//! Topology optimization on a voxel grid (roadmap Phase 7A).
//!
//! A problem is *constructed* from a design space (the model's solid or a box
//! around it), supports and loads (a load case on named face sets), keep-solid
//! and keep-empty bodies, a material baseline and targets. The optimizer is our
//! own SIMP implementation: trilinear hexahedra, a matrix-free conjugate-gradient
//! solver, a density filter for minimum member size and optimality-criteria
//! updates. Results are linear-elastic, isotropic voxel estimates: no FDM
//! anisotropy, strength, safety factor or validation is implied.
mod case_solver;
mod density;
mod element;
pub mod extraction;
mod filter;
mod grid;
pub mod load_study;
pub mod overhang;
pub mod projection;
mod simp;
mod solver;
mod surface;

pub use grid::{ElementKind, Grid};
pub use simp::{Outcome, Progress};

use dpo_core::{BodyFeature, FaceSet, LoadCase, ValidationError};
use dpo_mesh::Mesh;
use serde::{Deserialize, Serialize};

/// Largest number of solid or design elements in one problem.
pub const MAX_ELEMENTS: usize = 250_000;
/// Largest voxel count along any axis.
pub const MAX_CELLS_PER_AXIS: usize = 400;
pub const MAX_REGIONS: usize = 16;
pub const MAX_ITERATIONS: usize = 300;
pub const MAX_LOAD_CASES: usize = dpo_core::MAX_LOAD_CASES;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum Error {
    #[error("topology optimization cancelled")]
    Cancelled,
    #[error("invalid topology problem: {0}")]
    Request(String),
}

impl From<ValidationError> for Error {
    fn from(error: ValidationError) -> Self {
        Self::Request(error.0)
    }
}

impl From<dpo_mesh::boolean::BooleanError> for Error {
    fn from(error: dpo_mesh::boolean::BooleanError) -> Self {
        match error {
            dpo_mesh::boolean::BooleanError::Cancelled => Self::Cancelled,
            dpo_mesh::boolean::BooleanError::Invalid(message) => Self::Request(message),
        }
    }
}

/// Where material may be placed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DesignSpace {
    /// Inside the model's closed surface.
    ModelSolid,
    /// The model's bounding box grown by a margin (generative design from a block).
    BoundingBox { margin_mm: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegionRole {
    /// Always material (for example a boss that must stay).
    KeepSolid,
    /// Never material (bolt access, cable paths, mating parts).
    KeepEmpty,
}

/// A keep-solid or keep-empty body; the body's add/cut operation is ignored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Region {
    pub role: RegionRole,
    pub body: BodyFeature,
}

/// Linear-elastic isotropic baseline entered by the user (not measured FDM data).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub youngs_modulus_mpa: f64,
    pub poissons_ratio: f64,
}

