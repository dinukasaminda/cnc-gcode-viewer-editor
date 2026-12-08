//! Single-joint position control: PID torque, saturation and gravity load.
//!
//! The joint carries its child subtree in the air (no ground contact):
//! J·θ̈ = τ_motor + τ_gravity(θ) − b·θ̇, where J is the subtree's inertia about
//! the joint axis at the analysed pose and τ_gravity is tabulated over the joint
//! range. The motor torque is PID on the angle error, saturated at the joint's
//! rating; hard stops hold the limits. This models a custom position loop;
//! hobby servos run their own internal controller.
use crate::kinematics::{cross, dot, forward, link_boxes, mass_points, sub, WorldBox, V3};
use crate::model::RobotModel;
use crate::statics::G;
use crate::Error;

const DT: f64 = 0.0005;
const RECORD_EVERY: usize = 10;

#[derive(Clone, Debug)]
pub struct Plant {
    pub joint: usize,
    pub inertia_kg_m2: f64,
    pub damping_nms_per_rad: f64,
    pub max_torque_nm: f64,
    pub limits_deg: [f64; 2],
    /// (angle °, gravity load torque N·m) at 1° steps across the limits.
    gravity: Vec<(f64, f64)>,
}

impl Plant {
    pub fn gravity_nm(&self, angle_deg: f64) -> f64 {
        let first = self.gravity[0].0;
        let position = ((angle_deg - first).max(0.)).min((self.gravity.len() - 1) as f64);
        let i = position.floor() as usize;
        let j = (i + 1).min(self.gravity.len() - 1);
        let f = position - i as f64;
        self.gravity[i].1 * (1. - f) + self.gravity[j].1 * f
    }
}

