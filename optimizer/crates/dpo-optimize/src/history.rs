//! Read exported stack recipes by replaying them against a verified current source.
//! Stored placements/metrics are compared to new results, never executed directly.
use crate::stack::{self, Evaluation, Step};
use dpo_core::Project;
use dpo_mesh::Mesh;
use serde::Deserialize;
use serde_json::Value;
use thiserror::Error;

/// Includes the captured project and selected-candidate metadata, not mesh bytes.
pub const MAX_HISTORY_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum Error {
    #[error("history JSON exceeds the 8 MiB limit")]
    TooLarge,
    #[error("invalid history JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported history schema or algorithm version")]
    Unsupported,
    #[error("history does not match the loaded source and project; open the original model or matching saved project first")]
    SourceMismatch,
    #[error("history integrity check failed: {0}")]
    Integrity(&'static str),
    #[error(transparent)]
    Replay(#[from] crate::Error),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bundle {
    history: StoredHistory,
    artifact: Artifact,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Artifact {
    path: String,
    sha256: String,
    byte_length: u64,
    units: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredHistory {
    schema_version: u32,
    algorithm_version: String,
    orientation_algorithm_version: String,
    application_version: String,
    id: String,
    input_project: Project,
    source_geometry_sha256: String,
    output_geometry_sha256: String,
    steps: Vec<StoredStep>,
    warnings: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredStep {
    step: Step,
    input_geometry_sha256: String,
    candidates_evaluated: usize,
    selected: Value,
}

/// Supports schema-1 stack.json exports from the current algorithm versions.
/// The loaded source/project must match exactly; this never imports permissions,
/// reads artifact paths or replaces the source. Artifact metadata is shape-checked
/// only; the exported OBJ file is not inspected. New metrics and warnings replace
/// stored display data. The application version is provenance, not a replay gate.
pub fn restore(
    bytes: &[u8],
    project: &Project,
    source: &Mesh,
    mut proceed: impl FnMut(usize, usize) -> bool,
) -> Result<Evaluation, Error> {
    if bytes.len() > MAX_HISTORY_BYTES {
        return Err(Error::TooLarge);
    }
    if !proceed(0, 0) {
        return Err(crate::Error::Cancelled.into());
    }
    let bundle: Bundle = serde_json::from_slice(bytes)?;
    let saved = bundle.history;
    if saved.schema_version != 1
        || saved.algorithm_version != stack::ALGORITHM_VERSION
        || saved.orientation_algorithm_version != crate::ALGORITHM_VERSION
    {
        return Err(Error::Unsupported);
    }
    if saved.steps.is_empty() || saved.steps.len() > stack::MAX_STEPS {
        return Err(Error::Integrity("expected 1–16 steps"));
    }
    if saved.application_version.is_empty()
        || saved.application_version.len() > 128
        || saved.application_version.chars().any(char::is_control)
        || saved.warnings.len() > 64
        || saved.warnings.iter().any(|text| text.len() > 2048)
    {
        return Err(Error::Integrity("invalid version or warning metadata"));
    }
    let artifact = bundle.artifact;
    if artifact.path != "stack.obj"
        || artifact.units != "millimetres"
        || artifact.byte_length == 0
        || artifact.sha256.len() != 64
        || !artifact.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(Error::Integrity("invalid artifact metadata"));
    }
    if saved.input_project != *project
        || saved.source_geometry_sha256 != crate::geometry_sha256(source)
    {
        return Err(Error::SourceMismatch);
    }
    let recipe: Vec<_> = saved.steps.iter().map(|step| step.step.clone()).collect();
    let evaluation = stack::evaluate(project, source, &recipe, &mut proceed)?;
    if evaluation.report.id != saved.id
        || evaluation.report.output_geometry_sha256 != saved.output_geometry_sha256
    {
        return Err(Error::Integrity(
            "recipe identity or output geometry differs after replay",
        ));
    }
    for (expected, actual) in saved.steps.iter().zip(&evaluation.report.steps) {
        if expected.input_geometry_sha256 != actual.input_geometry_sha256
            || expected.candidates_evaluated != actual.candidates_evaluated
            || expected.selected != serde_json::to_value(&actual.selected)?
        {
            return Err(Error::Integrity(
                "step placement, geometry or metrics differ after replay",
            ));
        }
    }
    if !proceed(recipe.len(), recipe.len()) {
        return Err(crate::Error::Cancelled.into());
    }
    Ok(evaluation)
}
