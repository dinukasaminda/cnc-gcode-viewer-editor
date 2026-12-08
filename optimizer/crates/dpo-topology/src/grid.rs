//! Voxel grid construction and boundary conditions from a load case.
//!
//! Element centres are classified in priority order: keep-empty bodies → void,
//! keep-solid bodies → solid, otherwise the design space decides. Elements
//! touching supported or loaded faces (within half a voxel diagonal) become a
//! solid skin so supports and loads always act on material.
use crate::{DesignSpace, Error, Problem, RegionRole, MAX_CELLS_PER_AXIS, MAX_ELEMENTS};
use dpo_core::{LoadKind, STANDARD_GRAVITY};
use dpo_mesh::boolean::SolidQuery;
use dpo_mesh::Mesh;

type P3 = [f64; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementKind {
    Void,
    Design,
    Solid,
}

pub struct Grid {
    /// Minimum corner of element (0, 0, 0) in source-frame millimetres.
    pub origin: P3,
    pub voxel_mm: f64,
    pub cells: [usize; 3],
    pub kinds: Vec<ElementKind>,
}

/// Distance reach for "touching" a face: half a voxel's space diagonal.
const REACH: f64 = 0.87;

fn sub(a: P3, b: P3) -> P3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Closest point on triangle `t` to `p` (Ericson, Real-Time Collision Detection 5.1.5).
fn closest(p: P3, t: [P3; 3]) -> P3 {
    let [a, b, c] = t;
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0. && d2 <= 0. {
        return a;
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0. && d4 <= d3 {
        return b;
    }
    let along = |o: P3, d: P3, t: f64| std::array::from_fn(|i| o[i] + d[i] * t);
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0. && d1 >= 0. && d3 <= 0. {
        return along(a, ab, d1 / (d1 - d3));
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0. && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0. && d2 >= 0. && d6 <= 0. {
        return along(a, ac, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0. && (d4 - d3) >= 0. && (d5 - d6) >= 0. {
        return along(b, sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denom = 1. / (va + vb + vc);
    let (v, w) = (vb * denom, vc * denom);
    std::array::from_fn(|i| a[i] + ab[i] * v + ac[i] * w)
}

fn distance(p: P3, t: [P3; 3]) -> f64 {
    let q = closest(p, t);
    dot(sub(p, q), sub(p, q)).sqrt()
}

fn mesh_bounds(mesh: &Mesh) -> (P3, P3) {
    mesh.vertices_mm.iter().fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(lo, hi), p| {
            (
                std::array::from_fn(|i| lo[i].min(p[i])),
                std::array::from_fn(|i| hi[i].max(p[i])),
            )
        },
    )
}

impl Grid {
    pub fn element(&self, i: usize, j: usize, k: usize) -> usize {
        i + self.cells[0] * (j + self.cells[1] * k)
    }

    pub fn ijk(&self, e: usize) -> [usize; 3] {
        let [nx, ny, _] = self.cells;
        [e % nx, (e / nx) % ny, e / (nx * ny)]
    }

    pub fn node(&self, i: usize, j: usize, k: usize) -> usize {
        i + (self.cells[0] + 1) * (j + (self.cells[1] + 1) * k)
    }

    pub fn node_count(&self) -> usize {
        self.cells.iter().map(|n| n + 1).product()
    }

    pub fn node_ijk(&self, n: usize) -> [usize; 3] {
        let (nx, ny) = (self.cells[0] + 1, self.cells[1] + 1);
        [n % nx, (n / nx) % ny, n / (nx * ny)]
    }

    pub fn center(&self, e: usize) -> P3 {
        let c = self.ijk(e);
        std::array::from_fn(|a| self.origin[a] + (c[a] as f64 + 0.5) * self.voxel_mm)
    }

    pub fn node_position(&self, n: usize) -> P3 {
        let c = self.node_ijk(n);
        std::array::from_fn(|a| self.origin[a] + c[a] as f64 * self.voxel_mm)
    }

    pub fn count(&self, kind: ElementKind) -> usize {
        self.kinds.iter().filter(|k| **k == kind).count()
    }

    /// Cell index range (inclusive) covering `lo..hi` grown by `pad` cells.
    fn range(&self, lo: P3, hi: P3, pad: f64, nodes: bool) -> [[usize; 2]; 3] {
        std::array::from_fn(|a| {
            let limit = self.cells[a] + usize::from(nodes);
            let cell = |v: f64| ((v - self.origin[a]) / self.voxel_mm).floor();
            let start = (cell(lo[a]) - pad).max(0.) as usize;
            let end = ((cell(hi[a]) + pad).max(0.) as usize).min(limit - 1);
            [start.min(limit - 1), end]
        })
    }

    pub(crate) fn build(
        problem: &Problem<'_>,
        cases: &[crate::load_study::WeightedCase<'_>],
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<Self, Error> {
        let settings = &problem.settings;
        let h = settings.voxel_mm;
        let (mut lo, mut hi) = mesh_bounds(problem.mesh);
        if let DesignSpace::BoundingBox { margin_mm } = settings.design_space {
            lo = lo.map(|v| v - margin_mm);
            hi = hi.map(|v| v + margin_mm);
        }
        let mut regions = Vec::with_capacity(problem.regions.len());
        for region in problem.regions {
            let body = dpo_mesh::primitives::body_mesh(&region.body)?;
            if region.role == RegionRole::KeepSolid {
                let (blo, bhi) = mesh_bounds(&body);
                lo = std::array::from_fn(|i| lo[i].min(blo[i]));
                hi = std::array::from_fn(|i| hi[i].max(bhi[i]));
            }
            regions.push((region.role, SolidQuery::new(&body, &region.body.name)?));
        }
        let extent: P3 = sub(hi, lo);
        let cells: [usize; 3] = extent.map(|e| ((e / h).ceil() as usize).max(1));
        if cells.iter().any(|n| *n > MAX_CELLS_PER_AXIS)
            || cells.iter().product::<usize>() > 4 * MAX_ELEMENTS
        {
            return Err(Error::Request(format!(
                "{}×{}×{} voxels is too fine; use larger voxels (at most {MAX_CELLS_PER_AXIS} per axis)",
                cells[0], cells[1], cells[2]
            )));
        }
        let origin = std::array::from_fn(|a| lo[a] - (cells[a] as f64 * h - extent[a]) / 2.);
        let design = match settings.design_space {
            DesignSpace::ModelSolid => {
                Some(SolidQuery::new(problem.mesh, "the design space (model)")?)
            }
            DesignSpace::BoundingBox { .. } => None,
        };
        let mut grid = Self {
            origin,
            voxel_mm: h,
            cells,
            kinds: vec![ElementKind::Void; cells.iter().product()],
        };
        for e in 0..grid.kinds.len() {
            if e % 4096 == 0 && cancelled() {
                return Err(Error::Cancelled);
            }
            let c = grid.center(e);
            let inside = |role: RegionRole| {
                regions
                    .iter()
                    .any(|(r, query)| *r == role && query.contains(c) == Some(true))
            };
            grid.kinds[e] = if inside(RegionRole::KeepEmpty) {
                ElementKind::Void
            } else if inside(RegionRole::KeepSolid) {
                ElementKind::Solid
            } else {
                match &design {
                    Some(query) if query.contains(c) == Some(true) => ElementKind::Design,
                    Some(_) => ElementKind::Void,
                    None => ElementKind::Design,
                }
            };
        }
        for entry in cases {
            crate::filter::checkpoint(cancelled)?;
            grid.add_skin(
                &Problem {
                    load_case: entry.case,
                    ..*problem
                },
                cancelled,
            )?;
        }
        let active = grid.kinds.len() - grid.count(ElementKind::Void);
        if active > MAX_ELEMENTS {
            return Err(Error::Request(format!(
                "{active} material elements exceed {MAX_ELEMENTS}; use larger voxels"
            )));
        }
        if grid.count(ElementKind::Design) == 0 {
            return Err(Error::Request(
                "the design space has no free elements".into(),
            ));
        }
        Ok(grid)
    }

    fn triangles<'a>(
        problem: &'a Problem<'_>,
        name: &'a str,
    ) -> impl Iterator<Item = [P3; 3]> + 'a {
        let mesh = problem.mesh;
        problem
            .face_sets
            .iter()
            .filter(move |s| s.name == name)
            .flat_map(|s| s.faces.iter())
            .map(move |f| mesh.triangles[*f as usize].map(|v| mesh.vertices_mm[v]))
    }

    /// Turns design elements touching supported or loaded faces into solid.
    fn add_skin(
        &mut self,
        problem: &Problem<'_>,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<(), Error> {
        let case = problem.load_case;
        let names = case
            .fixed
            .iter()
            .chain(case.loads.iter().map(|l| &l.face_set));
        let reach = REACH * self.voxel_mm;
        for name in names {
            let mut touched = 0;
            for t in Self::triangles(problem, name) {
                crate::filter::checkpoint(cancelled)?;
                let (lo, hi) = (
                    std::array::from_fn(|a| t.iter().map(|p| p[a]).fold(f64::INFINITY, f64::min)),
                    std::array::from_fn(|a| {
                        t.iter().map(|p| p[a]).fold(f64::NEG_INFINITY, f64::max)
                    }),
                );
                let [x, y, z] = self.range(lo, hi, 1., false);
                for k in z[0]..=z[1] {
                    crate::filter::checkpoint(cancelled)?;
                    for j in y[0]..=y[1] {
                        for i in x[0]..=x[1] {
                            let e = self.element(i, j, k);
                            if self.kinds[e] != ElementKind::Void
                                && distance(self.center(e), t) <= reach
                            {
                                self.kinds[e] = ElementKind::Solid;
                                touched += 1;
                            }
                        }
                    }
                }
            }
            if touched == 0 {
                return Err(Error::Request(format!(
                    "face set '{name}' does not touch the design space at this voxel size"
                )));
            }
        }
        Ok(())
    }

    /// Nodes of at least one non-void element.
    pub(crate) fn attached(&self) -> Vec<bool> {
        let mut attached = vec![false; self.node_count()];
        for (e, kind) in self.kinds.iter().enumerate() {
            if *kind == ElementKind::Void {
                continue;
            }
            let [i, j, k] = self.ijk(e);
            for l in 0..8 {
                attached[self.node(i + (l & 1), j + ((l >> 1) & 1), k + ((l >> 2) & 1))] = true;
            }
        }
        attached
    }

    /// Attached nodes within reach of triangle `t`.
    fn nodes_near(
        &self,
        t: [P3; 3],
        attached: &[bool],
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<Vec<usize>, Error> {
        let lo = std::array::from_fn(|a| t.iter().map(|p| p[a]).fold(f64::INFINITY, f64::min));
        let hi = std::array::from_fn(|a| t.iter().map(|p| p[a]).fold(f64::NEG_INFINITY, f64::max));
        let [x, y, z] = self.range(lo, hi, 1., true);
        let reach = REACH * self.voxel_mm;
        let mut found = Vec::new();
        for k in z[0]..=z[1] {
            crate::filter::checkpoint(cancelled)?;
            for j in y[0]..=y[1] {
                for i in x[0]..=x[1] {
                    let n = self.node(i, j, k);
                    if attached[n] && distance(self.node_position(n), t) <= reach {
                        found.push(n);
                    }
                }
            }
        }
        Ok(found)
    }
}

/// Nodal forces (N, three per node) and fixed degrees of freedom.
pub(crate) struct Loads {
    pub forces: Vec<f64>,
    pub fixed: Vec<bool>,
}

/// Supports clamp nodes near fixed faces; each loaded triangle's force (as in
/// `dpo_mesh::loads`) is shared equally by the nodes near it.
pub(crate) fn boundary_conditions(
    problem: &Problem<'_>,
    grid: &Grid,
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<Loads, Error> {
    let attached = grid.attached();
    let nodes = grid.node_count();
    let mut loads = Loads {
        forces: vec![0.; 3 * nodes],
        fixed: vec![false; 3 * nodes],
    };
    let case = problem.load_case;
    for name in &case.fixed {
        for t in Grid::triangles(problem, name) {
            for n in grid.nodes_near(t, &attached, cancelled)? {
                loads.fixed[3 * n..3 * n + 3].fill(true);
            }
        }
    }
    if !loads.fixed.iter().any(|f| *f) {
        return Err(Error::Request(
            "no supported nodes; check the fixed face sets".into(),
        ));
    }
    let gravity = case.gravity_unit()?;
    for load in &case.loads {
        let triangles: Vec<[P3; 3]> = Grid::triangles(problem, &load.face_set).collect();
        let area_of = |t: &[P3; 3]| {
            dot(
                cross(sub(t[1], t[0]), sub(t[2], t[0])),
                cross(sub(t[1], t[0]), sub(t[2], t[0])),
            )
            .sqrt()
                / 2.
        };
        let total: f64 = triangles.iter().map(area_of).sum();
        if total <= 0. {
            return Err(Error::Request(format!(
                "loaded face set '{}' has no area",
                load.face_set
            )));
        }
        // Traction (N/mm²) of each triangle: uniform for mass and force loads,
        // along the inward normal for pressure.
        let traction: Vec<P3> = triangles
            .iter()
            .map(|t| {
                let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
                let length = dot(n, n).sqrt().max(f64::MIN_POSITIVE);
                match load.applied {
                    LoadKind::Mass { kilograms } => {
                        gravity.map(|g| kilograms * STANDARD_GRAVITY * g / total)
                    }
                    LoadKind::Force { newtons } => newtons.map(|f| f / total),
                    LoadKind::Pressure { kilopascals } => {
                        n.map(|v| -kilopascals * 1e-3 * v / length)
                    }
                }
            })
            .collect();
        // Every free node near the face set represents an equal share of its
        // area and takes the traction of its closest triangle, so the result
        // does not depend on how the faces were triangulated.
        let mut near: Vec<(usize, usize)> = Vec::new();
        for (index, t) in triangles.iter().enumerate() {
            for n in grid.nodes_near(*t, &attached, cancelled)? {
                if near.len() >= 8_000_000 {
                    return Err(Error::Request("loaded face mapping exceeds the 8-million node/triangle pair budget; simplify face sets or use coarser voxels".into()));
                }
                near.push((n, index));
            }
        }
        near.sort_unstable();
        near.dedup_by_key(|(n, _)| *n);
        near.retain(|(n, _)| !loads.fixed[3 * n]);
        if near.is_empty() {
            return Err(Error::Request(format!(
                "loaded face set '{}' has no free nodes; use smaller voxels or check the supports",
                load.face_set
            )));
        }
        let share = total / near.len() as f64;
        for (n, _) in near {
            crate::filter::checkpoint(cancelled)?;
            let position = grid.node_position(n);
            let closest = (0..triangles.len())
                .min_by(|a, b| {
                    distance(position, triangles[*a]).total_cmp(&distance(position, triangles[*b]))
                })
                .unwrap_or(0);
            for (force, t) in loads.forces[3 * n..3 * n + 3]
                .iter_mut()
                .zip(traction[closest])
            {
                *force += t * share;
            }
        }
    }
    if loads.forces.iter().all(|f| *f == 0.) {
        return Err(Error::Request(
            "every loaded node is also supported; the load would do nothing".into(),
        ));
    }
    Ok(loads)
}
