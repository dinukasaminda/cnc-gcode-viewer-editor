//! Robot part folders: link meshes for editing in Blender or another modeller.
//!
//! A folder holds `robot.json`, one OBJ per link in `parts/` (link frame,
//! millimetres), a `parts.json` manifest of the exported part hashes, a
//! `robot.urdf` for other robotics tools (see [`crate::robot_urdf`]) and two
//! Blender scripts (see [`crate::robot_blender`]). Export and import always
//! create a new folder; the folder a modeller edited is read, never changed.
//!
//! On import, a part whose bytes still match the manifest keeps its link as it
//! was. A changed part becomes the link's mesh: its bytes are copied exactly,
//! its bounding box becomes the link's collision box, its volume centroid the
//! link's centre of mass, and its volume optionally sets the mass.
use crate::ImportLimits;
use crate::{import_bytes, read_bounded, robot_blender, sha256, write_obj_new, Error, Result};
use dpo_core::{BodyShape, LengthUnit, MeshFormat};
use dpo_mesh::{inspect, primitives, Mesh};
use dpo_robot::collision::{Collider, LinkGeometry};
use dpo_robot::edit::{apply_edits_moving, RobotEdits};
use dpo_robot::model::{Link, LinkMesh, RobotModel, Shape, MAX_BYTES};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const ROBOT_FILE: &str = "robot.json";
pub const PARTS_DIR: &str = "parts";
pub const MANIFEST_FILE: &str = "parts.json";
const MANIFEST_FORMAT: &str = "dhorix-robot-parts";
/// Largest accepted part extent; larger usually means metres read as mm.
const MAX_PART_MM: f64 = 5000.;
/// Per-part bounds: robot links are small parts, not whole scans.
const PART_LIMITS: ImportLimits = ImportLimits {
    max_bytes: 32 * 1024 * 1024,
    max_vertices: 250_000,
    max_triangles: 250_000,
    max_objects: 64,
};

/// A robot and the verified mesh bytes of its mesh links (by link index).
#[derive(Clone, Debug)]
pub struct RobotFolder {
    pub model: RobotModel,
    pub parts: Vec<Option<Part>>,
}

