//! Bounded nearest-surface queries over an indexed triangle mesh.
//!
//! A median-split bounding-volume hierarchy keeps memory linear in the triangle
//! count; queries prune boxes farther than the best distance found so far.
use crate::{dot, sub};

const LEAF_TRIANGLES: usize = 4;
const CHECKPOINT_INTERVAL: usize = 1024;

#[derive(Clone, Copy)]
struct Aabb {
    min: [f64; 3],
    max: [f64; 3],
}

impl Aabb {
    fn empty() -> Self {
        Self {
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
        }
    }

    fn include(&mut self, p: [f64; 3]) {
        for ((lo, hi), v) in self.min.iter_mut().zip(&mut self.max).zip(p) {
            *lo = lo.min(v);
            *hi = hi.max(v);
        }
    }

    fn distance_sq(&self, p: [f64; 3]) -> f64 {
        (0..3)
            .map(|i| {
                let d = (self.min[i] - p[i]).max(p[i] - self.max[i]).max(0.);
                d * d
            })
            .sum()
    }
}

struct Node {
    bounds: Aabb,
    /// Leaf: triangle range in `order`. Interior: `start` is the left child.
    start: usize,
    count: usize,
    right: usize,
}

pub(crate) struct TriangleTree<'a> {
    vertices: &'a [[f64; 3]],
    triangles: &'a [[usize; 3]],
    order: Vec<usize>,
    nodes: Vec<Node>,
}

/// Returned when the caller's cancellation callback reports true.
pub(crate) struct Cancelled;

impl<'a> TriangleTree<'a> {
    /// Builds over already validated vertex indices.
    pub(crate) fn build(
        vertices: &'a [[f64; 3]],
        triangles: &'a [[usize; 3]],
        cancelled: &mut dyn FnMut() -> bool,
    ) -> Result<Self, Cancelled> {
        let centroids: Vec<[f64; 3]> = triangles
            .iter()
            .map(|t| std::array::from_fn(|i| t.iter().map(|v| vertices[*v][i]).sum::<f64>() / 3.))
            .collect();
        let mut tree = Self {
            vertices,
            triangles,
            order: (0..triangles.len()).collect(),
            nodes: Vec::with_capacity(2 * triangles.len() / LEAF_TRIANGLES + 1),
        };
        let mut visited = 0usize;
        // (node index, start, count); interior nodes are patched after both children exist.
        let mut stack = vec![(tree.push_node(0, triangles.len()), 0, triangles.len())];
        while let Some((node, start, count)) = stack.pop() {
            if visited.is_multiple_of(CHECKPOINT_INTERVAL) && cancelled() {
                return Err(Cancelled);
            }
            visited += 1;
            if count <= LEAF_TRIANGLES {
                continue;
            }
            let mut centre_box = Aabb::empty();
            for index in &tree.order[start..start + count] {
                centre_box.include(centroids[*index]);
            }
            let axis = (0..3)
                .max_by(|a, b| {
                    let span = |i: usize| centre_box.max[i] - centre_box.min[i];
                    span(*a).total_cmp(&span(*b))
                })
                .expect("three axes");
            let half = count / 2;
            tree.order[start..start + count].select_nth_unstable_by(half, |a, b| {
                centroids[*a][axis].total_cmp(&centroids[*b][axis])
            });
            let left = tree.push_node(start, half);
            let right = tree.push_node(start + half, count - half);
            let parent = &mut tree.nodes[node];
            parent.start = left;
            parent.count = 0;
            parent.right = right;
            stack.push((left, start, half));
            stack.push((right, start + half, count - half));
        }
        Ok(tree)
    }

    fn push_node(&mut self, start: usize, count: usize) -> usize {
        let mut bounds = Aabb::empty();
        for index in &self.order[start..start + count] {
            for vertex in self.triangles[*index] {
                bounds.include(self.vertices[vertex]);
            }
        }
        self.nodes.push(Node {
            bounds,
            start,
            count,
            right: 0,
        });
        self.nodes.len() - 1
    }

    /// Squared distance from `point` to the nearest triangle surface.
    pub(crate) fn distance_sq(&self, point: [f64; 3]) -> f64 {
        let mut best = f64::INFINITY;
        let mut stack = vec![0];
        while let Some(index) = stack.pop() {
            let node = &self.nodes[index];
            if node.bounds.distance_sq(point) >= best {
                continue;
            }
            if node.count > 0 {
                for triangle in &self.order[node.start..node.start + node.count] {
                    let [a, b, c] = self.triangles[*triangle].map(|v| self.vertices[v]);
                    let q = closest_point_on_triangle(point, a, b, c);
                    let d = sub(point, q);
                    best = best.min(dot(d, d));
                }
                continue;
            }
            let (near, far) = if self.nodes[node.start].bounds.distance_sq(point)
                <= self.nodes[node.right].bounds.distance_sq(point)
            {
                (node.start, node.right)
            } else {
                (node.right, node.start)
            };
            stack.push(far);
            stack.push(near);
        }
        best
    }
}

