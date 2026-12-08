//! Union and difference of closed, consistently wound triangle meshes.
//!
//! Each triangle that meets the other solid is split along the contact (crossing
//! segments and coplanar overlaps) into convex pieces. Vertices that one side
//! creates on a shared edge or seam are inserted on the other side too, so the
//! result has no T-junctions. Every piece is classified against the other solid
//! as outside, inside, or on its surface facing the same or opposite way, and
//! kept per operation: union keeps A outside/on-same and B outside; difference
//! keeps A outside/on-opposite and B inside, flipped. Untouched triangles keep
//! their exact vertices. Results must be closed, manifold and consistently
//! wound, otherwise an error is returned instead of a broken mesh.
#[path = "boolean_classify.rs"]
mod classify;
#[path = "boolean_intersect.rs"]
mod intersect;
#[path = "boolean_split.rs"]
mod split;

use crate::Mesh;
use dpo_core::ValidationError;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

type P3 = [f64; 3];
const CHECKPOINT: usize = 256;
const MAX_PROPAGATION_ROUNDS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Union,
    Difference,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BooleanError {
    Cancelled,
    Invalid(String),
}

impl fmt::Display for BooleanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => write!(f, "body operation cancelled"),
            Self::Invalid(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for BooleanError {}

impl From<ValidationError> for BooleanError {
    fn from(error: ValidationError) -> Self {
        Self::Invalid(error.0)
    }
}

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
fn norm(a: P3) -> f64 {
    dot(a, a).sqrt()
}
fn lerp(a: P3, b: P3, t: f64) -> P3 {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Vertex store that welds points closer than `eps`.
struct Pool {
    points: Vec<P3>,
    cells: HashMap<[i64; 3], Vec<usize>>,
    cell: f64,
    eps: f64,
}

impl Pool {
    fn new(eps: f64) -> Self {
        Self {
            points: Vec::new(),
            cells: HashMap::new(),
            cell: 2. * eps,
            eps,
        }
    }

    fn key(&self, p: P3) -> [i64; 3] {
        p.map(|v| (v / self.cell).floor() as i64)
    }

    fn find(&self, p: P3) -> Option<usize> {
        let k = self.key(p);
        let mut best = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let Some(ids) = self.cells.get(&[k[0] + dx, k[1] + dy, k[2] + dz]) else {
                        continue;
                    };
                    for &id in ids {
                        if norm(sub(self.points[id], p)) <= self.eps && best.is_none_or(|b| id < b)
                        {
                            best = Some(id);
                        }
                    }
                }
            }
        }
        best
    }

    fn push(&mut self, p: P3) -> usize {
        let id = self.points.len();
        self.points.push(p);
        self.cells.entry(self.key(p)).or_default().push(id);
        id
    }

    fn id(&mut self, p: P3) -> usize {
        match self.find(p) {
            Some(id) => id,
            None => self.push(p),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Outside,
    Inside,
    OnSame,
    OnOpposite,
}

/// Whether a piece of A (`from_a`) or B is kept, and if it is flipped.
fn keep(op: Operation, from_a: bool, class: Class) -> Option<bool> {
    match (op, from_a, class) {
        (Operation::Union, true, Class::Outside | Class::OnSame)
        | (Operation::Union, false, Class::Outside)
        | (Operation::Difference, true, Class::Outside | Class::OnOpposite) => Some(false),
        (Operation::Difference, false, Class::Inside) => Some(true),
        _ => None,
    }
}

/// Signed volume of all shells together; inner cavities count negatively.
pub fn signed_volume(mesh: &Mesh) -> f64 {
    mesh.triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|v| mesh.vertices_mm[v]);
            dot(a, cross(b, c)) / 6.
        })
        .sum()
}

/// Requires closed, manifold, consistently wound shells enclosing positive
/// volume. Internal cavities (inward shells nested inside) are allowed.
pub fn check_solid(mesh: &Mesh, what: &str) -> Result<(), BooleanError> {
    mesh.validate()?;
    let report = crate::inspect(mesh)?;
    if report.boundary_edges > 0
        || report.non_manifold_edges > 0
        || report.inconsistent_winding_edges > 0
        || report.degenerate_triangles > 0
        || signed_volume(mesh) <= 0.
    {
        return Err(BooleanError::Invalid(format!(
            "{what} must be a closed, consistently wound solid without degenerate faces"
        )));
    }
    Ok(())
}

