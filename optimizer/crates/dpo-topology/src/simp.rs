//! SIMP iterations: filter, solve, sensitivities, optimality-criteria update.
use crate::case_solver::Cases;
use crate::density::{self, Mapping};
use crate::element::unit_stiffness;
use crate::filter::{self, Filter};
use crate::grid::{ElementKind, Grid};
use crate::load_study::CaseResult;
use crate::overhang::{Audit, BuildFilter};
use crate::solver;
use crate::{Error, Settings};
use dpo_mesh::Mesh;

/// Largest density change per iteration, and the stopping change.
const MOVE: f64 = 0.2;
const CONVERGED_CHANGE: f64 = 0.01;
/// Void-like stiffness keeps the system positive definite.
const MIN_STIFFNESS_RATIO: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    pub iteration: usize,
    pub compliance_nmm: f64,
    pub volume_fraction: f64,
    pub change: f64,
    pub solver_iterations: usize,
    pub projection_beta: f64,
}

pub struct Outcome {
    pub grid: Grid,
    /// Physical density after filtering, optional projection and build filtering;
    /// 1 for kept solid, 0 for void.
    pub density: Vec<f32>,
    /// Compliance (N·mm) per iteration; lower is stiffer.
    pub history: Vec<f64>,
    /// Normalized weighted compliance; single-case behavior is unchanged.
    pub compliance_nmm: f64,
    pub load_cases: Vec<CaseResult>,
    /// Mean density over the free design elements.
    pub volume_fraction: f64,
    /// Volume of the extracted shape (density ≥ 0.5 plus kept solid).
    pub solid_volume_mm3: f64,
    pub max_displacement_mm: f64,
    pub iterations: usize,
    pub converged: bool,
    /// Actual final beta; zero means projection disabled.
    pub projection_beta: f64,
    /// Mean 4ρ(1−ρ) over design voxels: 0 is binary, 1 is entirely density 0.5.
    pub grayness: f64,
    /// None when the build-direction filter was disabled. Kept-solid exceptions
    /// are reported without weakening mandatory support/load/keep regions.
    pub overhang_audit: Option<Audit>,
    /// Closed voxel surface of the extracted shape in source-frame millimetres.
    pub mesh: Mesh,
}

