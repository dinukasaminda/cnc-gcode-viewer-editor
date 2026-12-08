//! Free-angle orientation suggestions (roadmap Phase 5, geometric proxy).
//!
//! Screening (`crate::search`) tries the 24 axis-aligned turns. This search
//! instead puts candidate source directions straight down: the largest flat
//! faces (so a part modelled at an angle can be laid flat) and a deterministic
//! Fibonacci sweep of the sphere. Each pose is scored with the same overhang
//! classifier and Pareto rule as screening. Rotation about Z does not change
//! these proxies, so one pose per down direction is evaluated. Results are
//! suggestions for the Model-stage orientation, not slicer supports or prints.
use crate::orientation::ManualOrientation;
use crate::overhang::{self, FaceClass};
use crate::{dominates, Error, ProxyMetrics, MAX_TRIANGLES};
use dpo_mesh::Mesh;
use serde::Serialize;
use std::collections::BTreeMap;

/// Largest flat-face directions tried.
const FACE_DIRECTIONS: usize = 24;
/// Evenly spread sweep directions.
const SWEEP_DIRECTIONS: usize = 96;
/// Down directions closer than this are treated as the same pose.
const DUPLICATE_DEGREES: f64 = 3.;
/// Normals are grouped on this grid; fine enough that one plane stays one group.
const NORMAL_GRID: f64 = 1e3;
pub const MAX_SUGGESTIONS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// The orientation in use when the search ran.
    Current,
    /// One of the largest flat face groups placed on the bed.
    FlatFace,
    /// A direction from the even sphere sweep.
    Sweep,
}

#[derive(Clone, Debug, Serialize)]
pub struct Suggestion {
    pub orientation: ManualOrientation,
    /// Unit source-frame direction that points straight down in this pose.
    pub down: [f64; 3],
    pub origin: Origin,
    pub metrics: ProxyMetrics,
    /// X × Y extent as placed. Suggestions are turned about Z to their smallest
    /// footprint rectangle; the current pose keeps its own turn.
    pub footprint_mm: [f64; 2],
    /// Footprint checked as placed and turned 90° about Z; height checked as placed.
    pub fits_envelope: bool,
    /// Not dominated on overhang proxy and height among fitting poses.
    pub pareto: bool,
}

#[derive(Clone, Debug)]
pub struct Request {
    pub build_envelope_mm: [f64; 3],
    pub overhang_angle_from_vertical_deg: f64,
    /// The pose to compare against (the Model-stage orientation).
    pub current: ManualOrientation,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub current: Suggestion,
    /// Best first: fitting Pareto poses by overhang then height, then the rest.
    pub suggestions: Vec<Suggestion>,
    pub poses_evaluated: usize,
    pub warnings: Vec<String>,
}

fn normalize(v: [f64; 3]) -> Option<[f64; 3]> {
    let length = v.iter().map(|c| c * c).sum::<f64>().sqrt();
    (length.is_finite() && length > 1e-12).then(|| v.map(|c| c / length))
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

/// Area-weighted outward normal groups, largest first.
fn flat_face_directions(mesh: &Mesh) -> Vec<[f64; 3]> {
    // Ordered keys keep equal-area ties in the same order on every run.
    let mut groups: BTreeMap<[i64; 3], ([f64; 3], f64)> = BTreeMap::new();
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|v| mesh.vertices_mm[v]);
        let u: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
        let v: [f64; 3] = std::array::from_fn(|i| c[i] - a[i]);
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let Some(unit) = normalize(n) else { continue };
        let area = dot(n, n).sqrt() / 2.;
        let key = unit.map(|c| (c * NORMAL_GRID).round() as i64);
        let entry = groups.entry(key).or_insert(([0.; 3], 0.));
        for (sum, component) in entry.0.iter_mut().zip(unit) {
            *sum += component * area;
        }
        entry.1 += area;
    }
    let mut ranked: Vec<([f64; 3], f64)> = groups.into_values().collect();
    // Stable sort: equal areas keep their deterministic key order.
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    ranked
        .into_iter()
        .filter_map(|(sum, _)| normalize(sum))
        .take(FACE_DIRECTIONS)
        .collect()
}

/// Deterministic, evenly spread unit directions (Fibonacci sphere).
fn sweep_directions() -> Vec<[f64; 3]> {
    let golden = std::f64::consts::PI * (3. - 5_f64.sqrt());
    (0..SWEEP_DIRECTIONS)
        .map(|i| {
            let z = 1. - 2. * (i as f64 + 0.5) / SWEEP_DIRECTIONS as f64;
            let r = (1. - z * z).sqrt();
            let a = golden * i as f64;
            [r * a.cos(), r * a.sin(), z]
        })
        .collect()
}

/// Source direction that `orientation` sends straight down: Rᵀ · (0, 0, -1).
fn down_of(orientation: &ManualOrientation) -> [f64; 3] {
    let r = orientation.matrix();
    [-r[2][0], -r[2][1], -r[2][2]]
}

/// `orientation` turned about Z to its smallest footprint (same height and overhang).
fn square(mesh: &Mesh, orientation: ManualOrientation) -> ManualOrientation {
    crate::footprint::square_to_axes(mesh, orientation).unwrap_or(orientation)
}

