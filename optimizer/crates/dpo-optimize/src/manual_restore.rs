//! Reopen manual parameter exports by regenerating their source-bound plan.
use crate::manual::{self, Plan, Request};
use crate::manual_results::{self, Observation};
use dpo_core::Project;
use dpo_mesh::Mesh;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

pub const MAX_REPORT_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum Error {
    #[error("parameter report exceeds the 8 MiB limit")]
    TooLarge,
    #[error("parameter report review cancelled")]
    Cancelled,
    #[error("invalid parameter report JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported parameter report schema or evidence type")]
    Unsupported,
    #[error("parameter report does not match the loaded source and project")]
    SourceMismatch,
    #[error("parameter report integrity check failed: {0}")]
    Integrity(&'static str),
    #[error(transparent)]
    Plan(#[from] manual::Error),
    #[error(transparent)]
    Observation(#[from] manual_results::Error),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bundle {
    selected_trial: usize,
    plan: StoredPlan,
    reported_slicer_results: StoredResults,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct StoredPlan {
    schema_version: u32,
    input_project: Project,
    source_geometry_sha256: String,
    request: Request,
    fits_envelope_after_translation: bool,
    policy_denials: Value,
    trials: Value,
    slicer_metrics: Value,
    structural_results: Value,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct StoredResults {
    schema_version: u32,
    evidence: String,
    verified_by_application: bool,
    observations: Vec<Option<Observation>>,
    comparisons: Value,
}

#[derive(Debug)]
pub struct Restored {
    pub plan: Plan,
    pub selected_trial: usize,
    pub observations: Vec<Option<Observation>>,
}

/// Rebuild schema-1 exports against the exact loaded project and ordered source.
/// Derived trials, permissions, fit and comparisons must match regeneration.
/// Observations remain unverified user reports; references are never opened.
/// Cancellation is checked between bounded phases, including after generation.
pub fn restore(
    bytes: &[u8],
    project: &Project,
    source: &Mesh,
    mut proceed: impl FnMut() -> bool,
) -> Result<Restored, Error> {
    if bytes.len() > MAX_REPORT_BYTES {
        return Err(Error::TooLarge);
    }
    if !proceed() {
        return Err(Error::Cancelled);
    }
    let bundle: Bundle = serde_json::from_slice(bytes)?;
    let saved = bundle.plan;
    let results = bundle.reported_slicer_results;
    if saved.schema_version != 1
        || results.schema_version != 1
        || results.evidence != "user_reported_slicer_estimates"
        || results.verified_by_application
    {
        return Err(Error::Unsupported);
    }
    if saved.input_project != *project
        || saved.source_geometry_sha256 != dpo_mesh::geometry_sha256(source)
    {
        return Err(Error::SourceMismatch);
    }
    if results.observations.is_empty() || results.observations.len() > 4 {
        return Err(Error::Integrity("expected 1–4 trial observations"));
    }
    if !proceed() {
        return Err(Error::Cancelled);
    }
    let plan = manual::generate(project, source, saved.request.clone())?;
    if serde_json::to_value(&saved)? != serde_json::to_value(&plan)? {
        return Err(Error::Integrity(
            "plan differs from regenerated parameters or permissions",
        ));
    }
    if bundle.selected_trial >= plan.trials.len() {
        return Err(Error::Integrity(
            "selected trial is outside the regenerated plan",
        ));
    }
    let report = manual_results::report(&plan, &results.observations)?;
    if serde_json::to_value(&results)? != serde_json::to_value(&report)? {
        return Err(Error::Integrity(
            "comparisons differ from recorded observations",
        ));
    }
    if !proceed() {
        return Err(Error::Cancelled);
    }
    Ok(Restored {
        plan,
        selected_trial: bundle.selected_trial,
        observations: results.observations,
    })
}
