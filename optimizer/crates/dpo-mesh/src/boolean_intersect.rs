//! Triangle–triangle contact: crossing segments and coplanar overlaps.
use super::{cross, dot, lerp, norm, sub, Pool, P3};

/// A split constraint between two vertex ids.
pub(super) type Segment = (usize, usize);

pub(super) enum Contact {
    None,
    /// Shared segment between two vertex ids.
    Segment(usize, usize),
    Coplanar,
}

/// Unit normal and offset (n · p = d), or `None` for a degenerate triangle.
pub(super) fn plane(p: [P3; 3]) -> Option<(P3, f64)> {
    let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
    let length = norm(n);
    if length.is_finite() && length > 0. {
        let n = n.map(|v| v / length);
        Some((n, dot(n, p[0])))
    } else {
        None
    }
}

/// Projection axes that keep a triangle with normal `n` counter-clockwise.
pub(super) fn frame(n: P3) -> (usize, usize) {
    let k = (0..3)
        .max_by(|a, b| n[*a].abs().total_cmp(&n[*b].abs()))
        .unwrap_or(2);
    let (i, j) = ((k + 1) % 3, (k + 2) % 3);
    if n[k] >= 0. {
        (i, j)
    } else {
        (j, i)
    }
}

/// Points where a triangle meets a plane, given signed vertex distances `d`.
/// Edge crossings are interpolated from the lower vertex id so neighbouring
/// triangles produce bit-identical points.
fn crossings(pool: &mut Pool, tri: [usize; 3], d: [f64; 3]) -> Vec<usize> {
    let mut out = Vec::with_capacity(3);
    for k in 0..3 {
        if d[k] == 0. {
            out.push(tri[k]);
        }
    }
    for k in 0..3 {
        let (i, j) = (k, (k + 1) % 3);
        if d[i] * d[j] < 0. {
            let ((u, du), (v, dv)) = if tri[i] < tri[j] {
                ((tri[i], d[i]), (tri[j], d[j]))
            } else {
                ((tri[j], d[j]), (tri[i], d[i]))
            };
            let point = lerp(pool.points[u], pool.points[v], du / (du - dv));
            out.push(pool.id(point));
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

pub(super) fn intersect(pool: &mut Pool, ta: [usize; 3], tb: [usize; 3]) -> Contact {
    let eps = pool.eps;
    let pa = ta.map(|i| pool.points[i]);
    let pb = tb.map(|i| pool.points[i]);
    let (Some((na, oa)), Some((nb, ob))) = (plane(pa), plane(pb)) else {
        return Contact::None;
    };
    let snap = |d: f64| if d.abs() <= eps { 0. } else { d };
    let da = pa.map(|p| snap(dot(nb, p) - ob));
    let db = pb.map(|p| snap(dot(na, p) - oa));
    if da.iter().all(|d| *d == 0.) || db.iter().all(|d| *d == 0.) {
        return Contact::Coplanar;
    }
    let one_side = |d: &[f64; 3]| d.iter().all(|v| *v > 0.) || d.iter().all(|v| *v < 0.);
    if one_side(&da) || one_side(&db) {
        return Contact::None;
    }
    let sa = crossings(pool, ta, da);
    let sb = crossings(pool, tb, db);
    let direction = cross(na, nb);
    let length = norm(direction);
    if sa.is_empty() || sb.is_empty() || length < 1e-12 {
        return Contact::None;
    }
    let direction = direction.map(|v| v / length);
    let t = |id: usize| dot(pool.points[id], direction);
    let range = |s: &[usize]| {
        let lo = *s
            .iter()
            .min_by(|a, b| t(**a).total_cmp(&t(**b)))
            .expect("nonempty");
        let hi = *s
            .iter()
            .max_by(|a, b| t(**a).total_cmp(&t(**b)))
            .expect("nonempty");
        (lo, hi)
    };
    let ((a0, a1), (b0, b1)) = (range(&sa), range(&sb));
    let lo = if t(a0) >= t(b0) { a0 } else { b0 };
    let hi = if t(a1) <= t(b1) { a1 } else { b1 };
    if lo == hi || t(hi) - t(lo) <= eps {
        return Contact::None;
    }
    Contact::Segment(lo, hi)
}

/// Parameter range of segment p→q inside a 2D triangle, allowing `eps` slack.
fn clip(p: [f64; 2], q: [f64; 2], tri: [[f64; 2]; 3], eps: f64) -> Option<(f64, f64)> {
    let area = (tri[1][0] - tri[0][0]) * (tri[2][1] - tri[0][1])
        - (tri[1][1] - tri[0][1]) * (tri[2][0] - tri[0][0]);
    let sign = area.signum();
    let (mut t0, mut t1) = (0f64, 1f64);
    for k in 0..3 {
        let (a, b) = (tri[k], tri[(k + 1) % 3]);
        let edge = [b[0] - a[0], b[1] - a[1]];
        let length = edge[0].hypot(edge[1]);
        if length <= 0. {
            return None;
        }
        let f = |x: [f64; 2]| sign * (edge[0] * (x[1] - a[1]) - edge[1] * (x[0] - a[0])) / length;
        let (f0, f1) = (f(p), f(q));
        if f0 < -eps && f1 < -eps {
            return None;
        }
        if f0 < -eps {
            t0 = t0.max(f0 / (f0 - f1));
        } else if f1 < -eps {
            t1 = t1.min(f0 / (f0 - f1));
        }
    }
    let span = ((q[0] - p[0]).hypot(q[1] - p[1])).max(f64::MIN_POSITIVE);
    (t1 - t0 > eps / span).then_some((t0, t1))
}

/// Edges of each coplanar triangle clipped to the other, as split constraints
/// for (a, b). Endpoints reuse vertex ids at the ends of the edge.
pub(super) fn coplanar(
    pool: &mut Pool,
    ta: [usize; 3],
    tb: [usize; 3],
) -> (Vec<Segment>, Vec<Segment>) {
    let Some((normal, _)) = plane(ta.map(|i| pool.points[i])) else {
        return (Vec::new(), Vec::new());
    };
    let (i, j) = frame(normal);
    let cut = |pool: &mut Pool, edges_of: [usize; 3], inside: [usize; 3]| {
        let to2 = |pool: &Pool, id: usize| [pool.points[id][i], pool.points[id][j]];
        let tri = inside.map(|id| to2(pool, id));
        let mut out = Vec::new();
        for k in 0..3 {
            let (u, v) = (edges_of[k], edges_of[(k + 1) % 3]);
            let Some((t0, t1)) = clip(to2(pool, u), to2(pool, v), tri, pool.eps) else {
                continue;
            };
            let length = norm(sub(pool.points[v], pool.points[u]));
            let tiny = pool.eps / length.max(f64::MIN_POSITIVE);
            let mut end = |t: f64| {
                if t <= tiny {
                    u
                } else if t >= 1. - tiny {
                    v
                } else {
                    let point = lerp(pool.points[u], pool.points[v], t);
                    pool.id(point)
                }
            };
            let (p, q) = (end(t0), end(t1));
            if p != q {
                out.push((p, q));
            }
        }
        out
    };
    let for_a = cut(pool, tb, ta);
    let for_b = cut(pool, ta, tb);
    (for_a, for_b)
}