#[derive(Clone, Debug)]
pub struct Part {
    pub bytes: Vec<u8>,
    pub mesh: Mesh,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: String,
    version: u32,
    parts: Vec<ManifestPart>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestPart {
    pub link: String,
    pub file: String,
    pub sha256: String,
    /// True when the part is the link's primitive shape, not an imported mesh.
    pub primitive: bool,
}

/// Part file for a link name: ASCII letters, digits, `_` and `-` are kept.
pub fn part_file(link: &str) -> String {
    let stem: String = link
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{PARTS_DIR}/{}.obj", stem.trim_start_matches('.'))
}

fn part_files(model: &RobotModel) -> Result<Vec<String>> {
    let files: Vec<String> = model.links.iter().map(|l| part_file(&l.name)).collect();
    let unique: HashSet<&String> = files.iter().collect();
    if unique.len() != files.len() {
        return Err(Error::Parse(
            "link names must stay distinct as part file names (letters, digits, _ and -)".into(),
        ));
    }
    Ok(files)
}

fn robot_error(error: dpo_robot::Error) -> Error {
    Error::Parse(format!("robot: {error}"))
}

/// Rejects a symlinked part so a folder cannot point outside itself.
fn read_part(folder: &Path, file: &str) -> Result<Option<Vec<u8>>> {
    let path = folder.join(file);
    match std::fs::symlink_metadata(&path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(Error::Parse(format!(
            "{file} is a symbolic link; parts must be regular files"
        ))),
        Ok(_) => Ok(Some(read_bounded(&path, PART_LIMITS.max_bytes)?)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub(crate) fn parse_part(bytes: &[u8]) -> Result<Mesh> {
    import_bytes(bytes, MeshFormat::Obj, LengthUnit::Millimetres, PART_LIMITS)
}

/// `path` is a robot folder or its `robot.json`.
fn split_robot_path(path: &Path) -> (PathBuf, PathBuf) {
    if path.is_dir() {
        (path.to_path_buf(), path.join(ROBOT_FILE))
    } else {
        let folder = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        (folder, path.to_path_buf())
    }
}

/// Loads a robot folder (`robot.json`) or a `.dhx` project, verifying each
/// mesh link's bytes against its hash.
pub fn load_robot(path: &Path) -> Result<RobotFolder> {
    if crate::dhx::is_project(path) {
        return crate::dhx::load(path).map(|p| p.folder);
    }
    let (folder, file) = split_robot_path(path);
    let model = RobotModel::from_json(&read_bounded(&file, MAX_BYTES)?).map_err(robot_error)?;
    let mut parts = Vec::with_capacity(model.links.len());
    for link in &model.links {
        let Some(mesh) = &link.mesh else {
            parts.push(None);
            continue;
        };
        let bytes = read_part(&folder, &mesh.file)?
            .ok_or_else(|| Error::Integrity(format!("missing {}", mesh.file)))?;
        if sha256(&bytes) != mesh.sha256 {
            return Err(Error::Integrity(format!(
                "{} changed since the robot was saved",
                mesh.file
            )));
        }
        let parsed = parse_part(&bytes)?;
        parts.push(Some(Part {
            bytes,
            mesh: parsed,
        }));
    }
    Ok(RobotFolder { model, parts })
}

/// Mesh of a link's primitive shape, in the link frame.
pub fn primitive_mesh(link: &Link) -> Result<Mesh> {
    let shape = match link.shape {
        Shape::Box { size_mm } => BodyShape::Box { size_mm },
        Shape::Cylinder {
            diameter_mm,
            length_mm,
        } => BodyShape::Cylinder {
            diameter_mm,
            height_mm: length_mm,
        },
        Shape::Sphere { diameter_mm } => BodyShape::Sphere { diameter_mm },
    };
    let mut mesh = primitives::shape_mesh(&shape)?;
    for v in &mut mesh.vertices_mm {
        *v = std::array::from_fn(|i| v[i] + link.offset_mm[i]);
    }
    if let Some(object) = mesh.objects.first_mut() {
        object.name = link.name.clone();
    }
    Ok(mesh)
}

/// The mesh shown for each link: its imported mesh or its primitive shape.
pub fn link_meshes(robot: &RobotFolder) -> Result<Vec<Mesh>> {
    robot
        .model
        .links
        .iter()
        .zip(&robot.parts)
        .map(|(link, part)| match part {
            Some(part) => Ok(part.mesh.clone()),
            None => primitive_mesh(link),
        })
        .collect()
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct PartsExport {
    pub folder: PathBuf,
    pub parts: Vec<ManifestPart>,
}

/// Writes a new folder with the robot, one OBJ per link, the manifest and the
/// Blender scripts. The folder must not exist; its parent must.
pub fn export_parts_new(robot: &RobotFolder, folder: &Path) -> Result<PartsExport> {
    let files = part_files(&robot.model)?;
    std::fs::create_dir(folder)?;
    std::fs::create_dir(folder.join(PARTS_DIR))?;
    let mut model = robot.model.clone();
    let mut manifest = Vec::with_capacity(files.len());
    for ((link, part), file) in model.links.iter_mut().zip(&robot.parts).zip(&files) {
        let hash = match part {
            Some(part) => {
                write_new(&folder.join(file), &part.bytes)?;
                let hash = sha256(&part.bytes);
                if let Some(mesh) = &mut link.mesh {
                    mesh.file = file.clone();
                    mesh.sha256 = hash.clone();
                }
                hash
            }
            None => write_obj_new(&folder.join(file), &primitive_mesh(link)?)?.sha256,
        };
        manifest.push(ManifestPart {
            link: link.name.clone(),
            file: file.clone(),
            sha256: hash,
            primitive: part.is_none(),
        });
    }
    write_new(
        &folder.join(ROBOT_FILE),
        model.to_json().map_err(robot_error)?.as_bytes(),
    )?;
    let manifest_json = serde_json::to_string_pretty(&Manifest {
        format: MANIFEST_FORMAT.into(),
        version: 1,
        parts: manifest.clone(),
    })?;
    write_new(&folder.join(MANIFEST_FILE), manifest_json.as_bytes())?;
    write_new(
        &folder.join(crate::robot_urdf::URDF_FILE),
        crate::robot_urdf::urdf(&model, &files).as_bytes(),
    )?;
    let absolute = std::fs::canonicalize(folder)?;
    let scripts = robot_blender::scripts(&model, &absolute, &files);
    write_new(
        &folder.join(robot_blender::IMPORT_SCRIPT),
        scripts.import.as_bytes(),
    )?;
    write_new(
        &folder.join(robot_blender::EXPORT_SCRIPT),
        scripts.export.as_bytes(),
    )?;
    Ok(PartsExport {
        folder: folder.to_path_buf(),
        parts: manifest,
    })
}

/// How an imported part sets its link's mass.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum MassMode {
    /// Keep the link's entered mass.
    Keep,
    /// Mass = mesh volume × effective density (solid density × fill fraction).
    Density { g_per_cm3: f64 },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PartChange {
    pub link: String,
    pub file: String,
    pub volume_mm3: f64,
    pub size_before_mm: [f64; 3],
    pub size_after_mm: [f64; 3],
    pub mass_before_kg: f64,
    pub mass_after_kg: f64,
}

#[derive(Clone, Debug)]
pub struct PartsImport {
    pub export: PartsExport,
    pub changed: Vec<PartChange>,
    /// Links whose part file was missing; they keep their previous geometry.
    pub missing: Vec<String>,
}

/// Volume, volume centroid and bounds of a closed, outward mesh (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MassProperties {
    pub volume_mm3: f64,
    pub centroid_mm: [f64; 3],
    pub min_mm: [f64; 3],
    pub max_mm: [f64; 3],
}

pub fn mesh_mass_properties(mesh: &Mesh) -> Result<MassProperties> {
    let report = inspect(mesh)?;
    let volume = report
        .volume_mm3
        .filter(|v| *v > 0.)
        .ok_or_else(|| Error::Parse("part must be a closed, outward-wound mesh".into()))?;
    let mut moment = [0.; 3];
    let mut signed = 0.;
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.vertices_mm[i]);
        let v = (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]))
            / 6.;
        signed += v;
        for i in 0..3 {
            moment[i] += v * (a[i] + b[i] + c[i]) / 4.;
        }
    }
    let centroid = moment.map(|m| m / signed);
    Ok(MassProperties {
        volume_mm3: volume,
        centroid_mm: centroid,
        min_mm: report.bounds_mm.min,
        max_mm: report.bounds_mm.max,
    })
}

