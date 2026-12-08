//! Triangle-mesh collision between links (narrow phase after box overlap).
//!
//! Each link's mesh is kept in its link frame under an axis-aligned bounding-
//! volume hierarchy. Two posed links intersect when any pair of their triangles
//! intersects (separating-axis test with a small tolerance). One mesh lying
//! wholly inside another without touching its surface is not detected; motions
//! normally pass through a surface first, but a large step between samples can
//! skip it.
use crate::kinematics::{apply, boxes_overlap, cross, dot, link_boxes, sub, Frame, Posed, M3, V3};
use crate::model::RobotModel;

const LEAF: usize = 8;
const EPS: f64 = 1e-9;

type Triangle = [V3; 3];

#[derive(Clone, Debug)]
struct Node {
    lo: V3,
    hi: V3,
    /// Leaf: range into `order`; inner: child node indices.
    first: usize,
    count: usize,
    children: Option<(usize, usize)>,
}

/// A link mesh in its link frame, ready for intersection queries.
#[derive(Clone, Debug)]
pub struct LinkGeometry {
    triangles: Vec<Triangle>,
    /// Distinct vertices used by the triangles.
    points: Vec<V3>,
    order: Vec<usize>,
    nodes: Vec<Node>,
}

fn bounds(triangles: &[Triangle], indices: &[usize]) -> (V3, V3) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for &i in indices {
        for p in &triangles[i] {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    (lo, hi)
}

fn triangle_bounds(t: &Triangle) -> (V3, V3) {
    let lo = std::array::from_fn(|k| t[0][k].min(t[1][k]).min(t[2][k]));
    let hi = std::array::from_fn(|k| t[0][k].max(t[1][k]).max(t[2][k]));
    (lo, hi)
}

fn boxes_touch(a: (V3, V3), b: (V3, V3)) -> bool {
    (0..3).all(|k| a.0[k] <= b.1[k] + EPS && b.0[k] <= a.1[k] + EPS)
}

impl LinkGeometry {
    /// Builds from indexed triangles (millimetres, link frame); invalid indices
    /// and degenerate triangles are skipped.
    pub fn new(vertices: &[V3], indexed: &[[usize; 3]]) -> Self {
        let triangles_in = |vertices: &[V3], indexed: &[[usize; 3]]| -> Vec<usize> {
            indexed
                .iter()
                .filter(|t| t.iter().all(|&i| i < vertices.len()))
                .flatten()
                .copied()
                .collect()
        };
        let triangles: Vec<Triangle> = indexed
            .iter()
            .filter(|t| t.iter().all(|&i| i < vertices.len()))
            .map(|t| t.map(|i| vertices[i]))
            .filter(|t| {
                let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
                dot(n, n) > 1e-18
            })
            .collect();
        let mut used = vec![false; vertices.len()];
        for t in triangles_in(vertices, indexed) {
            used[t] = true;
        }
        let points = vertices
            .iter()
            .zip(&used)
            .filter(|(_, u)| **u)
            .map(|(v, _)| *v)
            .collect();
        let mut geometry = Self {
            order: (0..triangles.len()).collect(),
            triangles,
            points,
            nodes: Vec::new(),
        };
        if !geometry.triangles.is_empty() {
            geometry.build(0, geometry.order.len());
        }
        geometry
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    /// Distinct vertices of the mesh, in the link frame.
    pub fn points(&self) -> &[V3] {
        &self.points
    }

    /// Distance from `p` (link frame) to the surface, if closer than `limit`.
    pub fn distance(&self, p: V3, limit: f64) -> Option<f64> {
        let mut best = limit;
        let mut stack = vec![0];
        while let Some(n) = stack.pop() {
            let Some(node) = self.nodes.get(n) else {
                break;
            };
            if box_distance(node.lo, node.hi, p) >= best {
                continue;
            }
            match node.children {
                Some((l, r)) => stack.extend([l, r]),
                None => {
                    for &i in &self.order[node.first..node.first + node.count] {
                        let q = closest_on_triangle(p, &self.triangles[i]);
                        let d = dot(sub(p, q), sub(p, q)).sqrt();
                        best = best.min(d);
                    }
                }
            }
        }
        (best < limit).then_some(best)
    }

    fn build(&mut self, first: usize, count: usize) -> usize {
        let (lo, hi) = bounds(&self.triangles, &self.order[first..first + count]);
        let index = self.nodes.len();
        self.nodes.push(Node {
            lo,
            hi,
            first,
            count,
            children: None,
        });
        if count > LEAF {
            let axis = (0..3)
                .max_by(|&a, &b| (hi[a] - lo[a]).total_cmp(&(hi[b] - lo[b])))
                .expect("three axes");
            let triangles = &self.triangles;
            let centre = |i: usize| triangles[i].iter().map(|p| p[axis]).sum::<f64>();
            self.order[first..first + count]
                .sort_unstable_by(|&a, &b| centre(a).total_cmp(&centre(b)));
            let half = count / 2;
            let left = self.build(first, half);
            let right = self.build(first + half, count - half);
            self.nodes[index].children = Some((left, right));
        }
        index
    }

    /// Whether triangle `t` (in this link's frame) intersects the mesh.
    fn hits(&self, t: &Triangle) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let tb = triangle_bounds(t);
        let mut stack = vec![0];
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            if !boxes_touch((node.lo, node.hi), tb) {
                continue;
            }
            match node.children {
                Some((l, r)) => stack.extend([l, r]),
                None => {
                    for &i in &self.order[node.first..node.first + node.count] {
                        let other = &self.triangles[i];
                        if boxes_touch(triangle_bounds(other), tb) && triangles_intersect(other, t)
                        {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
}

fn box_distance(lo: V3, hi: V3, p: V3) -> f64 {
    let d: V3 = std::array::from_fn(|k| (lo[k] - p[k]).max(0.).max(p[k] - hi[k]));
    dot(d, d).sqrt()
}

/// Closest point to `p` on triangle `t` (Ericson, Real-Time Collision Detection).
fn closest_on_triangle(p: V3, t: &Triangle) -> V3 {
    let [a, b, c] = *t;
    let along = |base: V3, d: V3, s: f64| -> V3 { std::array::from_fn(|k| base[k] + d[k] * s) };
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
    if va <= 0. && d4 - d3 >= 0. && d5 - d6 >= 0. {
        return along(b, sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denom = 1. / (va + vb + vc);
    let (v, w) = (vb * denom, vc * denom);
    std::array::from_fn(|k| a[k] + ab[k] * v + ac[k] * w)
}

fn project(t: &Triangle, axis: V3) -> (f64, f64) {
    let d = t.map(|p| dot(p, axis));
    (d[0].min(d[1]).min(d[2]), d[0].max(d[1]).max(d[2]))
}

/// Separating-axis test for two triangles, including coplanar ones.
pub fn triangles_intersect(a: &Triangle, b: &Triangle) -> bool {
    let ea = [sub(a[1], a[0]), sub(a[2], a[1]), sub(a[0], a[2])];
    let eb = [sub(b[1], b[0]), sub(b[2], b[1]), sub(b[0], b[2])];
    let na = cross(ea[0], ea[1]);
    let nb = cross(eb[0], eb[1]);
    let mut axes = vec![na, nb];
    for x in ea {
        for y in eb {
            axes.push(cross(x, y));
        }
    }
    // In-plane edge normals separate coplanar triangles.
    for e in ea {
        axes.push(cross(na, e));
    }
    for e in eb {
        axes.push(cross(nb, e));
    }
    let scale = ea
        .iter()
        .chain(&eb)
        .map(|e| dot(*e, *e))
        .fold(0., f64::max)
        .max(1e-12);
    !axes.into_iter().any(|axis| {
        let length = dot(axis, axis);
        if length <= 1e-12 * scale * scale {
            return false;
        }
        let (a0, a1) = project(a, axis);
        let (b0, b1) = project(b, axis);
        let tolerance = 1e-9 * length.sqrt() * scale.sqrt();
        a1 < b0 - tolerance || b1 < a0 - tolerance
    })
}

/// Link meshes for collision checks, by link index (`None`: use the box).
#[derive(Clone, Debug, Default)]
pub struct Collider {
    links: Vec<Option<LinkGeometry>>,
}

fn transpose(m: M3) -> M3 {
    std::array::from_fn(|i| std::array::from_fn(|j| m[j][i]))
}

impl Collider {
    pub fn new(links: Vec<Option<LinkGeometry>>) -> Self {
        Self { links }
    }

    pub fn has(&self, link: usize) -> bool {
        self.links.get(link).is_some_and(|g| g.is_some())
    }

    pub fn geometry(&self, link: usize) -> Option<&LinkGeometry> {
        self.links.get(link).and_then(Option::as_ref)
    }

    /// Whether every one of `count` links has a mesh.
    pub fn covers(&self, count: usize) -> bool {
        (0..count).all(|i| self.has(i))
    }

    /// Whether links `a` and `b`, posed by their world frames, intersect;
    /// `None` when either has no mesh.
    pub fn intersect(&self, a: usize, frame_a: &Frame, b: usize, frame_b: &Frame) -> Option<bool> {
        let (ga, gb) = (self.links.get(a)?.as_ref()?, self.links.get(b)?.as_ref()?);
        // Query the larger mesh with the smaller one's triangles.
        let (big, fb, small, fs) = if ga.triangles.len() >= gb.triangles.len() {
            (ga, frame_a, gb, frame_b)
        } else {
            (gb, frame_b, ga, frame_a)
        };
        let to_big = transpose(fb.rotation);
        let rotation: M3 = std::array::from_fn(|i| {
            std::array::from_fn(|j| (0..3).map(|k| to_big[i][k] * fs.rotation[k][j]).sum())
        });
        let offset = apply(to_big, sub(fs.origin, fb.origin));
        let moved = |p: V3| {
            let r = apply(rotation, p);
            [r[0] + offset[0], r[1] + offset[1], r[2] + offset[2]]
        };
        Some(small.triangles.iter().any(|t| big.hits(&t.map(moved))))
    }
}

/// Links joined directly by a joint, which may touch.
pub fn adjacent(model: &RobotModel, a: usize, b: usize) -> bool {
    let (na, nb) = (&model.links[a].name, &model.links[b].name);
    model
        .joints
        .iter()
        .any(|j| (&j.parent == na && &j.child == nb) || (&j.parent == nb && &j.child == na))
}

/// Non-adjacent link pairs that touch in `posed`: link boxes first, then the
/// meshes where `collider` has both.
pub fn colliding_pairs(
    model: &RobotModel,
    posed: &Posed,
    collider: Option<&Collider>,
) -> Vec<(usize, usize)> {
    let boxes = link_boxes(model, posed);
    let mut pairs = Vec::new();
    for a in 0..boxes.len() {
        for b in a + 1..boxes.len() {
            if adjacent(model, a, b) || !boxes_overlap(&boxes[a], &boxes[b], 0.) {
                continue;
            }
            let touching = collider
                .and_then(|c| c.intersect(a, &posed.links[a], b, &posed.links[b]))
                .unwrap_or(true);
            if touching {
                pairs.push((a, b));
            }
        }
    }
    pairs
}

/// Which geometry the collision checks used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollisionGeometry {
    /// Link bounding boxes only (a conservative proxy).
    Boxes,
    /// Every link's mesh, after a box test.
    Meshes,
    /// Meshes where available, boxes elsewhere.
    Mixed,
}

impl CollisionGeometry {
    pub fn of(model: &RobotModel, collider: Option<&Collider>) -> Self {
        let n = model.links.len();
        match collider {
            Some(c) if c.covers(n) => Self::Meshes,
            Some(c) if (0..n).any(|i| c.has(i)) => Self::Mixed,
            _ => Self::Boxes,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Boxes => "link bounding boxes",
            Self::Meshes => "link meshes",
            Self::Mixed => "link meshes where available, boxes elsewhere",
        }
    }
}