type Bounds = (P3, P3);

fn bounds(points: impl Iterator<Item = P3>) -> Bounds {
    points.fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(lo, hi), p| {
            (
                std::array::from_fn(|i| lo[i].min(p[i])),
                std::array::from_fn(|i| hi[i].max(p[i])),
            )
        },
    )
}

fn overlaps(a: &Bounds, b: &Bounds, eps: f64) -> bool {
    (0..3).all(|i| a.0[i] <= b.1[i] + eps && b.0[i] <= a.1[i] + eps)
}

struct Solver {
    pool: Pool,
    tris: Vec<[usize; 3]>,
    split_a: usize,
    pieces: Vec<Option<Vec<Vec<usize>>>>,
    endpoints: Vec<BTreeSet<usize>>,
    partners: Vec<Vec<usize>>,
    seams: Vec<(usize, usize, usize, usize)>,
}

impl Solver {
    fn verts(&self, g: usize) -> Vec<usize> {
        match &self.pieces[g] {
            Some(pieces) => {
                let mut all: Vec<usize> = pieces.iter().flatten().copied().collect();
                all.sort_unstable();
                all.dedup();
                all
            }
            None => self.tris[g].to_vec(),
        }
    }

    /// Inserts shared vertices until no piece edge passes through another's vertex.
    fn close_t_junctions(
        &mut self,
        cancelled: &mut impl FnMut() -> bool,
    ) -> Result<(), BooleanError> {
        let total = self.tris.len();
        let mut edge_maps: [HashMap<(usize, usize), Vec<usize>>; 2] = Default::default();
        for g in 0..total {
            let t = self.tris[g];
            for k in 0..3 {
                let (u, v) = (t[k], t[(k + 1) % 3]);
                edge_maps[usize::from(g >= self.split_a)]
                    .entry((u.min(v), u.max(v)))
                    .or_default()
                    .push(g);
            }
        }
        for _ in 0..MAX_PROPAGATION_ROUNDS {
            if cancelled() {
                return Err(BooleanError::Cancelled);
            }
            let mut changed = false;
            for g in 0..total {
                let Some(mut pieces) = self.pieces[g].take() else {
                    continue;
                };
                let mut candidates = self.endpoints[g].iter().copied().collect::<Vec<_>>();
                candidates.extend(pieces.iter().flatten().copied());
                candidates.sort_unstable();
                candidates.dedup();
                for piece in &mut pieces {
                    changed |= split::insert_collinear(&self.pool, piece, &candidates);
                }
                self.pieces[g] = Some(pieces);
            }
            let mut extras: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
            for g in 0..total {
                if self.pieces[g].is_none() {
                    continue;
                }
                let t = self.tris[g];
                let verts = self.verts(g);
                for k in 0..3 {
                    let (u, v) = (t[k], t[(k + 1) % 3]);
                    let on: Vec<usize> = verts
                        .iter()
                        .copied()
                        .filter(|w| *w != u && *w != v)
                        .filter(|w| split::on_segment(&self.pool, *w, u, v).is_some())
                        .collect();
                    if on.is_empty() {
                        continue;
                    }
                    let side = usize::from(g >= self.split_a);
                    for &h in &edge_maps[side][&(u.min(v), u.max(v))] {
                        if h == g {
                            continue;
                        }
                        let have = self.verts(h);
                        for w in &on {
                            if !have.contains(w) {
                                extras.entry(h).or_default().insert(*w);
                            }
                        }
                    }
                }
            }
            for &(ga, gb, p, q) in &self.seams {
                for (from, to) in [(ga, gb), (gb, ga)] {
                    let have = self.verts(to);
                    for w in self.verts(from) {
                        if w != p
                            && w != q
                            && !have.contains(&w)
                            && split::on_segment(&self.pool, w, p, q).is_some()
                        {
                            extras.entry(to).or_default().insert(w);
                        }
                    }
                }
            }
            if extras.is_empty() && !changed {
                return Ok(());
            }
            for (h, ws) in extras {
                let tri = self.tris[h];
                let pieces = self.pieces[h].get_or_insert_with(|| vec![tri.to_vec()]);
                let candidates: Vec<usize> = ws.into_iter().collect();
                for piece in pieces.iter_mut() {
                    split::insert_collinear(&self.pool, piece, &candidates);
                }
            }
        }
        Err(BooleanError::Invalid(
            "body contact did not settle; move the body slightly".into(),
        ))
    }

