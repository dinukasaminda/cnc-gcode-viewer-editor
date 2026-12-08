//! Gravity: the robot as one rigid body falling, landing, sliding and tipping
//! on the ground or a [`World`], its joints held by the servos at the
//! commanded pose (a drop test, or a pose sequence played with gravity).
//!
//! The body's mass, centre of mass and inertia come from the links (point
//! masses at each link's mass centre plus each link box's own inertia) and are
//! recomputed as the pose changes, keeping the centre of mass where momentum
//! carries it. Contact points (feet soles and thinned link mesh points) press on
//! the surface under them through stiff spring-dampers with Coulomb friction;
//! moving limbs push on the ground through their own point velocities. The
//! integrator is semi-implicit Euler with a fixed step.
//!
//! This is a simplified simulation, not a measurement: joints are perfectly
//! rigid (no servo compliance, stalls or backlash), parts do not deform or
//! bounce like real plastic, and points only meet upward-facing surfaces (a
//! limb pushing into a wall's side passes through it and is reported as a hit).
use crate::kinematics::{
    add, apply, axis_angle, cross, dot, forward, link_boxes, norm, scale, sub, Frame, M3, V3,
};
use crate::model::RobotModel;
use crate::world::World;
use crate::Error;
use std::sync::atomic::{AtomicBool, Ordering};

/// Gravity, mm/s².
pub const G_MM_S2: f64 = 9810.;
/// Integration step, seconds.
const DT: f64 = 0.0005;
/// Samples kept per second of simulation.
const SAMPLE_HZ: f64 = 60.;
/// Contact points tested per link (thinned evenly).
const POINTS_PER_LINK: usize = 48;
/// Longest simulation.
pub const MAX_DURATION_S: f64 = 20.;
/// Below this the robot has fallen off the world.
const LOST_MM: f64 = -2000.;

/// What to simulate.
#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    /// Seconds to simulate (0.1 to 20).
    pub duration_s: f64,
    /// Coulomb friction coefficient between the robot and the ground.
    pub friction: f64,
    /// Contact points within this of the surface count as touching, mm.
    pub touch_mm: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            duration_s: 3.,
            friction: 0.6,
            touch_mm: 1.,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub time_s: f64,
    pub base: Frame,
    pub angles_deg: Vec<f64>,
    /// Contact points touching the ground.
    pub contacts: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub samples: Vec<Sample>,
    /// First time any point touched the ground.
    pub landed_s: Option<f64>,
    /// Largest total ground force as a multiple of the robot's weight.
    pub peak_load_x_weight: f64,
    /// Fastest the centre of mass moved at first touch, mm/s.
    pub impact_speed_mm_s: f64,
    /// Angle between the root's up axis and vertical at the end, degrees.
    pub final_tilt_deg: f64,
    /// It ended tipped over (more than 45°) or fell off the world.
    pub fell: bool,
    /// It dropped below the world.
    pub lost: bool,
    /// Moved less than 1 mm and 0.5° over the last quarter second.
    pub at_rest: bool,
    pub mass_kg: f64,
}

/// Mass, centre of mass, inertia (about the centre of mass) and contact
/// points of the robot in its root frame for one pose.
struct Body {
    mass: f64,
    com: V3,
    inertia: M3,
    points: Vec<V3>,
}

fn body(model: &RobotModel, angles: &[f64], link_points: &[Vec<V3>]) -> Body {
    let posed = forward(model, [0.; 3], angles);
    let boxes = link_boxes(model, &posed);
    let mass: f64 = model.links.iter().map(|l| l.mass_kg).sum::<f64>().max(1e-6);
    let centres: Vec<V3> = model
        .links
        .iter()
        .zip(&posed.links)
        .map(|(l, f)| f.point(l.mass_center_mm()))
        .collect();
    let com = model
        .links
        .iter()
        .zip(&centres)
        .fold([0.; 3], |acc, (l, c)| add(acc, scale(*c, l.mass_kg / mass)));
    let mut inertia = [[0.; 3]; 3];
    for ((link, c), b) in model.links.iter().zip(&centres).zip(&boxes) {
        let m = link.mass_kg;
        let [x, y, z] = b.half.map(|h| 2. * h);
        // The box's own inertia on its axes, turned into the root frame.
        let own = [
            m * (y * y + z * z) / 12.,
            m * (x * x + z * z) / 12.,
            m * (x * x + y * y) / 12.,
        ];
        let r = sub(*c, com);
        for i in 0..3 {
            for j in 0..3 {
                let rotated: f64 = (0..3).map(|k| b.axes[k][i] * b.axes[k][j] * own[k]).sum();
                let parallel = m * (if i == j { dot(r, r) } else { 0. } - r[i] * r[j]);
                inertia[i][j] += rotated + parallel;
            }
        }
    }
    let mut points = Vec::new();
    for (k, (link, frame)) in model.links.iter().zip(&posed.links).enumerate() {
        // A foot with a sole presses through its sole points only: mesh
        // vertices cluster at fillets and holes and would skew the pressure.
        if link.foot && !link.sole_mm.is_empty() {
            points.extend(link.sole_mm.iter().map(|p| frame.point(*p)));
            continue;
        }
        let mine = link_points.get(k).map_or(&[][..], |p| &p[..]);
        let step = mine.len().div_ceil(POINTS_PER_LINK).max(1);
        if mine.is_empty() {
            points.extend(boxes[k].corners());
        } else {
            points.extend(mine.iter().step_by(step).map(|p| frame.point(*p)));
        }
    }
    Body {
        mass,
        com,
        inertia,
        points,
    }
}

