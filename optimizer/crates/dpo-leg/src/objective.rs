//! What the tuning aims for. Every candidate is assessed (gait simulation,
//! whole-robot balance and, when asked, a rough-terrain replay) and scored:
//! hard violations (reach, joint limits, μ window, servo travel, assembly)
//! dominate, then each selected objective adds its term × its priority weight.
use serde::{Deserialize, Serialize};

use crate::gait::{mode_info, trajectory, GaitSpec, Mode};
use crate::model::Design;
use crate::sim::{simulate, Limits, ServoSpec, SimReport};
use crate::stability::{stability, Environment, StabilityReport};

/// Priority weights; 0 turns an objective off. Very high = 10, high = 3,
/// medium = 1, low = 0.3 (the UI's priority choices).
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Objectives {
    /// Robot stays balanced (support polygon) and no servo stalls under load.
    pub avoid_falling: f64,
    /// Hip / knee servo torque and speed within the servo line × safety factor.
    pub servo_torque: f64,
    /// Printed links and pins within their allowables × structural SF.
    pub structure: f64,
    /// Feet land on stones / in holes (± stone height, 1.25× impact) and clear them.
    pub rough_terrain: f64,
    /// Lower average servo power.
    pub power: f64,
    /// Faster walking (stride ÷ stance time).
    pub speed: f64,
    /// Lighter legs (and robot).
    pub weight: f64,
}

impl Default for Objectives {
    fn default() -> Self {
        Objectives {
            avoid_falling: 10.0,
            servo_torque: 10.0,
            structure: 10.0,
            rough_terrain: 3.0,
            power: 3.0,
            speed: 1.0,
            weight: 1.0,
        }
    }
}

/// Reserve the optimizer aims for on every margin (10 %).
pub const TARGET: f64 = 1.1;
/// Impact factor for feet landing on uneven ground.
pub const ROUGH_IMPACT: f64 = 1.25;
/// Foot clearance wanted over a stone at mid-swing (mm).
pub const STONE_CLEARANCE_MM: f64 = 5.0;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoughReport {
    pub stone_mm: f64,
    /// Weakest servo / link / pin margin with the foot on a stone or in a hole.
    pub min_margin: f64,
    /// Reach / joint / μ / travel violations of both replays (mean per sample).
    pub violations: f64,
    /// Swing height above the stone (walk / run only), mm.
    pub step_clearance_mm: Option<f64>,
    pub passed: bool,
}

/// One candidate's simulation, balance and (optionally) rough-terrain results.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Assessment {
    pub report: SimReport,
    pub stability: StabilityReport,
    pub rough: Option<RoughReport>,
}

/// Everything about a run that is not the leg itself.
pub struct Case<'a> {
    pub limits: &'a Limits,
    pub servo: &'a ServoSpec,
    pub env: &'a Environment,
    pub mode: Mode,
    pub samples: usize,
}

/// Values of the inputs as given, used to normalise power, speed and weight.
#[derive(Clone, Copy, Debug)]
pub struct Baseline {
    pub power_w: f64,
    pub speed_mm_s: f64,
    pub link_mass_g: f64,
}

impl Baseline {
    pub fn of(a: &Assessment) -> Baseline {
        Baseline {
            power_w: a.report.avg_power_w,
            speed_mm_s: a.report.speed_mm_s,
            link_mass_g: a.report.link_mass_g,
        }
    }
}

fn worst(r: &SimReport) -> f64 {
    r.min_hip_margin
        .min(r.min_knee_margin)
        .min(r.min_link_margin)
        .min(r.min_pin_margin)
}

fn rough(c: &Case, d: &Design, g: &GaitSpec) -> RoughReport {
    let stone = c.env.stone_mm.max(0.0);
    let shifted = |dz: f64| {
        let mut g = g.clone();
        g.load_scale *= ROUGH_IMPACT;
        match c.mode {
            Mode::Walk | Mode::Run => g.walk_height_mm += dz,
            Mode::Stand | Mode::Down => {
                g.tall_height_mm += dz;
                g.crouch_height_mm += dz;
            }
        }
        simulate(d, &g, c.limits, c.servo, c.mode, c.samples)
    };
    // Foot on a stone: the hip sits closer to it (leg shorter); in a hole: longer.
    let on_stone = shifted(-stone);
    let in_hole = shifted(stone);
    let min_margin = worst(&on_stone).min(worst(&in_hole));
    // Mean per sample, so the term does not grow with the sample count.
    let n = (on_stone.samples.len() + in_hole.samples.len()).max(1) as f64;
    let violations = (on_stone.violations.total() + in_hole.violations.total()) / n;
    let info = mode_info(c.mode);
    let step_clearance_mm = (info.duty < 1.0).then_some(g.step_height_mm * info.step_scale - stone);
    let passed = violations < 1e-6
        && min_margin >= 1.0
        && step_clearance_mm.is_none_or(|s| s >= STONE_CLEARANCE_MM);
    RoughReport {
        stone_mm: stone,
        min_margin,
        violations,
        step_clearance_mm,
        passed,
    }
}

pub fn assess(c: &Case, d: &Design, g: &GaitSpec, with_rough: bool) -> Assessment {
    let report = simulate(d, g, c.limits, c.servo, c.mode, c.samples);
    let (traj, _) = trajectory(c.mode, g, c.samples);
    Assessment {
        report,
        stability: stability(c.mode, &traj, c.env),
        rough: with_rough.then(|| rough(c, d, g)),
    }
}

/// Lower is better. Ratio terms (power, speed, weight) are 1 at the baseline.
pub fn score(a: &Assessment, base: &Baseline, obj: &Objectives, c: &Case) -> f64 {
    let r = &a.report;
    let short = |m: f64| (TARGET - m).max(0.0).powi(2);
    let ratio = |v: f64, b: f64| if b > 1e-9 { v / b } else { 1.0 };
    let viol = r.violations.total();
    let mut j = viol + if viol > 1e-6 { 100.0 } else { 0.0 };
    j += obj.servo_torque
        * (short(r.min_hip_margin)
            + short(r.min_knee_margin)
            + 0.1 * r.peak_hip_kg_cm.max(r.peak_knee_kg_cm) / c.servo.stall_kg_cm.max(1e-9));
    j += obj.structure * (short(r.min_link_margin) + short(r.min_pin_margin));
    // A stalled servo drops the body even when the feet are well placed.
    let stall =
        (1.0 - r.min_hip_margin).max(0.0).powi(2) + (1.0 - r.min_knee_margin).max(0.0).powi(2);
    j += obj.avoid_falling
        * (a.stability.shortfall(c.env.stability_target_mm).powi(2) + 4.0 * stall);
    if let Some(rough) = &a.rough {
        let stone = rough.stone_mm.max(1.0);
        let clear = rough
            .step_clearance_mm
            .map_or(0.0, |s| ((STONE_CLEARANCE_MM - s) / stone).max(0.0).powi(2));
        j += obj.rough_terrain * (rough.violations + short(rough.min_margin) + clear);
    }
    j += 0.2 * obj.power * ratio(r.avg_power_w, base.power_w);
    if base.speed_mm_s > 1e-9 && r.speed_mm_s > 1e-9 {
        j += 0.2 * obj.speed * base.speed_mm_s / r.speed_mm_s;
    }
    j += 0.2 * obj.weight * ratio(r.link_mass_g, base.link_mass_g);
    j
}
