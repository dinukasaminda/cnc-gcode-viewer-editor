//! Versioned source-bound workspace sidecar. All geometry is in source-frame mm.
//! Source annotations and permissions remain authoritative in `project.json`.
use crate::{Error, ImportLimits, Result};
use dpo_core::{BodyFeature, BodyOperation, Bounds, LoadCase, Project};
use dpo_mesh::{bodies, Mesh};
use dpo_regions::OperationKind;
use dpo_topology::{Region, Settings};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const FILE_NAME: &str = "workspace.json";
pub const MAX_WORKSPACE_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_WORKSPACE_TRIANGLES: usize = 250_000;

/// Applied recipe and editable analysis inputs, without transient solver results.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub bodies: Vec<BodyFeature>,
    pub load_cases: Vec<LoadCase>,
    pub selected_load: usize,
    pub topology: Settings,
    #[serde(default)]
    pub topology_loads: dpo_topology::load_study::Selection,
    pub keep_regions: Vec<Region>,
    pub topology_margin_mm: f64,
    pub three_variants: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            bodies: Vec::new(),
            load_cases: Vec::new(),
            selected_load: 0,
            topology: Settings::default(),
            topology_loads: dpo_topology::load_study::Selection::default(),
            keep_regions: Vec::new(),
            topology_margin_mm: 5.,
            three_variants: false,
        }
    }
}

/// Indexed extraction output; order is preserved exactly, without OBJ rounding.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Geometry {
    geometry_sha256: String,
    vertices_mm: Vec<[f64; 3]>,
    triangles: Vec<[usize; 3]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workspace {
    format: String,
    version: u32,
    source_sha256: String,
    source_geometry_sha256: String,
    face_sets_sha256: String,
    pub state: State,
    generated: Option<Geometry>,
    frame_sha256: String,
}

/// Replayed geometry and inputs, published only after every check succeeds.
pub struct Restored {
    pub state: State,
    pub generated: Option<Mesh>,
    pub frame: Mesh,
    pub reports: Vec<bodies::FeatureReport>,
}

fn invalid(message: impl Into<String>) -> Error {
    Error::Integrity(message.into())
}
fn check(cancelled: &(impl Fn() -> bool + Sync)) -> Result<()> {
    if cancelled() {
        Err(invalid("Workspace operation cancelled"))
    } else {
        Ok(())
    }
}
fn union(a: Bounds, b: Bounds) -> Bounds {
    Bounds {
        min: std::array::from_fn(|i| a.min[i].min(b.min[i])),
        max: std::array::from_fn(|i| a.max[i].max(b.max[i])),
    }
}
fn bounds(mesh: &Mesh) -> Result<Bounds> {
    Ok(dpo_mesh::inspect(mesh)?.bounds_mm)
}
fn permit(project: &Project, bounds: Bounds) -> Result<()> {
    let denied = dpo_regions::preflight(&project.regions, bounds, OperationKind::ExteriorGeometry)?;
    if denied.is_empty() {
        Ok(())
    } else {
        Err(invalid(format!(
            "Saved geometry blocked by project permissions: {}",
            denied
                .iter()
                .map(|d| d.reason.as_str())
                .collect::<Vec<_>>()
                .join("; ")
        )))
    }
}

impl Workspace {
    /// Capture on a worker. Replays and checks the snapshot before any output exists.
    pub fn capture(
        project: &Project,
        source: &Mesh,
        state: State,
        generated: Option<&Mesh>,
        frame_sha256: String,
        cancelled: &(impl Fn() -> bool + Sync),
    ) -> Result<Self> {
        let generated = generated.map(|mesh| Geometry {
            geometry_sha256: dpo_mesh::geometry_sha256(mesh),
            vertices_mm: mesh.vertices_mm.clone(),
            triangles: mesh.triangles.clone(),
        });
        let saved = Self {
            format: "dhorix-workspace".into(),
            version: 1,
            source_sha256: project.source.sha256.clone(),
            source_geometry_sha256: dpo_mesh::geometry_sha256(source),
            face_sets_sha256: crate::sha256(&serde_json::to_vec(&project.face_sets)?),
            state,
            generated,
            frame_sha256,
        };
        saved.restore(project, source, cancelled)?;
        Ok(saved)
    }