pub(crate) fn run(
    grid: Grid,
    mut loads: Cases,
    settings: &Settings,
    mut progress: impl FnMut(Progress) -> bool,
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<Outcome, Error> {
    let ke = unit_stiffness(settings.material.poissons_ratio);
    let e0 = settings.material.youngs_modulus_mpa;
    let e_min = MIN_STIFFNESS_RATIO * e0;
    let h = settings.voxel_mm;
    let p = settings.penalty;
    let mapping = Mapping {
        grid: &grid,
        filter: Filter::new(&grid, settings.min_member_mm / h, cancelled)?,
        projection: settings.projection,
        overhang: BuildFilter::new(&grid, settings.overhang, cancelled)?,
        cancelled,
    };
    let target_beta = settings.projection.target();
    let mut beta = target_beta.min(1.);
    let mut stage_iterations = 0;
    let dofs = solver::dof_table(&grid);
    let mut x: Vec<f64> = grid
        .kinds
        .iter()
        .map(|k| match k {
            ElementKind::Void => 0.,
            ElementKind::Solid => 1.,
            ElementKind::Design => settings.volume_fraction,
        })
        .collect();
    if beta > 0. || mapping.overhang.is_some() {
        mapping.balance_volume(&mut x, beta, settings.volume_fraction)?;
    }
    let scale_of = |physical: &[f64]| -> Vec<f64> {
        grid.kinds
            .iter()
            .zip(physical)
            .map(|(k, rho)| match k {
                ElementKind::Void => 0.,
                _ => h * (e_min + rho.powf(p) * (e0 - e_min)),
            })
            .collect()
    };
    let mut history = Vec::new();
    let mut converged = false;
    let mut iterations = 0;
    for iteration in 1..=settings.max_iterations {
        filter::checkpoint(cancelled)?;
        let (physical, derivatives) = mapping.evaluate(&x, beta)?;
        let scale = scale_of(&physical);
        let evaluation = loads.solve(&grid, &ke, &dofs, &scale, cancelled)?;
        let compliance = evaluation.compliance;
        history.push(compliance);
        // dc/dρ = −p ρ^(p−1) (E0 − Emin) h · uᵀ KE u for design elements.
        let dc: Vec<f64> = (0..x.len())
            .map(|e| match grid.kinds[e] {
                ElementKind::Design => {
                    -p * physical[e].powf(p - 1.) * (e0 - e_min) * h * evaluation.energy[e]
                }
                _ => 0.,
            })
            .collect();
        let dc = mapping.gradient(&dc, &derivatives)?;
        let ones: Vec<f64> = grid
            .kinds
            .iter()
            .map(|k| f64::from(u8::from(*k == ElementKind::Design)))
            .collect();
        let dv = mapping.gradient(&ones, &derivatives)?;
        let upper = dc
            .iter()
            .zip(&dv)
            .map(|(c, v)| (-c).max(0.) / v.max(1e-12))
            .fold(0., f64::max)
            .max(1e-30)
            * 4.;
        let (mut low, mut high) = (0f64, upper);
        let mut next = x.clone();
        for _ in 0..80 {
            filter::checkpoint(cancelled)?;
            if (high - low) / (high + low).max(f64::MIN_POSITIVE) <= 1e-4 {
                break;
            }
            let mid = 0.5 * (low + high);
            for e in 0..x.len() {
                if grid.kinds[e] != ElementKind::Design {
                    continue;
                }
                // A support-limited blueprint can have zero influence on both
                // objective and volume. Retain it instead of erasing it via 0/0.
                if dv[e] <= 1e-12 && dc[e].abs() <= 1e-12 {
                    next[e] = x[e];
                    continue;
                }
                let ratio = (-dc[e]).max(0.) / (dv[e].max(1e-12) * mid);
                next[e] = (x[e] * ratio.sqrt()).clamp((x[e] - MOVE).max(0.), (x[e] + MOVE).min(1.));
            }
            if density::design_mean(&grid, &mapping.evaluate(&next, beta)?.0)
                > settings.volume_fraction
            {
                low = mid;
            } else {
                high = mid;
            }
        }
        let next_physical = mapping.evaluate(&next, beta)?.0;
        let physical_change = physical
            .iter()
            .zip(&next_physical)
            .map(|(a, b)| (a - b).abs())
            .fold(0., f64::max);
        let change = x
            .iter()
            .zip(&next)
            .map(|(a, b)| (a - b).abs())
            .fold(physical_change, f64::max);
        x = next;
        iterations = iteration;
        let report = Progress {
            iteration,
            compliance_nmm: compliance,
            volume_fraction: density::design_mean(&grid, &physical),
            change,
            solver_iterations: evaluation.iterations,
            projection_beta: beta,
        };
        if !progress(report) || cancelled() {
            return Err(Error::Cancelled);
        }
        stage_iterations += 1;
        if beta < target_beta
            && iteration < settings.max_iterations
            && (stage_iterations >= 20 || change < CONVERGED_CHANGE)
        {
            beta = (beta * 2.).min(target_beta);
            mapping.balance_volume(&mut x, beta, settings.volume_fraction)?;
            stage_iterations = 0;
        } else if beta == target_beta && change < CONVERGED_CHANGE {
            converged = true;
            break;
        }
    }
    // Final state: solve once more for the densities actually returned.
    let (physical, _) = mapping.evaluate(&x, beta)?;
    let scale = scale_of(&physical);
    let evaluation = loads.solve(&grid, &ke, &dofs, &scale, cancelled)?;
    let compliance_nmm = evaluation.compliance;
    let max_displacement_mm = evaluation
        .cases
        .iter()
        .map(|c| c.max_displacement_mm)
        .fold(0., f64::max);
    let solid: Vec<bool> = grid
        .kinds
        .iter()
        .zip(&physical)
        .map(|(k, rho)| *k == ElementKind::Solid || (*k == ElementKind::Design && *rho >= 0.5))
        .collect();
    let mesh = crate::surface::voxel_surface(&grid, &solid);
    let grayness = density::design_mean(
        &grid,
        &physical
            .iter()
            .map(|rho| 4. * rho * (1. - rho))
            .collect::<Vec<_>>(),
    );
    let overhang_audit = mapping
        .overhang
        .as_ref()
        .map(|filter| filter.audit(&grid, &physical, cancelled))
        .transpose()?;
    Ok(Outcome {
        solid_volume_mm3: solid.iter().filter(|s| **s).count() as f64 * h.powi(3),
        volume_fraction: density::design_mean(&grid, &physical),
        density: physical.iter().map(|v| *v as f32).collect(),
        grid,
        history,
        compliance_nmm,
        load_cases: evaluation.cases,
        max_displacement_mm,
        iterations,
        converged,
        projection_beta: beta,
        grayness,
        overhang_audit,
        mesh,
    })
}
