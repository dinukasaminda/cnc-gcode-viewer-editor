//! Bounded display-only fills of simple closed section profiles, using even/odd interiors.
//! Snap to a 1e-7 mm grid; reject open, branching, crossing or ambiguous profiles.
use crate::scene::Vertex;
use crate::section_metrics::{self, Measurements};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

type Point = [i64; 2];
type Edge = [Point; 2];
type Triangle = [[f64; 2]; 3];
const GRID_MM: f64 = 1e-7;
const MAX_SEGMENTS: usize = 1024;
const MAX_TRIANGLES: usize = 32768;
const MAX_WORK: usize = 2_000_000;

pub enum Cap {
    Filled {
        vertices: Arc<Vec<Vertex>>,
        measurements: Measurements,
    },
    Unavailable(&'static str),
    Empty,
}

impl Cap {
    pub fn measurements(&self) -> Option<&Measurements> {
        match self {
            Self::Filled { measurements, .. } => Some(measurements),
            _ => None,
        }
    }

    pub fn vertices(&self) -> Option<Arc<Vec<Vertex>>> {
        match self {
            Self::Filled { vertices, .. } => Some(vertices.clone()),
            _ => None,
        }
    }
}

struct Budget<'a> {
    remaining: usize,
    cancelled: &'a mut dyn FnMut() -> bool,
}

impl Budget<'_> {
    fn step(&mut self) -> Result<(), &'static str> {
        if self.remaining == 0 {
            return Err("Profile exceeds the fill work limit");
        }
        self.remaining -= 1;
        if self.remaining.is_multiple_of(256) && (self.cancelled)() {
            return Err("Section cancelled");
        }
        Ok(())
    }
}

/// Produces separate normalized display vertices, never modifies the source mesh.
pub fn build(
    section: &crate::section::Section,
    bounds: [[f64; 3]; 2],
    cancelled: &mut dyn FnMut() -> bool,
) -> Result<Cap, String> {
    if cancelled() {
        return Err("Section cancelled".into());
    }
    if section.coplanar_faces > 0 {
        return Ok(Cap::Unavailable(
            "Plane touches coplanar faces; move it into the model",
        ));
    }
    if section.segments.is_empty() {
        return Ok(Cap::Empty);
    }
    let mut budget = Budget {
        remaining: MAX_WORK,
        cancelled,
    };
    let profile = match tessellate(&section.segments, &mut budget) {
        Ok(triangles) => triangles,
        Err("Section cancelled") => return Err("Section cancelled".into()),
        Err(reason) => return Ok(Cap::Unavailable(reason)),
    };
    let measurements = match section_metrics::measure(
        &profile.triangles,
        profile.boundary_length_mm,
        budget.cancelled,
    ) {
        Ok(measurements) => measurements,
        Err(section_metrics::Error::Cancelled) => return Err("Section cancelled".into()),
        Err(section_metrics::Error::InvalidProfile) => {
            return Ok(Cap::Unavailable(
                "Profile measurements are numerically degenerate",
            ));
        }
    };
    let triangles = profile.triangles;
    let size: [f64; 3] = std::array::from_fn(|a| bounds[1][a] - bounds[0][a]);
    let center: [f64; 3] = std::array::from_fn(|a| bounds[0][a] + size[a] / 2.);
    let scale = size.into_iter().fold(0., f64::max) / 2.;
    if scale <= 0. || !scale.is_finite() {
        return Ok(Cap::Unavailable("Model has no displayable extent"));
    }
    let axes = crate::section::plane_axes(section.axis);
    let mut vertices = Vec::with_capacity(triangles.len() * 3);
    for (index, triangle) in triangles.into_iter().enumerate() {
        if index % 256 == 0 && (budget.cancelled)() {
            return Err("Section cancelled".into());
        }
        for point in triangle {
            let mut p = [0.; 3];
            p[section.axis] = section.offset_mm;
            p[axes[0]] = point[0];
            p[axes[1]] = point[1];
            let mut vertex = [0.; 10];
            for a in 0..3 {
                vertex[a] = ((p[a] - center[a]) / scale) as f32;
            }
            vertex[3 + section.axis] = 1.;
            vertex[9] = -1.;
            vertices.push(vertex);
        }
    }
    Ok(Cap::Filled {
        vertices: Arc::new(vertices),
        measurements,
    })
}

struct Profile {
    triangles: Vec<Triangle>,
    boundary_length_mm: f64,
}

