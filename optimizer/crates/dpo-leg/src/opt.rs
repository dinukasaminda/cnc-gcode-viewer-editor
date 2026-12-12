//! Input tuning: four derivative-free algorithms over the chosen inputs, all in
//! a normalised [0, 1]ⁿ box, stepped one generation / iteration at a time so the
//! caller can report progress and stop at any point.
use serde::{Deserialize, Serialize};

use crate::gait::{GaitSpec, Mode};
use crate::model::Design;
use crate::objective::{assess, score, Assessment, Baseline, Case, Objectives};
use crate::sim::{Limits, ServoSpec};
use crate::stability::Environment;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Algorithm {
    /// Differential evolution (rand/1/bin).
    De,
    /// Particle swarm (constriction coefficients).
    Pso,
    /// Simulated annealing (Gaussian moves, geometric cooling).
    Sa,
    /// Nelder–Mead simplex with restarts.
    Nm,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Variable {
    /// Input name as in the UI (`thighMm`, `walkHeightMm`, …).
    pub id: String,
    pub min: f64,
    pub max: f64,
    #[serde(default)]
    pub integer: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub design: Design,
    pub gait: GaitSpec,
    pub limits: Limits,
    pub servo: ServoSpec,
    pub mode: Mode,
    pub algorithm: Algorithm,
    pub variables: Vec<Variable>,
    /// Total design evaluations.
    pub budget: usize,
    pub seed: u64,
    /// Samples per gait cycle.
    #[serde(default = "default_samples")]
    pub samples: usize,
    /// Priority weight of each objective (0 = off).
    #[serde(default)]
    pub objectives: Objectives,
    /// Body layout and terrain for balance and rough ground.
    #[serde(default)]
    pub environment: Environment,
}

fn default_samples() -> usize {
    96
}

/// Bounds on one run (inputs, evaluations, samples per cycle).
pub const MAX_VARIABLES: usize = 20;
pub const MAX_BUDGET: usize = 50_000;
pub const MAX_SAMPLES: usize = 360;

pub(crate) struct Problem {
    req: Request,
    base: Design,
    base_gait: GaitSpec,
    baseline: Baseline,
}

impl Problem {
    fn new(req: Request) -> Self {
        let base = req.design.clone();
        let base_gait = req.gait.clone();
        let mut p = Problem {
            req,
            base,
            base_gait,
            baseline: Baseline {
                power_w: 0.0,
                speed_mm_s: 0.0,
                link_mass_g: 0.0,
            },
        };
        p.baseline = Baseline::of(&p.assess(&p.initial_values(), false));
        p
    }

    fn case(&self) -> Case<'_> {
        Case {
            limits: &self.req.limits,
            servo: &self.req.servo,
            env: &self.req.environment,
            mode: self.req.mode,
            samples: self.req.samples,
        }
    }

    fn dims(&self) -> usize {
        self.req.variables.len()
    }

    /// Real input values for a normalised point.
    fn values(&self, u: &[f64]) -> Vec<f64> {
        self.req
            .variables
            .iter()
            .zip(u)
            .map(|(v, &x)| {
                let val = v.min + (v.max - v.min) * x.clamp(0.0, 1.0);
                if v.integer {
                    val.round()
                } else {
                    val
                }
            })
            .collect()
    }

    fn normalise(&self, vals: &[f64]) -> Vec<f64> {
        self.req
            .variables
            .iter()
            .zip(vals)
            .map(|(v, &x)| {
                if v.max > v.min {
                    ((x - v.min) / (v.max - v.min)).clamp(0.0, 1.0)
                } else {
                    0.5
                }
            })
            .collect()
    }

    /// Current inputs (from the request) for each variable.
    fn initial_values(&self) -> Vec<f64> {
        self.req
            .variables
            .iter()
            .map(|v| read(&self.base, &self.base_gait, &v.id).unwrap_or((v.min + v.max) / 2.0))
            .collect()
    }

    /// Design and gait with the values applied; link masses scale with length × section.
    fn apply(&self, vals: &[f64]) -> (Design, GaitSpec) {
        let mut d = self.base.clone();
        let mut g = self.base_gait.clone();
        for (v, &x) in self.req.variables.iter().zip(vals) {
            write(&mut d, &mut g, &v.id, x);
        }
        let b = &self.base;
        let sec = (d.link_section_w_mm * d.link_section_h_mm)
            / (b.link_section_w_mm * b.link_section_h_mm).max(1e-9);
        d.thigh_mass_g = b.thigh_mass_g * sec * d.thigh_mm / b.thigh_mm.max(1e-9);
        d.shin_mass_g = b.shin_mass_g * sec * d.shin_mm / b.shin_mm.max(1e-9);
        // Four legs: the robot gets heavier or lighter with the links.
        let dm = d.thigh_mass_g + d.shin_mass_g - b.thigh_mass_g - b.shin_mass_g;
        g.mass_kg = (self.base_gait.mass_kg + 4.0 * dm / 1000.0).max(0.05);
        (d, g)
    }

    /// Simulation and balance; the rough-terrain replay only when asked.
    pub(crate) fn assess(&self, vals: &[f64], with_rough: bool) -> Assessment {
        let (d, g) = self.apply(vals);
        assess(&self.case(), &d, &g, with_rough)
    }

    fn cost(&self, u: &[f64]) -> f64 {
        let vals = self.values(u);
        let a = self.assess(&vals, self.req.objectives.rough_terrain > 0.0);
        score(&a, &self.baseline, &self.req.objectives, &self.case())
    }
}

