//! Keyframe motions for robots that do not walk: sitting, waving, turning the
//! head, wagging a tail.
//!
//! Joint angles ease between keyframes (smoothstep, so each keyframe is a
//! momentary stop); a joint a keyframe omits keeps its previous value, starting
//! from zero. The robot rests on its foot links (pads and tips) on level ground
//! without sliding, rocking onto other feet when needed (see [`crate::settle`]);
//! each sample is analysed quasi-statically for stability,
//! load torques, joint speeds, limits and link-box collisions. Pairs of links
//! whose boxes already overlap at rest are coarse-proxy contacts and are
//! ignored.
use crate::collision::{colliding_pairs, Collider, CollisionGeometry};
use crate::gait::Constraints;
use crate::kinematics::{forward, forward_from, Frame};
use crate::model::RobotModel;
use crate::settle::settle;
use crate::statics::{analyze, Contact};
use crate::Error;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_KEYFRAMES: usize = 256;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keyframe {
    pub time_s: f64,
    /// Joint name → angle (degrees).
    pub angles_deg: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motion {
    pub name: String,
    pub keyframes: Vec<Keyframe>,
}

impl Motion {
    pub fn duration_s(&self) -> f64 {
        self.keyframes.last().map_or(0., |k| k.time_s)
    }

    /// Joint angles for each keyframe (missing joints carry over).
    fn poses(&self, model: &RobotModel) -> Result<Vec<Vec<f64>>, Error> {
        let n = self.keyframes.len();
        if !(1..=MAX_KEYFRAMES).contains(&n) {
            return Err(Error::Invalid(format!(
                "a motion needs 1–{MAX_KEYFRAMES} keyframes"
            )));
        }
        let mut pose = vec![0.; model.joints.len()];
        let mut poses = Vec::with_capacity(n);
        let mut last = -1.;
        for keyframe in &self.keyframes {
            if !(keyframe.time_s.is_finite() && keyframe.time_s > last && keyframe.time_s <= 600.) {
                return Err(Error::Invalid(
                    "keyframe times must increase from 0 and stay within 600 s".into(),
                ));
            }
            last = keyframe.time_s;
            for (name, angle) in &keyframe.angles_deg {
                let joint = model
                    .joints
                    .iter()
                    .position(|j| &j.name == name)
                    .ok_or_else(|| Error::Invalid(format!("motion names unknown joint {name}")))?;
                if !(angle.is_finite() && angle.abs() <= 720.) {
                    return Err(Error::Invalid(format!("angle for {name} is out of range")));
                }
                pose[joint] = *angle;
            }
            poses.push(pose.clone());
        }
        Ok(poses)
    }
}

/// Eased joint angles at time `t` (clamped to the motion's span).
fn angles_at(times: &[f64], poses: &[Vec<f64>], t: f64) -> Vec<f64> {
    let k = times.partition_point(|&k| k <= t);
    if k == 0 {
        return poses[0].clone();
    }
    if k >= times.len() {
        return poses[times.len() - 1].clone();
    }
    let (a, b) = (k - 1, k);
    let s = ((t - times[a]) / (times[b] - times[a])).clamp(0., 1.);
    let e = s * s * (3. - 2. * s);
    poses[a]
        .iter()
        .zip(&poses[b])
        .map(|(x, y)| x + (y - x) * e)
        .collect()
}

#[derive(Clone, Debug)]
pub struct MotionSample {
    pub time_s: f64,
    pub angles_deg: Vec<f64>,
    /// Root frame at rest on the ground (it may rock onto other feet).
    pub base: Frame,
    pub tilt_deg: f64,
    /// The robot would fall over here (it is shown level).
    pub fell: bool,
    pub com_mm: [f64; 3],
    pub contacts: Vec<Contact>,
    pub margin_mm: f64,
    pub torques_nm: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct MotionReport {
    pub name: String,
    pub samples: Vec<MotionSample>,
    pub min_margin_mm: f64,
    pub peak_torque_nm: Vec<f64>,
    pub peak_speed_dps: Vec<f64>,
    pub collision_samples: usize,
    /// Link pairs that collide during the motion (not at rest).
    pub colliding_pairs: Vec<(String, String)>,
    /// Link pairs that already touch at rest and are ignored.
    pub resting_overlaps: Vec<(String, String)>,
    pub collision_geometry: CollisionGeometry,
    pub limit_excess_deg: f64,
    /// Largest rocking of the root away from level, degrees.
    pub max_tilt_deg: f64,
    pub fell: bool,
    pub violations: Vec<String>,
    pub violation: f64,
}

impl MotionReport {
    pub fn feasible(&self) -> bool {
        self.violation == 0.
    }
}

/// Simulates `motion` with `steps` samples over its duration, checking
/// collisions with link boxes.
pub fn simulate_motion(
    model: &RobotModel,
    motion: &Motion,
    constraints: &Constraints,
    steps: usize,
) -> Result<MotionReport, Error> {
    simulate_motion_with(model, motion, constraints, steps, None)
}

/// As [`simulate_motion`], refining box overlaps with link meshes from
/// `collider`.
pub fn simulate_motion_with(
    model: &RobotModel,
    motion: &Motion,
    constraints: &Constraints,
    steps: usize,
    collider: Option<&Collider>,
) -> Result<MotionReport, Error> {
    model.validate()?;
    if !(2..=5000).contains(&steps) {
        return Err(Error::Invalid("a motion needs 2–5000 samples".into()));
    }
    if !model.links.iter().any(|l| l.foot) {
        return Err(Error::Invalid(
            "mark the links that rest on the ground as feet".into(),
        ));
    }
    let poses = motion.poses(model)?;
    let times: Vec<f64> = motion.keyframes.iter().map(|k| k.time_s).collect();
    let duration = motion.duration_s().max(1e-3);
    let dt = duration / (steps - 1) as f64;
    let n = model.joints.len();
    let resting = colliding_pairs(model, &forward(model, [0.; 3], &vec![0.; n]), collider);
    let mut colliding: Vec<(usize, usize)> = Vec::new();
    let (mut peak_torque, mut peak_speed) = (vec![0f64; n], vec![0f64; n]);
    let (mut collisions, mut limit_excess) = (0usize, 0f64);
    let (mut fell, mut max_tilt) = (false, 0f64);
    let mut samples = Vec::with_capacity(steps);
    for k in 0..steps {
        let t = k as f64 * dt;
        let angles = angles_at(&times, &poses, t);
        let next = angles_at(&times, &poses, t + dt);
        let rest = settle(model, &angles, constraints.contact_tolerance_mm);
        fell |= rest.fell;
        max_tilt = max_tilt.max(rest.tilt_deg);
        let posed = forward_from(model, rest.base, &angles);
        let statics = analyze(model, &posed, constraints.contact_tolerance_mm);
        let mut hit = false;
        for pair in colliding_pairs(model, &posed, collider) {
            if !resting.contains(&pair) {
                hit = true;
                if !colliding.contains(&pair) {
                    colliding.push(pair);
                }
            }
        }
        collisions += usize::from(hit);
        for (j, joint) in model.joints.iter().enumerate() {
            peak_torque[j] = peak_torque[j].max(statics.torques_nm[j].abs());
            if k + 1 < steps {
                peak_speed[j] = peak_speed[j].max((next[j] - angles[j]).abs() / dt);
            }
            let [lo, hi] = joint.limits_deg;
            limit_excess = limit_excess.max(lo - angles[j]).max(angles[j] - hi);
        }
        samples.push(MotionSample {
            time_s: t,
            angles_deg: angles,
            base: rest.base,
            tilt_deg: rest.tilt_deg,
            fell: rest.fell,
            com_mm: statics.com_mm,
            contacts: statics.contacts,
            margin_mm: statics.margin_mm,
            torques_nm: statics.torques_nm,
        });
    }
    let min_margin_mm = samples
        .iter()
        .map(|s| s.margin_mm)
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
        f64::from(u8::from(fell)),
        "the robot falls over: no foot catches it".into(),
    );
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
    let name =
        |(a, b): &(usize, usize)| (model.links[*a].name.clone(), model.links[*b].name.clone());
    let colliding_pairs: Vec<(String, String)> = colliding.iter().map(name).collect();
    flag(
        collisions as f64 / steps as f64,
        format!(
            "links collide in {collisions} of {steps} samples ({}): {}",
            CollisionGeometry::of(model, collider).label(),
            colliding_pairs
                .iter()
                .map(|(a, b)| format!("{a}–{b}"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    );
    Ok(MotionReport {
        name: motion.name.clone(),
        min_margin_mm,
        peak_torque_nm: peak_torque,
        peak_speed_dps: peak_speed,
        collision_samples: collisions,
        colliding_pairs,
        resting_overlaps: resting.iter().map(name).collect(),
        collision_geometry: CollisionGeometry::of(model, collider),
        limit_excess_deg: limit_excess.max(0.),
        max_tilt_deg: max_tilt,
        fell,
        violations,
        violation,
        samples,
    })
}

fn keyframe(time_s: f64, angles: &[(&str, f64)]) -> Keyframe {
    Keyframe {
        time_s,
        angles_deg: angles.iter().map(|(n, a)| (n.to_string(), *a)).collect(),
    }
}

/// Ready-made motions for the joints a robot has (by conventional names):
/// `look_around` (head_yaw), `tail_wag` (tail_yaw), `wave_hello` (right_wrist,
/// else right_shoulder), `arms_turn` (both shoulders), `hands_up` (both
/// wrists) and `kick` (both hips).
pub fn presets(model: &RobotModel) -> Vec<Motion> {
    let has = |name: &str| model.joints.iter().any(|j| j.name == name);
    let mut motions = Vec::new();
    let mut add = |name: &str, frames: Vec<Keyframe>| {
        motions.push(Motion {
            name: name.into(),
            keyframes: frames,
        })
    };
    if has("head_yaw") {
        let h = "head_yaw";
        add(
            "look_around",
            vec![
                keyframe(0., &[(h, 0.)]),
                keyframe(0.6, &[(h, 55.)]),
                keyframe(1.4, &[(h, -55.)]),
                keyframe(2., &[(h, 0.)]),
            ],
        );
    }
    if has("tail_yaw") {
        let t = "tail_yaw";
        let mut frames = vec![keyframe(0., &[(t, 0.)])];
        for k in 0..3 {
            let base = 0.1 + 0.5 * k as f64;
            frames.push(keyframe(base + 0.125, &[(t, 25.)]));
            frames.push(keyframe(base + 0.375, &[(t, -25.)]));
        }
        frames.push(keyframe(1.85, &[(t, 0.)]));
        add("tail_wag", frames);
    }
    if has("right_wrist") {
        // Hand waves at the wrist.
        let w = "right_wrist";
        add(
            "wave_hello",
            vec![
                keyframe(0., &[(w, 0.)]),
                keyframe(0.4, &[(w, 45.)]),
                keyframe(0.7, &[(w, -15.)]),
                keyframe(1., &[(w, 45.)]),
                keyframe(1.3, &[(w, -15.)]),
                keyframe(1.6, &[(w, 45.)]),
                keyframe(2., &[(w, 0.)]),
            ],
        );
    } else if has("right_shoulder") {
        let s = "right_shoulder";
        add(
            "wave_hello",
            vec![
                keyframe(0., &[(s, 0.)]),
                keyframe(0.5, &[(s, 75.)]),
                keyframe(0.8, &[(s, 55.)]),
                keyframe(1.1, &[(s, 75.)]),
                keyframe(1.4, &[(s, 55.)]),
                keyframe(1.7, &[(s, 75.)]),
                keyframe(2.3, &[(s, 0.)]),
            ],
        );
    }
    if has("left_shoulder") && has("right_shoulder") {
        let (l, r) = ("left_shoulder", "right_shoulder");
        add(
            "arms_turn",
            vec![
                keyframe(0., &[(l, 0.), (r, 0.)]),
                keyframe(0.8, &[(l, 85.), (r, 85.)]),
                keyframe(1.6, &[(l, 0.), (r, 0.)]),
            ],
        );
    }
    if has("left_wrist") && has("right_wrist") {
        let (l, r) = ("left_wrist", "right_wrist");
        add(
            "hands_up",
            vec![
                keyframe(0., &[(l, 0.), (r, 0.)]),
                keyframe(0.6, &[(l, 55.), (r, 55.)]),
                keyframe(1.2, &[(l, 0.), (r, 0.)]),
            ],
        );
    }
    if has("left_hip") && has("right_hip") {
        let (l, r) = ("left_hip", "right_hip");
        add(
            "kick",
            vec![
                keyframe(0., &[(l, 0.), (r, 0.)]),
                keyframe(0.4, &[(l, 40.), (r, 0.)]),
                keyframe(0.8, &[(l, 0.), (r, 40.)]),
                keyframe(1.2, &[(l, 0.), (r, 0.)]),
            ],
        );
    }
    motions
}
