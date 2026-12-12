//! Whole-robot balance for the simulated mode: all four legs replay the same
//! foot path with the mode's phase leads (crawl, trot, stand, down) and the
//! centre of mass is checked against the feet on the ground (top view).
//!
//! With three or more feet down this is the static stability margin: the
//! distance from the centre of mass to the nearest edge of the support polygon
//! (negative = outside, the robot tips). A trot has only a diagonal pair down,
//! so it balances dynamically; there the check is how far the centre of mass
//! sits off the diagonal support line. Flight phases (run) are skipped.
use serde::{Deserialize, Serialize};

use crate::gait::{leg_phases, Mode, Sample};

/// Robot body layout and terrain used by the objectives (mm).
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Environment {
    /// Hip pitch axes front ↔ rear (X) and left ↔ right leg planes (Y).
    pub body_length_mm: f64,
    pub body_width_mm: f64,
    /// Centre of mass ahead of the body centre (+X).
    pub com_offset_x_mm: f64,
    /// Body sway toward the support centroid while feet swing (0 = rigid body,
    /// 1 = centre of mass over the centroid); a crawl normally sways.
    pub sway: f64,
    /// Stability margin the optimizer aims for.
    pub stability_target_mm: f64,
    /// Stone / hole height for the dirt and small stones check.
    pub stone_mm: f64,
}

impl Default for Environment {
    fn default() -> Self {
        Environment {
            body_length_mm: 200.0,
            body_width_mm: 120.0,
            com_offset_x_mm: 0.0,
            sway: 0.5,
            stability_target_mm: 15.0,
            stone_mm: 15.0,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StabilityReport {
    /// Smallest static margin over samples with ≥ 3 feet down (mm); None if never.
    pub static_margin_mm: Option<f64>,
    /// Largest centre-of-mass offset from a diagonal support line (trot, mm).
    pub diagonal_offset_mm: Option<f64>,
    /// Share of the cycle with no foot on the ground.
    pub flight_fraction: f64,
    /// Fewest feet on the ground at any sample.
    pub min_feet: usize,
}

impl StabilityReport {
    /// Shortfall against the target (0 = balanced), normalised by the target.
    pub fn shortfall(&self, target_mm: f64) -> f64 {
        let t = target_mm.max(1.0);
        let stat = self
            .static_margin_mm
            .map_or(0.0, |m| ((t - m) / t).max(0.0));
        let diag = self
            .diagonal_offset_mm
            .map_or(0.0, |o| ((o - t) / t).max(0.0));
        stat + diag
    }

    pub fn passed(&self) -> bool {
        self.static_margin_mm.is_none_or(|m| m > 0.0)
    }
}

type P = [f64; 2];

fn cross(o: P, a: P, b: P) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// Convex hull, counter-clockwise (monotone chain).
fn hull(mut pts: Vec<P>) -> Vec<P> {
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let mut lower: Vec<P> = Vec::new();
    for &p in &pts {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<P> = Vec::new();
    for &p in pts.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Signed distance from `c` to the polygon edges (positive inside a CCW hull).
fn margin(poly: &[P], c: P) -> f64 {
    let n = poly.len();
    (0..n)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
            cross(a, b, c) / l
        })
        .fold(f64::INFINITY, f64::min)
}

fn line_offset(a: P, b: P, c: P) -> f64 {
    let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
    (cross(a, b, c) / l).abs()
}

/// Balance over one cycle of the leg's foot path `traj` (hip frame, X forward).
pub fn stability(mode: Mode, traj: &[Sample], env: &Environment) -> StabilityReport {
    let n = traj.len();
    let phases = leg_phases(mode);
    let (hx, hy) = (env.body_length_mm / 2.0, env.body_width_mm / 2.0);
    // LF, RF, LH, RH hips (top view, Y left).
    let hips: [P; 4] = [[hx, hy], [hx, -hy], [-hx, hy], [-hx, -hy]];
    let sway = env.sway.clamp(0.0, 1.0);
    let mut stat: Option<f64> = None;
    let mut diag: Option<f64> = None;
    let mut flight = 0usize;
    let mut min_feet = 4;
    for i in 0..n {
        let feet: Vec<P> = hips
            .iter()
            .zip(phases)
            .filter_map(|(h, ph)| {
                let s = &traj[(i + (ph * n as f64).round() as usize) % n.max(1)];
                s.stance.then_some([h[0] + s.foot[0], h[1]])
            })
            .collect();
        min_feet = min_feet.min(feet.len());
        let centre = if feet.is_empty() {
            [0.0, 0.0]
        } else {
            let k = feet.len() as f64;
            [
                feet.iter().map(|f| f[0]).sum::<f64>() / k,
                feet.iter().map(|f| f[1]).sum::<f64>() / k,
            ]
        };
        // Sideways only: the body leans away from the swinging foot.
        let com = [env.com_offset_x_mm, sway * centre[1]];
        match feet.len() {
            0 => flight += 1,
            1 | 2 => {
                // One foot: distance to it; two feet: distance to their line.
                let o = match feet[..] {
                    [a, b] => line_offset(a, b, com),
                    _ => (feet[0][0] - com[0]).hypot(feet[0][1] - com[1]),
                };
                diag = Some(diag.map_or(o, |d: f64| d.max(o)));
            }
            _ => {
                let m = margin(&hull(feet), com);
                stat = Some(stat.map_or(m, |s: f64| s.min(m)));
            }
        }
    }
    StabilityReport {
        static_margin_mm: stat,
        diagonal_offset_mm: diag,
        flight_fraction: flight as f64 / n.max(1) as f64,
        min_feet,
    }
}