fn read(d: &Design, g: &GaitSpec, id: &str) -> Option<f64> {
    Some(match id {
        "thighMm" => d.thigh_mm,
        "shinMm" => d.shin_mm,
        "crankMm" => d.crank_mm,
        "leverMm" => d.lever_mm,
        "couplerMm" => d.coupler_mm,
        "crankIndexDeg" => d.crank_index_deg,
        "kneeServoXMm" => d.knee_servo_x_mm,
        "kneeServoZMm" => d.knee_servo_z_mm,
        "servoPulleyTeeth" => d.servo_pulley_teeth,
        "kneePulleyTeeth" => d.knee_pulley_teeth,
        "linkSectionWMm" => d.link_section_w_mm,
        "linkSectionHMm" => d.link_section_h_mm,
        "pinDiameterMm" => d.pin_diameter_mm,
        "bellPivotMm" => d.bell.pivot_mm,
        "bellPivotOffsetMm" => d.bell.pivot_offset_mm,
        "bellInMm" => d.bell.in_mm,
        "bellOutMm" => d.bell.out_mm,
        "bellAngleDeg" => d.bell.angle_deg,
        "bellRod1Mm" => d.bell.rod1_mm,
        "bellRod2Mm" => d.bell.rod2_mm,
        "walkHeightMm" => g.walk_height_mm,
        "tallHeightMm" => g.tall_height_mm,
        "crouchHeightMm" => g.crouch_height_mm,
        "strideMm" => g.stride_mm,
        "strideCenterMm" => g.stride_center_mm,
        "stepHeightMm" => g.step_height_mm,
        "swingTimeS" => g.swing_time_s,
        _ => return None,
    })
}

fn write(d: &mut Design, g: &mut GaitSpec, id: &str, x: f64) {
    match id {
        "thighMm" => d.thigh_mm = x,
        "shinMm" => d.shin_mm = x,
        "crankMm" => d.crank_mm = x,
        "leverMm" => d.lever_mm = x,
        "couplerMm" => d.coupler_mm = x,
        "crankIndexDeg" => d.crank_index_deg = x,
        "kneeServoXMm" => d.knee_servo_x_mm = x,
        "kneeServoZMm" => d.knee_servo_z_mm = x,
        "servoPulleyTeeth" => d.servo_pulley_teeth = x,
        "kneePulleyTeeth" => d.knee_pulley_teeth = x,
        "linkSectionWMm" => d.link_section_w_mm = x,
        "linkSectionHMm" => d.link_section_h_mm = x,
        "pinDiameterMm" => d.pin_diameter_mm = x,
        "bellPivotMm" => d.bell.pivot_mm = x,
        "bellPivotOffsetMm" => d.bell.pivot_offset_mm = x,
        "bellInMm" => d.bell.in_mm = x,
        "bellOutMm" => d.bell.out_mm = x,
        "bellAngleDeg" => d.bell.angle_deg = x,
        "bellRod1Mm" => d.bell.rod1_mm = x,
        "bellRod2Mm" => d.bell.rod2_mm = x,
        "walkHeightMm" => g.walk_height_mm = x,
        "tallHeightMm" => g.tall_height_mm = x,
        "crouchHeightMm" => g.crouch_height_mm = x,
        "strideMm" => g.stride_mm = x,
        "strideCenterMm" => g.stride_center_mm = x,
        "stepHeightMm" => g.step_height_mm = x,
        "swingTimeS" => g.swing_time_s = x,
        _ => {}
    }
}

