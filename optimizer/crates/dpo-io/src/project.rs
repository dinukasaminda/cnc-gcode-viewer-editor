use crate::{import_bytes, read_bounded, sha256, Error, ImportLimits, ImportedModel, Result};
use dpo_core::{Project, RegionMask, SCHEMA_VERSION};
use dpo_mesh::Mesh;
use std::io::Write;
use std::path::Path;

const MANIFEST: &str = "project.json";
const SOURCE: &str = "source.bin";
const MAX_MANIFEST_BYTES: usize = 4 * 1024 * 1024;
/// Optional saved orientation (Model stage), bound to the source bytes.
const ORIENTATION: &str = "orientation.json";
const MAX_ORIENTATION_BYTES: usize = 4096;
const ORIENTATION_FORMAT: &str = "dhorix-orientation";

/// Versioned contents of `orientation.json`. Unknown fields are rejected.
#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedOrientation {
    format: String,
    version: u32,
    source_sha256: String,
    /// Degrees about the source X, then Y, then Z axes; the part rests on its lowest point.
    rotation_deg: [f64; 3],
}

fn check_rotation(rotation_deg: [f64; 3]) -> Result<()> {
    if rotation_deg
        .iter()
        .any(|d| !d.is_finite() || d.abs() > 3600.)
    {
        return Err(Error::Validation(dpo_core::ValidationError(
            "saved orientation angles must be finite degrees".into(),
        )));
    }
    Ok(())
}

/// Prototype directory format: source.bin is the exact input, project.json is versioned.
/// Refuse any existing target, including symlinks. No source path is used as output.
pub fn create_project(
    path: &Path,
    name: &str,
    imported: &ImportedModel,
    regions: Vec<RegionMask>,
) -> Result<Project> {
    let project = Project {
        schema_version: SCHEMA_VERSION,
        name: name.into(),
        source: imported.source.clone(),
        regions,
        face_sets: Vec::new(),
    };
    save_project(path, &project, &imported.source_bytes)?;
    Ok(project)
}

/// Save a validated project snapshot and its exact preserved source to a new directory.
/// Hash/length validation happens before creating any output. Geometry edits are not saved here.
pub fn save_project(path: &Path, project: &Project, source_bytes: &[u8]) -> Result<()> {
    save_project_oriented(path, project, source_bytes, None)
}

/// Like `save_project`, also recording a Model-stage orientation (degrees about the
/// source X, then Y, then Z axes) in `orientation.json`. `project.json` is unchanged,
/// so readers that do not know the file still open the project as imported.
pub fn save_project_oriented(
    path: &Path,
    project: &Project,
    source_bytes: &[u8],
    rotation_deg: Option<[f64; 3]>,
) -> Result<()> {
    save_with_workspace(path, project, source_bytes, rotation_deg, None)
}

pub(crate) fn save_with_workspace(
    path: &Path,
    project: &Project,
    source_bytes: &[u8],
    rotation_deg: Option<[f64; 3]>,
    workspace: Option<&[u8]>,
) -> Result<()> {
    project.validate()?;
    let orientation = match rotation_deg {
        Some(rotation_deg) => {
            check_rotation(rotation_deg)?;
            Some(serde_json::to_vec_pretty(&SavedOrientation {
                format: ORIENTATION_FORMAT.into(),
                version: 1,
                source_sha256: project.source.sha256.clone(),
                rotation_deg,
            })?)
        }
        None => None,
    };
    if source_bytes.len() as u64 != project.source.byte_length
        || sha256(source_bytes) != project.source.sha256
    {
        return Err(Error::Integrity(
            "source bytes do not match the project snapshot".into(),
        ));
    }
    let manifest = serde_json::to_vec_pretty(project)?;
    if manifest.len() > MAX_MANIFEST_BYTES {
        return Err(Error::Limit("project manifest bytes"));
    }
    // Verify stored indices against a fresh bounded import of the preserved bytes,
    // not against a caller-supplied or possibly transformed display mesh.
    if !project.face_sets.is_empty() {
        let mesh = import_bytes(
            source_bytes,
            project.source.format,
            project.source.input_units,
            ImportLimits::default(),
        )?;
        dpo_mesh::validate_face_sets(&mesh, &project.face_sets)?;
    }
    // Validate fully before reserving the destination. The manifest is published last.
    std::fs::create_dir(path)?;
    // Use create_new at the destination too: a racing writer cannot be overwritten.
    // On an I/O failure leave the incomplete directory for inspection, never recursively delete it.
    write_new(&path.join(SOURCE), source_bytes)?;
    if let Some(orientation) = orientation {
        write_new(&path.join(ORIENTATION), &orientation)?;
    }
    if let Some(workspace) = workspace {
        write_new(&path.join(crate::workspace::FILE_NAME), workspace)?;
    }
    write_new(&path.join(MANIFEST), &manifest)?;
    Ok(())
}

/// The saved orientation of an opened project, if it has one. A file for other
/// source bytes, an unknown version or invalid angles is rejected, never ignored.
pub fn load_project_orientation(path: &Path, project: &Project) -> Result<Option<[f64; 3]>> {
    let file = path.join(ORIENTATION);
    let metadata = match std::fs::symlink_metadata(&file) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if metadata.file_type().is_symlink() {
        return Err(Error::Integrity(format!(
            "project entry {ORIENTATION} must not be a symlink"
        )));
    }
    let saved: SavedOrientation =
        serde_json::from_slice(&read_bounded(&file, MAX_ORIENTATION_BYTES)?)?;
    if saved.format != ORIENTATION_FORMAT || saved.version != 1 {
        return Err(Error::Validation(dpo_core::ValidationError(format!(
            "unsupported orientation file {} version {}",
            saved.format, saved.version
        ))));
    }
    if saved.source_sha256 != project.source.sha256 {
        return Err(Error::Integrity(
            "saved orientation belongs to different source bytes".into(),
        ));
    }
    check_rotation(saved.rotation_deg)?;
    Ok(Some(saved.rotation_deg))
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

pub fn load_project(path: &Path, limits: ImportLimits) -> Result<(Project, Mesh)> {
    let (project, imported) = load_project_source(path, limits)?;
    Ok((project, imported.mesh))
}

/// Reopen both geometry and the already verified source bytes without a second file read.
pub fn load_project_source(path: &Path, limits: ImportLimits) -> Result<(Project, ImportedModel)> {
    for child in [MANIFEST, SOURCE] {
        if std::fs::symlink_metadata(path.join(child))?
            .file_type()
            .is_symlink()
        {
            return Err(Error::Integrity(format!(
                "project entry {child} must not be a symlink"
            )));
        }
    }
    let manifest = read_bounded(&path.join(MANIFEST), MAX_MANIFEST_BYTES)?;
    let project = crate::project_schema::decode(&manifest)?;
    let bytes = read_bounded(&path.join(SOURCE), limits.max_bytes)?;
    if bytes.len() as u64 != project.source.byte_length || sha256(&bytes) != project.source.sha256 {
        return Err(Error::Integrity(
            "source bytes do not match the recorded SHA-256 and length".into(),
        ));
    }
    let mesh = import_bytes(
        &bytes,
        project.source.format,
        project.source.input_units,
        limits,
    )?;
    dpo_mesh::validate_face_sets(&mesh, &project.face_sets)?;
    let imported = ImportedModel {
        mesh,
        source: project.source.clone(),
        source_bytes: bytes,
    };
    Ok((project, imported))
}
