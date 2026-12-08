//! Writing a robot as a new `.dhx` project: `project.py`, one OBJ file per
//! meshed component in `meshes/`, the guide, and the matching build cache so
//! the project opens without Python until it is edited.
use super::python::{self, PROJECT_FILE};
use super::spec::{
    Build, ComponentSpec, Finish, JointMotion, JointSpec, Material, MeshSpec, MotionSpec, PartSpec,
    PidSetting, RobotSpec, Servo,
};
use crate::robot_parts::{collider, obj_text, RobotFolder};
use crate::{Error, Result};
use dpo_core::BodyShape;
use dpo_mesh::primitives;
use dpo_robot::joints::{attachment, kind, JointKind};
use dpo_robot::model::Shape;
use dpo_robot::motion::presets;
use std::collections::BTreeMap;
use std::path::Path;

/// The project guide (`docs/dhx/index.html` in the repository).
pub const DOCS_HTML: &str = include_str!("../../../../docs/dhx/index.html");

/// Stable file stem: ASCII letters, digits, `_` and `-`.
fn stem(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let s = s.trim_start_matches('.').to_string();
    if s.is_empty() {
        "unnamed".into()
    } else {
        s
    }
}

/// A Python number, rounded to 0.001.
fn num(v: f64) -> String {
    let r = (v * 1000.).round() / 1000.;
    let r = if r == 0. { 0. } else { r };
    format!("{r}")
}

fn vec3(v: [f64; 3]) -> String {
    format!("({}, {}, {})", num(v[0]), num(v[1]), num(v[2]))
}