impl Default for Material {
    /// A typical datasheet value for PLA; replace with measured data when known.
    fn default() -> Self {
        Self {
            youngs_modulus_mpa: 3500.,
            poissons_ratio: 0.35,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub design_space: DesignSpace,
    /// Fraction of the design elements' volume to keep (0.05–0.95).
    pub volume_fraction: f64,
    /// Edge length of a voxel in millimetres.
    pub voxel_mm: f64,
    /// Density filter radius: members thinner than this are suppressed.
    pub min_member_mm: f64,
    /// SIMP penalization exponent (usually 3).
    pub penalty: f64,
    pub max_iterations: usize,
    pub material: Material,
    /// Missing in older workspace sidecars: preserve their unprojected behavior.
    #[serde(default)]
    pub projection: projection::Projection,
    /// Source-frame print-direction filter. Older sidecars reopen disabled.
    #[serde(default)]
    pub overhang: overhang::Overhang,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            design_space: DesignSpace::ModelSolid,
            volume_fraction: 0.3,
            voxel_mm: 2.,
            min_member_mm: 3.,
            penalty: 3.,
            max_iterations: 60,
            material: Material::default(),
            projection: projection::Projection::default(),
            overhang: overhang::Overhang::default(),
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<(), Error> {
        self.projection.validate()?;
        let finite_in = |v: f64, lo: f64, hi: f64| v.is_finite() && v >= lo && v <= hi;
        let margin_ok = match self.design_space {
            DesignSpace::ModelSolid => true,
            DesignSpace::BoundingBox { margin_mm } => finite_in(margin_mm, 0., 1000.),
        };
        if !margin_ok
            || !finite_in(self.volume_fraction, 0.05, 0.95)
            || !finite_in(self.voxel_mm, 0.05, 100.)
            || !finite_in(self.min_member_mm, 0., 1000.)
            || !finite_in(self.penalty, 1., 5.)
            || !(1..=MAX_ITERATIONS).contains(&self.max_iterations)
            || !finite_in(self.material.youngs_modulus_mpa, 1., 1e7)
            || !finite_in(self.material.poissons_ratio, 0., 0.45)
        {
            return Err(Error::Request(format!(
                "settings out of range: fraction 0.05–0.95, voxel 0.05–100 mm, member 0–1000 mm, penalty 1–5, iterations 1–{MAX_ITERATIONS}, E 1–1e7 MPa, Poisson 0–0.45, margin 0–1000 mm"
            )));
        }
        Ok(())
    }
}

/// Everything needed to optimize: geometry, constraints and settings.
pub struct Problem<'a> {
    /// Source-frame mesh the face sets are bound to (millimetres).
    pub mesh: &'a Mesh,
    pub face_sets: &'a [FaceSet],
    pub load_case: &'a LoadCase,
    pub regions: &'a [Region],
    pub settings: Settings,
}

impl Problem<'_> {
    pub fn validate(&self) -> Result<(), Error> {
        self.settings.validate()?;
        dpo_mesh::validate_face_sets(self.mesh, self.face_sets)?;
        let names: Vec<&str> = self.face_sets.iter().map(|s| s.name.as_str()).collect();
        self.load_case.validate(&names)?;
        if self.regions.len() > MAX_REGIONS {
            return Err(Error::Request(format!(
                "at most {MAX_REGIONS} keep regions are supported"
            )));
        }
        for region in self.regions {
            region.body.validate()?;
        }
        Ok(())
    }
}

/// Runs SIMP optimization. `progress` is called after each iteration and
/// returns false to stop; `cancelled` is polled inside the solver.
pub fn optimize(
    problem: &Problem<'_>,
    progress: impl FnMut(Progress) -> bool,
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<Outcome, Error> {
    optimize_weighted(
        problem,
        &[load_study::WeightedCase {
            case: problem.load_case,
            weight: 1.,
        }],
        progress,
        cancelled,
    )
}

/// Minimize normalized weighted compliance over independent load cases. The
/// first entry must match `problem.load_case`; additional supports are NOT merged.
/// All cases contribute mandatory solid skins to the shared design grid.
pub fn optimize_weighted(
    problem: &Problem<'_>,
    cases: &[load_study::WeightedCase<'_>],
    progress: impl FnMut(Progress) -> bool,
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<Outcome, Error> {
    if cases.is_empty() || cases.len() > MAX_LOAD_CASES {
        return Err(Error::Request(format!(
            "choose 1–{MAX_LOAD_CASES} weighted load cases"
        )));
    }
    if cases[0].case != problem.load_case {
        return Err(Error::Request(
            "the first weighted case must match the primary problem case".into(),
        ));
    }
    problem.validate()?;
    let names: Vec<_> = problem.face_sets.iter().map(|s| s.name.as_str()).collect();
    for (i, entry) in cases.iter().enumerate() {
        load_study::validate_weight(entry.weight)?;
        if cases[..i].iter().any(|c| c.case.name == entry.case.name) {
            return Err(Error::Request(format!(
                "duplicate load case '{}'",
                entry.case.name
            )));
        }
        entry.case.validate(&names)?;
    }
    let grid = grid::Grid::build(problem, cases, cancelled)?;
    let loads = case_solver::Cases::new(&grid, problem, cases, cancelled)?;
    simp::run(grid, loads, &problem.settings, progress, cancelled)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod extraction_tests;

#[cfg(test)]
mod projection_tests;

#[cfg(test)]
mod overhang_tests;

#[cfg(test)]
mod multiload_tests;
