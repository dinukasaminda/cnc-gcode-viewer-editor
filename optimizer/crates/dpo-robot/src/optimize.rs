//! Gait optimization: fastest walk that satisfies the constraints.
//!
//! Seeded random sampling within bounds, then a (1+1) evolution strategy with
//! one-fifth-rule step adaptation around the best gait. Feasible gaits rank by
//! speed; infeasible ones by their normalized violation, so the search first
//! finds a feasible gait and then speeds it up. Deterministic for a seed.
use crate::collision::Collider;
use crate::gait::{simulate_with, Constraints, GaitKind, GaitParams, GaitReport};
use crate::model::RobotModel;
use crate::Error;

/// Samples per simulated cycle during the search.
const SEARCH_STEPS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub period_s: [f64; 2],
    pub step_length_mm: [f64; 2],
    pub step_height_mm: [f64; 2],
    pub stance_knee_deg: [f64; 2],
    pub duty: [f64; 2],
    pub sway_mm: [f64; 2],
    pub sway_phase_deg: [f64; 2],
}

const PARAMS: usize = 7;

impl Bounds {
    pub fn for_kind(kind: GaitKind) -> Self {
        Self {
            period_s: [0.6, 3.],
            step_length_mm: [5., 90.],
            step_height_mm: [3., 40.],
            stance_knee_deg: [10., 75.],
            duty: match kind {
                GaitKind::Crawl => [0.6, 0.92],
                GaitKind::Trot => [0.5, 0.75],
            },
            sway_mm: [0., 40.],
            sway_phase_deg: [0., 360.],
        }
    }

    fn ranges(&self) -> [[f64; 2]; PARAMS] {
        [
            self.period_s,
            self.step_length_mm,
            self.step_height_mm,
            self.stance_knee_deg,
            self.duty,
            self.sway_mm,
            self.sway_phase_deg,
        ]
    }
}

fn to_vec(p: &GaitParams) -> [f64; PARAMS] {
    [
        p.period_s,
        p.step_length_mm,
        p.step_height_mm,
        p.stance_knee_deg,
        p.duty,
        p.sway_mm,
        p.sway_phase_deg,
    ]
}

fn from_vec(kind: GaitKind, v: [f64; PARAMS]) -> GaitParams {
    GaitParams {
        kind,
        period_s: v[0],
        step_length_mm: v[1],
        step_height_mm: v[2],
        stance_knee_deg: v[3],
        duty: v[4],
        sway_mm: v[5],
        sway_phase_deg: v[6],
    }
}

/// Higher is better: speed when feasible, otherwise minus the violation.
pub fn fitness(report: &GaitReport) -> f64 {
    if report.feasible() {
        report.speed_mm_s
    } else {
        -1000. * report.violation
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn normal(&mut self) -> f64 {
        let (u, v) = (self.next().max(1e-12), self.next());
        (-2. * u.ln()).sqrt() * (2. * std::f64::consts::PI * v).cos()
    }
}

#[derive(Clone, Debug)]
pub struct Optimized {
    pub baseline: GaitReport,
    pub best: GaitReport,
    pub evaluations: usize,
    /// Best fitness after each evaluation.
    pub history: Vec<f64>,
}

/// Searches gaits of `start.kind` within `bounds` for `budget` evaluations.
pub fn optimize(
    model: &RobotModel,
    start: &GaitParams,
    bounds: &Bounds,
    constraints: &Constraints,
    budget: usize,
    seed: u64,
    proceed: impl FnMut(usize, usize) -> bool,
) -> Result<Optimized, Error> {
    let search = Search {
        bounds,
        constraints,
        budget,
        seed,
        collider: None,
    };
    optimize_with(model, start, &search, proceed)
}

/// Search settings; `collider` refines collisions with link meshes.
pub struct Search<'a> {
    pub bounds: &'a Bounds,
    pub constraints: &'a Constraints,
    pub budget: usize,
    pub seed: u64,
    pub collider: Option<&'a Collider>,
}

/// As [`optimize`], with all settings in `search`.
pub fn optimize_with(
    model: &RobotModel,
    start: &GaitParams,
    search: &Search,
    mut proceed: impl FnMut(usize, usize) -> bool,
) -> Result<Optimized, Error> {
    let Search {
        bounds,
        constraints,
        budget,
        seed,
        collider,
    } = *search;
    if !(2..=5000).contains(&budget) {
        return Err(Error::Invalid(
            "optimization budget must be 2–5000 evaluations".into(),
        ));
    }
    let ranges = bounds.ranges();
    let clamp = |v: [f64; PARAMS]| -> [f64; PARAMS] {
        std::array::from_fn(|i| v[i].clamp(ranges[i][0], ranges[i][1]))
    };
    let evaluate = |v: [f64; PARAMS]| {
        simulate_with(
            model,
            &from_vec(start.kind, v),
            constraints,
            SEARCH_STEPS,
            collider,
        )
    };
    let baseline = simulate_with(model, start, constraints, SEARCH_STEPS, collider)?;
    let mut best_v = clamp(to_vec(start));
    let mut best = evaluate(best_v)?;
    let mut history = vec![fitness(&best)];
    let mut rng = Rng(seed.max(1) ^ 0x9e37_79b9_7f4a_7c15);
    let sampling = budget / 2;
    let mut step = 0.15;
    let mut accepted = 0usize;
    for evaluation in 1..budget {
        if !proceed(evaluation, budget) {
            return Err(Error::Cancelled);
        }
        let candidate = if evaluation < sampling {
            std::array::from_fn(|i| ranges[i][0] + rng.next() * (ranges[i][1] - ranges[i][0]))
        } else {
            clamp(std::array::from_fn(|i| {
                best_v[i] + step * (ranges[i][1] - ranges[i][0]) * rng.normal()
            }))
        };
        let report = evaluate(candidate)?;
        let better = fitness(&report) > fitness(&best);
        if better {
            best = report;
            best_v = candidate;
            accepted += 1;
        }
        if evaluation >= sampling && (evaluation - sampling) % 10 == 9 {
            // One-fifth rule: widen when more than a fifth of mutations succeed.
            step = if accepted > 2 {
                (step * 1.5).min(0.5)
            } else {
                (step / 1.5).max(0.005)
            };
            accepted = 0;
        }
        history.push(fitness(&best));
    }
    // Report the winner at the same resolution as the baseline.
    let best = simulate_with(model, &best.params, constraints, SEARCH_STEPS, collider)?;
    Ok(Optimized {
        baseline,
        best,
        evaluations: budget,
        history,
    })
}
