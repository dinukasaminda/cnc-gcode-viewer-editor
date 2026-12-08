//! Bounded imports and a versioned directory-project prototype.
pub mod dhx;
mod export;
mod obj;
mod printer_profile;
mod project;
mod project_schema;
pub mod robot_blender;
pub mod robot_blender_fit;
pub mod robot_parts;
pub mod robot_urdf;
mod stl;
mod three_mf;
mod three_mf_model;
mod three_mf_write;
pub mod workspace;

use dpo_core::{LengthUnit, MeshFormat, SourceAsset, ValidationError, MAX_COORDINATE_MM};
use dpo_mesh::{Mesh, ObjectGroup};
pub use export::{write_obj_new, ExportedMesh};
pub use printer_profile::{
    load_printer_profile, parse_printer_profile, LoadedPrinterProfile, MAX_PRINTER_PROFILE_BYTES,
};
pub use project::{
    create_project, load_project, load_project_orientation, load_project_source, save_project,
    save_project_oriented,
};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, fs::File, io::Read, path::Path};
use thiserror::Error;
pub use three_mf_write::write_3mf_new;

#[derive(Debug, Error)]
pub enum Error {
    #[error(transparent)]
    PrinterProfile(#[from] dpo_core::PrinterProfileError),
    #[error("invalid printer profile JSON: {0}")]
    PrinterProfileJson(serde_json::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid mesh: {0}")]
    Parse(String),
    #[error("resource limit exceeded: {0}")]
    Limit(&'static str),
    #[error("unsupported input: {0}; supported formats are STL, triangulated OBJ and the documented 3MF geometry subset")]
    Unsupported(String),
    #[error(transparent)]
    Validation(#[from] ValidationError),
    #[error("invalid or incompatible project manifest: {0}")]
    Json(#[from] serde_json::Error),
    #[error("project integrity check failed: {0}")]
    Integrity(String),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy, Debug)]
pub struct ImportLimits {
    pub max_bytes: usize,
    pub max_vertices: usize,
    pub max_triangles: usize,
    pub max_objects: usize,
}

impl Default for ImportLimits {
    fn default() -> Self {
        Self {
            max_bytes: 64 * 1024 * 1024,
            max_vertices: 1_000_000,
            max_triangles: 1_000_000,
            max_objects: 10_000,
        }
    }
}

pub struct ImportedModel {
    pub mesh: Mesh,
    // Private to prevent callers changing the preserved bytes without a matching hash.
    source_bytes: Vec<u8>,
    source: SourceAsset,
}

impl ImportedModel {
    pub fn source(&self) -> &SourceAsset {
        &self.source
    }

    /// Exact immutable input bytes, independently of the working mesh.
    pub fn source_bytes(&self) -> &[u8] {
        &self.source_bytes
    }
}

pub fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(crate) fn read_bounded(path: &Path, max_bytes: usize) -> Result<Vec<u8>> {
    // Reject ordinary pipes/devices before opening, which could otherwise block.
    if !std::fs::metadata(path)?.is_file() {
        return Err(Error::Parse("input must be a regular file".into()));
    }
    let file = File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(Error::Parse("input must be a regular file".into()));
    }
    if metadata.len() > max_bytes as u64 {
        return Err(Error::Limit("file bytes"));
    }
    let mut bytes = Vec::new();
    file.take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() > max_bytes {
        return Err(Error::Limit("file bytes"));
    }
    Ok(bytes)
}

pub fn import_file(path: &Path, units: LengthUnit, limits: ImportLimits) -> Result<ImportedModel> {
    import_file_with_units(path, Some(units), limits)
}

/// STL/OBJ require explicit units. 3MF uses its embedded units; a supplied unit
/// is an assertion and must match, never an override of package geometry.
pub fn import_file_with_units(
    path: &Path,
    units: Option<LengthUnit>,
    limits: ImportLimits,
) -> Result<ImportedModel> {
    let format = match path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("stl") => MeshFormat::Stl,
        Some("obj") => MeshFormat::Obj,
        Some("3mf") => MeshFormat::ThreeMf,
        _ => return Err(Error::Unsupported(path.display().to_string())),
    };
    let bytes = read_bounded(path, limits.max_bytes)?;
    let (mesh, units) = if format == MeshFormat::ThreeMf {
        let (mesh, embedded) = three_mf::parse(&bytes, limits)?;
        if units.is_some_and(|u| u != embedded) {
            return Err(Error::Parse(
                "supplied units conflict with embedded 3MF units".into(),
            ));
        }
        mesh.validate()?;
        (mesh, embedded)
    } else {
        let units =
            units.ok_or_else(|| Error::Parse("STL/OBJ require explicit input units".into()))?;
        (import_bytes(&bytes, format, units, limits)?, units)
    };
    Ok(ImportedModel {
        source: SourceAsset {
            original_name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            sha256: sha256(&bytes),
            byte_length: bytes.len() as u64,
            format,
            input_units: units,
        },
        source_bytes: bytes,
        mesh,
    })
}

pub fn import_bytes(
    bytes: &[u8],
    format: MeshFormat,
    units: LengthUnit,
    limits: ImportLimits,
) -> Result<Mesh> {
    if bytes.len() > limits.max_bytes {
        return Err(Error::Limit("file bytes"));
    }
    let mesh = match format {
        MeshFormat::Stl => stl::parse(bytes, units, limits)?,
        MeshFormat::Obj => obj::parse(bytes, units, limits)?,
        MeshFormat::ThreeMf => {
            let (mesh, embedded) = three_mf::parse(bytes, limits)?;
            if units != embedded {
                return Err(Error::Parse(
                    "recorded units conflict with embedded 3MF units".into(),
                ));
            }
            mesh
        }
    };
    mesh.validate()?;
    Ok(mesh)
}

struct Builder {
    mesh: Mesh,
    vertex_map: HashMap<[u64; 3], usize>,
    limits: ImportLimits,
    scale: f64,
}

impl Builder {
    fn new(units: LengthUnit, limits: ImportLimits) -> Self {
        Self {
            mesh: Mesh {
                vertices_mm: vec![],
                triangles: vec![],
                objects: vec![],
            },
            vertex_map: HashMap::new(),
            limits,
            scale: units.to_mm(),
        }
    }

    fn vertex(&mut self, mut point: [f64; 3]) -> Result<usize> {
        for value in &mut point {
            *value *= self.scale;
            if !value.is_finite() || value.abs() > MAX_COORDINATE_MM {
                return Err(Error::Parse("non-finite or out-of-range vertex".into()));
            }
            if *value == 0.0 {
                *value = 0.0;
            } // Canonicalize negative zero only.
        }
        let key = point.map(f64::to_bits);
        if let Some(&index) = self.vertex_map.get(&key) {
            return Ok(index);
        }
        if self.mesh.vertices_mm.len() >= self.limits.max_vertices {
            return Err(Error::Limit("vertices"));
        }
        let index = self.mesh.vertices_mm.len();
        self.mesh.vertices_mm.push(point);
        self.vertex_map.insert(key, index);
        Ok(index)
    }

    fn object(&mut self, name: &str) -> Result<()> {
        if self.mesh.objects.len() >= self.limits.max_objects {
            return Err(Error::Limit("objects"));
        }
        self.mesh.objects.push(ObjectGroup {
            name: if name.is_empty() {
                "model".into()
            } else {
                name.into()
            },
            first_triangle: self.mesh.triangles.len(),
            triangle_count: 0,
        });
        Ok(())
    }

    fn triangle(&mut self, indices: [usize; 3]) -> Result<()> {
        if self.mesh.triangles.len() >= self.limits.max_triangles {
            return Err(Error::Limit("triangles"));
        }
        if self.mesh.objects.is_empty() {
            self.object("model")?;
        }
        self.mesh.triangles.push(indices);
        self.mesh
            .objects
            .last_mut()
            .expect("object created above")
            .triangle_count += 1;
        Ok(())
    }
}

fn number(token: Option<&str>) -> Result<f64> {
    let value = token
        .ok_or_else(|| Error::Parse("expected a number".into()))?
        .parse::<f64>()
        .map_err(|_| Error::Parse("invalid number".into()))?;
    if !value.is_finite() {
        return Err(Error::Parse("non-finite number".into()));
    }
    Ok(value)
}