/// Builds the plant for `joint` with the other joints at `pose_deg`.
pub fn plant(
    model: &RobotModel,
    joint: usize,
    pose_deg: &[f64],
    damping: f64,
) -> Result<Plant, Error> {
    model.validate()?;
    let spec = model
        .joints
        .get(joint)
        .ok_or_else(|| Error::Invalid("unknown joint".into()))?;
    if !(damping.is_finite() && damping >= 0.) {
        return Err(Error::Invalid(
            "damping must be finite and non-negative".into(),
        ));
    }
    let subtree = model.subtree(joint);
    let mut pose = pose_deg.to_vec();
    pose.resize(model.joints.len(), 0.);
    let moments = |angles: &[f64]| -> (V3, V3, Vec<WorldBox>, Vec<V3>) {
        let posed = forward(model, [0.; 3], angles);
        (
            posed.joint_points[joint],
            posed.joint_axes[joint],
            link_boxes(model, &posed),
            mass_points(model, &posed),
        )
    };
    // Box inertia about the mass point, moved to the axis (parallel axes).
    let (point, axis, boxes, masses) = moments(&pose);
    let mut inertia = 0.;
    for &l in &subtree {
        let link = &model.links[l];
        let b = &boxes[l];
        let size = b.half.map(|h| 2. * h);
        let principal = [
            link.mass_kg / 12. * (size[1] * size[1] + size[2] * size[2]),
            link.mass_kg / 12. * (size[0] * size[0] + size[2] * size[2]),
            link.mass_kg / 12. * (size[0] * size[0] + size[1] * size[1]),
        ];
        let about_centre: f64 = (0..3)
            .map(|i| principal[i] * dot(b.axes[i], axis).powi(2))
            .sum();
        let r = sub(masses[l], point);
        let perpendicular = sub(r, axis.map(|a| a * dot(r, axis)));
        inertia += about_centre + link.mass_kg * dot(perpendicular, perpendicular);
    }
    let [lo, hi] = spec.limits_deg;
    let steps = ((hi - lo).ceil() as usize).max(1);
    let gravity = (0..=steps)
        .map(|k| {
            let angle = lo + k as f64;
            let mut angles = pose.clone();
            angles[joint] = angle;
            let (p, u, _, masses) = moments(&angles);
            let moment = subtree.iter().fold([0.; 3], |acc, &l| {
                let m = cross(sub(masses[l], p), [0., 0., -model.links[l].mass_kg * G]);
                std::array::from_fn(|i| acc[i] + m[i])
            });
            (angle, dot(moment, u) / 1000.)
        })
        .collect();
    Ok(Plant {
        joint,
        inertia_kg_m2: inertia * 1e-6,
        damping_nms_per_rad: damping,
        max_torque_nm: spec.max_torque_nm,
        limits_deg: spec.limits_deg,
        gravity,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gains {
    /// N·m per radian of error.
    pub kp: f64,
    /// N·m per radian-second of accumulated error.
    pub ki: f64,
    /// N·m per radian per second.
    pub kd: f64,
}

#[derive(Clone, Debug)]
pub struct StepResponse {
    pub time_s: Vec<f64>,
    pub angle_deg: Vec<f64>,
    pub torque_nm: Vec<f64>,
    pub overshoot_pct: f64,
    pub rise_s: Option<f64>,
    pub settle_s: Option<f64>,
    pub steady_error_deg: f64,
    pub peak_torque_nm: f64,
    pub saturated_fraction: f64,
    /// ∫ t·|error| dt in rad·s², the tuning objective.
    pub itae: f64,
}

pub fn step(
    plant: &Plant,
    gains: &Gains,
    start_deg: f64,
    target_deg: f64,
    duration_s: f64,
) -> Result<StepResponse, Error> {
    let valid = [
        gains.kp, gains.ki, gains.kd, start_deg, target_deg, duration_s,
    ]
    .iter()
    .all(|v| v.is_finite())
        && gains.kp >= 0.
        && gains.ki >= 0.
        && gains.kd >= 0.
        && (0.05..=20.).contains(&duration_s)
        && plant.inertia_kg_m2 > 0.;
    if !valid {
        return Err(Error::Invalid(
            "gains must be non-negative and the duration 0.05–20 s".into(),
        ));
    }
    let [lo, hi] = plant.limits_deg;
    let target = target_deg.clamp(lo, hi).to_radians();
    let mut theta = start_deg.clamp(lo, hi).to_radians();
    let (mut omega, mut integral) = (0., 0.);
    let steps = (duration_s / DT).round() as usize;
    let mut response = StepResponse {
        time_s: Vec::new(),
        angle_deg: Vec::new(),
        torque_nm: Vec::new(),
        overshoot_pct: 0.,
        rise_s: None,
        settle_s: None,
        steady_error_deg: 0.,
        peak_torque_nm: 0.,
        saturated_fraction: 0.,
        itae: 0.,
    };
    let start = theta;
    let span = target - start;
    let mut saturated = 0usize;
    let (mut ten, mut ninety) = (None, None);
    let mut last_outside = 0.;
    let mut extreme = 0f64;
    for k in 0..steps {
        let t = k as f64 * DT;
        let error = target - theta;
        integral += error * DT;
        let raw = gains.kp * error + gains.ki * integral - gains.kd * omega;
        let torque = raw.clamp(-plant.max_torque_nm, plant.max_torque_nm);
        if (raw - torque).abs() > 1e-12 {
            saturated += 1;
            integral -= error * DT; // anti-windup while saturated
        }
        let alpha = (torque + plant.gravity_nm(theta.to_degrees())
            - plant.damping_nms_per_rad * omega)
            / plant.inertia_kg_m2;
        omega += alpha * DT;
        theta += omega * DT;
        if theta <= lo.to_radians() || theta >= hi.to_radians() {
            theta = theta.clamp(lo.to_radians(), hi.to_radians());
            omega = 0.;
        }
        let progress = if span.abs() > 1e-12 {
            (theta - start) / span
        } else {
            1.
        };
        if ten.is_none() && progress >= 0.1 {
            ten = Some(t);
        }
        if ninety.is_none() && progress >= 0.9 {
            ninety = Some(t);
        }
        extreme = extreme.max(progress);
        if (target - theta).abs() > 0.02 * span.abs().max(1e-3) {
            last_outside = t;
        }
        response.itae += t * error.abs() * DT;
        response.peak_torque_nm = response.peak_torque_nm.max(torque.abs());
        if k % RECORD_EVERY == 0 {
            response.time_s.push(t);
            response.angle_deg.push(theta.to_degrees());
            response.torque_nm.push(torque);
        }
    }
    response.overshoot_pct = ((extreme - 1.) * 100.).max(0.);
    response.rise_s = ten.zip(ninety).map(|(a, b)| b - a);
    response.settle_s = (last_outside < duration_s - 0.05).then_some(last_outside);
    response.steady_error_deg = (target - theta).to_degrees();
    response.saturated_fraction = saturated as f64 / steps.max(1) as f64;
    Ok(response)
}

/// Tuning objective: ITAE plus penalties for overshoot above
/// `max_overshoot_pct` and for the remaining error.
pub fn tuning_cost(response: &StepResponse, max_overshoot_pct: f64) -> f64 {
    response.itae
        + 0.05 * (response.overshoot_pct - max_overshoot_pct).max(0.)
        + 0.05 * response.steady_error_deg.abs()
}

/// Searches gains minimizing [`tuning_cost`], starting from `initial`: random
/// log-uniform samples, then refinement around the best. The result is never
/// worse than `initial`. Deterministic.
pub fn autotune(
    plant: &Plant,
    initial: &Gains,
    start_deg: f64,
    target_deg: f64,
    duration_s: f64,
    max_overshoot_pct: f64,
    budget: usize,
) -> Result<(Gains, StepResponse), Error> {
    let scale = plant.max_torque_nm;
    let from = |v: [f64; 3]| Gains {
        kp: scale * 10f64.powf(v[0]),
        ki: if v[1] < -2.9 {
            0.
        } else {
            scale * 10f64.powf(v[1])
        },
        kd: scale * 10f64.powf(v[2]),
    };
    let ranges = [[-1., 2.5], [-3., 1.5], [-3.5, 0.]];
    let to = |g: &Gains| -> [f64; 3] {
        let log = |x: f64, lo: f64| if x > 0. { (x / scale).log10() } else { lo };
        std::array::from_fn(|i| {
            let x = [g.kp, g.ki, g.kd][i];
            log(x, ranges[i][0]).clamp(ranges[i][0], ranges[i][1])
        })
    };
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let first = step(plant, initial, start_deg, target_deg, duration_s)?;
    let mut best = (
        to(initial),
        tuning_cost(&first, max_overshoot_pct),
        *initial,
        first,
    );
    for k in 0..budget.max(4) {
        let v: [f64; 3] = if k >= budget / 2 {
            std::array::from_fn(|i| {
                (best.0[i] + 0.3 * (next() - 0.5)).clamp(ranges[i][0], ranges[i][1])
            })
        } else {
            std::array::from_fn(|i| ranges[i][0] + next() * (ranges[i][1] - ranges[i][0]))
        };
        let gains = from(v);
        let response = step(plant, &gains, start_deg, target_deg, duration_s)?;
        let c = tuning_cost(&response, max_overshoot_pct);
        if c < best.1 {
            best = (v, c, gains, response);
        }
    }
    Ok((best.2, best.3))
}
