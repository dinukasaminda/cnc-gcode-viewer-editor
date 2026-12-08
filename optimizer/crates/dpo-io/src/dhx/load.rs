//! Loading a `.dhx` project (a folder with `project.py`) into a robot.
use super::python::{self, PROJECT_FILE};
use super::spec::{Build, ComponentSpec, Material, MeshSpec, PidSetting};
use crate::robot_parts::{
    mesh_mass_properties, obj_text, parse_part, part_file, Part, RobotFolder,
};
use crate::{read_bounded, sha256, Error, Result};
use dpo_mesh::{primitives, Mesh};
use dpo_robot::model::{Joint, Link, LinkMesh, RobotModel, Shape, FORMAT as ROBOT_FORMAT};
use dpo_robot::motion::Motion;
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

const MAX_MESH_FILE_BYTES: usize = 64 * 1024 * 1024;
/// Rating used when no servo is given for a joint.
const DEFAULT_TORQUE_NM: f64 = 0.21;
const DEFAULT_SPEED_DPS: f64 = 600.;

/// A loaded project: the robot plus its motions and PID settings.
#[derive(Clone, Debug)]
pub struct Project {
    pub root: PathBuf,
    pub name: String,
    pub folder: RobotFolder,
    pub motions: Vec<Motion>,
    pub pid: Vec<PidSetting>,
    pub materials: Vec<Material>,
    /// Joints without a servo (default ratings were used).
    pub unrated_joints: Vec<String>,
    /// Project Python files in the order they ran (`project.py` first).
    pub files: Vec<String>,
    /// Components as `project.py` defined them, root first.
    pub components: Vec<ComponentSpec>,
    /// Per link (in model order): each triangle's material colour.
    pub triangle_colors: Vec<Vec<[u8; 3]>>,
    /// Python ran for this load (false: the cached build was current).
    pub rebuilt: bool,
    /// The playground `project.py` built with `dx.World`, if any.
    pub world: Option<dpo_robot::world::World>,
}

/// `path` is a project folder or its `project.py`.
pub fn is_project(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n == PROJECT_FILE)
        || (path.is_dir() && path.join(PROJECT_FILE).is_file())
}

/// The project folder for a folder or its `project.py`.
pub fn project_root(path: &Path) -> PathBuf {
    if path.is_dir() {
        path.to_path_buf()
    } else {
        path.parent().unwrap_or(Path::new(".")).to_path_buf()
    }
}

/// Places a part's mesh in its component: rotation, then origin.
pub fn place(mesh: &mut Mesh, rotation_deg: [f64; 3], origin: [f64; 3]) {
    let r = primitives::rotation_matrix(rotation_deg);
    for v in &mut mesh.vertices_mm {
        let p = *v;
        *v = std::array::from_fn(|i| r[i][0] * p[0] + r[i][1] * p[1] + r[i][2] * p[2] + origin[i]);
    }
}

/// A part's mesh: tessellated triangles, or an OBJ file inside the project.
pub(super) fn part_mesh(root: &Path, spec: &MeshSpec) -> std::result::Result<Mesh, String> {
    let mesh = match spec {
        MeshSpec::Triangles {
            vertices_mm,
            triangles,
        } => Mesh::single_object(vertices_mm.clone(), triangles.clone()),
        MeshSpec::File { file } => {
            let rel = Path::new(file);
            let inside =
                !file.is_empty() && rel.components().all(|c| matches!(c, Component::Normal(_)));
            if !inside || !file.ends_with(".obj") {
                return Err(format!(
                    "{file}: mesh files are .obj files inside the project folder"
                ));
            }
            let bytes = read_bounded(&root.join(rel), MAX_MESH_FILE_BYTES)
                .map_err(|e| format!("{file}: {e}"))?;
            parse_part(&bytes).map_err(|e| format!("{file}: {e}"))?
        }
    };
    mesh.validate().map_err(|e| e.to_string())?;
    Ok(mesh)
}

/// Merged mesh and mass properties of one component.
struct Built {
    mesh: Mesh,
    mass_kg: f64,
    centroid: [f64; 3],
    volume: f64,
    color: [u8; 3],
    /// Material colour of each triangle of `mesh`.
    triangle_colors: Vec<[u8; 3]>,
}