fn evaluate(
    mesh: &Mesh,
    orientation: ManualOrientation,
    origin: Origin,
    request: &Request,
) -> Suggestion {
    let orientation = match origin {
        Origin::Current => orientation,
        _ => square(mesh, orientation),
    };
    let r = orientation.matrix();
    let rotated: Vec<[f64; 3]> = mesh
        .vertices_mm
        .iter()
        .map(|p| std::array::from_fn(|i| dot(r[i], *p)))
        .collect();
    let (lo, hi) = mesh.triangles.iter().flatten().map(|v| rotated[*v]).fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(lo, hi), p| {
            (
                std::array::from_fn(|i| lo[i].min(p[i])),
                std::array::from_fn(|i| hi[i].max(p[i])),
            )
        },
    );
    let threshold = request.overhang_angle_from_vertical_deg.to_radians().sin();
    let (mut overhang, mut contact) = (0., 0.);
    for triangle in &mesh.triangles {
        let face = overhang::classify(triangle.map(|v| rotated[v]), lo[2], threshold);
        match face.class {
            FaceClass::Overhang => overhang += face.area_mm2,
            FaceClass::BedContact => contact += face.area_mm2,
            FaceClass::SelfSupporting => {}
        }
    }
    let size: [f64; 3] = std::array::from_fn(|i| hi[i] - lo[i]);
    let [ex, ey, ez] = request.build_envelope_mm;
    let footprint = (size[0] <= ex && size[1] <= ey) || (size[0] <= ey && size[1] <= ex);
    Suggestion {
        orientation,
        down: down_of(&orientation),
        origin,
        footprint_mm: [size[0], size[1]],
        metrics: ProxyMetrics {
            overhang_area_proxy_mm2: overhang,
            build_height_mm: size[2],
            bed_contact_area_mm2: contact,
        },
        fits_envelope: footprint && size[2] <= ez,
        pareto: false,
    }
}

/// Ranks free-angle poses for `source` against the request's current pose.
/// `proceed(done, total)` runs before each pose; returning false cancels.
pub fn suggest(
    source: &Mesh,
    request: &Request,
    mut proceed: impl FnMut(usize, usize) -> bool,
) -> Result<Report, Error> {
    source.validate()?;
    if source.triangles.len() > MAX_TRIANGLES {
        return Err(Error::Request(format!(
            "orientation suggestions are limited to {MAX_TRIANGLES} triangles"
        )));
    }
    overhang::validate_angle(request.overhang_angle_from_vertical_deg)?;
    request.current.validate()?;
    if request
        .build_envelope_mm
        .iter()
        .any(|v| !v.is_finite() || *v <= 0.)
    {
        return Err(Error::Request(
            "build envelope must be finite and positive".into(),
        ));
    }
    let current_down = down_of(&request.current);
    let limit = DUPLICATE_DEGREES.to_radians().cos();
    let mut downs: Vec<([f64; 3], Origin)> = vec![(current_down, Origin::Current)];
    let candidates = flat_face_directions(source)
        .into_iter()
        .map(|d| (d, Origin::FlatFace))
        .chain(sweep_directions().into_iter().map(|d| (d, Origin::Sweep)));
    for (down, origin) in candidates {
        if downs.iter().all(|(seen, _)| dot(*seen, down) < limit) {
            downs.push((down, origin));
        }
    }
    let total = downs.len();
    let mut poses = Vec::with_capacity(total);
    for (index, (down, origin)) in downs.into_iter().enumerate() {
        if !proceed(index, total) {
            return Err(Error::Cancelled);
        }
        let orientation = match origin {
            Origin::Current => request.current,
            _ => ManualOrientation::lay_flat(down)?,
        };
        poses.push(evaluate(source, orientation, origin, request));
    }
    if !proceed(total, total) {
        return Err(Error::Cancelled);
    }
    let fitting: Vec<ProxyMetrics> = poses
        .iter()
        .filter(|p| p.fits_envelope)
        .map(|p| p.metrics)
        .collect();
    for pose in &mut poses {
        pose.pareto = pose.fits_envelope && !fitting.iter().any(|m| dominates(*m, pose.metrics));
    }
    let current = poses.remove(0);
    poses.sort_by(|a, b| {
        (b.fits_envelope, b.pareto)
            .cmp(&(a.fits_envelope, a.pareto))
            .then(
                a.metrics
                    .overhang_area_proxy_mm2
                    .total_cmp(&b.metrics.overhang_area_proxy_mm2),
            )
            .then(
                a.metrics
                    .build_height_mm
                    .total_cmp(&b.metrics.build_height_mm),
            )
    });
    poses.truncate(MAX_SUGGESTIONS);
    Ok(Report {
        current,
        suggestions: poses,
        poses_evaluated: total,
        warnings: vec![
            "Free-angle suggestions rank the overhang-area proxy and build height; they are not support volume, print time, adhesion or strength results.".into(),
            "Each pose rests the part on its lowest point and is turned about Z to its smallest footprint rectangle; the envelope check tries that footprint as placed and turned 90°.".into(),
        ],
    })
}

#[cfg(test)]
#[path = "orientation_search_tests.rs"]
mod tests;
