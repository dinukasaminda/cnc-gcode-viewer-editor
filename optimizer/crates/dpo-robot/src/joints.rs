//! Where links attach, and whether they stay attached as their joints turn.
//!
//! A child link's *contact band* is its mesh vertices within a small distance
//! of the parent's surface at rest. Fitting a plane to the band gives the
//! attachment ring: its centre and normal are the natural pivot and axis of a
//! joint that turns the part without opening a gap. Sweeping a joint across its
//! limits and measuring how far the ring's points leave their place relative
//! to the ring (height along its axis, distance from it) shows whether the part
//! stays seated: a turn about the ring's own axis keeps both, any other turn
//! opens a gap on one side and sinks the part in on the other.
use crate::collision::{colliding_pairs, Collider};
use crate::kinematics::{apply, axis_angle, dot, forward, norm, sub, Frame, V3};
use crate::model::RobotModel;
use serde::Serialize;

/// Vertices this close to the parent's surface at rest form the contact band.
pub const BAND_MM: f64 = 1.0;
/// A ring point that moves further than this off its seat breaks the joint.
/// It allows for rings fitted on decimated meshes (about 2 mm from the exact
/// cut); misplaced pivots move rings several millimetres or more.
pub const DRIFT_LIMIT_MM: f64 = 2.0;

/// The ring where a child link meets its parent, in the parent frame at rest.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Attachment {
    pub centre_mm: V3,
    /// Unit normal pointing from the parent into the child.
    pub normal: V3,
    pub radius_mm: f64,
    pub points: usize,
}

/// Child-frame points within `band` of the parent's surface at rest, with the
/// child-to-parent frame transform.
fn band(
    model: &RobotModel,
    collider: &Collider,
    joint: usize,
    band: f64,
) -> Option<(Vec<V3>, Frame, Frame)> {
    let spec = &model.joints[joint];
    let (parent, child) = (
        model.link_index(&spec.parent)?,
        model.link_index(&spec.child)?,
    );
    let (pg, cg) = (collider.geometry(parent)?, collider.geometry(child)?);
    let posed = forward(model, [0.; 3], &vec![0.; model.joints.len()]);
    let (pf, cf) = (posed.links[parent], posed.links[child]);
    let points = cg
        .points()
        .iter()
        .copied()
        .filter(|p| pg.distance(relative(&pf, &cf, *p), band).is_some())
        .collect();
    Some((points, pf, cf))
}

/// A child-frame point expressed in the parent frame.
fn relative(parent: &Frame, child: &Frame, p: V3) -> V3 {
    let world = child.point(p);
    let d = sub(world, parent.origin);
    let rt: [[f64; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|j| parent.rotation[j][i]));
    apply(rt, d)
}

/// Eigenvector of the smallest eigenvalue of a symmetric 3×3 matrix (Jacobi).
fn smallest_axis(mut a: [[f64; 3]; 3]) -> V3 {
    let mut v = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    for _ in 0..50 {
        let (mut p, mut q, mut largest) = (0, 1, 0.);
        for (i, j) in [(0, 1), (0, 2), (1, 2)] {
            if a[i][j].abs() > largest {
                (p, q, largest) = (i, j, a[i][j].abs());
            }
        }
        if largest < 1e-15 {
            break;
        }
        let theta = (a[q][q] - a[p][p]) / (2. * a[p][q]);
        let t = theta.signum() / (theta.abs() + (theta * theta + 1.).sqrt());
        let t = if theta == 0. { 1. } else { t };
        let (c, s) = (1. / (t * t + 1.).sqrt(), t / (t * t + 1.).sqrt());
        for row in &mut a {
            let (akp, akq) = (row[p], row[q]);
            row[p] = c * akp - s * akq;
            row[q] = s * akp + c * akq;
        }
        let (rp, rq) = (a[p], a[q]);
        a[p] = std::array::from_fn(|k| c * rp[k] - s * rq[k]);
        a[q] = std::array::from_fn(|k| s * rp[k] + c * rq[k]);
        for row in &mut v {
            let (vp, vq) = (row[p], row[q]);
            row[p] = c * vp - s * vq;
            row[q] = s * vp + c * vq;
        }
    }
    let k = (0..3)
        .min_by(|&i, &j| a[i][i].total_cmp(&a[j][j]))
        .expect("three eigenvalues");
    [v[0][k], v[1][k], v[2][k]]
}

/// Centroid and unit normal of the best-fit plane through `points`.
fn plane(points: &[V3]) -> (V3, V3) {
    let n = points.len().max(1) as f64;
    let centre: V3 = std::array::from_fn(|k| points.iter().map(|p| p[k]).sum::<f64>() / n);
    let mut covariance = [[0.; 3]; 3];
    for p in points {
        let d = sub(*p, centre);
        for i in 0..3 {
            for j in 0..3 {
                covariance[i][j] += d[i] * d[j] / n;
            }
        }
    }
    let normal = smallest_axis(covariance);
    (centre, normal.map(|v| v / norm(normal)))
}