    fn normal(&self, g: usize) -> P3 {
        intersect::plane(self.tris[g].map(|i| self.pool.points[i])).map_or([0.; 3], |(n, _)| n)
    }

    /// On-surface test against coplanar partners, then ray parity.
    fn classify(&self, g: usize, point: P3, other: &classify::RayIndex) -> Option<Class> {
        let n = self.normal(g);
        for &h in &self.partners[g] {
            let t = self.tris[h].map(|i| self.pool.points[i]);
            let Some((nh, offset)) = intersect::plane(t) else {
                continue;
            };
            if (dot(nh, point) - offset).abs() > self.pool.eps {
                continue;
            }
            let inside = (0..3).all(|k| {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let edge = sub(b, a);
                dot(cross(edge, sub(point, a)), nh) / norm(edge).max(f64::MIN_POSITIVE)
                    >= -self.pool.eps
            });
            if inside {
                return Some(if dot(n, nh) > 0. {
                    Class::OnSame
                } else {
                    Class::OnOpposite
                });
            }
        }
        other.inside(point, self.pool.eps).map(|inside| {
            if inside {
                Class::Inside
            } else {
                Class::Outside
            }
        })
    }
}

/// Point-in-solid queries against a closed mesh by oblique ray parity.
pub struct SolidQuery {
    index: classify::RayIndex,
    eps: f64,
}

impl SolidQuery {
    /// Requires a closed, consistently wound solid (see `check_solid`).
    pub fn new(mesh: &Mesh, what: &str) -> Result<Self, BooleanError> {
        check_solid(mesh, what)?;
        let (lo, hi) = bounds(mesh.vertices_mm.iter().copied());
        let corners = mesh
            .triangles
            .iter()
            .map(|t| t.map(|v| mesh.vertices_mm[v]))
            .collect();
        Ok(Self {
            index: classify::RayIndex::new(corners),
            eps: 1e-9 * norm(sub(hi, lo)).max(1.),
        })
    }

    /// Whether `point` is inside; `None` when it lies on the surface.
    pub fn contains(&self, point: [f64; 3]) -> Option<bool> {
        self.index.inside(point, self.eps)
    }
}

/// A boolean result and how far the body was moved to resolve exact contact.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub mesh: Mesh,
    /// Zero unless the exact placement could not be resolved; then the body was
    /// moved by this distance, at most `MAX_NUDGE` of the combined size.
    pub nudge_mm: f64,
}

/// Retry offsets as fractions of the combined bounding-box diagonal.
const NUDGES: [f64; 4] = [0., 1e-7, 1e-6, 1e-5];
pub const MAX_NUDGE: f64 = 1e-5;
const NUDGE_DIRECTION: P3 = [0.577_215_664, 0.314_159_265, -0.753_645_239];

/// Union or difference of two closed solids `a` and `b` (in millimetres).
///
/// The exact placement is tried first. If its result is not a closed solid,
/// the body is moved by tiny fixed offsets (up to `MAX_NUDGE` of the size) and
/// retried; the offset used is reported in the outcome.
pub fn boolean(
    a: &Mesh,
    b: &Mesh,
    op: Operation,
    mut cancelled: impl FnMut() -> bool,
) -> Result<Outcome, BooleanError> {
    check_solid(a, "the model")?;
    check_solid(b, "the body")?;
    let all = bounds(a.vertices_mm.iter().chain(&b.vertices_mm).copied());
    let diagonal = norm(sub(all.1, all.0)).max(1.);
    let direction = NUDGE_DIRECTION.map(|v| v / norm(NUDGE_DIRECTION));
    let mut last = None;
    for fraction in NUDGES {
        let nudge_mm = fraction * diagonal;
        let mut moved = b.clone();
        for p in &mut moved.vertices_mm {
            *p = std::array::from_fn(|i| p[i] + direction[i] * nudge_mm);
        }
        match solve(a, &moved, op, &mut cancelled) {
            Ok(mesh) => return Ok(Outcome { mesh, nudge_mm }),
            Err(BooleanError::Cancelled) => return Err(BooleanError::Cancelled),
            Err(error) => last = Some(error),
        }
    }
    Err(last.unwrap_or_else(|| BooleanError::Invalid("no result".into())))
}

