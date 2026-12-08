//! Bridge candidates among overhangs (roadmap Phase 5, geometric proxy).
//!
//! Near-horizontal downward faces are grouped into connected regions. A region
//! edge is *anchored* when an adjacent face outside the region continues
//! downward from it, i.e. material below supports that edge. A region is a
//! bridge candidate when, along some horizontal direction, anchored edges lying
//! across that direction exist at both ends of the region and the span between
//! them is within the limit. A cantilever is anchored on one side only and stays
//! an overhang. Slicer bridge settings, cooling and material decide in practice.
use crate::overhang::{FaceClass, OverhangMap};
use crate::Error;
use dpo_mesh::Mesh;
use serde::Serialize;
use std::collections::{BTreeMap, VecDeque};

/// Faces at most this far from facing straight down can be bridged.
const FLAT_TILT_DEGREES: f64 = 10.;
/// Horizontal directions tried for a span, in degrees.
const DIRECTION_STEP_DEGREES: f64 = 15.;
/// Anchors must lie across the span direction: |edge · direction| below this.
const ACROSS: f64 = 0.5;
pub const MAX_SPAN_LIMIT_MM: f64 = 1000.;

#[derive(Clone, Debug, Serialize)]
pub struct BridgeMap {
    pub max_span_mm: f64,
    pub bridge_area_mm2: f64,
    /// Shortest qualifying span of each bridge region, in millimetres.
    pub spans_mm: Vec<f64>,
    /// One flag per mesh triangle.
    #[serde(skip)]
    pub bridge: Vec<bool>,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

fn unit_normal(mesh: &Mesh, face: usize) -> Option<[f64; 3]> {
    let [a, b, c] = mesh.triangles[face].map(|v| mesh.vertices_mm[v]);
    let (u, v) = (sub(b, a), sub(c, a));
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let length = n.iter().map(|x| x * x).sum::<f64>().sqrt();
    (length.is_finite() && length > 0.).then(|| n.map(|x| x / length))
}

/// Classifies overhang regions of `mesh` (as mapped in `overhang`) into bridge
/// candidates. The mesh is only read; screening's overhang proxy is unchanged.
pub fn classify_bridges(
    mesh: &Mesh,
    overhang: &OverhangMap,
    max_span_mm: f64,
    mut cancelled: impl FnMut() -> bool,
) -> Result<BridgeMap, Error> {
    if !max_span_mm.is_finite() || max_span_mm <= 0. || max_span_mm > MAX_SPAN_LIMIT_MM {
        return Err(Error::Request(format!(
            "maximum bridge span must be greater than 0 and at most {MAX_SPAN_LIMIT_MM} mm"
        )));
    }
    if overhang.faces.len() != mesh.triangles.len() {
        return Err(Error::Request(
            "overhang map does not match the mesh".into(),
        ));
    }
    let flat_cos = FLAT_TILT_DEGREES.to_radians().cos();
    let candidate: Vec<bool> = (0..mesh.triangles.len())
        .map(|f| {
            overhang.faces[f].class == FaceClass::Overhang
                && unit_normal(mesh, f).is_some_and(|n| -n[2] >= flat_cos)
        })
        .collect();
    let mut edges: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (face, t) in mesh.triangles.iter().enumerate() {
        if face % 4096 == 0 && cancelled() {
            return Err(Error::Cancelled);
        }
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            edges.entry((a.min(b), a.max(b))).or_default().push(face);
        }
    }
    let mut region = vec![usize::MAX; mesh.triangles.len()];
    let mut bridge = vec![false; mesh.triangles.len()];
    let (mut bridge_area, mut spans) = (0., Vec::new());
    for seed in 0..mesh.triangles.len() {
        if !candidate[seed] || region[seed] != usize::MAX {
            continue;
        }
        if cancelled() {
            return Err(Error::Cancelled);
        }
        // Connected candidate faces sharing an edge form one region.
        let mut members = Vec::new();
        let mut queue = VecDeque::from([seed]);
        region[seed] = seed;
        while let Some(face) = queue.pop_front() {
            members.push(face);
            let t = mesh.triangles[face];
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                for &next in &edges[&(a.min(b), a.max(b))] {
                    if candidate[next] && region[next] == usize::MAX {
                        region[next] = seed;
                        queue.push_back(next);
                    }
                }
            }
        }
        if let Some(span) = region_span(mesh, &members, &region, seed, &edges, max_span_mm) {
            for &face in &members {
                bridge[face] = true;
                bridge_area += overhang.faces[face].area_mm2;
            }
            spans.push(span);
        }
    }
    Ok(BridgeMap {
        max_span_mm,
        bridge_area_mm2: bridge_area,
        spans_mm: spans,
        bridge,
    })
}

/// Shortest qualifying span of a region, if it is anchored at both ends.
fn region_span(
    mesh: &Mesh,
    members: &[usize],
    region: &[usize],
    id: usize,
    edges: &BTreeMap<(usize, usize), Vec<usize>>,
    max_span_mm: f64,
) -> Option<f64> {
    let p = |v: usize| mesh.vertices_mm[v];
    // Anchored boundary edges as XY segments.
    let mut anchors: Vec<([f64; 2], [f64; 2])> = Vec::new();
    for &face in members {
        let t = mesh.triangles[face];
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let edge_top = p(a)[2].max(p(b)[2]);
            let tolerance = 1e-6 * (1. + edge_top.abs());
            let supported = edges[&(a.min(b), a.max(b))].iter().any(|&other| {
                region[other] != id
                    && mesh.triangles[other]
                        .iter()
                        .find(|v| **v != a && **v != b)
                        .is_some_and(|v| p(*v)[2] < edge_top - tolerance)
            });
            if supported {
                anchors.push(([p(a)[0], p(a)[1]], [p(b)[0], p(b)[1]]));
            }
        }
    }
    if anchors.is_empty() {
        return None;
    }
    let points: Vec<[f64; 2]> = members
        .iter()
        .flat_map(|f| mesh.triangles[*f].map(|v| [p(v)[0], p(v)[1]]))
        .collect();
    let mut best: Option<f64> = None;
    let steps = (180. / DIRECTION_STEP_DEGREES) as usize;
    for step in 0..steps {
        let angle = (step as f64 * DIRECTION_STEP_DEGREES).to_radians();
        let u = [angle.cos(), angle.sin()];
        let along = |q: [f64; 2]| q[0] * u[0] + q[1] * u[1];
        let (lo, hi) = points
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| {
                (lo.min(along(*q)), hi.max(along(*q)))
            });
        let span = hi - lo;
        if span > max_span_mm || span <= 0. {
            continue;
        }
        let tolerance = (0.05 * span).max(0.5);
        let mut ends = [false; 2];
        for (a, b) in &anchors {
            let d = [b[0] - a[0], b[1] - a[1]];
            let length = d[0].hypot(d[1]);
            if length <= 0. || (d[0] * u[0] + d[1] * u[1]).abs() / length >= ACROSS {
                continue;
            }
            let (pa, pb) = (along(*a), along(*b));
            ends[0] |= (pa - lo).abs() <= tolerance && (pb - lo).abs() <= tolerance;
            ends[1] |= (pa - hi).abs() <= tolerance && (pb - hi).abs() <= tolerance;
        }
        if ends[0] && ends[1] {
            best = Some(best.map_or(span, |b: f64| b.min(span)));
        }
    }
    best
}

#[cfg(test)]
#[path = "bridges_tests.rs"]
mod tests;