fn tessellate(
    segments: &[[[f64; 2]; 2]],
    budget: &mut Budget<'_>,
) -> Result<Profile, &'static str> {
    if segments.len() > MAX_SEGMENTS {
        return Err("Profile exceeds the 1024-segment fill limit");
    }
    let mut edges = Vec::with_capacity(segments.len());
    let mut degrees = BTreeMap::<Point, usize>::new();
    let mut unique = BTreeSet::new();
    let mut levels = BTreeSet::new();
    let mut boundary_length_mm = 0.;
    for segment in segments {
        budget.step()?;
        let mut edge = [[0; 2]; 2];
        for (i, point) in segment.iter().enumerate() {
            for (a, value) in point.iter().enumerate() {
                let q = (value / GRID_MM).round();
                if !q.is_finite() || q.abs() > 1e15 {
                    return Err("Profile coordinates exceed fill precision limits");
                }
                edge[i][a] = q as i64;
            }
            *degrees.entry(edge[i]).or_default() += 1;
            levels.insert(edge[i][1]);
        }
        edge.sort();
        if edge[0] == edge[1] || !unique.insert(edge) {
            return Err("Profile has collapsed or duplicate edges");
        }
        boundary_length_mm +=
            ((edge[1][0] - edge[0][0]) as f64).hypot((edge[1][1] - edge[0][1]) as f64) * GRID_MM;
        edges.push(edge);
    }
    if degrees.values().any(|degree| *degree != 2) {
        return Err("Profile is open or branching; fill omitted");
    }
    for (i, a) in edges.iter().enumerate() {
        for b in &edges[i + 1..] {
            budget.step()?;
            if ambiguous_intersection(*a, *b) {
                return Err("Profile crosses, overlaps or touches ambiguously");
            }
        }
    }
    // Every vertex Y splits a slab. Within a slab, validated edges cannot cross;
    // pairing sorted crossings fills concavity, separate islands and nested holes.
    let levels: Vec<_> = levels.into_iter().collect();
    let mut triangles = Vec::new();
    for pair in levels.windows(2) {
        let low = pair[0] as f64;
        let high = pair[1] as f64;
        let mid = (low + high) / 2.;
        let mut crossings = Vec::new();
        for edge in &edges {
            budget.step()?;
            let [a, b] = *edge;
            if mid > a[1].min(b[1]) as f64 && mid < a[1].max(b[1]) as f64 {
                let x = |y: f64| {
                    a[0] as f64 + (y - a[1] as f64) * (b[0] - a[0]) as f64 / (b[1] - a[1]) as f64
                };
                crossings.push([x(mid), x(low), x(high)]);
            }
        }
        crossings.sort_by(|a, b| a[0].total_cmp(&b[0]));
        if crossings.len() % 2 != 0 {
            return Err("Profile does not define closed interior spans");
        }
        for span in crossings.chunks_exact(2) {
            if span[0][0] >= span[1][0] {
                return Err("Profile has unresolved coincident crossings");
            }
            let points = [
                [span[0][1], low],
                [span[1][1], low],
                [span[1][2], high],
                [span[0][2], high],
            ]
            .map(|p| p.map(|v| v * GRID_MM));
            for ids in [[0, 1, 2], [0, 2, 3]] {
                if triangles.len() == MAX_TRIANGLES {
                    return Err("Profile exceeds the fill triangle limit");
                }
                triangles.push(ids.map(|i| points[i]));
            }
        }
    }
    if triangles.is_empty() {
        return Err("Profile has no fillable interior");
    }
    Ok(Profile {
        triangles,
        boundary_length_mm,
    })
}

fn cross(a: Point, b: Point, p: Point) -> i128 {
    (b[0] - a[0]) as i128 * (p[1] - a[1]) as i128 - (b[1] - a[1]) as i128 * (p[0] - a[0]) as i128
}

fn on_edge(p: Point, [a, b]: Edge) -> bool {
    cross(a, b, p) == 0 && (0..2).all(|i| p[i] >= a[i].min(b[i]) && p[i] <= a[i].max(b[i]))
}

fn ambiguous_intersection(a: Edge, b: Edge) -> bool {
    let ac = b.map(|p| cross(a[0], a[1], p).signum());
    let bc = a.map(|p| cross(b[0], b[1], p).signum());
    if ac[0] * ac[1] < 0 && bc[0] * bc[1] < 0 {
        return true;
    }
    // Shared endpoints are legal. T-junctions and collinear overlaps are not.
    a.into_iter().any(|p| !b.contains(&p) && on_edge(p, b))
        || b.into_iter().any(|p| !a.contains(&p) && on_edge(p, a))
}

#[cfg(test)]
#[path = "section_cap_tests.rs"]
mod tests;
