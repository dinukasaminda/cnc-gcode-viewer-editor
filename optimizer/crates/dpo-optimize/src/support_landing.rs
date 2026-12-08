//! Where vertical support columns under overhangs would land (roadmap Phase 5).
//!
//! Each overhang face that is not a bridge candidate is sampled on a bounded
//! grid. From every sample a column drops straight down (−Z); the first surface
//! below is where a support would rest. Columns that meet the part leave contact
//! marks on those faces; the rest reach the bed. This is a geometric proxy for
//! vertical supports only: no tree supports, interface gaps, XY distance,
//! material, cleanup effort or slicer results.
use crate::bridges::BridgeMap;
use crate::overhang::{FaceClass, OverhangMap};
use crate::{Error, MAX_TRIANGLES};
use dpo_mesh::Mesh;
use serde::Serialize;

/// Finest sample spacing on overhang faces, in millimetres.
const MIN_SPACING_MM: f64 = 1.;
/// The spacing grows so that roughly this many samples cover all overhangs.
const TARGET_SAMPLES: f64 = 200_000.;
/// At most this many subdivisions per triangle edge (k² samples per face).
const MAX_SUBDIVISIONS: usize = 8;
/// Upper bound on cells per axis of the XY lookup grid.
const MAX_GRID_CELLS: usize = 256;
/// Upper bound on triangle references stored in the XY lookup grid.
const MAX_GRID_ENTRIES: usize = 8_000_000;
const CHECKPOINT_INTERVAL: usize = 4096;

#[derive(Clone, Debug, Serialize)]
pub struct LandingMap {
    pub sample_spacing_mm: f64,
    pub samples: usize,
    /// Overhang area (bridge candidates excluded) whose columns reach the bed.
    pub over_bed_area_mm2: f64,
    /// Overhang area whose columns rest on the part itself.
    pub over_part_area_mm2: f64,
    /// Longest column from an overhang sample to what it lands on, in millimetres.
    pub tallest_column_mm: f64,
    pub landing_faces: usize,
    /// One flag per mesh triangle: a support column rests on this face.
    #[serde(skip)]
    pub landing: Vec<bool>,
}

/// Triangles indexed by the XY cells their projected bounds overlap (CSR layout).
struct Grid {
    origin: [f64; 2],
    cell_mm: [f64; 2],
    cells: [usize; 2],
    starts: Vec<usize>,
    faces: Vec<u32>,
}

type Corners = [[f64; 3]; 3];

fn projected_area2(t: &Corners) -> f64 {
    (t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[1][1] - t[0][1]) * (t[2][0] - t[0][0])
}

impl Grid {
    fn cell(&self, axis: usize, value: f64) -> usize {
        let index = ((value - self.origin[axis]) / self.cell_mm[axis]).floor();
        (index.max(0.) as usize).min(self.cells[axis] - 1)
    }

    fn range(&self, t: &Corners) -> [[usize; 2]; 2] {
        std::array::from_fn(|axis| {
            let lo = t.iter().map(|p| p[axis]).fold(f64::INFINITY, f64::min);
            let hi = t.iter().map(|p| p[axis]).fold(f64::NEG_INFINITY, f64::max);
            [self.cell(axis, lo), self.cell(axis, hi)]
        })
    }

    fn build(corners: &[Corners], cancelled: &mut impl FnMut() -> bool) -> Result<Self, Error> {
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for p in corners.iter().flatten() {
            for axis in 0..2 {
                lo[axis] = lo[axis].min(p[axis]);
                hi[axis] = hi[axis].max(p[axis]);
            }
        }
        let side = ((corners.len() as f64).sqrt().ceil() as usize).clamp(1, MAX_GRID_CELLS);
        let mut grid = Self::sized(lo, hi, side);
        // Coarsen until the references fit; one cell always fits (N ≤ MAX_TRIANGLES).
        loop {
            let mut entries = 0usize;
            for t in corners {
                let [x, y] = grid.range(t);
                entries += (x[1] - x[0] + 1) * (y[1] - y[0] + 1);
            }
            if entries <= MAX_GRID_ENTRIES || grid.cells == [1, 1] {
                break;
            }
            grid = Self::sized(lo, hi, (grid.cells[0].max(grid.cells[1]) / 2).max(1));
        }
        let count = grid.cells[0] * grid.cells[1];
        let mut buckets: Vec<Vec<u32>> = vec![Vec::new(); count];
        for (face, t) in corners.iter().enumerate() {
            if face.is_multiple_of(CHECKPOINT_INTERVAL) && cancelled() {
                return Err(Error::Cancelled);
            }
            if projected_area2(t).abs() <= f64::EPSILON {
                continue; // Vertical faces cannot stop a vertical column.
            }
            let [x, y] = grid.range(t);
            for cy in y[0]..=y[1] {
                for cx in x[0]..=x[1] {
                    buckets[cy * grid.cells[0] + cx].push(face as u32);
                }
            }
        }
        grid.starts.reserve(count + 1);
        grid.starts.push(0);
        for bucket in buckets {
            grid.faces.extend(bucket);
            grid.starts.push(grid.faces.len());
        }
        Ok(grid)
    }