fn add_scaled(a: [f64; 3], d: [f64; 3], t: f64) -> [f64; 3] {
    std::array::from_fn(|i| a[i] + d[i] * t)
}

fn closest_point_on_segment(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    let ab = sub(b, a);
    let length_sq = dot(ab, ab);
    if length_sq <= 0. {
        return a;
    }
    add_scaled(a, ab, (dot(sub(p, a), ab) / length_sq).clamp(0., 1.))
}

/// Ericson's Voronoi-region method; degenerate triangles fall back to their edges.
pub(crate) fn closest_point_on_triangle(
    p: [f64; 3],
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
) -> [f64; 3] {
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
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0. && d5 <= d6 {
        return c;
    }
    let vc = d1 * d4 - d3 * d2;
    let vb = d5 * d2 - d1 * d6;
    let va = d3 * d6 - d5 * d4;
    let candidate = if vc <= 0. && d1 >= 0. && d3 <= 0. {
        add_scaled(a, ab, d1 / (d1 - d3))
    } else if vb <= 0. && d2 >= 0. && d6 <= 0. {
        add_scaled(a, ac, d2 / (d2 - d6))
    } else if va <= 0. && d4 - d3 >= 0. && d5 - d6 >= 0. {
        add_scaled(b, sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6)))
    } else {
        let denominator = 1. / (va + vb + vc);
        add_scaled(add_scaled(a, ab, vb * denominator), ac, vc * denominator)
    };
    if candidate.iter().all(|v| v.is_finite()) {
        return candidate;
    }
    [
        closest_point_on_segment(p, a, b),
        closest_point_on_segment(p, b, c),
        closest_point_on_segment(p, c, a),
    ]
    .into_iter()
    .min_by(|x, y| {
        let (dx, dy) = (sub(p, *x), sub(p, *y));
        dot(dx, dx).total_cmp(&dot(dy, dy))
    })
    .expect("three edges")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closest_point_covers_vertex_edge_face_and_degenerate_regions() {
        let (a, b, c) = ([0., 0., 0.], [2., 0., 0.], [0., 2., 0.]);
        assert_eq!(closest_point_on_triangle([-1., -1., 3.], a, b, c), a);
        assert_eq!(
            closest_point_on_triangle([1., -2., 0.], a, b, c),
            [1., 0., 0.]
        );
        assert_eq!(
            closest_point_on_triangle([0.5, 0.5, 4.], a, b, c),
            [0.5, 0.5, 0.]
        );
        assert_eq!(
            closest_point_on_triangle([2., 2., 0.], a, b, c),
            [1., 1., 0.]
        );
        let line = closest_point_on_triangle([1., 1., 0.], a, b, [4., 0., 0.]);
        assert_eq!(line, [1., 0., 0.]);
        let point = closest_point_on_triangle([1., 1., 1.], a, a, a);
        assert_eq!(point, a);
    }

    #[test]
    fn tree_distance_matches_linear_scan_and_honours_cancellation() {
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        for i in 0..40 {
            let x = i as f64 * 0.7;
            let base = vertices.len();
            vertices.extend([[x, 0., (i % 3) as f64], [x + 0.5, 1., 0.], [x, 0.3, 2.]]);
            triangles.push([base, base + 1, base + 2]);
        }
        let tree = TriangleTree::build(&vertices, &triangles, &mut || false)
            .unwrap_or_else(|_| panic!("uncancelled build"));
        for p in [
            [-3., 2., 1.],
            [10.1, 0.4, 0.9],
            [27., -5., 8.],
            [14., 0.2, 0.1],
        ] {
            let linear = triangles
                .iter()
                .map(|t| {
                    let d = sub(
                        p,
                        closest_point_on_triangle(
                            p,
                            vertices[t[0]],
                            vertices[t[1]],
                            vertices[t[2]],
                        ),
                    );
                    dot(d, d)
                })
                .fold(f64::INFINITY, f64::min);
            assert!((tree.distance_sq(p) - linear).abs() < 1e-12);
        }
        assert!(TriangleTree::build(&vertices, &triangles, &mut || true).is_err());
    }
}