/// Whether `mesh` is the link's current geometry, within the 1e-6 mm text
/// precision modellers write (vertex order kept, as Blender does).
fn same_geometry(link: &Link, mesh: &Mesh) -> Result<bool> {
    const TOLERANCE_MM: f64 = 1e-4;
    let close = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() <= TOLERANCE_MM);
    match &link.mesh {
        None => {
            let reference = primitive_mesh(link)?;
            Ok(reference.triangles.len() == mesh.triangles.len()
                && reference.vertices_mm.len() == mesh.vertices_mm.len()
                && reference
                    .vertices_mm
                    .iter()
                    .zip(&mesh.vertices_mm)
                    .all(|(a, b)| close(*a, *b)))
        }
        Some(saved) => Ok(saved.triangles == mesh.triangles.len()
            && match mesh_mass_properties(mesh) {
                Ok(props) => {
                    (props.volume_mm3 - saved.volume_mm3).abs() <= 1e-6 * saved.volume_mm3.max(1.)
                        && close(props.centroid_mm, saved.centroid_mm)
                }
                Err(_) => false,
            }),
    }
}

fn read_manifest(folder: &Path) -> Result<Manifest> {
    let bytes = read_bounded(&folder.join(MANIFEST_FILE), MAX_BYTES)?;
    let manifest: Manifest = serde_json::from_slice(&bytes)?;
    if manifest.format != MANIFEST_FORMAT || manifest.version != 1 {
        return Err(Error::Parse("unsupported parts manifest".into()));
    }
    Ok(manifest)
}

