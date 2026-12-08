//! Matrix-free linear elasticity on the voxel grid with Jacobi-preconditioned CG.
//!
//! K·u is formed node by node: each node gathers the rows of its (up to eight)
//! neighbouring elements, so the parallel loop writes disjoint outputs. Fixed
//! and unattached degrees of freedom are masked to zero.
use crate::element::Stiffness;
use crate::grid::Grid;
use crate::Error;
use rayon::prelude::*;

/// Global degrees of freedom of every element's 24 local ones, built once.
pub(crate) fn dof_table(grid: &Grid) -> Vec<[u32; 24]> {
    (0..grid.kinds.len())
        .map(|e| {
            let [i, j, k] = grid.ijk(e);
            let mut dofs = [0u32; 24];
            for l in 0..8 {
                let n = grid.node(i + (l & 1), j + ((l >> 1) & 1), k + ((l >> 2) & 1));
                for a in 0..3 {
                    dofs[3 * l + a] = (3 * n + a) as u32;
                }
            }
            dofs
        })
        .collect()
}

pub(crate) struct Operator<'a> {
    pub grid: &'a Grid,
    pub ke: &'a Stiffness,
    pub dofs: &'a [[u32; 24]],
    /// Per element E·h (N/mm); zero for void elements.
    pub scale: &'a [f64],
    /// Masked degrees of freedom (supports and unattached nodes).
    pub mask: &'a [bool],
}

impl Operator<'_> {
    /// Visits the (element, local node) pairs around node `n`.
    fn around(&self, n: usize, mut visit: impl FnMut(usize, usize)) {
        let [i, j, k] = self.grid.node_ijk(n);
        let [nx, ny, nz] = self.grid.cells;
        for l in 0..8 {
            let (dx, dy, dz) = (l & 1, (l >> 1) & 1, (l >> 2) & 1);
            // The element whose local node `l` is this node.
            if i < dx || j < dy || k < dz {
                continue;
            }
            let (ei, ej, ek) = (i - dx, j - dy, k - dz);
            if ei >= nx || ej >= ny || ek >= nz {
                continue;
            }
            visit(self.grid.element(ei, ej, ek), l);
        }
    }

    pub fn apply(&self, x: &[f64], y: &mut [f64]) {
        y.par_chunks_mut(3)
            .enumerate()
            .with_min_len(256)
            .for_each(|(n, out)| {
                out.fill(0.);
                if self.mask[3 * n] && self.mask[3 * n + 1] && self.mask[3 * n + 2] {
                    return;
                }
                self.around(n, |e, l| {
                    let s = self.scale[e];
                    if s == 0. {
                        return;
                    }
                    let dofs = &self.dofs[e];
                    let xe: [f64; 24] = std::array::from_fn(|q| x[dofs[q] as usize]);
                    for (a, value) in out.iter_mut().enumerate() {
                        let row = &self.ke[3 * l + a];
                        *value += s * row.iter().zip(&xe).map(|(k, v)| k * v).sum::<f64>();
                    }
                });
                for (a, value) in out.iter_mut().enumerate() {
                    if self.mask[3 * n + a] {
                        *value = 0.;
                    }
                }
            });
    }

    pub fn diagonal(&self) -> Vec<f64> {
        let mut diag = vec![0.; self.mask.len()];
        diag.par_chunks_mut(3)
            .enumerate()
            .with_min_len(4096)
            .for_each(|(n, out)| {
                self.around(n, |e, l| {
                    for (a, value) in out.iter_mut().enumerate() {
                        *value += self.scale[e] * self.ke[3 * l + a][3 * l + a];
                    }
                });
            });
        diag
    }

    /// u_eᵀ·KE·u_e for element `e` (unscaled strain energy density term).
    pub fn element_energy(&self, e: usize, u: &[f64]) -> f64 {
        let ue: [f64; 24] = self.dofs[e].map(|d| u[d as usize]);
        (0..24)
            .map(|i| ue[i] * (0..24).map(|j| self.ke[i][j] * ue[j]).sum::<f64>())
            .sum()
    }
}

/// Below this many unknowns, thread start-up costs more than vector work saves.
const PARALLEL_DOFS: usize = 200_000;

fn dot(a: &[f64], b: &[f64]) -> f64 {
    if a.len() < PARALLEL_DOFS {
        a.iter().zip(b).map(|(x, y)| x * y).sum()
    } else {
        a.par_iter().zip(b).map(|(x, y)| x * y).sum()
    }
}

/// `out[i] = f(out[i], a[i], b[i])`, in parallel only for large vectors.
fn update(out: &mut [f64], a: &[f64], b: &[f64], f: impl Fn(f64, f64, f64) -> f64 + Sync) {
    if out.len() < PARALLEL_DOFS {
        for ((o, x), y) in out.iter_mut().zip(a).zip(b) {
            *o = f(*o, *x, *y);
        }
    } else {
        out.par_iter_mut()
            .zip(a)
            .zip(b)
            .for_each(|((o, x), y)| *o = f(*o, *x, *y));
    }
}

pub(crate) struct Solve {
    pub iterations: usize,
}

/// Solves K·u = f in place, starting from `u` (warm start).
pub(crate) fn solve(
    op: &Operator<'_>,
    f: &[f64],
    u: &mut [f64],
    tolerance: f64,
    max_iterations: usize,
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<Solve, Error> {
    let size = f.len();
    let inverse: Vec<f64> = op
        .diagonal()
        .into_iter()
        .zip(op.mask)
        .map(|(d, masked)| if *masked || d <= 0. { 0. } else { 1. / d })
        .collect();
    for (value, masked) in u.iter_mut().zip(op.mask) {
        if *masked {
            *value = 0.;
        }
    }
    let rhs: Vec<f64> = f
        .iter()
        .zip(op.mask)
        .map(|(v, masked)| if *masked { 0. } else { *v })
        .collect();
    let norm_f = dot(&rhs, &rhs).sqrt();
    if norm_f == 0. {
        u.fill(0.);
        return Ok(Solve { iterations: 0 });
    }
    let mut ku = vec![0.; size];
    op.apply(u, &mut ku);
    let mut r: Vec<f64> = rhs.iter().zip(&ku).map(|(b, a)| b - a).collect();
    let mut z: Vec<f64> = r.iter().zip(&inverse).map(|(a, m)| a * m).collect();
    let mut p = z.clone();
    let mut rz = dot(&r, &z);
    let mut q = vec![0.; size];
    for iteration in 0..max_iterations {
        let residual = dot(&r, &r).sqrt() / norm_f;
        if residual <= tolerance {
            return Ok(Solve {
                iterations: iteration,
            });
        }
        if iteration % 25 == 0 && cancelled() {
            return Err(Error::Cancelled);
        }
        op.apply(&p, &mut q);
        let pq = dot(&p, &q);
        if pq <= 0. {
            return Err(Error::Request(
                "the structure is not held: check supports and the design space".into(),
            ));
        }
        let alpha = rz / pq;
        update(u, &p, &p, |x, d, _| x + alpha * d);
        update(&mut r, &q, &q, |x, d, _| x - alpha * d);
        update(&mut z, &r, &inverse, |_, res, m| res * m);
        let next = dot(&r, &z);
        let beta = next / rz;
        rz = next;
        update(&mut p, &z, &z, |x, d, _| d + beta * x);
    }
    let residual = dot(&r, &r).sqrt() / norm_f;
    if residual <= tolerance * 100. {
        return Ok(Solve {
            iterations: max_iterations,
        });
    }
    Err(Error::Request(format!(
        "the solver did not converge (residual {residual:.1e}); the structure may be disconnected from its supports"
    )))
}
