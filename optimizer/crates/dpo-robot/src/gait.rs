//! Parametric walking gaits and their quasi-static simulation over one cycle.
//!
//! Each leg (a two-joint chain from the root to a foot: hip/shoulder pitch, then
//! knee) tracks a foot path in its sagittal plane, solved by two-link inverse
//! kinematics: during stance the foot moves straight back at constant height
//! and the same speed as the other stance feet (so they do not slip); during
//! swing it returns along a smooth arc lifted by the step height. The whole body
//! sways fore and aft at twice the gait frequency to move the centre of mass
//! away from the support triangle's diagonal. The level body is lowered until
//! its lowest foot touches the ground and moves forward by the backward motion
//! of the stance feet.
use crate::collision::{colliding_pairs, Collider};
use crate::kinematics::{forward, link_boxes, mass_points, sub, V3};
use crate::model::RobotModel;
use crate::statics::{analyze, center_of_mass, Contact};
use crate::Error;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GaitKind {
    /// One leg swings at a time (statically stable with duty ≥ 0.75).
    Crawl,
    /// Diagonal pairs swing together (needs dynamic balance).
    Trot,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GaitParams {
    pub kind: GaitKind,
    pub period_s: f64,
    /// How far each stance foot moves back per step, in millimetres.
    pub step_length_mm: f64,
    /// Peak swing lift above the stance height, in millimetres.
    pub step_height_mm: f64,
    /// Knee bend at mid-stance; sets the standing height and posture.
    pub stance_knee_deg: f64,
    /// Fraction of the cycle each foot spends on the ground.
    pub duty: f64,
    /// Fore-aft body sway amplitude, in millimetres.
    pub sway_mm: f64,
    pub sway_phase_deg: f64,
}

impl Default for GaitParams {
    /// A slow, statically stable crawl for the demo walker.
    fn default() -> Self {
        Self {
            kind: GaitKind::Crawl,
            period_s: 2.,
            step_length_mm: 20.,
            step_height_mm: 12.,
            stance_knee_deg: 50.,
            duty: 0.9,
            sway_mm: 25.,
            sway_phase_deg: 40.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Constraints {
    pub min_margin_mm: f64,
    /// Peak load torque × this must stay within each joint's rating.
    pub torque_safety: f64,
    pub min_clearance_mm: f64,
    pub contact_tolerance_mm: f64,
}

impl Default for Constraints {
    fn default() -> Self {
        Self {
            min_margin_mm: 5.,
            torque_safety: 2.,
            min_clearance_mm: 5.,
            contact_tolerance_mm: 1.,
        }
    }
}

/// A leg: hip and knee joint indices, its foot link and its phase offset.
#[derive(Clone, Debug, PartialEq)]
pub struct Leg {
    pub hip: usize,
    pub knee: usize,
    pub foot: usize,
    pub front: bool,
    pub left: bool,
    /// Hip-to-knee and knee-to-foot lengths in the leg plane (mm).
    pub upper_mm: f64,
    pub lower_mm: f64,
    /// Mid-stance foot position ahead of the hip (mm), centring the feet under
    /// the standing centre of mass.
    pub stance_x_mm: f64,
}

/// Finds two-joint legs ending in foot links, as in the demo walker.
pub fn legs(model: &RobotModel) -> Result<Vec<Leg>, Error> {
    let root = &model.links[model.root()].name;
    let posed = forward(model, [0.; 3], &vec![0.; model.joints.len()]);
    let boxes = link_boxes(model, &posed);
    let com_x = center_of_mass(model, &mass_points(model, &posed))[0];
    let mut legs = Vec::new();
    for (foot, link) in model.links.iter().enumerate().filter(|(_, l)| l.foot) {
        let knee = model.joints.iter().position(|j| j.child == link.name);
        let hip = knee.and_then(|k| {
            model
                .joints
                .iter()
                .position(|j| j.child == model.joints[k].parent)
        });
        match (hip, knee) {
            (Some(hip), Some(knee)) if &model.joints[hip].parent == root => {
                let origin = model.joints[hip].origin_mm;
                let foot_at = crate::kinematics::foot_point(&boxes[foot]);
                let upper_mm = crate::kinematics::norm(model.joints[knee].origin_mm);
                let lower_mm = crate::kinematics::norm(sub(foot_at, posed.joint_points[knee]));
                legs.push(Leg {
                    hip,
                    knee,
                    foot,
                    front: origin[0] > 0.,
                    left: origin[1] > 0.,
                    upper_mm,
                    lower_mm,
                    stance_x_mm: 0.,
                });
            }
            _ => {
                return Err(Error::Invalid(format!(
                    "foot '{}' must hang from the root by a hip joint and a knee joint",
                    link.name
                )))
            }
        }
    }
    if legs.len() != 4 {
        return Err(Error::Invalid("gaits need four legs".into()));
    }
    let hips_x = legs
        .iter()
        .map(|leg| posed.joint_points[leg.hip][0])
        .sum::<f64>()
        / 4.;
    for leg in &mut legs {
        leg.stance_x_mm = com_x - hips_x;
    }
    Ok(legs)
}

fn phase_offset(kind: GaitKind, leg: &Leg) -> f64 {
    match (kind, leg.front, leg.left) {
        (GaitKind::Crawl, false, true) => 0.,
        (GaitKind::Crawl, true, true) => 0.25,
        (GaitKind::Crawl, false, false) => 0.5,
        (GaitKind::Crawl, true, false) => 0.75,
        (GaitKind::Trot, true, true) | (GaitKind::Trot, false, false) => 0.,
        (GaitKind::Trot, _, _) => 0.5,
    }
}

/// Hip and knee angles (degrees) placing the foot at (x, z) relative to the hip
/// in the leg plane, with the knee bent the positive way; `None` if out of reach.
/// Convention: foot = −(L1·sin h + L2·sin(h + k), L1·cos h + L2·cos(h + k)).
pub fn leg_ik(leg: &Leg, x: f64, z: f64) -> Option<(f64, f64)> {
    let (l1, l2) = (leg.upper_mm, leg.lower_mm);
    let (u, w) = (-x, -z);
    let c = (u * u + w * w - l1 * l1 - l2 * l2) / (2. * l1 * l2);
    if !(-1.0..=1.0).contains(&c) {
        return None;
    }
    let k = c.acos();
    let h = u.atan2(w) - (l2 * k.sin()).atan2(l1 + l2 * k.cos());
    Some((h.to_degrees(), k.to_degrees()))
}

/// Standing height of the hips above the feet (mm): the lowest leg's height
/// with its knee at the stance angle, so legs of unequal length keep the body
/// level by bending their knees differently.
pub fn stance_height(legs: &[Leg], params: &GaitParams) -> f64 {
    let k0 = params.stance_knee_deg.to_radians();
    legs.iter()
        .map(|leg| {
            let (l1, l2) = (leg.upper_mm, leg.lower_mm);
            let reach = (l1 * l1 + l2 * l2 + 2. * l1 * l2 * k0.cos()).sqrt();
            (reach * reach - leg.stance_x_mm * leg.stance_x_mm)
                .max(0.)
                .sqrt()
        })
        .fold(f64::INFINITY, f64::min)
}

/// Foot target in the leg plane at time `t` for hips `height` above the
/// ground, and whether the foot is in stance.
fn foot_target(leg: &Leg, params: &GaitParams, height: f64, t: f64) -> (f64, f64, bool) {
    // Mid-stance: foot below the hip, shifted under the centre of mass.
    let (x0, z0) = (leg.stance_x_mm, -height);
    let (half, beta) = (params.step_length_mm / 2., params.duty);
    let p = (t / params.period_s + phase_offset(params.kind, leg)).rem_euclid(1.);
    // Body sway: feet shift opposite to the body.
    let sway =
        params.sway_mm * (4. * PI * t / params.period_s + params.sway_phase_deg.to_radians()).cos();
    if p < beta {
        (x0 + half - 2. * half * p / beta - sway, z0, true)
    } else {
        let s = (p - beta) / (1. - beta);
        let x = x0 - half + 2. * half * (1. - (PI * s).cos()) / 2.;
        (x - sway, z0 + params.step_height_mm * (PI * s).sin(), false)
    }
}

/// Whether `leg`'s foot is on the ground at time `t`.
pub fn in_stance(leg: &Leg, params: &GaitParams, t: f64) -> bool {
    foot_target(leg, params, 0., t).2
}

/// Joint angles at time `t` (degrees) and the number of unreachable feet;
/// joints outside legs stay at zero.
pub fn pose_at(model: &RobotModel, legs: &[Leg], params: &GaitParams, t: f64) -> (Vec<f64>, usize) {
    let mut angles = vec![0.; model.joints.len()];
    let mut unreachable = 0;
    let height = stance_height(legs, params);
    for leg in legs {
        let (x, z, _) = foot_target(leg, params, height, t);
        match leg_ik(leg, x, z) {
            Some((hip, knee)) => {
                angles[leg.hip] = hip;
                angles[leg.knee] = knee;
            }
            None => unreachable += 1,
        }
    }
    (angles, unreachable)
}

/// Joint angles at time `t` (degrees).
pub fn angles_at(model: &RobotModel, legs: &[Leg], params: &GaitParams, t: f64) -> Vec<f64> {
    pose_at(model, legs, params, t).0
}

#[derive(Clone, Debug)]
pub struct Sample {
    pub time_s: f64,
    pub angles_deg: Vec<f64>,
    /// Root position (mm); X advances along the walk.
    pub base_mm: V3,
    pub com_mm: V3,
    pub contacts: Vec<Contact>,
    pub support: Vec<[f64; 2]>,
    pub margin_mm: f64,
    pub torques_nm: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct GaitReport {
    pub params: GaitParams,
    pub samples: Vec<Sample>,
    pub stride_mm: f64,
    pub speed_mm_s: f64,
    pub min_margin_mm: f64,
    pub peak_torque_nm: Vec<f64>,
    pub peak_speed_dps: Vec<f64>,
    /// Lowest swing height among the feet, in millimetres.
    pub min_clearance_mm: f64,
    /// Stance feet that move differently from one another (would slip), mm per cycle.
    pub slip_mm: f64,
    pub collision_samples: usize,
    pub limit_excess_deg: f64,
    pub violations: Vec<String>,
    /// Normalized constraint violation; zero when feasible.
    pub violation: f64,
}

impl GaitReport {
    pub fn feasible(&self) -> bool {
        self.violation == 0.
    }
}

/// Simulates one gait cycle, checking collisions with link boxes.
pub fn simulate(
    model: &RobotModel,
    params: &GaitParams,
    constraints: &Constraints,
    steps: usize,
) -> Result<GaitReport, Error> {
    simulate_with(model, params, constraints, steps, None)
}

/// As [`simulate`], refining box overlaps with link meshes from `collider`;
/// link pairs that already touch standing still are ignored.
pub fn simulate_with(
    model: &RobotModel,
    params: &GaitParams,
    constraints: &Constraints,
    steps: usize,
    collider: Option<&Collider>,
) -> Result<GaitReport, Error> {
    model.validate()?;
    let valid = params.period_s.is_finite()
        && params.period_s > 0.05
        && params.duty > 0.05
        && params.duty < 0.99
        && [
            params.step_length_mm,
            params.step_height_mm,
            params.stance_knee_deg,
            params.sway_mm,
            params.sway_phase_deg,
        ]
        .iter()
        .all(|v| v.is_finite() && v.abs() < 1e4);
    if !valid || !(8..=2000).contains(&steps) {
        return Err(Error::Invalid(
            "gait needs a positive period, duty 0.05–0.99 and 8–2000 steps".into(),
        ));
    }
    let legs = legs(model)?;
    let resting = colliding_pairs(
        model,
        &forward(model, [0.; 3], &vec![0.; model.joints.len()]),
        collider,
    );
    let dt = params.period_s / steps as f64;
    let n = model.joints.len();
    let (mut base_x, mut slip, mut collisions) = (0., 0., 0);
    let mut samples = Vec::with_capacity(steps);
    let mut peak_torque = vec![0f64; n];
    let mut peak_speed = vec![0f64; n];
    let mut swing_height = vec![0f64; model.links.len()];
    let mut limit_excess = 0f64;
    let mut unreachable = 0usize;
    for k in 0..steps {
        let t = k as f64 * dt;
        let (angles, missed) = pose_at(model, &legs, params, t);
        unreachable += missed;
        let next = angles_at(model, &legs, params, t + dt);
        // Body-frame feet now and one step later (base at the origin).
        let local = forward(model, [0.; 3], &angles);
        let local_next = forward(model, [0.; 3], &next);
        let boxes = link_boxes(model, &local);
        let boxes_next = link_boxes(model, &local_next);
        let lowest = legs
            .iter()
            .map(|leg| crate::kinematics::foot_point(&boxes[leg.foot])[2])
            .fold(f64::INFINITY, f64::min);
        let base = [base_x, 0., -lowest];
        let posed = forward(model, base, &angles);
        let statics = analyze(model, &posed, constraints.contact_tolerance_mm);
        // Stance feet move backward relative to the body; the body moves forward.
        // Feet staying in stance over the step carry the body.
        let moves: Vec<f64> = statics
            .contacts
            .iter()
            .filter(|c| {
                legs.iter()
                    .find(|leg| leg.foot == c.link)
                    .is_none_or(|leg| in_stance(leg, params, t) && in_stance(leg, params, t + dt))
            })
            .map(|c| {
                let before = crate::kinematics::foot_point(&boxes[c.link]);
                let after = crate::kinematics::foot_point(&boxes_next[c.link]);
                sub(after, before)[0]
            })
            .collect();
        if !moves.is_empty() {
            let mean = moves.iter().sum::<f64>() / moves.len() as f64;
            slip += moves.iter().map(|m| (m - mean).abs()).fold(0., f64::max);
            base_x -= mean;
        }
        let world = link_boxes(model, &posed);
        for leg in &legs {
            let height = crate::kinematics::foot_point(&world[leg.foot])[2];
            if !statics.contacts.iter().any(|c| c.link == leg.foot) {
                swing_height[leg.foot] = swing_height[leg.foot].max(height);
            }
        }
        let colliding = colliding_pairs(model, &posed, collider)
            .iter()
            .any(|pair| !resting.contains(pair));
        collisions += usize::from(colliding);
        for (j, joint) in model.joints.iter().enumerate() {
            peak_torque[j] = peak_torque[j].max(statics.torques_nm[j].abs());
            peak_speed[j] = peak_speed[j].max((next[j] - angles[j]).abs() / dt);
            let [lo, hi] = joint.limits_deg;
            limit_excess = limit_excess.max(lo - angles[j]).max(angles[j] - hi);
        }
        samples.push(Sample {
            time_s: t,
            angles_deg: angles,
            base_mm: base,
            com_mm: statics.com_mm,
            contacts: statics.contacts,
            support: statics.support,
            margin_mm: statics.margin_mm,
            torques_nm: statics.torques_nm,
        });
    }
    let stride_mm = base_x;
    let min_margin_mm = samples
        .iter()
        .map(|s| s.margin_mm)
        .fold(f64::INFINITY, f64::min);
    let min_clearance_mm = legs
        .iter()
        .map(|leg| swing_height[leg.foot])
        .fold(f64::INFINITY, f64::min);
    let mut violations = Vec::new();
    let mut violation = 0.;
    let mut flag = |amount: f64, message: String| {
        if amount > 0. {
            violation += amount;
            violations.push(message);
        }
    };
    flag(
        (constraints.min_margin_mm - min_margin_mm) / 10.,
        format!(
            "stability margin {min_margin_mm:.1} mm below {:.1} mm",
            constraints.min_margin_mm
        ),
    );
    for (j, joint) in model.joints.iter().enumerate() {
        let need = peak_torque[j] * constraints.torque_safety;
        flag(
            need / joint.max_torque_nm - 1.,
            format!(
                "{} needs {need:.3} N·m with safety, rated {:.3} N·m",
                joint.name, joint.max_torque_nm
            ),
        );
        flag(
            peak_speed[j] / joint.max_speed_dps - 1.,
            format!(
                "{} turns {:.0}°/s, rated {:.0}°/s",
                joint.name, peak_speed[j], joint.max_speed_dps
            ),
        );
    }
    flag(
        limit_excess.max(0.) / 10.,
        format!("a joint exceeds its limits by {limit_excess:.1}°"),
    );
    flag(
        collisions as f64 / steps as f64,
        format!("links collide in {collisions} of {steps} samples"),
    );
    flag(
        unreachable as f64 / steps as f64,
        format!("feet out of reach in {unreachable} leg samples"),
    );
    flag(
        (constraints.min_clearance_mm - min_clearance_mm) / 5.,
        format!(
            "swing foot clearance {min_clearance_mm:.1} mm below {:.1} mm",
            constraints.min_clearance_mm
        ),
    );
    Ok(GaitReport {
        params: *params,
        speed_mm_s: stride_mm / params.period_s,
        stride_mm,
        min_margin_mm,
        peak_torque_nm: peak_torque,
        peak_speed_dps: peak_speed,
        min_clearance_mm,
        slip_mm: slip,
        collision_samples: collisions,
        limit_excess_deg: limit_excess.max(0.),
        violations,
        violation,
        samples,
    })
}