/// The contact band narrowed to its ring: points within the band distance of
/// the band's best-fit plane, refitted, so surfaces that merely lie near the
/// parent are left out. Returns child-frame points and the same points in the
/// parent frame.
fn ring(model: &RobotModel, collider: &Collider, joint: usize) -> Option<(Vec<V3>, Vec<V3>)> {
    let (points, parent, child) = band(model, collider, joint, BAND_MM)?;
    let mut keep: Vec<(V3, V3)> = points
        .iter()
        .map(|p| (*p, relative(&parent, &child, *p)))
        .collect();
    for _ in 0..4 {
        if keep.len() < 6 {
            return None;
        }
        let in_parent: Vec<V3> = keep.iter().map(|(_, q)| *q).collect();
        let (centre, normal) = plane(&in_parent);
        let before = keep.len();
        keep.retain(|(_, q)| dot(sub(*q, centre), normal).abs() <= BAND_MM);
        if keep.len() == before {
            break;
        }
    }
    (keep.len() >= 6).then(|| keep.into_iter().unzip())
}

/// Least-squares circle centre (Kåsa fit) of `points` in their plane; robust
/// when the points cover only part of the ring, unlike their centroid.
fn circle_centre(points: &[V3], origin: V3, normal: V3) -> Option<V3> {
    let helper = if normal[0].abs() < 0.9 {
        [1., 0., 0.]
    } else {
        [0., 1., 0.]
    };
    let u = {
        let c = crate::kinematics::cross(normal, helper);
        c.map(|v| v / norm(c))
    };
    let v = crate::kinematics::cross(normal, u);
    // Solve [x y 1]·[D E F] = -(x² + y²) by normal equations.
    let (mut m, mut b) = ([[0.; 3]; 3], [0.; 3]);
    for p in points {
        let d = sub(*p, origin);
        let row = [dot(d, u), dot(d, v), 1.];
        let rhs = -(row[0] * row[0] + row[1] * row[1]);
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += row[i] * row[j];
            }
            b[i] += row[i] * rhs;
        }
    }
    let [d, e, _] = solve3(m, b)?;
    let (x, y) = (-d / 2., -e / 2.);
    Some(std::array::from_fn(|k| origin[k] + u[k] * x + v[k] * y))
}

fn solve3(m: [[f64; 3]; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let det = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let full = det(m);
    if full.abs() < 1e-12 {
        return None;
    }
    Some(std::array::from_fn(|c| {
        let mut replaced = m;
        for r in 0..3 {
            replaced[r][c] = b[r];
        }
        det(replaced) / full
    }))
}

/// The ring where `joint`'s child meets its parent; `None` without meshes for
/// both links or when they do not touch at rest.
pub fn attachment(model: &RobotModel, collider: &Collider, joint: usize) -> Option<Attachment> {
    let (_, ring) = ring(model, collider, joint)?;
    let (centroid, mut normal) = plane(&ring);
    let centre = circle_centre(&ring, centroid, normal).unwrap_or(centroid);
    // Point from the parent into the child.
    let (_, parent, child) = band(model, collider, joint, 0.)?;
    let cg = collider.geometry(model.link_index(&model.joints[joint].child)?)?;
    let m = cg.points().len().max(1) as f64;
    let c: V3 = std::array::from_fn(|k| cg.points().iter().map(|p| p[k]).sum::<f64>() / m);
    if dot(normal, sub(relative(&parent, &child, c), centre)) < 0. {
        normal = normal.map(|v| -v);
    }
    let radius = ring.iter().map(|p| norm(sub(*p, centre))).sum::<f64>() / ring.len() as f64;
    Some(Attachment {
        centre_mm: centre,
        normal,
        radius_mm: radius,
        points: ring.len(),
    })
}

/// How a joint moves its part relative to the contact ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JointKind {
    /// Turns about (nearly) the ring's axis: the part stays seated.
    Turn,
    /// Bends across the ring, like a wrist: the ring opens on one side.
    Hinge,
}

/// A joint's axis more than 60° from its ring's normal makes it a hinge.
pub fn kind(axis: V3, ring: &Attachment) -> JointKind {
    if dot(axis, ring.normal).abs() / norm(axis) < 0.5 {
        JointKind::Hinge
    } else {
        JointKind::Turn
    }
}

