//! Sequential independent FE solves with bounded warm-start storage.
use crate::grid::{self, Loads};
use crate::load_study::{CaseResult, WeightedCase};
use crate::solver::{self, Operator};
use crate::{Error, Grid, Problem};

/// Bounds total force/displacement/mask storage across cases before allocation.
pub(crate) const MAX_CASE_DOFS: usize = 8_000_000;

struct Case {
    loads: Loads,
    mask: Vec<bool>,
    displacement: Vec<f64>,
    name: String,
    weight: f64,
}

pub(crate) struct Cases(Vec<Case>);

pub(crate) struct Evaluation {
    pub compliance: f64,
    pub energy: Vec<f64>,
    pub iterations: usize,
    pub cases: Vec<CaseResult>,
}

fn contextual(error: Error, name: &str) -> Error {
    match error {
        Error::Cancelled => Error::Cancelled,
        Error::Request(message) => Error::Request(format!("load case '{name}': {message}")),
    }
}

impl Cases {
    pub fn new(
        grid: &Grid,
        problem: &Problem<'_>,
        cases: &[WeightedCase<'_>],
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<Self, Error> {
        let dofs = grid
            .node_count()
            .checked_mul(3)
            .and_then(|n| n.checked_mul(cases.len()));
        if dofs.is_none_or(|n| n > MAX_CASE_DOFS) {
            return Err(Error::Request("combined load-case storage exceeds the 8-million DOF budget; use coarser voxels or fewer cases".into()));
        }
        let attached = grid.attached();
        let total: f64 = cases.iter().map(|c| c.weight).sum();
        let mut states = Vec::with_capacity(cases.len());
        for entry in cases {
            crate::filter::checkpoint(cancelled)?;
            let case_problem = Problem {
                load_case: entry.case,
                ..*problem
            };
            let loads = grid::boundary_conditions(&case_problem, grid, cancelled)
                .map_err(|e| contextual(e, &entry.case.name))?;
            let mask = (0..loads.fixed.len())
                .map(|d| loads.fixed[d] || !attached[d / 3])
                .collect();
            states.push(Case {
                displacement: vec![0.; loads.forces.len()],
                loads,
                mask,
                name: entry.case.name.clone(),
                weight: entry.weight / total,
            });
        }
        Ok(Self(states))
    }

    pub fn solve(
        &mut self,
        grid: &Grid,
        ke: &[[f64; 24]; 24],
        dofs: &[[u32; 24]],
        scale: &[f64],
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<Evaluation, Error> {
        let mut result = Evaluation {
            compliance: 0.,
            energy: vec![0.; grid.kinds.len()],
            iterations: 0,
            cases: Vec::with_capacity(self.0.len()),
        };
        for case in &mut self.0 {
            crate::filter::checkpoint(cancelled)?;
            let op = Operator {
                grid,
                ke,
                dofs,
                scale,
                mask: &case.mask,
            };
            let solve = solver::solve(
                &op,
                &case.loads.forces,
                &mut case.displacement,
                1e-6,
                4000,
                cancelled,
            )
            .map_err(|e| contextual(e, &case.name))?;
            let compliance = case
                .loads
                .forces
                .iter()
                .zip(&case.displacement)
                .map(|(f, u)| f * u)
                .sum::<f64>();
            result.compliance += case.weight * compliance;
            result.iterations += solve.iterations;
            for (e, energy) in result.energy.iter_mut().enumerate() {
                if e % 4096 == 0 {
                    crate::filter::checkpoint(cancelled)?;
                }
                *energy += case.weight * op.element_energy(e, &case.displacement);
            }
            let max_displacement_mm = case
                .displacement
                .chunks_exact(3)
                .map(|d| d.iter().map(|v| v * v).sum::<f64>().sqrt())
                .fold(0., f64::max);
            result.cases.push(CaseResult {
                name: case.name.clone(),
                normalized_weight: case.weight,
                compliance_nmm: compliance,
                max_displacement_mm,
            });
        }
        Ok(result)
    }
}
