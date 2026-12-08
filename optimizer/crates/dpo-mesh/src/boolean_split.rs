//! Splitting a triangle into convex pieces along constraint lines, closing
//! T-junctions with collinear vertices, and triangulating the pieces.
use super::intersect::{frame, plane};
use super::{dot, lerp, norm, sub, Pool};

type Point2 = [f64; 2];

pub(super) struct Projection {
    axes: (usize, usize),
}

impl Projection {
    pub(super) fn of(pool: &Pool, tri: [usize; 3]) -> Option<Self> {
        let (normal, _) = plane(tri.map(|i| pool.points[i]))?;
        Some(Self {
            axes: frame(normal),
        })
    }

    fn at(&self, pool: &Pool, id: usize) -> Point2 {
        let p = pool.points[id];
        [p[self.axes.0], p[self.axes.1]]
    }
}

fn cross2(o: Point2, a: Point2, b: Point2) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

fn dedup_ring(ring: &mut Vec<usize>) {
    ring.dedup();
    while ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
}

fn area2(pool: &Pool, view: &Projection, ring: &[usize]) -> f64 {
    let o = view.at(pool, ring[0]);
    (1..ring.len().saturating_sub(1))
        .map(|k| cross2(o, view.at(pool, ring[k]), view.at(pool, ring[k + 1])))
        .sum()
}

/// Whether segment p→q passes through the interior of a convex ring.
fn crosses_interior(pool: &Pool, view: &Projection, ring: &[usize], p: Point2, q: Point2) -> bool {
    let eps = pool.eps;
    let (mut t0, mut t1) = (0f64, 1f64);
    for k in 0..ring.len() {
        let a = view.at(pool, ring[k]);
        let b = view.at(pool, ring[(k + 1) % ring.len()]);
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        if length <= 0. {
            continue;
        }
        // Positive strictly inside, shrunk by eps.
        let f = |x: Point2| cross2(a, b, x) / length - eps;
        let (f0, f1) = (f(p), f(q));
        if f0 <= 0. && f1 <= 0. {
            return false;
        }
        if f0 <= 0. {
            t0 = t0.max(f0 / (f0 - f1));
        } else if f1 <= 0. {
            t1 = t1.min(f0 / (f0 - f1));
        }
    }
    t1 > t0
}

/// Cuts a convex ring by the line through p and q; `None` if it does not cross.
fn cut(
    pool: &mut Pool,
    view: &Projection,
    ring: &[usize],
    p: Point2,
    q: Point2,
) -> Option<(Vec<usize>, Vec<usize>)> {
    let length = (q[0] - p[0]).hypot(q[1] - p[1]);
    let eps = pool.eps;
    let side: Vec<f64> = ring
        .iter()
        .map(|id| {
            let s = cross2(p, q, view.at(pool, *id)) / length;
            if s.abs() <= eps {
                0.
            } else {
                s
            }
        })
        .collect();
    if !side.iter().any(|s| *s > 0.) || !side.iter().any(|s| *s < 0.) {
        return None;
    }
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for k in 0..ring.len() {
        let n = (k + 1) % ring.len();
        let (u, v, su, sv) = (ring[k], ring[n], side[k], side[n]);
        if su >= 0. {
            left.push(u);
        }
        if su <= 0. {
            right.push(u);
        }
        if su * sv < 0. {
            let point = lerp(pool.points[u], pool.points[v], su / (su - sv));
            let id = pool.id(point);
            left.push(id);
            right.push(id);
        }
    }
    dedup_ring(&mut left);
    dedup_ring(&mut right);
    Some((left, right))
}

/// Convex pieces of `tri` with no constraint segment crossing a piece interior.
pub(super) fn split(
    pool: &mut Pool,
    tri: [usize; 3],
    constraints: &[(usize, usize)],
) -> Vec<Vec<usize>> {
    let Some(view) = Projection::of(pool, tri) else {
        return vec![tri.to_vec()];
    };
    let min_area = pool.eps * pool.eps;
    let mut pieces = vec![tri.to_vec()];
    for &(a, b) in constraints {
        let (p, q) = (view.at(pool, a), view.at(pool, b));
        if (q[0] - p[0]).hypot(q[1] - p[1]) <= pool.eps {
            continue;
        }
        let mut next = Vec::with_capacity(pieces.len() + 2);
        for piece in pieces {
            if !crosses_interior(pool, &view, &piece, p, q) {
                next.push(piece);
                continue;
            }
            match cut(pool, &view, &piece, p, q) {
                Some((left, right)) => {
                    for half in [left, right] {
                        if half.len() >= 3 && area2(pool, &view, &half) > min_area {
                            next.push(half);
                        }
                    }
                }
                None => next.push(piece),
            }
        }
        pieces = next;
    }
    pieces
}