/// A Python string literal (JSON strings are valid Python literals).
fn text(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

fn color_name(c: [u8; 3]) -> String {
    format!("pla_{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// `project.py` lines, with the line each item is defined on.
struct Source {
    lines: Vec<String>,
}

impl Source {
    fn push(&mut self, line: impl Into<String>) -> String {
        self.lines.push(line.into());
        format!("{PROJECT_FILE}:{}", self.lines.len())
    }
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    std::io::Write::write_all(&mut file, bytes)?;
    Ok(())
}

/// Writes `robot` as a new project folder `out` (which must not exist) and
/// returns the number of files written.
pub fn export_new(robot: &RobotFolder, out: &Path, project_name: &str) -> Result<usize> {
    if out.exists() || out.is_symlink() {
        return Err(Error::Parse(format!("{} already exists", out.display())));
    }
    std::fs::create_dir(out)?;
    let model = &robot.model;
    let mut src = Source { lines: Vec::new() };
    for line in [
        format!(
            "\"\"\"{}: exported from Dhorix.",
            project_name.replace('"', "'")
        ),
        String::new(),
        "Millimetres, degrees, kilograms; X forward, Y left, Z up. Each component's".into(),
        "frame sits on the pivot of the joint that moves it. Masses are as entered.".into(),
        "Edit anything (shapes are CadQuery) and the Robot lab reloads.".into(),
        "\"\"\"".into(),
        String::new(),
        "import cadquery as cq".into(),
        "import dhorix as dx".into(),
        String::new(),
    ] {
        src.push(line);
    }
    let root = model.links[model.root()].name.clone();
    src.push(format!(
        "robot = dx.Robot({}, root={})",
        text(&model.name),
        text(&root)
    ));
    // Materials: one per link colour (densities are estimates: masses are written).
    let mut colors = BTreeMap::new();
    for link in &model.links {
        let c = link.color.unwrap_or([200, 200, 200]);
        colors.entry(color_name(c)).or_insert(c);
    }
    let mut materials = Vec::new();
    for (name, c) in &colors {
        let description = "Printed PLA; density and fill estimate computed masses";
        let where_ = src.push(format!(
            "robot.material({}, color_rgb=({}, {}, {}), finish=\"matte\", density_g_cm3=1.24, \
             fill_fraction=0.3, description={})",
            text(name),
            c[0],
            c[1],
            c[2],
            text(description)
        ));
        materials.push(Material {
            name: name.clone(),
            color_rgb: *c,
            finish: Finish::Matte,
            density_g_cm3: 1.24,
            fill_fraction: 0.3,
            description: description.into(),
            r#where: where_,
        });
    }
    src.push("");
    let mut meshes = Vec::new();
    let mut components = Vec::new();
    let mut files = 0;
    for (i, (link, part)) in model.links.iter().zip(&robot.parts).enumerate() {
        let material = color_name(link.color.unwrap_or([200, 200, 200]));
        let var = format!("c{i}");
        let description = "Rigid component";
        let c_where = src.push(format!(
            "{var} = robot.component({}, mass_kg={}, foot={}, description={})",
            text(&link.name),
            num(link.mass_kg),
            if link.foot { "True" } else { "False" },
            text(description)
        ));
        let (shape_code, origin, mesh) = match part {
            Some(part) => {
                let file = format!("meshes/{}.obj", stem(&link.name));
                write_new(&out.join(&file), obj_text(&part.mesh).as_bytes())?;
                files += 1;
                (
                    format!("dx.mesh_file({})", text(&file)),
                    [0.; 3],
                    MeshSpec::File { file },
                )
            }
            None => {
                let (code, body) = match link.shape {
                    Shape::Box { size_mm } => (
                        format!(
                            "cq.Workplane(\"XY\").box({}, {}, {})",
                            num(size_mm[0]),
                            num(size_mm[1]),
                            num(size_mm[2])
                        ),
                        BodyShape::Box { size_mm },
                    ),
                    Shape::Cylinder {
                        diameter_mm,
                        length_mm,
                    } => (
                        format!(
                            "cq.Workplane(\"XY\").cylinder({}, {})",
                            num(length_mm),
                            num(diameter_mm / 2.)
                        ),
                        BodyShape::Cylinder {
                            diameter_mm,
                            height_mm: length_mm,
                        },
                    ),
                    Shape::Sphere { diameter_mm } => (
                        format!("cq.Workplane(\"XY\").sphere({})", num(diameter_mm / 2.)),
                        BodyShape::Sphere { diameter_mm },
                    ),
                };
                let mesh =
                    primitives::shape_mesh(&body).map_err(|e| Error::Parse(e.to_string()))?;
                (
                    code,
                    link.offset_mm,
                    MeshSpec::Triangles {
                        vertices_mm: mesh.vertices_mm,
                        triangles: mesh.triangles,
                    },
                )
            }
        };
        let p_where = src.push(format!(
            "{var}.part(\"shell\", {}, {shape_code}, origin_mm={})",
            text(&material),
            vec3(origin)
        ));
        meshes.push(mesh);
        components.push(ComponentSpec {
            name: link.name.clone(),
            foot: link.foot,
            mass_kg: Some(link.mass_kg),
            description: description.into(),
            parts: vec![PartSpec {
                name: "shell".into(),
                material,
                mesh: meshes.len() - 1,
                origin_mm: origin,
                rotation_deg: [0.; 3],
                r#where: p_where,
            }],
            r#where: c_where,
        });
    }
    src.push("");
    let collider = collider(robot)?;
    let mut joints = Vec::new();
    let mut servos = Vec::new();
    for (j, joint) in model.joints.iter().enumerate() {
        let ring = collider.as_ref().and_then(|c| attachment(model, c, j));
        let motion = match ring.map(|r| kind(joint.axis, &r)) {
            Some(JointKind::Hinge) => JointMotion::Hinge,
            _ => JointMotion::Turn,
        };
        let motion_name = if motion == JointMotion::Hinge {
            "hinge"
        } else {
            "turn"
        };
        let description = "Revolute joint: pivot and axis in the parent's frame";
        let pivot = joint.origin_mm.map(|v| (v * 1000.).round() / 1000.);
        let where_ = src.push(format!(
            "robot.joint({}, {}, {}, pivot_mm={}, axis={}, limits_deg=({}, {}), motion={}, \
             description={})",
            text(&joint.name),
            text(&joint.parent),
            text(&joint.child),
            vec3(pivot),
            vec3(joint.axis),
            num(joint.limits_deg[0]),
            num(joint.limits_deg[1]),
            text(motion_name),
            text(description)
        ));
        joints.push(JointSpec {
            name: joint.name.clone(),
            parent: joint.parent.clone(),
            child: joint.child.clone(),
            pivot_mm: pivot,
            axis: joint.axis,
            limits_deg: joint.limits_deg,
            motion,
            description: description.into(),
            r#where: where_,
        });
        let where_ = src.push(format!(
            "robot.servo({}, \"entered rating\", torque_nm={}, speed_dps={})",
            text(&joint.name),
            num(joint.max_torque_nm),
            num(joint.max_speed_dps)
        ));
        servos.push(Servo {
            joint: joint.name.clone(),
            model: "entered rating".into(),
            torque_nm: joint.max_torque_nm,
            speed_dps: joint.max_speed_dps,
            mass_g: 0.,
            r#where: where_,
        });
    }
    src.push("");
    let mut motions = Vec::new();
    for m in presets(model) {
        let frames: Vec<String> = m
            .keyframes
            .iter()
            .map(|k| {
                let angles: Vec<String> = k
                    .angles_deg
                    .iter()
                    .map(|(j, a)| format!("{}: {}", text(j), num(*a)))
                    .collect();
                format!("({}, {{{}}})", num(k.time_s), angles.join(", "))
            })
            .collect();
        let where_ = src.push(format!(
            "robot.motion({}, [{}])",
            text(&m.name),
            frames.join(", ")
        ));
        motions.push(MotionSpec {
            name: m.name,
            keyframes: m.keyframes,
            description: String::new(),
            r#where: where_,
        });
    }
    let mut pid = Vec::new();
    for j in &model.joints {
        let r = j.max_torque_nm;
        let target = j.limits_deg[1].min(30.);
        let where_ = src.push(format!(
            "robot.pid({}, kp={}, ki={}, kd={}, target_deg={})",
            text(&j.name),
            num(4. * r),
            num(2. * r),
            num(0.2 * r),
            num(target)
        ));
        pid.push(PidSetting {
            joint: j.name.clone(),
            kp: (4. * r * 1000.).round() / 1000.,
            ki: (2. * r * 1000.).round() / 1000.,
            kd: (0.2 * r * 1000.).round() / 1000.,
            start_deg: 0.,
            target_deg: (target * 1000.).round() / 1000.,
            duration_s: 1.5,
            max_overshoot_pct: 5.,
            r#where: where_,
        });
    }
    let mut code = src.lines.join("\n");
    code.push('\n');
    write_new(&out.join(PROJECT_FILE), code.as_bytes())?;
    write_new(&out.join("docs/index.html"), DOCS_HTML.as_bytes())?;
    files += 2;
    let build = Build {
        api_version: 1,
        robot: RobotSpec {
            name: model.name.clone(),
            root,
            origin_mm: [0.; 3],
            description: String::new(),
            materials,
            components,
            joints,
            servos,
            motions,
            pid,
        },
        world: None,
        meshes,
        files: vec![PROJECT_FILE.into()],
    };
    let key = python::key(out)?;
    python::store(out, &key, &build);
    Ok(files + 1)
}
