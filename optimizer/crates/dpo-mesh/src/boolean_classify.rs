//! Inside/outside tests by ray parity against a closed mesh.
//!
//! Rays use fixed oblique directions so axis-aligned models rarely meet edges
//! exactly. A hit near an edge, vertex or the start point is ambiguous and the
//! next direction is tried; the first direction uses a 2D grid of triangles
//! projected along it.
use super::{cross, dot, norm, sub, P3};

/// Oblique, irrational ray directions (normalized when used).
const DIRECTIONS: [P3; 3] = [
    [0.314_159_265, 0.577_215_664, 0.753_645_239],
    [-0.662_743_419, 0.271_828_182, 0.697_316_694],
    [0.414_213_562, -0.732_050_807, 0.236_067_977],
];

fn direction(k: usize) -> P3 {
    let d = DIRECTIONS[k];
    d.map(|v| v / norm(d))
}
const MAX_CELLS: usize = 256;
const MAX_ENTRIES: usize = 8_000_000;
const BARYCENTRIC_MARGIN: f64 = 1e-9;

pub(super) struct RayIndex {
    tris: Vec<[P3; 3]>,
    basis: [P3; 2],
    origin: [f64; 2],
    cell: [f64; 2],
    cells: [usize; 2],
    starts: Vec<usize>,
    items: Vec<u32>,
}

fn basis(d: P3) -> [P3; 2] {
    let helper = if d[0].abs() < 0.9 {
        [1., 0., 0.]
    } else {
        [0., 1., 0.]
    };
    let u = cross(d, helper);
    let u = u.map(|v| v / norm(u));
    [u, cross(d, u)]
}

impl RayIndex {
    pub(super) fn new(tris: Vec<[P3; 3]>) -> Self {
        let basis = basis(direction(0));
        let project = |p: P3| [dot(p, basis[0]), dot(p, basis[1])];
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for p in tris.iter().flatten() {
            let q = project(*p);
            for axis in 0..2 {
                lo[axis] = lo[axis].min(q[axis]);
                hi[axis] = hi[axis].max(q[axis]);
            }
        }
        let mut side = ((tris.len() as f64).sqrt().ceil() as usize).clamp(1, MAX_CELLS);
        let mut index = loop {
            let cells = [side; 2];
            let cell = std::array::from_fn(|axis| ((hi[axis] - lo[axis]) / side as f64).max(1e-12));
            let mut index = Self {
                tris: Vec::new(),
                basis,
                origin: lo,
                cell,
                cells,
                starts: Vec::new(),
                items: Vec::new(),
            };
            let entries: usize = tris
                .iter()
                .map(|t| {
                    let [x, y] = index.range(t);
                    (x[1] - x[0] + 1) * (y[1] - y[0] + 1)
                })
                .sum();
            if entries <= MAX_ENTRIES || side == 1 {
                index.tris = Vec::new();
                break index;
            }
            side = (side / 2).max(1);
        };
        let count = index.cells[0] * index.cells[1];
        let mut buckets: Vec<Vec<u32>> = vec![Vec::new(); count];
        for (k, t) in tris.iter().enumerate() {
            let [x, y] = index.range(t);
            for cy in y[0]..=y[1] {
                for cx in x[0]..=x[1] {
                    buckets[cy * index.cells[0] + cx].push(k as u32);
                }
            }
        }
        index.starts.push(0);
        for bucket in buckets {
            index.items.extend(bucket);
            index.starts.push(index.items.len());
        }
        index.tris = tris;
        index
    }

    fn cell_of(&self, axis: usize, value: f64) -> usize {
        let k = ((value - self.origin[axis]) / self.cell[axis]).floor();
        (k.max(0.) as usize).min(self.cells[axis] - 1)
    }

    fn range(&self, t: &[P3; 3]) -> [[usize; 2]; 2] {
        std::array::from_fn(|axis| {
            let values = t.map(|p| dot(p, self.basis[axis]));
            let lo = values.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            [self.cell_of(axis, lo), self.cell_of(axis, hi)]
        })
    }

    /// Hit count along `d` from `c`, or `None` if any hit is ambiguous.
    fn cast(
        &self,
        c: P3,
        d: P3,
        candidates: &mut dyn Iterator<Item = usize>,
        eps: f64,
    ) -> Option<usize> {
        let mut hits = 0;
        for k in candidates {
            let [a, b, t] = self.tris[k];
            let (e1, e2) = (sub(b, a), sub(t, a));
            let p = cross(d, e2);
            let det = dot(e1, p);
            if det.abs() <= 1e-14 * norm(e1) * norm(e2) {
                continue;
            }
            let inv = 1. / det;
            let s = sub(c, a);
            let u = dot(s, p) * inv;
            if !(-BARYCENTRIC_MARGIN..=1. + BARYCENTRIC_MARGIN).contains(&u) {
                continue;
            }
            let q = cross(s, e1);
            let v = dot(d, q) * inv;
            if v < -BARYCENTRIC_MARGIN || u + v > 1. + BARYCENTRIC_MARGIN {
                continue;
            }
            let distance = dot(e2, q) * inv;
            if distance < -eps {
                continue;
            }
            if distance <= eps
                || u < BARYCENTRIC_MARGIN
                || v < BARYCENTRIC_MARGIN
                || u + v > 1. - BARYCENTRIC_MARGIN
            {
                return None;
            }
            hits += 1;
        }
        Some(hits)
    }

    /// Whether `c` is inside the closed mesh, or `None` if every ray was ambiguous.
    pub(super) fn inside(&self, c: P3, eps: f64) -> Option<bool> {
        let q = [dot(c, self.basis[0]), dot(c, self.basis[1])];
        let cell = self.cell_of(1, q[1]) * self.cells[0] + self.cell_of(0, q[0]);
        let mut gridded = self.items[self.starts[cell]..self.starts[cell + 1]]
            .iter()
            .map(|k| *k as usize);
        if let Some(hits) = self.cast(c, direction(0), &mut gridded, eps) {
            return Some(hits % 2 == 1);
        }
        for k in 1..DIRECTIONS.len() {
            if let Some(hits) = self.cast(c, direction(k), &mut (0..self.tris.len()), eps) {
                return Some(hits % 2 == 1);
            }
        }
        None
    }
}