    fn sized(lo: [f64; 2], hi: [f64; 2], side: usize) -> Self {
        let mut cells = [side; 2];
        let cell_mm = std::array::from_fn(|axis| {
            let extent = hi[axis] - lo[axis];
            if extent > 0. {
                extent / side as f64
            } else {
                cells[axis] = 1;
                1.
            }
        });
        Self {
            origin: lo,
            cell_mm,
            cells,
            starts: Vec::new(),
            faces: Vec::new(),
        }
    }

    fn candidates(&self, x: f64, y: f64) -> &[u32] {
        let index = self.cell(1, y) * self.cells[0] + self.cell(0, x);
        &self.faces[self.starts[index]..self.starts[index + 1]]
    }
}

/// Height of triangle `t` above (x, y), if the point lies inside its projection.
fn height_at(t: &Corners, x: f64, y: f64) -> Option<f64> {
    let area2 = projected_area2(t);
    let edge = |a: [f64; 3], b: [f64; 3]| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
    let w = [edge(t[1], t[2]), edge(t[2], t[0]), edge(t[0], t[1])].map(|e| e / area2);
    let tolerance = -1e-9;
    w.iter()
        .all(|v| *v >= tolerance)
        .then(|| w[0] * t[0][2] + w[1] * t[1][2] + w[2] * t[2][2])
}

/// Traces vertical support columns under `overhang`'s overhang faces, skipping
/// bridge candidates when `bridges` is given. The mesh is only read.
pub fn support_landing(
    mesh: &Mesh,
    overhang: &OverhangMap,
    bridges: Option<&BridgeMap>,
    mut cancelled: impl FnMut() -> bool,
) -> Result<LandingMap, Error> {
    mesh.validate()?;
    if mesh.triangles.len() > MAX_TRIANGLES {
        return Err(Error::Request(format!(
            "support landing checks are limited to {MAX_TRIANGLES} triangles"
        )));
    }
    let faces = mesh.triangles.len();
    if overhang.faces.len() != faces || bridges.is_some_and(|b| b.bridge.len() != faces) {
        return Err(Error::Request(
            "overhang or bridge map does not match the mesh".into(),
        ));
    }
    let corners: Vec<Corners> = mesh
        .triangles
        .iter()
        .map(|t| t.map(|v| mesh.vertices_mm[v]))
        .collect();
    let supported: Vec<usize> = (0..faces)
        .filter(|f| {
            overhang.faces[*f].class == FaceClass::Overhang
                && !bridges.is_some_and(|b| b.bridge[*f])
        })
        .collect();
    let total: f64 = supported.iter().map(|f| overhang.faces[*f].area_mm2).sum();
    let spacing = MIN_SPACING_MM.max((total / TARGET_SAMPLES).sqrt());
    let grid = Grid::build(&corners, &mut cancelled)?;
    let mut map = LandingMap {
        sample_spacing_mm: spacing,
        samples: 0,
        over_bed_area_mm2: 0.,
        over_part_area_mm2: 0.,
        tallest_column_mm: 0.,
        landing_faces: 0,
        landing: vec![false; faces],
    };
    for &face in &supported {
        let t = &corners[face];
        let area = overhang.faces[face].area_mm2;
        let k = ((area.sqrt() / spacing).ceil() as usize).clamp(1, MAX_SUBDIVISIONS);
        let share = area / (k * k) as f64;
        // Centroids of the k² sub-triangles of a regular barycentric subdivision.
        let mut points = Vec::with_capacity(k * k);
        for i in 0..k {
            for j in 0..k - i {
                points.push([
                    (i as f64 + 1. / 3.) / k as f64,
                    (j as f64 + 1. / 3.) / k as f64,
                ]);
                if i + j + 2 <= k {
                    points.push([
                        (i as f64 + 2. / 3.) / k as f64,
                        (j as f64 + 2. / 3.) / k as f64,
                    ]);
                }
            }
        }
        for [u, v] in points {
            if map.samples.is_multiple_of(CHECKPOINT_INTERVAL) && cancelled() {
                return Err(Error::Cancelled);
            }
            map.samples += 1;
            let p: [f64; 3] = std::array::from_fn(|i| {
                t[0][i] + u * (t[1][i] - t[0][i]) + v * (t[2][i] - t[0][i])
            });
            let below = p[2] - 1e-6 * (1. + p[2].abs());
            let hit = grid
                .candidates(p[0], p[1])
                .iter()
                .map(|other| *other as usize)
                .filter(|other| *other != face)
                .filter_map(|other| {
                    height_at(&corners[other], p[0], p[1])
                        .filter(|z| *z < below)
                        .map(|z| (z, other))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
            let floor = match hit {
                Some((z, other)) => {
                    map.over_part_area_mm2 += share;
                    map.landing[other] = true;
                    z
                }
                None => {
                    map.over_bed_area_mm2 += share;
                    overhang.bed_z_mm
                }
            };
            map.tallest_column_mm = map.tallest_column_mm.max(p[2] - floor);
        }
    }
    map.landing_faces = map.landing.iter().filter(|l| **l).count();
    Ok(map)
}

#[cfg(test)]
#[path = "support_landing_tests.rs"]
mod tests;
