//! The open model: immutable source import plus the current Model-stage pose.

use std::path::PathBuf;
use std::sync::Arc;

use dpo_core::{
    LengthUnit, MeshFormat, Project, RegionMask, RegionMode, DEFAULT_BOUNDARY_TOLERANCE_MM,
    SCHEMA_VERSION,
};
use dpo_io::ImportedModel;
use dpo_mesh::{inspect, Mesh, MeshReport};
use dpo_optimize::orientation::{self, ManualOrientation};
use dpo_optimize::SearchReport;
use serde::Serialize;

use super::{err, CmdResult};

#[derive(Clone)]
pub struct Session {
    pub path: PathBuf,
    pub imported: Arc<ImportedModel>,
    pub orientation: ManualOrientation,
    /// Source rotated by `orientation` and resting on the bed (min corner at 0).
    pub oriented: Arc<Mesh>,
    /// Last axis-aligned screening of `oriented`, kept for "apply candidate".
    pub screening: Option<Arc<SearchReport>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelSummary {
    pub name: String,
    pub path: String,
    pub format: MeshFormat,
    pub units: LengthUnit,
    pub sha256: String,
    pub byte_length: u64,
    pub orientation_deg: [f64; 3],
    /// Geometry report for the current pose (dimensions are as placed on the bed).
    pub report: MeshReport,
}

impl Session {
    pub fn new(
        path: PathBuf,
        imported: Arc<ImportedModel>,
        orientation: ManualOrientation,
    ) -> CmdResult<Self> {
        let oriented = orientation::orient(&imported.mesh, orientation).map_err(err)?;
        Ok(Self {
            path,
            imported,
            orientation: oriented.orientation.normalized(),
            oriented: Arc::new(oriented.mesh),
            screening: None,
        })
    }

    /// Same source in a new pose; screening results no longer apply.
    pub fn with_orientation(&self, orientation: ManualOrientation) -> CmdResult<Self> {
        Self::new(self.path.clone(), self.imported.clone(), orientation)
    }

    pub fn title(&self) -> String {
        self.path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "model".into())
    }

    pub fn summary(&self) -> CmdResult<ModelSummary> {
        let source = self.imported.source();
        Ok(ModelSummary {
            name: source.original_name.clone(),
            path: self.path.display().to_string(),
            format: source.format,
            units: source.input_units,
            sha256: source.sha256.clone(),
            byte_length: source.byte_length,
            orientation_deg: self.orientation.rotation_deg,
            report: inspect(&self.oriented).map_err(err)?,
        })
    }

    /// In-memory project for screening: one fully locked region around the posed part.
    /// `allow_reorientation` explicitly permits whole-part rigid turns of locked parts.
    pub fn screening_project(&self) -> CmdResult<Project> {
        let report = inspect(&self.oriented).map_err(err)?;
        Ok(Project {
            schema_version: SCHEMA_VERSION,
            name: self.title(),
            source: self.imported.source().clone(),
            regions: vec![RegionMask {
                id: "original-model".into(),
                bounds_mm: report.bounds_mm,
                mode: RegionMode::FullyLocked,
                boundary_tolerance_mm: DEFAULT_BOUNDARY_TOLERANCE_MM,
                protected_features: vec![],
            }],
            face_sets: vec![],
        })
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

pub fn face_normal(mesh: &Mesh, face: usize) -> Option<[f64; 3]> {
    let [a, b, c] = mesh.triangles.get(face)?.map(|v| mesh.vertices_mm[v]);
    let n = cross(sub(b, a), sub(c, a));
    let length = dot(n, n).sqrt();
    (length.is_finite() && length > 1e-12).then(|| n.map(|v| v / length))
}

/// Squared distance from `p` to triangle `abc` (Ericson, Real-Time Collision Detection 5.1.5).
fn point_triangle_distance_sq(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let at = |s: f64, t: f64| -> [f64; 3] { std::array::from_fn(|i| a[i] + s * ab[i] + t * ac[i]) };
    let dist = |q: [f64; 3]| {
        let d = sub(p, q);
        dot(d, d)
    };
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0. && d2 <= 0. {
        return dist(a);
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0. && d4 <= d3 {
        return dist(b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0. && d1 >= 0. && d3 <= 0. {
        return dist(at(d1 / (d1 - d3), 0.));
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0. && d5 <= d6 {
        return dist(c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0. && d2 >= 0. && d6 <= 0. {
        return dist(at(0., d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0. && (d4 - d3) >= 0. && (d5 - d6) >= 0. {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let bc = sub(c, b);
        return dist(std::array::from_fn(|i| b[i] + w * bc[i]));
    }
    let denom = 1. / (va + vb + vc);
    dist(at(vb * denom, vc * denom))
}

/// Triangle closest to a picked surface point (brute force; picks are rare).
pub fn nearest_face(mesh: &Mesh, point: [f64; 3]) -> Option<usize> {
    mesh.triangles
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let [a, b, c] = t.map(|v| mesh.vertices_mm[v]);
            (i, point_triangle_distance_sq(point, a, b, c))
        })
        .filter(|(_, d)| d.is_finite())
        .min_by(|x, y| x.1.total_cmp(&y.1))
        .map(|(i, _)| i)
}