    /// Revalidate against the project's current permissions and source annotations.
    pub fn restore(
        &self,
        project: &Project,
        source: &Mesh,
        cancelled: &(impl Fn() -> bool + Sync),
    ) -> Result<Restored> {
        check(cancelled)?;
        project.validate()?;
        source.validate()?;
        dpo_mesh::validate_face_sets(source, &project.face_sets)?;
        if self.format != "dhorix-workspace" || self.version != 1 {
            return Err(invalid("Unsupported workspace format or version"));
        }
        if self.source_sha256 != project.source.sha256
            || self.source_geometry_sha256 != dpo_mesh::geometry_sha256(source)
            || self.face_sets_sha256 != crate::sha256(&serde_json::to_vec(&project.face_sets)?)
        {
            return Err(invalid(
                "Workspace source geometry or face references are stale",
            ));
        }
        let s = &self.state;
        dpo_core::validate_body_features(&s.bodies)?;
        let names: Vec<_> = project.face_sets.iter().map(|s| s.name.as_str()).collect();
        dpo_core::validate_load_case_drafts(&s.load_cases, &names)?;
        if (s.load_cases.is_empty() && s.selected_load != 0)
            || (!s.load_cases.is_empty() && s.selected_load >= s.load_cases.len())
        {
            return Err(invalid("Saved load case selection is out of range"));
        }
        s.topology.validate().map_err(|e| invalid(e.to_string()))?;
        s.topology_loads
            .validate(&s.load_cases)
            .map_err(|e| invalid(e.to_string()))?;
        if s.keep_regions.len() > dpo_topology::MAX_REGIONS
            || !s.topology_margin_mm.is_finite()
            || !(0.0..=1000.).contains(&s.topology_margin_mm)
        {
            return Err(invalid("Saved topology regions or margin exceed limits"));
        }
        for region in &s.keep_regions {
            region.body.validate()?;
        }
        let generated = self
            .generated
            .as_ref()
            .map(|g| {
                if g.triangles.len() > MAX_WORKSPACE_TRIANGLES
                    || g.vertices_mm.len() > 3 * MAX_WORKSPACE_TRIANGLES
                {
                    return Err(Error::Limit("generated workspace geometry"));
                }
                let mesh = Mesh::single_object(g.vertices_mm.clone(), g.triangles.clone());
                mesh.validate()?;
                if g.geometry_sha256 != dpo_mesh::geometry_sha256(&mesh) {
                    return Err(invalid("Generated geometry hash mismatch"));
                }
                dpo_topology::extraction::validate_surface(&mesh, cancelled)
                    .map_err(|e| invalid(e.to_string()))?;
                permit(project, union(bounds(source)?, bounds(&mesh)?))?;
                Ok(mesh)
            })
            .transpose()?;
        check(cancelled)?;
        let input = generated.as_ref().unwrap_or(source);
        let mut extent = bounds(input)?;
        for feature in &s.bodies {
            check(cancelled)?;
            let body = dpo_mesh::primitives::body_mesh(feature)?;
            let body_bounds = bounds(&body)?;
            let affected = match feature.operation {
                BodyOperation::Add => {
                    extent = union(extent, body_bounds);
                    Some(body_bounds)
                }
                BodyOperation::Subtract => {
                    let overlap = Bounds {
                        min: std::array::from_fn(|i| extent.min[i].max(body_bounds.min[i])),
                        max: std::array::from_fn(|i| extent.max[i].min(body_bounds.max[i])),
                    };
                    (0..3)
                        .all(|i| overlap.min[i] <= overlap.max[i])
                        .then_some(overlap)
                }
            };
            if let Some(affected) = affected {
                permit(project, affected)?;
            }
        }
        let (frame, reports) = if s.bodies.is_empty() {
            (input.clone(), Vec::new())
        } else {
            bodies::apply_bodies(input, &s.bodies, cancelled).map_err(|e| invalid(e.to_string()))?
        };
        check(cancelled)?;
        if frame.triangles.len() > MAX_WORKSPACE_TRIANGLES {
            return Err(Error::Limit("replayed workspace triangles"));
        }
        if dpo_mesh::geometry_sha256(&frame) != self.frame_sha256 {
            return Err(invalid("Body replay does not match saved geometry"));
        }
        Ok(Restored {
            state: s.clone(),
            generated,
            frame,
            reports,
        })
    }
}

/// Missing sidecars keep legacy source-only projects readable. Malformed sidecars fail.
pub fn load(path: &Path) -> Result<Option<Workspace>> {
    let file = path.join(FILE_NAME);
    match std::fs::symlink_metadata(&file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
        Ok(m) if !m.is_file() || m.file_type().is_symlink() => {
            return Err(invalid("Workspace must be a regular file, not a symlink"))
        }
        Ok(_) => {}
    }
    Ok(Some(serde_json::from_slice(&crate::read_bounded(
        &file,
        MAX_WORKSPACE_BYTES,
    )?)?))
}

/// Validate before reserving a new destination; publish the manifest last.
pub fn save(
    path: &Path,
    project: &Project,
    bytes: &[u8],
    rotation: Option<[f64; 3]>,
    workspace: &Workspace,
    cancelled: &(impl Fn() -> bool + Sync),
) -> Result<()> {
    check(cancelled)?;
    let source = crate::import_bytes(
        bytes,
        project.source.format,
        project.source.input_units,
        ImportLimits::default(),
    )?;
    workspace.restore(project, &source, cancelled)?;
    let encoded = serde_json::to_vec(workspace)?;
    if encoded.len() > MAX_WORKSPACE_BYTES {
        return Err(Error::Limit("workspace bytes"));
    }
    check(cancelled)?;
    crate::project::save_with_workspace(path, project, bytes, rotation, Some(&encoded))
}