/// Small deterministic PRNG (xorshift64*).
pub(crate) struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn below(&mut self, n: usize) -> usize {
        (self.f() * n as f64) as usize % n.max(1)
    }
    fn gauss(&mut self) -> f64 {
        let u = self.f().max(1e-12);
        let v = self.f();
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
}

/// Shared bookkeeping for every algorithm.
struct Eval<'a> {
    problem: &'a Problem,
    evals: &'a mut usize,
    best_u: &'a mut Vec<f64>,
    best_j: &'a mut f64,
}

impl Eval<'_> {
    fn f(&mut self, u: &[f64]) -> f64 {
        *self.evals += 1;
        let j = self.problem.cost(u);
        if j < *self.best_j {
            *self.best_j = j;
            *self.best_u = u.to_vec();
        }
        j
    }
}

enum State {
    De {
        pop: Vec<Vec<f64>>,
        cost: Vec<f64>,
    },
    Pso {
        x: Vec<Vec<f64>>,
        v: Vec<Vec<f64>>,
        pb: Vec<Vec<f64>>,
        pbc: Vec<f64>,
    },
    Sa {
        cur: Vec<f64>,
        cur_j: f64,
        temp: f64,
        sigma: f64,
    },
    Nm {
        simplex: Vec<Vec<f64>>,
        cost: Vec<f64>,
    },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunProgress {
    pub evaluations: usize,
    pub budget: usize,
    pub iteration: usize,
    pub best_cost: f64,
    pub initial_cost: f64,
    /// Variable id → current best value.
    pub best: Vec<(String, f64)>,
    pub best_passed: bool,
    pub min_hip_margin: f64,
    pub min_knee_margin: f64,
    pub min_link_margin: f64,
    pub min_pin_margin: f64,
    /// Static stability margin of the best inputs (mm; None for a trot).
    pub stability_mm: Option<f64>,
    pub avg_power_w: f64,
    pub speed_mm_s: f64,
    pub link_mass_g: f64,
    /// (evaluations, best cost) after each step.
    pub history: Vec<(usize, f64)>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunResult {
    pub progress: RunProgress,
    /// Inputs as given and best inputs, each with the rough-terrain replay.
    pub initial: Assessment,
    pub optimized: Assessment,
    pub mode: Mode,
    pub algorithm: Algorithm,
    pub objectives: Objectives,
    pub initial_values: Vec<(String, f64)>,
    pub stopped: bool,
}

pub struct Run {
    problem: Problem,
    rng: Rng,
    state: State,
    evals: usize,
    iteration: usize,
    best_u: Vec<f64>,
    best_j: f64,
    initial_j: f64,
    history: Vec<(usize, f64)>,
    best_report: Option<Assessment>,
}

impl Run {
    /// Starts a run; the budget and cycle samples are bounded to keep runs short.
    pub fn new(mut req: Request) -> Result<Run, String> {
        if req.variables.is_empty() {
            return Err("choose at least one input to tune".into());
        }
        if req.variables.len() > MAX_VARIABLES {
            return Err(format!("tune at most {MAX_VARIABLES} inputs at once"));
        }
        for v in &req.variables {
            if !v.min.is_finite() || !v.max.is_finite() || v.max <= v.min {
                return Err(format!("{}: max must be above min", v.id));
            }
            if read(&req.design, &req.gait, &v.id).is_none() {
                return Err(format!("{}: not a tunable input", v.id));
            }
        }
        req.budget = req.budget.clamp(10, MAX_BUDGET);
        req.samples = req.samples.clamp(24, MAX_SAMPLES);
        let problem = Problem::new(req);
        let n = problem.dims();
        let mut rng = Rng::new(problem.req.seed);
        let init_vals = problem.initial_values();
        let u0 = problem.normalise(&init_vals);
        let mut evals = 0;
        let mut best_u = u0.clone();
        let mut best_j = f64::INFINITY;
        let initial_j;
        let state = {
            let mut e = Eval {
                problem: &problem,
                evals: &mut evals,
                best_u: &mut best_u,
                best_j: &mut best_j,
            };
            initial_j = e.f(&u0);
            let rand_point = |rng: &mut Rng| (0..n).map(|_| rng.f()).collect::<Vec<f64>>();
            match problem.req.algorithm {
                Algorithm::De => {
                    let np = (10 * n).clamp(20, 60);
                    let mut pop = vec![u0.clone()];
                    let mut cost = vec![initial_j];
                    while pop.len() < np {
                        let p = rand_point(&mut rng);
                        cost.push(e.f(&p));
                        pop.push(p);
                    }
                    State::De { pop, cost }
                }
                Algorithm::Pso => {
                    let np = 30;
                    let mut x = vec![u0.clone()];
                    let mut pbc = vec![initial_j];
                    while x.len() < np {
                        let p = rand_point(&mut rng);
                        pbc.push(e.f(&p));
                        x.push(p);
                    }
                    let v = (0..np)
                        .map(|_| (0..n).map(|_| (rng.f() - 0.5) * 0.2).collect())
                        .collect();
                    State::Pso {
                        pb: x.clone(),
                        x,
                        v,
                        pbc,
                    }
                }
                Algorithm::Sa => State::Sa {
                    cur: u0.clone(),
                    cur_j: initial_j,
                    temp: 1.0,
                    sigma: 0.2,
                },
                Algorithm::Nm => {
                    let mut simplex = vec![u0.clone()];
                    let mut cost = vec![initial_j];
                    for i in 0..n {
                        let mut p = u0.clone();
                        p[i] = if p[i] + 0.15 <= 1.0 {
                            p[i] + 0.15
                        } else {
                            p[i] - 0.15
                        };
                        cost.push(e.f(&p));
                        simplex.push(p);
                    }
                    State::Nm { simplex, cost }
                }
            }
        };
        let history = vec![(evals, best_j)];
        Ok(Run {
            problem,
            rng,
            state,
            evals,
            iteration: 0,
            best_u,
            best_j,
            initial_j,
            history,
            best_report: None,
        })
    }

    pub fn done(&self) -> bool {
        self.evals >= self.problem.req.budget
    }

    /// One generation / iteration. Returns true when the budget is used up.
    pub fn step(&mut self) -> bool {
        if self.done() {
            return true;
        }
        let n = self.problem.dims();
        let budget = self.problem.req.budget;
        let progress = (self.evals as f64 / budget.max(1) as f64).min(1.0);
        let rng = &mut self.rng;
        let mut e = Eval {
            problem: &self.problem,
            evals: &mut self.evals,
            best_u: &mut self.best_u,
            best_j: &mut self.best_j,
        };
        let clamp = |p: &mut Vec<f64>| p.iter_mut().for_each(|x| *x = x.clamp(0.0, 1.0));
        match &mut self.state {
            State::De { pop, cost } => {
                let np = pop.len();
                for i in 0..np {
                    let pick = |rng: &mut Rng, not: &[usize]| loop {
                        let k = rng.below(np);
                        if !not.contains(&k) {
                            break k;
                        }
                    };
                    let a = pick(rng, &[i]);
                    let b = pick(rng, &[i, a]);
                    let c = pick(rng, &[i, a, b]);
                    let jr = rng.below(n);
                    let mut trial = pop[i].clone();
                    for j in 0..n {
                        if j == jr || rng.f() < 0.9 {
                            trial[j] = pop[a][j] + 0.6 * (pop[b][j] - pop[c][j]);
                            // Bounce back inside the box instead of sticking to the wall.
                            if trial[j] < 0.0 {
                                trial[j] = pop[i][j] * rng.f();
                            } else if trial[j] > 1.0 {
                                trial[j] = pop[i][j] + (1.0 - pop[i][j]) * rng.f();
                            }
                        }
                    }
                    let tj = e.f(&trial);
                    if tj <= cost[i] {
                        pop[i] = trial;
                        cost[i] = tj;
                    }
                    if *e.evals >= budget {
                        break;
                    }
                }
            }
            State::Pso { x, v, pb, pbc } => {
                let gb = e.best_u.clone();
                let (w, c1, c2) = (0.7298, 1.4962, 1.4962);
                for i in 0..x.len() {
                    for j in 0..n {
                        v[i][j] = w * v[i][j]
                            + c1 * rng.f() * (pb[i][j] - x[i][j])
                            + c2 * rng.f() * (gb[j] - x[i][j]);
                        v[i][j] = v[i][j].clamp(-0.3, 0.3);
                        x[i][j] += v[i][j];
                        if !(0.0..=1.0).contains(&x[i][j]) {
                            x[i][j] = x[i][j].clamp(0.0, 1.0);
                            v[i][j] *= -0.5;
                        }
                    }
                    let j = e.f(&x[i]);
                    if j < pbc[i] {
                        pbc[i] = j;
                        pb[i] = x[i].clone();
                    }
                    if *e.evals >= budget {
                        break;
                    }
                }
            }
            State::Sa {
                cur,
                cur_j,
                temp,
                sigma,
            } => {
                // Cool from T = 1 to 1e-3 and shrink the step 0.2 → 0.01 over the budget.
                *temp = (1e-3_f64).powf(progress);
                *sigma = 0.2 * (0.05_f64).powf(progress);
                for _ in 0..20 {
                    let mut p: Vec<f64> = cur.iter().map(|&x| x + *sigma * rng.gauss()).collect();
                    clamp(&mut p);
                    let j = e.f(&p);
                    if j <= *cur_j || rng.f() < (-(j - *cur_j) / temp.max(1e-9)).exp() {
                        *cur = p;
                        *cur_j = j;
                    }
                    if *e.evals >= budget {
                        break;
                    }
                }
            }
            State::Nm { simplex, cost } => {
                let mut idx: Vec<usize> = (0..simplex.len()).collect();
                idx.sort_by(|&a, &b| cost[a].total_cmp(&cost[b]));
                let s: Vec<Vec<f64>> = idx.iter().map(|&i| simplex[i].clone()).collect();
                let c: Vec<f64> = idx.iter().map(|&i| cost[i]).collect();
                *simplex = s;
                *cost = c;
                let size: f64 = simplex[1..]
                    .iter()
                    .map(|p| {
                        p.iter()
                            .zip(&simplex[0])
                            .map(|(a, b)| (a - b).abs())
                            .fold(0.0, f64::max)
                    })
                    .fold(0.0, f64::max);
                if size < 1e-4 {
                    // Restart around the best point with a fresh simplex.
                    let best = simplex[0].clone();
                    for i in 1..simplex.len() {
                        let mut p = best.clone();
                        for x in p.iter_mut() {
                            *x += 0.1 * rng.gauss();
                        }
                        clamp(&mut p);
                        cost[i] = e.f(&p);
                        simplex[i] = p;
                    }
                } else {
                    let last = simplex.len() - 1;
                    let centroid: Vec<f64> = (0..n)
                        .map(|j| simplex[..last].iter().map(|p| p[j]).sum::<f64>() / last as f64)
                        .collect();
                    let along = |t: f64| -> Vec<f64> {
                        let mut p: Vec<f64> = (0..n)
                            .map(|j| centroid[j] + t * (simplex[last][j] - centroid[j]))
                            .collect();
                        p.iter_mut().for_each(|x| *x = x.clamp(0.0, 1.0));
                        p
                    };
                    let r = along(-1.0);
                    let jr = e.f(&r);
                    if jr < cost[0] {
                        let x = along(-2.0);
                        let jx = e.f(&x);
                        if jx < jr {
                            simplex[last] = x;
                            cost[last] = jx;
                        } else {
                            simplex[last] = r;
                            cost[last] = jr;
                        }
                    } else if jr < cost[last - 1] {
                        simplex[last] = r;
                        cost[last] = jr;
                    } else {
                        let k = if jr < cost[last] {
                            along(-0.5)
                        } else {
                            along(0.5)
                        };
                        let jk = e.f(&k);
                        if jk < cost[last].min(jr) {
                            simplex[last] = k;
                            cost[last] = jk;
                        } else {
                            // Shrink toward the best vertex.
                            for i in 1..simplex.len() {
                                let p: Vec<f64> = (0..n)
                                    .map(|j| simplex[0][j] + 0.5 * (simplex[i][j] - simplex[0][j]))
                                    .collect();
                                cost[i] = e.f(&p);
                                simplex[i] = p;
                            }
                        }
                    }
                }
            }
        }
        self.iteration += 1;
        self.best_report = None;
        self.history.push((self.evals, self.best_j));
        if self.history.len() > 400 {
            // Keep the curve light: drop every other point of the older half.
            let keep: Vec<(usize, f64)> = self
                .history
                .iter()
                .enumerate()
                .filter(|(i, _)| *i >= 200 || i % 2 == 0)
                .map(|(_, p)| *p)
                .collect();
            self.history = keep;
        }
        self.done()
    }

    fn named(&self, vals: &[f64]) -> Vec<(String, f64)> {
        self.problem
            .req
            .variables
            .iter()
            .zip(vals)
            .map(|(v, &x)| (v.id.clone(), x))
            .collect()
    }

    /// Assessment of the best inputs so far (cached until the next step).
    pub fn best_report(&mut self) -> &Assessment {
        if self.best_report.is_none() {
            let vals = self.problem.values(&self.best_u);
            self.best_report = Some(self.problem.assess(&vals, true));
        }
        self.best_report.as_ref().expect("set above")
    }

    pub fn progress(&mut self) -> RunProgress {
        let vals = self.problem.values(&self.best_u);
        let best = self.named(&vals);
        let a = self.best_report().clone();
        let r = &a.report;
        RunProgress {
            evaluations: self.evals,
            budget: self.problem.req.budget,
            iteration: self.iteration,
            best_cost: self.best_j,
            initial_cost: self.initial_j,
            best,
            best_passed: passed(&a),
            min_hip_margin: r.min_hip_margin,
            min_knee_margin: r.min_knee_margin,
            min_link_margin: r.min_link_margin,
            min_pin_margin: r.min_pin_margin,
            stability_mm: a.stability.static_margin_mm,
            avg_power_w: r.avg_power_w,
            speed_mm_s: r.speed_mm_s,
            link_mass_g: r.link_mass_g,
            history: self.history.clone(),
        }
    }

    pub fn result(&mut self, stopped: bool) -> RunResult {
        let initial_values = self.problem.initial_values();
        let initial = self.problem.assess(&initial_values, true);
        let progress = self.progress();
        RunResult {
            optimized: self.best_report().clone(),
            initial,
            progress,
            mode: self.problem.req.mode,
            algorithm: self.problem.req.algorithm,
            objectives: self.problem.req.objectives.clone(),
            initial_values: self.named(&initial_values),
            stopped,
        }
    }
}

/// Servo, structure and balance all pass (rough terrain is reported apart).
pub fn passed(a: &Assessment) -> bool {
    a.report.passed && a.stability.passed()
}

/// Simulate the inputs as they are (no tuning), with balance and rough terrain.
pub fn evaluate(req: &Request) -> Assessment {
    let case = Case {
        limits: &req.limits,
        servo: &req.servo,
        env: &req.environment,
        mode: req.mode,
        samples: req.samples,
    };
    assess(&case, &req.design, &req.gait, true)
}