fn solve(
    a: &Mesh,
    b: &Mesh,
    op: Operation,
    cancelled: &mut impl FnMut() -> bool,
) -> Result<Mesh, BooleanError> {
    let all = bounds(a.vertices_mm.iter().chain(&b.vertices_mm).copied());
    let eps = 1e-9 * norm(sub(all.1, all.0)).max(1.);
    let mut pool = Pool::new(eps);
    for p in &a.vertices_mm {
        pool.push(*p);
    }
    let b_ids: Vec<usize> = b.vertices_mm.iter().map(|p| pool.id(*p)).collect();
    let split_a = a.triangles.len();
    let tris: Vec<[usize; 3]> = a
        .triangles
        .iter()
        .copied()
        .chain(b.triangles.iter().map(|t| t.map(|v| b_ids[v])))
        .collect();
    let total = tris.len();
    let boxes: Vec<Bounds> = tris
        .iter()
        .map(|t| bounds(t.iter().map(|i| pool.points[*i])))
        .collect();
    let a_box = bounds(a.vertices_mm.iter().copied());
    let b_box = bounds(b.vertices_mm.iter().copied());
    let mut solver = Solver {
        pool,
        tris,
        split_a,
        pieces: vec![None; total],
        endpoints: vec![BTreeSet::new(); total],
        partners: vec![Vec::new(); total],
        seams: Vec::new(),
    };
    let mut constraints: Vec<Vec<(usize, usize)>> = vec![Vec::new(); total];
    let near_b: Vec<usize> = (0..split_a)
        .filter(|g| overlaps(&boxes[*g], &b_box, eps))
        .collect();
    for (k, &ga) in near_b.iter().enumerate() {
        if k % CHECKPOINT == 0 && cancelled() {
            return Err(BooleanError::Cancelled);
        }
        for gb in split_a..total {
            if !overlaps(&boxes[ga], &boxes[gb], eps) {
                continue;
            }
            let (ta, tb) = (solver.tris[ga], solver.tris[gb]);
            match intersect::intersect(&mut solver.pool, ta, tb) {
                intersect::Contact::None => {}
                intersect::Contact::Segment(p, q) => {
                    constraints[ga].push((p, q));
                    constraints[gb].push((p, q));
                    solver.seams.push((ga, gb, p, q));
                }
                intersect::Contact::Coplanar => {
                    solver.partners[ga].push(gb);
                    solver.partners[gb].push(ga);
                    let (for_a, for_b) = intersect::coplanar(&mut solver.pool, ta, tb);
                    for &(p, q) in for_a.iter().chain(&for_b) {
                        solver.seams.push((ga, gb, p, q));
                    }
                    constraints[ga].extend(for_a);
                    constraints[gb].extend(for_b);
                }
            }
        }
    }
    for (g, list) in constraints.iter_mut().enumerate() {
        if list.is_empty() {
            continue;
        }
        for pair in list.iter_mut() {
            *pair = (pair.0.min(pair.1), pair.0.max(pair.1));
        }
        list.sort_unstable();
        list.dedup();
        for &(p, q) in list.iter() {
            solver.endpoints[g].insert(p);
            solver.endpoints[g].insert(q);
        }
        solver.pieces[g] = Some(split::split(&mut solver.pool, solver.tris[g], list));
    }
    solver.close_t_junctions(cancelled)?;
    assemble(&solver, a, op, (&a_box, &b_box), cancelled)
}

