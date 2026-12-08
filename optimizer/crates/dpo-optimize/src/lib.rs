//! Deterministic rigid-placement screening. Objectives are geometry proxies, not slice estimates.
pub mod bridges;
pub mod footprint;
pub mod history;
pub mod manual;
pub mod manual_restore;
pub mod manual_results;
pub mod orientation;
pub mod orientation_search;
pub mod overhang;
pub mod stack;
pub mod support_landing;
use dpo_core::{Bounds, Project, ValidationError};
pub use dpo_mesh::geometry_sha256;
use dpo_mesh::{inspect, Mesh};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub const ALGORITHM_VERSION: &str = "axis-orientation-v1";
pub const MAX_TRIANGLES: usize = 250_000;
const CONTACT_TOLERANCE_MM: f64 = 1e-7;
const PRESERVATION_TOLERANCE_MM: f64 = 1e-7;

#[derive(Debug, Error)]
pub enum Error {
    #[error("orientation search cancelled")]
    Cancelled,
    #[error(transparent)]
    Validation(#[from] ValidationError),
    #[error("invalid optimization request: {0}")]
    Request(String),
    #[error("baseline requires mesh repair before orientation search: {0}")]
    Baseline(String),
    #[error("cannot serialize optimization provenance: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchOptions {
    pub build_envelope_mm: [f64; 3],
    /// Includes the baseline; valid range is 1..=24.
    pub max_candidates: usize,
    pub seed: u64,
    pub overhang_angle_from_vertical_deg: f64,
    /// Explicitly permits whole-part rotation. Regional edit permissions are not relaxed.
    pub allow_reorientation: bool,
}

impl SearchOptions {
    fn validate(&self) -> Result<(), Error> {
        if self
            .build_envelope_mm
            .iter()
            .any(|v| !v.is_finite() || *v <= 0.0)
        {
            return Err(Error::Request(
                "build envelope must be finite and positive".into(),
            ));
        }
        if !(1..=24).contains(&self.max_candidates) {
            return Err(Error::Request(
                "candidate budget must be between 1 and 24, including the baseline".into(),
            ));
        }
        overhang::validate_angle(self.overhang_angle_from_vertical_deg)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Rotation {
    /// Proper signed permutation matrix, determinant +1. No reflection or scaling.
    matrix: [[i8; 3]; 3],
}

impl Rotation {
    /// The signed permutation matrix (rows map model axes to print axes).
    pub fn matrix(&self) -> [[i8; 3]; 3] {
        self.matrix
    }

    fn apply(self, point: [f64; 3]) -> [f64; 3] {
        self.matrix
            .map(|row| row.iter().zip(point).map(|(a, b)| f64::from(*a) * b).sum())
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Placement {
    pub rotation: Rotation,
    /// p_print = rotation * p_model + translation_mm. Masks remain in model coordinates.
    pub translation_mm: [f64; 3],
}

impl Placement {
    pub fn apply(&self, point: [f64; 3]) -> [f64; 3] {
        let rotated = self.rotation.apply(point);
        std::array::from_fn(|i| {
            let value = rotated[i] + self.translation_mm[i];
            if value == 0.0 {
                0.0
            } else {
                value
            }
        })
    }

    pub fn apply_mesh(&self, mesh: &Mesh) -> Result<Mesh, ValidationError> {
        mesh.validate()?;
        let mut placed = mesh.clone();
        for vertex in &mut placed.vertices_mm {
            *vertex = self.apply(*vertex);
        }
        placed.validate()?;
        Ok(placed)
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct ProxyMetrics {
    /// Area of down-facing facets beyond the angle threshold, excluding bed-contact facets.
    /// No occlusion, bridge, existing support, material, or toolpath analysis is performed.
    pub overhang_area_proxy_mm2: f64,
    pub build_height_mm: f64,
    /// Diagnostic only: not an adhesion/stability score and not a Pareto objective.
    pub bed_contact_area_mm2: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreeningStatus {
    Screened,
    Rejected,
}

#[derive(Debug, Serialize)]
pub struct Candidate {
    pub id: String,
    pub baseline: bool,
    pub placement: Placement,
    pub dimensions_mm: Option<[f64; 3]>,
    pub proxy_metrics: Option<ProxyMetrics>,
    pub geometry_sha256: Option<String>,
    pub max_edge_length_change_mm: Option<f64>,
    pub status: ScreeningStatus,
    pub rejection_reasons: Vec<String>,
    pub on_proxy_pareto_front: bool,
    pub slicer_metrics: Option<()>,
    pub structural_results: Option<()>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    NoFittingOrientation,
    NoProxyImprovement,
    ProxyTradeoffsFound,
    FittingOrientationsFound,
}

#[derive(Debug, Serialize)]
pub struct SearchReport {
    pub schema_version: u32,
    pub algorithm_version: String,
    pub application_version: String,
    pub run_id: String,
    pub input_project: Project,
    pub project_sha256: String,
    pub source_geometry_sha256: String,
    pub options: SearchOptions,
    pub outcome: Outcome,
    pub candidates: Vec<Candidate>,
    pub pareto_candidate_ids: Vec<String>,
    pub warnings: Vec<String>,
}

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn rotations(seed: u64) -> Vec<Rotation> {
    let identity = Rotation {
        matrix: [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
    };
    let mut choices = Vec::new();
    for axes in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let inversions = (0..3)
            .flat_map(|i| (i + 1..3).map(move |j| (i, j)))
            .filter(|(i, j)| axes[*i] > axes[*j])
            .count();
        let parity = if inversions % 2 == 0 { 1 } else { -1 };
        for x in [-1, 1] {
            for y in [-1, 1] {
                for z in [-1, 1] {
                    if x * y * z * parity != 1 {
                        continue;
                    }
                    let mut matrix = [[0; 3]; 3];
                    for (i, sign) in [x, y, z].into_iter().enumerate() {
                        matrix[i][axes[i]] = sign;
                    }
                    let rotation = Rotation { matrix };
                    if rotation != identity {
                        choices.push(rotation);
                    }
                }
            }
        }
    }
    // SplitMix64 + Fisher–Yates: fixed algorithm, reproducible even for seed zero.
    let mut state = seed;
    for i in (1..choices.len()).rev() {
        state = state.wrapping_add(0x9e3779b97f4a7c15);
        let mut value = state;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
        value ^= value >> 31;
        choices.swap(i, (value % (i as u64 + 1)) as usize);
    }
    choices.insert(0, identity);
    choices
}

fn placement(rotation: Rotation, bounds: Bounds) -> Placement {
    let min = std::array::from_fn::<_, 3, _>(|i| {
        let axis = rotation.matrix[i].iter().position(|s| *s != 0).unwrap();
        if rotation.matrix[i][axis] == 1 {
            bounds.min[axis]
        } else {
            -bounds.max[axis]
        }
    });
    Placement {
        rotation,
        translation_mm: min.map(|v| if v == 0.0 { 0.0 } else { -v }),
    }
}

fn length(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f64>()
        .sqrt()
}

fn max_edge_change(original: &Mesh, placed: &Mesh) -> f64 {
    original
        .triangles
        .iter()
        .flat_map(|[a, b, c]| [(*a, *b), (*b, *c), (*c, *a)])
        .map(|(a, b)| {
            (length(original.vertices_mm[a], original.vertices_mm[b])
                - length(placed.vertices_mm[a], placed.vertices_mm[b]))
            .abs()
        })
        .fold(0.0, f64::max)
}

/// Placed meshes rest on z = 0; classification is shared with `overhang::overhang_map`.
fn proxy_metrics(mesh: &Mesh, height: f64, angle: f64) -> ProxyMetrics {
    let threshold = angle.to_radians().sin();
    let mut overhang = 0.0;
    let mut contact = 0.0;
    for indices in &mesh.triangles {
        let face = overhang::classify(indices.map(|i| mesh.vertices_mm[i]), 0., threshold);
        match face.class {
            overhang::FaceClass::BedContact => contact += face.area_mm2,
            overhang::FaceClass::Overhang => overhang += face.area_mm2,
            overhang::FaceClass::SelfSupporting => {}
        }
    }
    ProxyMetrics {
        overhang_area_proxy_mm2: overhang,
        build_height_mm: height,
        bed_contact_area_mm2: contact,
    }
}

// Noise tolerance avoids claiming improvements from floating-point summation alone.
fn less(a: f64, b: f64) -> bool {
    a < b - 1e-9 * b.abs().max(1.0)
}
fn dominates(a: ProxyMetrics, b: ProxyMetrics) -> bool {
    !less(b.overhang_area_proxy_mm2, a.overhang_area_proxy_mm2)
        && !less(b.build_height_mm, a.build_height_mm)
        && (less(a.overhang_area_proxy_mm2, b.overhang_area_proxy_mm2)
            || less(a.build_height_mm, b.build_height_mm))
}

fn rank(candidates: &mut [Candidate]) -> Vec<String> {
    let front: Vec<bool> = candidates
        .iter()
        .map(|candidate| {
            candidate.status == ScreeningStatus::Screened
                && candidate.proxy_metrics.is_some_and(|metrics| {
                    !candidates.iter().any(|other| {
                        other.status == ScreeningStatus::Screened
                            && other
                                .proxy_metrics
                                .is_some_and(|other_metrics| dominates(other_metrics, metrics))
                    })
                })
        })
        .collect();
    let mut ids = Vec::new();
    for (candidate, on_front) in candidates.iter_mut().zip(front) {
        candidate.on_proxy_pareto_front = on_front;
        if on_front {
            ids.push(candidate.id.clone());
        }
    }
    ids
}

/// Call with a source-integrity-verified project and its imported mesh. Both the
/// project snapshot and actual mesh hash are retained. No input is mutated.
pub fn search(
    project: &Project,
    mesh: &Mesh,
    options: SearchOptions,
) -> Result<SearchReport, Error> {
    search_with_control(project, mesh, options, |_, _| true)
}

/// Called before each candidate and after the final candidate. Returning false
/// cooperatively cancels without publishing a partial report.
pub fn search_with_control(
    project: &Project,
    mesh: &Mesh,
    options: SearchOptions,
    mut proceed: impl FnMut(usize, usize) -> bool,
) -> Result<SearchReport, Error> {
    options.validate()?;
    project.validate()?;
    if mesh.triangles.len() > MAX_TRIANGLES {
        return Err(Error::Request(format!(
            "orientation prototype supports at most {MAX_TRIANGLES} triangles"
        )));
    }
    let budget = if options.allow_reorientation {
        options.max_candidates
    } else {
        1
    };
    if !proceed(0, budget) {
        return Err(Error::Cancelled);
    }
    dpo_mesh::validate_face_sets(mesh, &project.face_sets)?;
    let baseline = inspect(mesh)?;
    if baseline.volume_mm3.is_none() {
        return Err(Error::Baseline(
            "need closed, outward, consistently wound shells without duplicate or degenerate faces"
                .into(),
        ));
    }
    let project_sha256 = hash(&serde_json::to_vec(project)?);
    let source_geometry_sha256 = geometry_sha256(mesh);
    let run_id = hash(&serde_json::to_vec(&(
        ALGORITHM_VERSION,
        &project_sha256,
        &source_geometry_sha256,
        &options,
    ))?);
    let mut candidates = Vec::new();
    for (index, rotation) in rotations(options.seed).into_iter().take(budget).enumerate() {
        if index > 0 && !proceed(index, budget) {
            return Err(Error::Cancelled);
        }
        let placement = placement(rotation, baseline.bounds_mm);
        let id = format!(
            "candidate-{}",
            &hash(&serde_json::to_vec(&(&run_id, rotation))?)[..20]
        );
        let mut candidate = Candidate {
            id,
            baseline: index == 0,
            placement,
            dimensions_mm: None,
            proxy_metrics: None,
            geometry_sha256: None,
            max_edge_length_change_mm: None,
            status: ScreeningStatus::Rejected,
            rejection_reasons: vec![],
            on_proxy_pareto_front: false,
            slicer_metrics: None,
            structural_results: None,
        };
        match placement.apply_mesh(mesh) {
            Err(error) => candidate.rejection_reasons.push(error.to_string()),
            Ok(placed) => {
                let report = inspect(&placed)?;
                candidate.dimensions_mm = Some(report.dimensions_mm);
                candidate.geometry_sha256 = Some(geometry_sha256(&placed));
                let edge_change = max_edge_change(mesh, &placed);
                candidate.max_edge_length_change_mm = Some(edge_change);
                if edge_change > PRESERVATION_TOLERANCE_MM || report.volume_mm3.is_none() {
                    candidate.rejection_reasons.push("rigid placement exceeded numeric preservation tolerance or invalidated topology".into());
                }
                if !report.bounds_mm.fits_envelope(options.build_envelope_mm)? {
                    candidate
                        .rejection_reasons
                        .push("exceeds the rectangular build envelope".into());
                }
                if candidate.rejection_reasons.is_empty() {
                    candidate.proxy_metrics = Some(proxy_metrics(
                        &placed,
                        report.dimensions_mm[2],
                        options.overhang_angle_from_vertical_deg,
                    ));
                    candidate.status = ScreeningStatus::Screened;
                }
            }
        }
        candidates.push(candidate);
    }
    if !proceed(budget, budget) {
        return Err(Error::Cancelled);
    }
    let pareto_candidate_ids = rank(&mut candidates);
    let outcome = if pareto_candidate_ids.is_empty() {
        Outcome::NoFittingOrientation
    } else if candidates[0].status == ScreeningStatus::Rejected {
        Outcome::FittingOrientationsFound
    } else {
        let original = candidates[0].proxy_metrics.unwrap();
        if candidates.iter().any(|c| {
            c.on_proxy_pareto_front
                && c.proxy_metrics.is_some_and(|m| {
                    less(m.overhang_area_proxy_mm2, original.overhang_area_proxy_mm2)
                        || less(m.build_height_mm, original.build_height_mm)
                })
        }) {
            Outcome::ProxyTradeoffsFound
        } else {
            Outcome::NoProxyImprovement
        }
    };
    let mut warnings = baseline.warnings;
    warnings.extend([
        "Geometry screening only: overhang area and height are not support grams, filament savings or print time. Slicing has not run.".into(),
        "Whole-part placement changes the print coordinate frame; all regions remain unchanged in model coordinates. No local geometry or process settings were edited.".into(),
        "Orientation changes may affect FDM strength and surface quality. Loads, anisotropy, adhesion, stability, bridges, occlusion and printer keep-outs are not evaluated.".into(),
        "The Pareto front minimizes overhang-area proxy and build height; equal alternatives are retained. This is not a print recommendation.".into(),
    ]);
    if !options.allow_reorientation {
        warnings.push("Reorientation was not authorized; only the original orientation placed on the bed was evaluated.".into());
    }
    if budget < 24 {
        warnings.push(format!("Search evaluated {budget} of 24 possible axis-aligned orientations; unexplored orientations may be better."));
    }
    Ok(SearchReport {
        schema_version: 1,
        algorithm_version: ALGORITHM_VERSION.into(),
        application_version: env!("CARGO_PKG_VERSION").into(),
        run_id,
        input_project: project.clone(),
        project_sha256,
        source_geometry_sha256,
        options,
        outcome,
        candidates,
        pareto_candidate_ids,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overhang_proxy_excludes_bed_contact_and_counts_downward_area() {
        let mut mesh = Mesh::single_object(
            vec![[0., 0., 1.], [0., 10., 1.], [10., 0., 1.]],
            vec![[0, 1, 2]],
        );
        let metrics = proxy_metrics(&mesh, 1., 45.);
        assert_eq!(metrics.overhang_area_proxy_mm2, 50.);
        assert_eq!(metrics.bed_contact_area_mm2, 0.);
        for p in &mut mesh.vertices_mm {
            p[2] = 0.;
        }
        let metrics = proxy_metrics(&mesh, 0., 45.);
        assert_eq!(metrics.overhang_area_proxy_mm2, 0.);
        assert_eq!(metrics.bed_contact_area_mm2, 50.);
        for p in &mut mesh.vertices_mm {
            p[2] = 1.;
        }
        mesh.triangles[0].swap(0, 1);
        assert_eq!(proxy_metrics(&mesh, 1., 45.).overhang_area_proxy_mm2, 0.);
    }

    #[test]
    fn overhang_threshold_changes_classification() {
        let mesh = Mesh::single_object(
            vec![[0., 0., 1.], [0., 10., 1.], [10., 0., 11.]],
            vec![[0, 1, 2]],
        );
        assert!(proxy_metrics(&mesh, 11., 30.).overhang_area_proxy_mm2 > 70.);
        assert_eq!(proxy_metrics(&mesh, 11., 60.).overhang_area_proxy_mm2, 0.);
    }

    #[test]
    fn pareto_keeps_tradeoffs_and_equal_values_without_weighted_scoring() {
        let m = |area, height| ProxyMetrics {
            overhang_area_proxy_mm2: area,
            build_height_mm: height,
            bed_contact_area_mm2: 100.,
        };
        assert!(dominates(m(10., 10.), m(20., 20.)));
        assert!(!dominates(m(10., 20.), m(20., 10.)));
        assert!(!dominates(m(20., 10.), m(10., 20.)));
        assert!(!dominates(m(10., 10.), m(10., 10.)));
        assert!(!dominates(m(10., 10.), m(10. + 1e-12, 10. + 1e-12)));
    }
}