/// The surface under a world point: height and unit normal.
fn surface(world: Option<&World>, p: V3, reach: f64) -> Option<(f64, V3)> {
    match world {
        Some(w) => w.surface_at(p[0], p[1], p[2] + reach),
        None => Some((0., [0., 0., 1.])),
    }
}

/// Joint angles over time: (time, angles) pairs, each held until the next and
/// repeated every `period_s` when it is positive.
#[derive(Clone, Debug, PartialEq)]
pub struct Schedule {
    pub poses: Vec<(f64, Vec<f64>)>,
    pub period_s: f64,
}

impl Schedule {
    /// One pose held throughout (a drop test).
    pub fn hold(angles: Vec<f64>) -> Self {
        Self {
            poses: vec![(0., angles)],
            period_s: 0.,
        }
    }
}

/// Simulates the robot starting at `start` (root frame in the world), at
/// rest, posed by `schedule`. `link_points` are each link's mesh points (link
/// frame) used as contact points; links without any use their box corners.
pub fn simulate(
    model: &RobotModel,
    world: Option<&World>,
    start: Frame,
    schedule: &Schedule,
    link_points: &[Vec<V3>],
    params: &Params,
    cancel: &AtomicBool,
) -> Result<Report, Error> {
    let (schedule, period_s) = (&schedule.poses[..], schedule.period_s);
    let first = schedule
        .first()
        .ok_or_else(|| Error::Invalid("gravity needs at least one pose".into()))?;
    if !(0.1..=MAX_DURATION_S).contains(&params.duration_s)
        || !(0.0..=3.).contains(&params.friction)
        || schedule.iter().any(|(_, a)| a.len() != model.joints.len())
    {
        return Err(Error::Invalid(
            "gravity: duration 0.1–20 s, friction 0–3, one angle per joint".into(),
        ));
    }
    let pose_at = |t: f64| -> &Vec<f64> {
        let t = if period_s > 0. { t % period_s } else { t };
        let i = schedule.partition_point(|(s, _)| *s <= t);
        &schedule[i.saturating_sub(1)].1
    };
    let mut angles = first.1.clone();
    let mut b = body(model, &angles, link_points);
    let mut rotation = start.rotation;
    let mut x = add(apply(rotation, b.com), start.origin);
    let mut v = [0.; 3];
    let mut w = [0.; 3];
    let weight = b.mass * G_MM_S2;
    // Ground stiffness and damping for the whole contact patch, shared among
    // the points pressing in, so dense meshes are not stiffer than box
    // corners: standing, the robot sinks ~0.2 mm; damping ratio ~0.7.
    let k = 5. * weight;
    let c = 1.4 * (k * b.mass).sqrt();
    let mut previous = b.points.clone();
    let steps = (params.duration_s / DT).round() as usize;
    let every = ((1. / SAMPLE_HZ) / DT).round().max(1.) as usize;
    let mut report = Report {
        samples: Vec::new(),
        landed_s: None,
        peak_load_x_weight: 0.,
        impact_speed_mm_s: 0.,
        final_tilt_deg: 0.,
        fell: false,
        lost: false,
        at_rest: false,
        mass_kg: b.mass,
    };
    for step in 0..=steps {
        let t = step as f64 * DT;
        if step % 2000 == 0 && cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let wanted = pose_at(t);
        if *wanted != angles {
            angles.clone_from(wanted);
            b = body(model, &angles, link_points);
        }
        let origin = sub(x, apply(rotation, b.com));
        let mut force = [0., 0., -weight];
        let mut torque = [0.; 3];
        let mut contacts = 0;
        // (lever arm, normal, depth, point velocity) of points pressing in.
        let mut pressing = Vec::new();
        for (p, before) in b.points.iter().zip(&previous) {
            let q = add(apply(rotation, *p), origin);
            let Some((h, n)) = surface(world, q, params.touch_mm + 2.) else {
                continue;
            };
            let depth = (h - q[2]) * n[2];
            if depth < -params.touch_mm {
                continue;
            }
            contacts += 1;
            if depth <= 0. {
                continue;
            }
            let r = sub(q, x);
            let own = scale(apply(rotation, sub(*p, *before)), 1. / DT);
            pressing.push((r, n, depth, add(add(v, cross(w, r)), own)));
        }
        let share = 1. / pressing.len().max(1) as f64;
        let world_inertia = similar(rotation, b.inertia);
        for (r, n, depth, vq) in pressing {
            let vn = dot(vq, n);
            // Damping grows with depth, so first touch has no force spike.
            let fn_ = share * (k * depth - c * vn * (depth / 1.).min(1.)).max(0.);
            let vt = sub(vq, scale(n, vn));
            let speed = norm(vt);
            let ft = if speed > 1e-9 {
                // Coulomb friction, capped at what stops the slip in one step
                // (the point's effective mass, turning included), so a hard
                // landing cannot make the explicit step overshoot.
                let t = scale(vt, 1. / speed);
                let turn = solve(world_inertia, cross(r, t));
                let inverse_mass = 1. / b.mass + dot(t, cross(turn, r));
                let stop = share * 0.5 * speed / (inverse_mass * DT);
                scale(t, -(params.friction * fn_ * (speed / 5.).min(1.)).min(stop))
            } else {
                [0.; 3]
            };
            let f = add(scale(n, fn_), ft);
            force = add(force, f);
            torque = add(torque, cross(r, f));
        }
        previous.clone_from(&b.points);
        if contacts > 0 && report.landed_s.is_none() {
            report.landed_s = Some(t);
            report.impact_speed_mm_s = norm(v);
        }
        report.peak_load_x_weight = report.peak_load_x_weight.max((force[2] + weight) / weight);
        if step % every == 0 {
            report.samples.push(Sample {
                time_s: t,
                base: Frame { rotation, origin },
                angles_deg: angles.clone(),
                contacts,
            });
        }
        // Semi-implicit Euler: velocities first, then positions.
        v = add(v, scale(force, DT / b.mass));
        let spin = sub(torque, cross(w, apply(world_inertia, w)));
        w = add(w, scale(solve(world_inertia, spin), DT));
        x = add(x, scale(v, DT));
        let turn = norm(w) * DT;
        if turn > 1e-12 {
            rotation = orthonormal(crate::kinematics::mul(
                axis_angle(scale(w, 1. / norm(w)), turn.to_degrees()),
                rotation,
            ));
        }
        if x[2] < LOST_MM {
            report.lost = true;
            break;
        }
    }
    let up = apply(rotation, [0., 0., 1.]);
    report.final_tilt_deg = up[2].clamp(-1., 1.).acos().to_degrees();
    report.fell = report.lost || report.final_tilt_deg > 45.;
    let settled = report
        .samples
        .len()
        .saturating_sub((SAMPLE_HZ / 4.) as usize + 1);
    report.at_rest = !report.lost
        && report
            .samples
            .last()
            .zip(report.samples.get(settled))
            .is_some_and(|(a, b)| {
                let moved = norm(sub(a.base.origin, b.base.origin));
                let up = |f: &Frame| apply(f.rotation, [0., 0., 1.]);
                let turned = dot(up(&a.base), up(&b.base))
                    .clamp(-1., 1.)
                    .acos()
                    .to_degrees();
                moved < 1. && turned < 0.5
            });
    Ok(report)
}

