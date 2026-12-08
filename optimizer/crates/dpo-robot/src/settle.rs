//! Resting orientation of a posed robot on level ground (quasi-static rocking).
//!
//! The robot is lowered level onto the ground. While its centre of mass lies
//! outside the polygon of touching foot points, it rolls about the nearest
//! support edge (or point), the way that lowers the centre of mass, until
//! another foot point touches. It stops when supported, or reports a fall when
//! no foot point would catch it within a quarter turn or it rolls past 60°
//! (the robot is then shown level). Feet do not slide.
use crate::kinematics::{
    add, apply, axis_angle, cross, foot_contacts, forward_from, link_boxes, mass_points, mul, norm,
    scale, sub, Frame, IDENTITY, M3, V3,
};
use crate::model::RobotModel;
use crate::statics::{center_of_mass, convex_hull, margin};

const MAX_ROLLS: usize = 16;
/// Rolling further than this counts as falling over.
const MAX_TILT_DEG: f64 = 60.;

#[derive(Clone, Copy, Debug)]
pub struct Rest {
    /// Root frame placing the robot at rest.
    pub base: Frame,
    /// Angle between the root's up axis and vertical, degrees.
    pub tilt_deg: f64,
    /// No foot point catches the robot within a quarter turn, or it rolls
    /// beyond 60°: it falls over. The base is then the level, grounded pose.
    pub fell: bool,
}

/// Foot corner points and the centre of mass, in the root frame.
fn body_frame_points(model: &RobotModel, angles: &[f64]) -> (Vec<V3>, V3) {
    let level = Frame {
        rotation: IDENTITY,
        origin: [0.; 3],
    };
    let posed = forward_from(model, level, angles);
    let feet = link_boxes(model, &posed)
        .iter()
        .zip(&model.links)
        .zip(&posed.links)
        .filter(|((_, l), _)| l.foot)
        .flat_map(|((b, l), frame)| foot_contacts(l, frame, b))
        .collect();
    (feet, center_of_mass(model, &mass_points(model, &posed)))
}

/// Smallest positive roll (radians, at most a quarter turn) about the
/// horizontal unit `axis` through `pivot`, turning with `sign`, at which a
/// point not yet touching reaches the ground.
fn next_touch(points: &[V3], pivot: V3, axis: V3, sign: f64, touch: f64) -> Option<f64> {
    points
        .iter()
        .filter(|p| p[2] > touch)
        .filter_map(|p| {
            let r = sub(*p, pivot);
            let along = scale(axis, r[0] * axis[0] + r[1] * axis[1] + r[2] * axis[2]);
            let perpendicular = sub(r, along);
            let a = perpendicular[2];
            let b = sign * cross(axis, perpendicular)[2];
            (b < 0.)
                .then(|| a.atan2(-b))
                .filter(|phi| *phi > 1e-9 && *phi <= std::f64::consts::FRAC_PI_2)
        })
        .min_by(f64::total_cmp)
}

/// Closest support feature to the centre of mass: a pivot point and, for an
/// edge, its horizontal direction.
fn pivot(support: &[V3], com: V3) -> (V3, Option<V3>) {
    let xy: Vec<[f64; 2]> = support.iter().map(|p| [p[0], p[1]]).collect();
    let hull = convex_hull(&xy);
    let at = |q: [f64; 2]| [q[0], q[1], 0.];
    if hull.len() == 1 {
        return (at(hull[0]), None);
    }
    let mut best = (f64::INFINITY, at(hull[0]), None);
    let edges = if hull.len() == 2 { 1 } else { hull.len() };
    for i in 0..edges {
        let (a, b) = (hull[i], hull[(i + 1) % hull.len()]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let length2 = d[0] * d[0] + d[1] * d[1];
        let s = (((com[0] - a[0]) * d[0] + (com[1] - a[1]) * d[1]) / length2).clamp(0., 1.);
        let q = [a[0] + s * d[0], a[1] + s * d[1]];
        let distance = (com[0] - q[0]).hypot(com[1] - q[1]);
        if distance < best.0 {
            let edge = (s > 1e-9 && s < 1. - 1e-9).then(|| {
                let l = length2.sqrt();
                [d[0] / l, d[1] / l, 0.]
            });
            best = (distance, at(q), edge);
        }
    }
    (best.1, best.2)
}

/// Rests the robot with joint `angles` on level ground; foot points within
/// `touch_mm` of the ground count as touching.
pub fn settle(model: &RobotModel, angles: &[f64], touch_mm: f64) -> Rest {
    let touch = touch_mm.clamp(0.01, 50.);
    let (feet, com) = body_frame_points(model, angles);
    let mut rotation: M3 = IDENTITY;
    let mut origin = [0.; 3];
    let mut level = None;
    let mut stable = false;
    for _ in 0..=MAX_ROLLS {
        let mut world: Vec<V3> = feet
            .iter()
            .map(|p| add(apply(rotation, *p), origin))
            .collect();
        let low = world.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        origin[2] -= low;
        for p in &mut world {
            p[2] -= low;
        }
        level.get_or_insert(origin);
        let com_w = add(apply(rotation, com), origin);
        let support: Vec<V3> = world.iter().copied().filter(|p| p[2] <= touch).collect();
        let xy: Vec<[f64; 2]> = support.iter().map(|p| [p[0], p[1]]).collect();
        let hull = convex_hull(&xy);
        if hull.len() >= 3 && margin(&hull, [com_w[0], com_w[1]]) >= 0. {
            stable = true;
            break;
        }
        let (q, edge) = pivot(&support, com_w);
        let axis = match edge {
            Some(axis) => axis,
            None => {
                let d = [com_w[0] - q[0], com_w[1] - q[1]];
                let l = d[0].hypot(d[1]);
                if l < 1e-9 {
                    stable = true; // balanced on a point; treat as resting
                    break;
                }
                [-d[1] / l, d[0] / l, 0.]
            }
        };
        // Turn the way that lowers the centre of mass.
        let sign = if cross(axis, sub(com_w, q))[2] > 0. {
            -1.
        } else {
            1.
        };
        let Some(phi) = next_touch(&world, q, axis, sign, touch) else {
            break; // nothing catches it
        };
        let turn = axis_angle(axis, (sign * phi).to_degrees());
        rotation = mul(turn, rotation);
        origin = add(apply(turn, sub(origin, q)), q);
        if tilt(rotation) > MAX_TILT_DEG {
            break; // tumbling over
        }
    }
    if !stable {
        // Report the fall, but keep the robot shown upright where it started.
        return Rest {
            base: Frame {
                rotation: IDENTITY,
                origin: level.unwrap_or([0.; 3]),
            },
            tilt_deg: 0.,
            fell: true,
        };
    }
    Rest {
        base: Frame { rotation, origin },
        tilt_deg: tilt(rotation),
        fell: false,
    }
}

/// Angle between the root's up axis and vertical, degrees.
fn tilt(rotation: M3) -> f64 {
    let up = apply(rotation, [0., 0., 1.]);
    (up[2] / norm(up)).clamp(-1., 1.).acos().to_degrees()
}