/// Where snapping puts a joint: on its ring's centre; a turning joint also
/// takes the ring's axis, a hinge keeps its bending axis.
pub fn snap_target(model: &RobotModel, collider: &Collider, joint: usize) -> Option<(V3, V3)> {
    let ring = attachment(model, collider, joint)?;
    let axis = model.joints[joint].axis;
    Some(match kind(axis, &ring) {
        JointKind::Turn => (ring.centre_mm, ring.normal),
        JointKind::Hinge => (ring.centre_mm, axis),
    })
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct JointCheck {
    pub joint: String,
    /// Turning or bending joint, once the contact ring is known.
    pub kind: Option<JointKind>,
    /// Contact-ring vertices (0: the parts do not touch at rest).
    pub band_points: usize,
    /// Largest move of a ring point off its seat across the range, mm.
    pub drift_mm: Option<f64>,
    pub worst_angle_deg: f64,
    pub attached: bool,
    /// Other link pairs that collide somewhere in the joint's range.
    pub collisions: Vec<(String, String)>,
    pub note: String,
}

/// Sweeps each joint alone across its limits (`samples` angles) and reports
/// whether its part stays attached and what it hits.
pub fn check_joints(
    model: &RobotModel,
    collider: Option<&Collider>,
    samples: usize,
) -> Vec<JointCheck> {
    let samples = samples.clamp(3, 181);
    let n = model.joints.len();
    let rest = forward(model, [0.; 3], &vec![0.; n]);
    let resting = colliding_pairs(model, &rest, collider);
    model
        .joints
        .iter()
        .enumerate()
        .map(|(j, joint)| {
            let [lo, hi] = joint.limits_deg;
            let angles: Vec<f64> = (0..samples)
                .map(|k| lo + (hi - lo) * k as f64 / (samples - 1) as f64)
                .collect();
            let mut collisions = Vec::new();
            for &angle in &angles {
                let mut pose = vec![0.; n];
                pose[j] = angle;
                for (a, b) in colliding_pairs(model, &forward(model, [0.; 3], &pose), collider) {
                    let pair = (model.links[a].name.clone(), model.links[b].name.clone());
                    if !resting.contains(&(a, b)) && !collisions.contains(&pair) {
                        collisions.push(pair);
                    }
                }
            }
            let base = JointCheck {
                joint: joint.name.clone(),
                kind: None,
                band_points: 0,
                drift_mm: None,
                worst_angle_deg: 0.,
                attached: false,
                collisions,
                note: String::new(),
            };
            let Some(collider) = collider else {
                return JointCheck {
                    note: "needs link meshes".into(),
                    ..base
                };
            };
            if band(model, collider, j, BAND_MM).is_none() {
                return JointCheck {
                    note: "needs link meshes".into(),
                    ..base
                };
            }
            let (Some((_, points)), Some(ring_fit)) =
                (ring(model, collider, j), attachment(model, collider, j))
            else {
                return JointCheck {
                    note: "the parts do not touch at rest".into(),
                    ..base
                };
            };
            // Each ring point's height along, and distance from, the ring axis.
            // Turning about the ring's own axis keeps both; anything else
            // opens a gap on one side and sinks the part in on the other.
            let cylindrical = |q: V3| {
                let d = sub(q, ring_fit.centre_mm);
                let h = dot(d, ring_fit.normal);
                let radial = norm(sub(d, ring_fit.normal.map(|v| v * h)));
                (h, radial)
            };
            let rest: Vec<(f64, f64)> = points.iter().map(|q| cylindrical(*q)).collect();
            let axis = joint.axis.map(|v| v / norm(joint.axis));
            let (mut drift, mut worst) = (0f64, 0.);
            for &angle in &angles {
                let turn = axis_angle(axis, angle);
                let far = points
                    .iter()
                    .zip(&rest)
                    .map(|(q, (h0, r0))| {
                        let moved = apply(turn, sub(*q, joint.origin_mm));
                        let (h, r) =
                            cylindrical(std::array::from_fn(|k| moved[k] + joint.origin_mm[k]));
                        ((h - h0).powi(2) + (r - r0).powi(2)).sqrt()
                    })
                    .fold(0., f64::max);
                if far > drift {
                    (drift, worst) = (far, angle);
                }
            }
            let joint_kind = kind(joint.axis, &ring_fit);
            if joint_kind == JointKind::Hinge {
                // A hinge holds on its pin: the pivot must lie on the ring.
                let d = sub(joint.origin_mm, ring_fit.centre_mm);
                let off_plane = dot(d, ring_fit.normal);
                let radial = norm(sub(d, ring_fit.normal.map(|v| v * off_plane)));
                let attached = off_plane.abs() <= DRIFT_LIMIT_MM
                    && radial <= ring_fit.radius_mm + DRIFT_LIMIT_MM;
                return JointCheck {
                    kind: Some(joint_kind),
                    band_points: points.len(),
                    drift_mm: Some(drift),
                    worst_angle_deg: worst,
                    attached,
                    note: if attached {
                        format!(
                            "bends on its ring; the edge opens up to {drift:.1} mm at {worst:.0}° \
                             (leave clearance)"
                        )
                    } else {
                        format!(
                            "hinge pivot is {:.1} mm off its contact ring",
                            off_plane.abs().max(radial - ring_fit.radius_mm)
                        )
                    },
                    ..base
                };
            }
            let attached = drift <= DRIFT_LIMIT_MM;
            JointCheck {
                kind: Some(joint_kind),
                band_points: points.len(),
                drift_mm: Some(drift),
                worst_angle_deg: worst,
                attached,
                note: if attached {
                    "stays attached".into()
                } else {
                    format!(
                        "contact ring moves {drift:.1} mm off its seat at {worst:.0}° \
                         (gap on one side, overlap on the other)"
                    )
                },
                ..base
            }
        })
        .collect()
}
