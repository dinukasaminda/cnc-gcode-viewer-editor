//! Fitting a keyframe motion to the robot: the largest safe amplitude, then the
//! timing its servos can follow.
//!
//! Amplitude scales every keyframe angle toward the zero pose; the largest
//! scale (bisection, 1/4096 resolution) that keeps the robot standing, within
//! torque ratings and limits and free of collisions is kept. In this
//! quasi-static model timing changes only joint speeds, so the time scale
//! follows directly from the peak speed over each rating (times a margin).
//! Faster playback would add inertial loads this model does not include.
use crate::collision::Collider;
use crate::gait::Constraints;
use crate::model::RobotModel;
use crate::motion::{simulate_motion_with, Keyframe, Motion, MotionReport};
use crate::Error;

const BISECTIONS: usize = 12;

/// Every keyframe angle multiplied by `factor`.
pub fn scale_amplitude(motion: &Motion, factor: f64) -> Motion {
    map_keyframes(motion, |k| Keyframe {
        time_s: k.time_s,
        angles_deg: k
            .angles_deg
            .iter()
            .map(|(n, a)| (n.clone(), a * factor))
            .collect(),
    })
}

/// Every keyframe time multiplied by `scale` (> 1 is slower).
pub fn retime(motion: &Motion, scale: f64) -> Motion {
    map_keyframes(motion, |k| Keyframe {
        time_s: k.time_s * scale,
        angles_deg: k.angles_deg.clone(),
    })
}

fn map_keyframes(motion: &Motion, f: impl Fn(&Keyframe) -> Keyframe) -> Motion {
    Motion {
        name: motion.name.clone(),
        keyframes: motion.keyframes.iter().map(f).collect(),
    }
}

/// The first pose problem in `report` (ignoring joint speed), if any.
fn pose_problem(
    model: &RobotModel,
    report: &MotionReport,
    constraints: &Constraints,
) -> Option<String> {
    if report.fell {
        return Some("the robot falls over".into());
    }
    if report.min_margin_mm < constraints.min_margin_mm {
        return Some(format!(
            "stability margin ({:.1} mm below {:.1} mm)",
            report.min_margin_mm, constraints.min_margin_mm
        ));
    }
    if let Some((a, b)) = report.colliding_pairs.first() {
        return Some(format!("collision {a}–{b}"));
    }
    if report.limit_excess_deg > 0. {
        return Some("joint limits".into());
    }
    model
        .joints
        .iter()
        .zip(&report.peak_torque_nm)
        .find(|(j, t)| *t * constraints.torque_safety > j.max_torque_nm)
        .map(|(j, _)| format!("{} torque", j.name))
}

#[derive(Clone, Debug)]
pub struct Fit {
    /// Kept fraction of the keyframe angles (1 = unchanged).
    pub amplitude: f64,
    /// Applied time scale (> 1 is slower).
    pub time_scale: f64,
    pub motion: Motion,
    pub report: MotionReport,
    /// What limited the amplitude and the timing, if anything.
    pub amplitude_limit: Option<String>,
    pub timing_limit: Option<String>,
}

/// Fits `motion`: largest safe amplitude, then slows it (never speeds it up
/// below `min_time_scale`) until every joint stays within its rated speed
/// divided by `speed_margin`.
pub fn fit_motion(
    model: &RobotModel,
    motion: &Motion,
    constraints: &Constraints,
    steps: usize,
    collider: Option<&Collider>,
    speed_margin: f64,
    min_time_scale: f64,
) -> Result<Fit, Error> {
    let valid = speed_margin.is_finite()
        && (1.0..=5.).contains(&speed_margin)
        && min_time_scale.is_finite()
        && (0.1..=10.).contains(&min_time_scale);
    if !valid {
        return Err(Error::Invalid(
            "speed margin must be 1–5 and the minimum time scale 0.1–10".into(),
        ));
    }
    let run = |m: &Motion| simulate_motion_with(model, m, constraints, steps, collider);
    let full = run(motion)?;
    let (amplitude, amplitude_limit) = match pose_problem(model, &full, constraints) {
        None => (1., None),
        Some(problem) => {
            let rest = run(&scale_amplitude(motion, 0.))?;
            if let Some(at_rest) = pose_problem(model, &rest, constraints) {
                return Err(Error::Invalid(format!(
                    "the robot is not feasible even at rest: {at_rest}"
                )));
            }
            let (mut lo, mut hi) = (0., 1.);
            for _ in 0..BISECTIONS {
                let mid = (lo + hi) / 2.;
                if pose_problem(model, &run(&scale_amplitude(motion, mid))?, constraints).is_none()
                {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            (lo, Some(problem))
        }
    };
    let scaled = scale_amplitude(motion, amplitude);
    let at_scale = run(&scaled)?;
    let (ratio, joint) = model
        .joints
        .iter()
        .zip(&at_scale.peak_speed_dps)
        .map(|(j, s)| (s * speed_margin / j.max_speed_dps, j.name.as_str()))
        .fold((0., ""), |best, x| if x.0 > best.0 { x } else { best });
    let time_scale = ratio.max(min_time_scale);
    let timing_limit = (ratio > min_time_scale).then(|| format!("{joint} speed"));
    let fitted = retime(&scaled, time_scale);
    let report = run(&fitted)?;
    Ok(Fit {
        amplitude,
        time_scale,
        motion: Motion {
            name: format!("{} (fitted)", motion.name),
            keyframes: fitted.keyframes,
        },
        report,
        amplitude_limit,
        timing_limit,
    })
}