fn build_component(
    root: &Path,
    c: &ComponentSpec,
    build: &Build,
    materials: &BTreeMap<String, Material>,
) -> Result<Built> {
    let fail = |where_: &str, m: String| Error::Parse(format!("{where_}: {m}"));
    if c.parts.is_empty() {
        return Err(fail(
            &c.r#where,
            format!("component {} has no parts", c.name),
        ));
    }
    let mut merged = Mesh::single_object(Vec::new(), Vec::new());
    let (mut mass, mut moment, mut volume) = (0., [0.; 3], 0.);
    let mut color = None;
    let mut triangle_colors = Vec::new();
    for part in &c.parts {
        let material = materials
            .get(&part.material)
            .ok_or_else(|| fail(&part.r#where, format!("unknown material {}", part.material)))?;
        color.get_or_insert(material.color_rgb);
        let spec = build
            .meshes
            .get(part.mesh)
            .ok_or_else(|| fail(&part.r#where, "missing mesh".into()))?;
        let mut mesh = part_mesh(root, spec)
            .map_err(|m| fail(&part.r#where, format!("part {}: {m}", part.name)))?;
        place(&mut mesh, part.rotation_deg, part.origin_mm);
        if let Ok(p) = mesh_mass_properties(&mesh) {
            let m = p.volume_mm3 / 1e6 * material.density_g_cm3 * material.fill_fraction;
            mass += m;
            volume += p.volume_mm3;
            for (sum, c) in moment.iter_mut().zip(p.centroid_mm) {
                *sum += m * c;
            }
        } else if c.mass_kg.is_none() {
            return Err(fail(
                &part.r#where,
                format!(
                    "part {} is not a closed solid; give {} a mass_kg",
                    part.name, c.name
                ),
            ));
        }
        let offset = merged.vertices_mm.len();
        triangle_colors.extend(std::iter::repeat_n(
            material.color_rgb,
            mesh.triangles.len(),
        ));
        merged.vertices_mm.extend(&mesh.vertices_mm);
        merged
            .triangles
            .extend(mesh.triangles.iter().map(|t| t.map(|i| i + offset)));
    }
    merged.objects[0].triangle_count = merged.triangles.len();
    merged
        .validate()
        .map_err(|e| fail(&c.r#where, e.to_string()))?;
    let centroid = if mass > 0. {
        moment.map(|m| m / mass)
    } else {
        let (lo, hi) = bounds(&merged);
        std::array::from_fn(|k| (lo[k] + hi[k]) / 2.)
    };
    Ok(Built {
        mass_kg: c.mass_kg.unwrap_or(mass),
        mesh: merged,
        centroid,
        volume,
        color: color.unwrap_or([200, 200, 200]),
        triangle_colors,
    })
}

/// A foot's sole: the convex outline of its lowest vertices (within 1 mm).
fn sole(mesh: &Mesh) -> Vec<[f64; 3]> {
    let low = mesh
        .vertices_mm
        .iter()
        .map(|v| v[2])
        .fold(f64::INFINITY, f64::min);
    let bottom: Vec<[f64; 2]> = mesh
        .vertices_mm
        .iter()
        .filter(|v| v[2] <= low + 1.)
        .map(|v| [v[0], v[1]])
        .collect();
    dpo_robot::statics::convex_hull(&bottom)
        .into_iter()
        .take(256)
        .map(|p| [p[0], p[1], low])
        .collect()
}

fn bounds(mesh: &Mesh) -> ([f64; 3], [f64; 3]) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for v in &mesh.vertices_mm {
        for k in 0..3 {
            lo[k] = lo[k].min(v[k]);
            hi[k] = hi[k].max(v[k]);
        }
    }
    (lo, hi)
}

/// Loads a project: runs `project.py` unless its cached build is current,
/// then checks and assembles the robot. Errors name the Python file and line.
pub fn load(path: &Path) -> Result<Project> {
    let root = project_root(path);
    if !root.join(PROJECT_FILE).is_file() {
        return Err(Error::Parse(format!(
            "{}: no {PROJECT_FILE} in this folder",
            root.display()
        )));
    }
    let (build, rebuilt) = python::build(&root)?;
    assemble(&root, build, rebuilt)
}

/// Builds the robot from a runner output.
pub fn assemble(root: &Path, build: Build, rebuilt: bool) -> Result<Project> {
    let spec = &build.robot;
    let mut materials = BTreeMap::new();
    for m in &spec.materials {
        materials.insert(m.name.clone(), m.clone());
    }
    let mut components: Vec<&ComponentSpec> = spec.components.iter().collect();
    // Root first, then the order project.py gave.
    components.sort_by_key(|c| c.name != spec.root);
    if components.first().is_none_or(|c| c.name != spec.root) {
        return Err(Error::Parse(format!(
            "{}: root component {} is not defined",
            spec_where(&build),
            spec.root
        )));
    }
    let mut joints = Vec::new();
    let mut unrated = Vec::new();
    for j in &spec.joints {
        let servo = spec.servos.iter().find(|s| s.joint == j.name);
        if servo.is_none() {
            unrated.push(j.name.clone());
        }
        joints.push(Joint {
            name: j.name.clone(),
            parent: j.parent.clone(),
            child: j.child.clone(),
            origin_mm: j.pivot_mm,
            axis: j.axis,
            limits_deg: j.limits_deg,
            max_torque_nm: servo.map_or(DEFAULT_TORQUE_NM, |s| s.torque_nm),
            max_speed_dps: servo.map_or(DEFAULT_SPEED_DPS, |s| s.speed_dps),
        });
    }
    for s in &spec.servos {
        if !spec.joints.iter().any(|j| j.name == s.joint) {
            return Err(Error::Parse(format!("{}: no joint {}", s.r#where, s.joint)));
        }
    }
    let mut links = Vec::new();
    let mut parts = Vec::new();
    let mut triangle_colors = Vec::new();
    for c in &components {
        let built = build_component(root, c, &build, &materials)?;
        let bytes = obj_text(&built.mesh).into_bytes();
        let (lo, hi) = bounds(&built.mesh);
        let size: [f64; 3] = std::array::from_fn(|k| (hi[k] - lo[k]).max(0.1));
        links.push(Link {
            mesh: Some(LinkMesh {
                file: part_file(&c.name),
                sha256: sha256(&bytes),
                volume_mm3: built.volume,
                centroid_mm: built.centroid,
                triangles: built.mesh.triangles.len(),
            }),
            name: c.name.clone(),
            mass_kg: built.mass_kg,
            shape: Shape::Box { size_mm: size },
            offset_mm: std::array::from_fn(|k| (lo[k] + hi[k]) / 2.),
            foot: c.foot,
            color: Some(built.color),
            sole_mm: if c.foot {
                sole(&built.mesh)
            } else {
                Vec::new()
            },
        });
        let mesh = parse_part(&bytes)?;
        let colors = built.triangle_colors;
        triangle_colors.push(if colors.len() == mesh.triangles.len() {
            colors
        } else {
            Vec::new()
        });
        parts.push(Some(Part { mesh, bytes }));
    }
    let model = RobotModel {
        format: ROBOT_FORMAT.into(),
        version: dpo_robot::model::VERSION,
        name: spec.name.clone(),
        links,
        joints,
    };
    model
        .validate()
        .map_err(|e| Error::Parse(format!("{}: {e}", spec_where(&build))))?;
    for m in &spec.motions {
        for k in &m.keyframes {
            if let Some(j) = k
                .angles_deg
                .keys()
                .find(|j| !model.joints.iter().any(|x| x.name == **j))
            {
                return Err(Error::Parse(format!("{}: no joint {j}", m.r#where)));
            }
        }
    }
    for p in &spec.pid {
        if !model.joints.iter().any(|j| j.name == p.joint) {
            return Err(Error::Parse(format!("{}: no joint {}", p.r#where, p.joint)));
        }
    }
    Ok(Project {
        root: root.to_path_buf(),
        name: spec.name.clone(),
        motions: spec
            .motions
            .iter()
            .map(|m| Motion {
                name: m.name.clone(),
                keyframes: m.keyframes.clone(),
            })
            .collect(),
        pid: spec.pid.clone(),
        materials: materials.into_values().collect(),
        unrated_joints: unrated,
        files: build.files.clone(),
        components: components.into_iter().cloned().collect(),
        triangle_colors,
        folder: RobotFolder { model, parts },
        rebuilt,
        world: super::world::build_world(root, &build)?,
    })
}

fn spec_where(build: &Build) -> String {
    build
        .files
        .first()
        .cloned()
        .unwrap_or_else(|| PROJECT_FILE.into())
}