/// Parameter of `w` strictly inside segment u→v when it lies on it, within eps.
pub(super) fn on_segment(pool: &Pool, w: usize, u: usize, v: usize) -> Option<f64> {
    let (a, b, p) = (pool.points[u], pool.points[v], pool.points[w]);
    let d = sub(b, a);
    let length2 = dot(d, d);
    if length2 <= 0. {
        return None;
    }
    let t = dot(sub(p, a), d) / length2;
    let margin = pool.eps / length2.sqrt();
    if t <= margin || t >= 1. - margin {
        return None;
    }
    let closest = lerp(a, b, t);
    (norm(sub(p, closest)) <= pool.eps).then_some(t)
}

/// Distance from `w` to the segment u→v when `w` lies strictly inside it.
fn segment_distance(pool: &Pool, w: usize, u: usize, v: usize) -> Option<(f64, f64)> {
    let t = on_segment(pool, w, u, v)?;
    let closest = lerp(pool.points[u], pool.points[v], t);
    Some((norm(sub(pool.points[w], closest)), t))
}

/// Inserts candidate vertices that lie on the ring's edges; true if any were
/// added. Each candidate goes on its single closest edge, so a point near a
/// flat corner is never inserted twice.
pub(super) fn insert_collinear(pool: &Pool, ring: &mut Vec<usize>, candidates: &[usize]) -> bool {
    let n = ring.len();
    let mut per_edge: Vec<Vec<(f64, usize)>> = vec![Vec::new(); n];
    for &w in candidates {
        if ring.contains(&w) {
            continue;
        }
        let best = (0..n)
            .filter_map(|k| {
                segment_distance(pool, w, ring[k], ring[(k + 1) % n]).map(|(d, t)| (d, k, t))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, k, t)) = best {
            per_edge[k].push((t, w));
        }
    }
    if per_edge.iter().all(Vec::is_empty) {
        return false;
    }
    let mut out = Vec::with_capacity(n + candidates.len());
    for (k, mut on) in per_edge.into_iter().enumerate() {
        out.push(ring[k]);
        on.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.extend(on.into_iter().map(|(_, w)| w));
    }
    dedup_ring(&mut out);
    *ring = out;
    true
}

/// Ear-clips a convex ring that may contain collinear vertices, keeping its
/// orientation. Returns fewer triangles than needed only for degenerate rings.
pub(super) fn triangulate(pool: &Pool, view: &Projection, ring: &[usize]) -> Vec<[usize; 3]> {
    let min_area = pool.eps * pool.eps;
    let eps = pool.eps;
    let mut ring = ring.to_vec();
    let mut out = Vec::with_capacity(ring.len().saturating_sub(2));
    let blocks = |ring: &[usize], a: usize, b: usize, c: usize| {
        let (pa, pb, pc) = (view.at(pool, a), view.at(pool, b), view.at(pool, c));
        ring.iter().any(|w| {
            if *w == a || *w == b || *w == c {
                return false;
            }
            let x = view.at(pool, *w);
            [(pa, pb), (pb, pc), (pc, pa)].iter().all(|(s, e)| {
                let length = (e[0] - s[0]).hypot(e[1] - s[1]).max(f64::MIN_POSITIVE);
                cross2(*s, *e, x) / length >= -eps
            })
        })
    };
    while ring.len() > 3 {
        let n = ring.len();
        let ear = (0..n).find(|k| {
            let (a, b, c) = (ring[(k + n - 1) % n], ring[*k], ring[(k + 1) % n]);
            cross2(view.at(pool, a), view.at(pool, b), view.at(pool, c)) > min_area
                && !blocks(&ring, a, b, c)
        });
        let Some(k) = ear else {
            break;
        };
        out.push([ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]]);
        ring.remove(k);
    }
    if ring.len() == 3 {
        let [a, b, c] = [ring[0], ring[1], ring[2]];
        if cross2(view.at(pool, a), view.at(pool, b), view.at(pool, c)) > min_area {
            out.push([a, b, c]);
        }
    }
    out
}