fn assemble(
    solver: &Solver,
    a: &Mesh,
    op: Operation,
    (a_box, b_box): (&Bounds, &Bounds),
    cancelled: &mut impl FnMut() -> bool,
) -> Result<Mesh, BooleanError> {
    let pool = &solver.pool;
    let eps = pool.eps;
    let corners = |range: std::ops::Range<usize>| -> Vec<[P3; 3]> {
        range
            .map(|g| solver.tris[g].map(|i| pool.points[i]))
            .collect()
    };
    let index_b = classify::RayIndex::new(corners(solver.split_a..solver.tris.len()));
    let mut index_a: Option<classify::RayIndex> = None;
    let mut out: Vec<[usize; 3]> = Vec::new();
    for g in 0..solver.tris.len() {
        if g % CHECKPOINT == 0 && cancelled() {
            return Err(BooleanError::Cancelled);
        }
        let from_a = g < solver.split_a;
        let tri = solver.tris[g];
        let corners3 = tri.map(|i| pool.points[i]);
        let (faces, samples): (Vec<Vec<[usize; 3]>>, Vec<Vec<P3>>) = match &solver.pieces[g] {
            None => {
                let own = bounds(corners3.into_iter());
                let other = if from_a { b_box } else { a_box };
                if solver.partners[g].is_empty() && !overlaps(&own, other, eps) {
                    if let Some(flip) = keep(op, from_a, Class::Outside) {
                        out.push(if flip { [tri[0], tri[2], tri[1]] } else { tri });
                    }
                    continue;
                }
                let at = |w: [f64; 3]| -> P3 {
                    std::array::from_fn(|i| {
                        w[0] * corners3[0][i] + w[1] * corners3[1][i] + w[2] * corners3[2][i]
                    })
                };
                let samples = [
                    [1. / 3., 1. / 3., 1. / 3.],
                    [0.5, 0.25, 0.25],
                    [0.25, 0.5, 0.25],
                    [0.25, 0.25, 0.5],
                ]
                .map(at)
                .to_vec();
                (vec![vec![tri]], vec![samples])
            }
            Some(pieces) => {
                let Some(view) = split::Projection::of(pool, tri) else {
                    continue;
                };
                let mut faces = Vec::with_capacity(pieces.len());
                let mut samples = Vec::with_capacity(pieces.len());
                for piece in pieces {
                    let mut tris = split::triangulate(pool, &view, piece);
                    if tris.is_empty() {
                        continue;
                    }
                    let area = |t: &[usize; 3]| {
                        let p = t.map(|i| pool.points[i]);
                        norm(cross(sub(p[1], p[0]), sub(p[2], p[0])))
                    };
                    let mut ranked = tris.clone();
                    ranked.sort_by(|x, y| area(y).total_cmp(&area(x)));
                    let points = ranked
                        .iter()
                        .take(8)
                        .map(|t| {
                            let p = t.map(|i| pool.points[i]);
                            std::array::from_fn(|i| (p[0][i] + p[1][i] + p[2][i]) / 3.)
                        })
                        .collect();
                    faces.push(std::mem::take(&mut tris));
                    samples.push(points);
                }
                (faces, samples)
            }
        };
        let other = if from_a {
            &index_b
        } else {
            &*index_a.get_or_insert_with(|| classify::RayIndex::new(corners(0..solver.split_a)))
        };
        for (group, points) in faces.into_iter().zip(samples) {
            let class = points
                .iter()
                .find_map(|p| solver.classify(g, *p, other))
                .ok_or_else(|| {
                    BooleanError::Invalid(
                        "a touching region could not be classified; move the body slightly".into(),
                    )
                })?;
            if let Some(flip) = keep(op, from_a, class) {
                out.extend(
                    group
                        .into_iter()
                        .map(|t| if flip { [t[0], t[2], t[1]] } else { t }),
                );
            }
        }
    }
    finish(pool, out, a)
}

/// Compacts vertices (keeping the model's vertex order) and validates the solid.
fn finish(pool: &Pool, triangles: Vec<[usize; 3]>, a: &Mesh) -> Result<Mesh, BooleanError> {
    if triangles.is_empty() {
        return Err(BooleanError::Invalid(
            "the result is empty: the cut removes the whole object".into(),
        ));
    }
    let mut used: Vec<usize> = triangles.iter().flatten().copied().collect();
    used.sort_unstable();
    used.dedup();
    let mut remap = HashMap::with_capacity(used.len());
    let vertices: Vec<P3> = used
        .iter()
        .enumerate()
        .map(|(new, old)| {
            remap.insert(*old, new);
            pool.points[*old]
        })
        .collect();
    let triangles = triangles
        .into_iter()
        .map(|t| t.map(|v| remap[&v]))
        .collect();
    let mut mesh = Mesh::single_object(vertices, triangles);
    if let Some(object) = a.objects.first() {
        mesh.objects[0].name.clone_from(&object.name);
    }
    check_solid(&mesh, "the result").map_err(|_| {
        BooleanError::Invalid(
            "the result would not be a closed solid; move or resize the body slightly".into(),
        )
    })?;
    Ok(mesh)
}

#[cfg(test)]
#[path = "boolean_tests.rs"]
mod tests;
