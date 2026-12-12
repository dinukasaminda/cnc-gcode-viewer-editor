//! Foot trajectories (hip frame, mm) and foot reactions for each simulated mode.
use serde::{Deserialize, Serialize};

/// What the robot is doing while the leg is simulated.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Crawl / walk: duty 0.75 (three feet down), cycloid swing.
    Walk,
    /// Trot / run: duty 0.4, longer and faster stride, higher foot force.
    Run,
    /// Stand: all four feet down at tall height with a slow weight shift.
    Stand,
    /// Down: lie down to the crouch and stand back up (all four feet down).
    Down,
}

/// Gait targets taken from the leg requirements.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GaitSpec {
    pub mass_kg: f64,
    pub tall_height_mm: f64,
    pub walk_height_mm: f64,
    pub crouch_height_mm: f64,
    pub crouch_x_mm: f64,
    pub stride_mm: f64,
    pub stride_center_mm: f64,
    pub step_height_mm: f64,
    pub swing_time_s: f64,
    /// Foot reaction multiplier (1 = level ground; rough terrain uses an impact factor).
    #[serde(default = "unit_scale")]
    pub load_scale: f64,
}

fn unit_scale() -> f64 {
    1.0
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub t: f64,
    pub foot: [f64; 2],
    pub stance: bool,
    /// Upward foot reaction (kgf).
    pub load_kgf: f64,
}

/// Mode presets shown in the UI.
pub struct ModeInfo {
    pub duty: f64,
    pub stride_scale: f64,
    pub swing_scale: f64,
    pub step_scale: f64,
}

pub fn mode_info(mode: Mode) -> ModeInfo {
    match mode {
        Mode::Walk => ModeInfo {
            duty: 0.75,
            stride_scale: 1.0,
            swing_scale: 1.0,
            step_scale: 1.0,
        },
        Mode::Run => ModeInfo {
            duty: 0.4,
            stride_scale: 1.4,
            swing_scale: 0.7,
            step_scale: 1.3,
        },
        Mode::Stand | Mode::Down => ModeInfo {
            duty: 1.0,
            stride_scale: 0.0,
            swing_scale: 1.0,
            step_scale: 0.0,
        },
    }
}

const TAU: f64 = std::f64::consts::TAU;
const PI: f64 = std::f64::consts::PI;
const G_MM_S2: f64 = 9806.65;

/// Phase lead of each leg in the order LF, RF, LH, RH. Crawl uses the lateral
/// sequence LH → LF → RH → RF (one foot up at a time; the statically most
/// stable crawl), trot moves diagonal pairs, stand / down keep all feet together.
pub fn leg_phases(mode: Mode) -> [f64; 4] {
    match mode {
        Mode::Walk => [0.5, 0.0, 0.75, 0.25],
        Mode::Run => [0.0, 0.5, 0.5, 0.0],
        Mode::Stand | Mode::Down => [0.0; 4],
    }
}

/// Body speed over the ground (mm/s): stride ÷ stance time; 0 when not walking.
pub fn speed_mm_s(mode: Mode, g: &GaitSpec) -> f64 {
    let info = mode_info(mode);
    if info.duty >= 1.0 {
        return 0.0;
    }
    let t_sw = (g.swing_time_s * info.swing_scale).max(0.02);
    let stance = t_sw * info.duty / (1.0 - info.duty);
    g.stride_mm * info.stride_scale / stance
}

/// One cycle of foot positions and reactions; the cycle wraps (last → first).
pub fn trajectory(mode: Mode, g: &GaitSpec, samples: usize) -> (Vec<Sample>, f64) {
    let (mut out, dt) = level_trajectory(mode, g, samples);
    if (g.load_scale - 1.0).abs() > 1e-12 {
        for s in &mut out {
            s.load_kgf *= g.load_scale;
        }
    }
    (out, dt)
}

fn level_trajectory(mode: Mode, g: &GaitSpec, samples: usize) -> (Vec<Sample>, f64) {
    let n = samples.max(24);
    let m = g.mass_kg.max(0.01);
    match mode {
        Mode::Walk | Mode::Run => {
            let info = mode_info(mode);
            let stride = g.stride_mm * info.stride_scale;
            let step = g.step_height_mm * info.step_scale;
            let t_sw = (g.swing_time_s * info.swing_scale).max(0.02);
            let beta = info.duty;
            let cycle = t_sw / (1.0 - beta);
            let dt = cycle / n as f64;
            // Half-sine stance force: ∫F dt over the stance = m·g/4 per cycle per leg.
            let f_peak = PI / 2.0 * m / (4.0 * beta);
            let h = g.walk_height_mm;
            let c = g.stride_center_mm;
            let out = (0..n)
                .map(|i| {
                    // Phase from the index (not t / cycle) so the stance count is exact.
                    let p = i as f64 / n as f64;
                    let t = p * cycle;
                    if p < beta {
                        let s = p / beta;
                        Sample {
                            t,
                            foot: [c + stride / 2.0 - stride * s, -h],
                            stance: true,
                            load_kgf: f_peak * (PI * s).sin(),
                        }
                    } else {
                        let u = (p - beta) / (1.0 - beta);
                        let x = c - stride / 2.0 + stride * (u - (TAU * u).sin() / TAU);
                        let z = -h + step * (1.0 - (TAU * u).cos()) / 2.0;
                        Sample {
                            t,
                            foot: [x, z],
                            stance: false,
                            load_kgf: 0.0,
                        }
                    }
                })
                .collect();
            (out, dt)
        }
        Mode::Stand => {
            let period = 2.0;
            let dt = period / n as f64;
            let sway = (0.1 * g.stride_mm).clamp(5.0, 20.0);
            let out = (0..n)
                .map(|i| {
                    let t = i as f64 * dt;
                    let w = (TAU * t / period).sin();
                    // Weight shifts onto this leg by up to +25 % while the body sways.
                    Sample {
                        t,
                        foot: [sway * w, -g.tall_height_mm],
                        stance: true,
                        load_kgf: m / 4.0 * (1.0 + 0.25 * w),
                    }
                })
                .collect();
            (out, dt)
        }
        Mode::Down => {
            // Tall → crouch → tall over 3 s with a cosine blend (smooth start/stop).
            let period = 3.0;
            let dt = period / n as f64;
            let dz = g.tall_height_mm - g.crouch_height_mm;
            let out = (0..n)
                .map(|i| {
                    let t = i as f64 * dt;
                    let s = (1.0 - (TAU * t / period).cos()) / 2.0;
                    // Body vertical acceleration of the hip (mm/s²): z_hip = −(tall − s·dz).
                    let acc = -dz * (TAU / period).powi(2) / 2.0 * (TAU * t / period).cos();
                    let load = m / 4.0 * (1.0 + acc / G_MM_S2).max(0.0);
                    Sample {
                        t,
                        foot: [g.crouch_x_mm * s, -(g.tall_height_mm - dz * s)],
                        stance: true,
                        load_kgf: load,
                    }
                })
                .collect();
            (out, dt)
        }
    }
}