/// R · I · Rᵀ.
fn similar(r: M3, i: M3) -> M3 {
    std::array::from_fn(|a| {
        std::array::from_fn(|b| {
            (0..3)
                .map(|k| (0..3).map(|l| r[a][k] * i[k][l] * r[b][l]).sum::<f64>())
                .sum()
        })
    })
}

/// Solves `m · x = y` for a symmetric positive-definite 3×3 `m`.
fn solve(m: M3, y: V3) -> V3 {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    if det.abs() < 1e-18 {
        return [0.; 3];
    }
    let col = |k: usize| -> M3 {
        std::array::from_fn(|r| std::array::from_fn(|c| if c == k { y[r] } else { m[r][c] }))
    };
    std::array::from_fn(|k| {
        let a = col(k);
        (a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
            - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]))
            / det
    })
}

/// Re-orthonormalizes a rotation (Gram–Schmidt on its columns).
fn orthonormal(r: M3) -> M3 {
    let col = |k: usize| [r[0][k], r[1][k], r[2][k]];
    let x = col(0);
    let x = scale(x, 1. / norm(x));
    let y = sub(col(1), scale(x, dot(x, col(1))));
    let y = scale(y, 1. / norm(y));
    let z = cross(x, y);
    std::array::from_fn(|i| [x[i], y[i], z[i]])
}