/// Reads an edited parts folder and writes the updated robot to a new folder.
pub fn import_parts_new(edited: &Path, out: &Path, mass: MassMode) -> Result<PartsImport> {
    if let MassMode::Density { g_per_cm3 } = mass {
        if !(g_per_cm3.is_finite() && (0.01..=25.).contains(&g_per_cm3)) {
            return Err(Error::Parse("density must be 0.01–25 g/cm³".into()));
        }
    }
    let (folder, file) = split_robot_path(edited);
    let model = RobotModel::from_json(&read_bounded(&file, MAX_BYTES)?).map_err(robot_error)?;
    let manifest = read_manifest(&folder)?;
    let files = part_files(&model)?;
    let mut updated = model.clone();
    let mut parts = Vec::with_capacity(model.links.len());
    let (mut changed, mut missing) = (Vec::new(), Vec::new());
    for (link, file) in updated.links.iter_mut().zip(&files) {
        let Some(bytes) = read_part(&folder, file)? else {
            if link.mesh.is_some() {
                return Err(Error::Integrity(format!("missing {file}")));
            }
            missing.push(link.name.clone());
            parts.push(None);
            continue;
        };
        let hash = sha256(&bytes);
        let entry = manifest.parts.iter().find(|p| p.link == link.name);
        if let Some(entry) = entry.filter(|e| e.sha256 == hash) {
            // Unchanged since export: a primitive stays a primitive.
            let mesh = parse_part(&bytes)?;
            parts.push((!entry.primitive).then_some(Part { bytes, mesh }));
            continue;
        }
        let mesh = parse_part(&bytes)?;
        if same_geometry(link, &mesh)? {
            // Rewritten (e.g. by Blender) without a shape change.
            let keep = link.mesh.is_some();
            parts.push(keep.then_some(Part { bytes, mesh }));
            continue;
        }
        let MassProperties {
            volume_mm3: volume,
            centroid_mm: centroid,
            min_mm: min,
            max_mm: max,
        } = mesh_mass_properties(&mesh).map_err(|e| Error::Parse(format!("{file}: {e}")))?;
        let size: [f64; 3] = std::array::from_fn(|i| (max[i] - min[i]).max(0.1));
        if size.iter().any(|s| *s > MAX_PART_MM) {
            return Err(Error::Parse(format!(
                "{file} is {:.0} × {:.0} × {:.0} mm; parts are read in millimetres, so check \
                 the export units",
                size[0], size[1], size[2]
            )));
        }
        let before = (link.shape.half_extents().map(|h| 2. * h), link.mass_kg);
        link.shape = Shape::Box { size_mm: size };
        link.offset_mm = std::array::from_fn(|i| (min[i] + max[i]) / 2.);
        if let MassMode::Density { g_per_cm3 } = mass {
            link.mass_kg = (volume / 1000. * g_per_cm3 / 1000.).max(1e-6);
        }
        link.mesh = Some(LinkMesh {
            file: file.clone(),
            sha256: hash,
            volume_mm3: volume,
            centroid_mm: centroid,
            triangles: mesh.triangles.len(),
        });
        changed.push(PartChange {
            link: link.name.clone(),
            file: file.clone(),
            volume_mm3: volume,
            size_before_mm: before.0,
            size_after_mm: size,
            mass_before_kg: before.1,
            mass_after_kg: link.mass_kg,
        });
        parts.push(Some(Part { bytes, mesh }));
    }
    updated.validate().map_err(robot_error)?;
    let export = export_parts_new(
        &RobotFolder {
            model: updated,
            parts,
        },
        out,
    )?;
    Ok(PartsImport {
        export,
        changed,
        missing,
    })
}

/// Mesh collision geometry for every link when any link has an imported mesh
/// (primitive links use their tessellated shapes); `None` for all-primitive
/// robots, whose box checks are already exact enough.
pub fn collider(robot: &RobotFolder) -> Result<Option<Collider>> {
    if robot.parts.iter().all(Option::is_none) {
        return Ok(None);
    }
    let links = link_meshes(robot)?
        .iter()
        .map(|mesh| Some(LinkGeometry::new(&mesh.vertices_mm, &mesh.triangles)))
        .collect();
    Ok(Some(Collider::new(links)))
}

/// OBJ text of a part mesh (millimetres, round-trippable numbers).
pub(crate) fn obj_text(mesh: &Mesh) -> String {
    use std::fmt::Write;
    let mut text = String::from("# Dhorix robot part; link frame, millimetres\n");
    for [x, y, z] in &mesh.vertices_mm {
        let _ = writeln!(text, "v {x} {y} {z}");
    }
    for [a, b, c] in &mesh.triangles {
        let _ = writeln!(text, "f {} {} {}", a + 1, b + 1, c + 1);
    }
    text
}

/// `folder` with `edits` applied. Moved pivots keep every part where it is:
/// a moved link's mesh is rewritten in its new frame (new bytes and hash).
pub fn edit_folder(folder: &RobotFolder, edits: &RobotEdits) -> Result<RobotFolder> {
    let edited = apply_edits_moving(&folder.model, edits).map_err(robot_error)?;
    let mut model = edited.model;
    let mut parts = folder.parts.clone();
    for (link, shift) in edited.moved {
        let Some(part) = parts.get_mut(link).and_then(Option::as_mut) else {
            continue;
        };
        let mut mesh = part.mesh.clone();
        for v in &mut mesh.vertices_mm {
            for k in 0..3 {
                v[k] -= shift[k];
            }
        }
        let bytes = obj_text(&mesh).into_bytes();
        let mesh = parse_part(&bytes)?;
        if let Some(saved) = &mut model.links[link].mesh {
            saved.sha256 = sha256(&bytes);
        }
        *part = Part { bytes, mesh };
    }
    Ok(RobotFolder { model, parts })
}
