//! Comparisons of manually transcribed slicer estimates, not verified measurements.
use crate::manual::Plan;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub slicer_version: String,
    /// Shared description/ID for orientation and all unchanged settings.
    pub comparison_setup: String,
    /// User's project/G-code/screenshot reference; never opened or verified here.
    pub source_reference: String,
    pub total_filament_g: f64,
    pub support_filament_g: Option<f64>,
    pub time_seconds: u64,
    pub matches_plan_and_setup: bool,
}

#[derive(Debug, Error)]
#[error("invalid reported slicer result: {0}")]
pub struct Error(pub String);

impl Observation {
    pub fn validate(&self) -> Result<(), Error> {
        for (label, text, max) in [
            ("slicer version", &self.slicer_version, 128),
            ("comparison setup", &self.comparison_setup, 256),
            ("source reference", &self.source_reference, 512),
        ] {
            if text.is_empty()
                || text.trim() != text
                || text.len() > max
                || text.chars().any(char::is_control)
            {
                return Err(Error(format!("{label} must be trimmed, nonempty, within {max} bytes and without control characters")));
            }
        }
        if !self.total_filament_g.is_finite()
            || !(0.0..=1_000_000.).contains(&self.total_filament_g)
        {
            return Err(Error(
                "total filament must be finite and 0–1000000 g".into(),
            ));
        }
        if self
            .support_filament_g
            .is_some_and(|v| !v.is_finite() || v < 0. || v > self.total_filament_g)
        {
            return Err(Error(
                "support filament must be finite, nonnegative and no greater than total filament"
                    .into(),
            ));
        }
        if self.time_seconds > 31_536_000 {
            return Err(Error(
                "print time exceeds the supported one-year limit".into(),
            ));
        }
        if !self.matches_plan_and_setup {
            return Err(Error(
                "confirm the model, trial and comparison setup before recording".into(),
            ));
        }
        Ok(())
    }
}

/// Signed candidate minus baseline changes. Negative means a reported reduction.
/// A zero baseline has no percentage change; missing support remains unavailable.
#[derive(Debug, PartialEq, Serialize)]
pub struct Delta {
    pub total_filament_g: f64,
    pub total_filament_percent: Option<f64>,
    pub time_seconds: i64,
    pub time_percent: Option<f64>,
    pub support_filament_g: Option<f64>,
    pub support_filament_percent: Option<f64>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", content = "details", rename_all = "snake_case")]
pub enum Comparison {
    MissingBaseline,
    MissingTrial,
    DifferentSetup,
    Compared(Delta),
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub schema_version: u32,
    pub evidence: &'static str,
    pub verified_by_application: bool,
    pub observations: Vec<Option<Observation>>,
    /// Element zero is the comparison for trial 1 (baseline has no comparison).
    pub comparisons: Vec<Comparison>,
}

fn percent(delta: f64, baseline: f64) -> Option<f64> {
    if baseline == 0. {
        return None;
    }
    let value = delta / baseline * 100.;
    value.is_finite().then_some(value)
}

pub fn compare(baseline: &Observation, trial: &Observation) -> Result<Comparison, Error> {
    baseline.validate()?;
    trial.validate()?;
    if baseline.slicer_version != trial.slicer_version
        || baseline.comparison_setup != trial.comparison_setup
    {
        return Ok(Comparison::DifferentSetup);
    }
    let mass = trial.total_filament_g - baseline.total_filament_g;
    let seconds = trial.time_seconds as i64 - baseline.time_seconds as i64;
    let support = baseline
        .support_filament_g
        .zip(trial.support_filament_g)
        .map(|(base, value)| value - base);
    Ok(Comparison::Compared(Delta {
        total_filament_g: mass,
        total_filament_percent: percent(mass, baseline.total_filament_g),
        time_seconds: seconds,
        time_percent: percent(seconds as f64, baseline.time_seconds as f64),
        support_filament_g: support,
        support_filament_percent: support
            .zip(baseline.support_filament_g)
            .and_then(|(delta, base)| percent(delta, base)),
    }))
}

/// The caller binds observations to this exact plan. Regeneration must not reuse
/// records by index across different inputs. Export includes the enclosing plan.
pub fn report(plan: &Plan, observations: &[Option<Observation>]) -> Result<Report, Error> {
    if observations.len() != plan.trials.len() || observations.is_empty() || observations.len() > 4
    {
        return Err(Error(
            "reported results must match this plan's 1–4 trials".into(),
        ));
    }
    for record in observations.iter().flatten() {
        record.validate()?;
    }
    let mut comparisons = Vec::new();
    for trial in &observations[1..] {
        comparisons.push(match (&observations[0], trial) {
            (None, _) => Comparison::MissingBaseline,
            (Some(_), None) => Comparison::MissingTrial,
            (Some(base), Some(value)) => compare(base, value)?,
        });
    }
    Ok(Report {
        schema_version: 1,
        evidence: "user_reported_slicer_estimates",
        verified_by_application: false,
        observations: observations.to_vec(),
        comparisons,
    })
}

pub fn text(plan: &Plan, observations: &[Option<Observation>]) -> Result<String, Error> {
    let report = report(plan, observations)?;
    let mut text = String::from("\nUSER-REPORTED SLICER ESTIMATES — NOT VERIFIED BY DHORIX\nReferences are user-entered, not inspected files. Values are slicer estimates, not physical print measurements or strength validation. Signed changes are trial minus baseline; negative means lower reported usage/time.\n");
    for (index, record) in report.observations.iter().enumerate() {
        text.push_str(&format!("\n{}\n", plan.trials[index].name));
        if let Some(record) = record {
            text.push_str(&format!("Version: {}\nComparison setup: {}\nSource reference: {}\nTotal filament: {} g\nTime: {} s\nSupport filament: {}\n", record.slicer_version, record.comparison_setup, record.source_reference, record.total_filament_g, record.time_seconds, record.support_filament_g.map_or("not supplied".into(), |v| format!("{v} g"))));
        } else {
            text.push_str("No result recorded.\n");
        }
        if index > 0 {
            match &report.comparisons[index - 1] {
                Comparison::MissingBaseline => {
                    text.push_str("Comparison unavailable: baseline missing.\n")
                }
                Comparison::MissingTrial => {
                    text.push_str("Comparison unavailable: trial result missing.\n")
                }
                Comparison::DifferentSetup => text
                    .push_str("Comparison blocked: slicer version or comparison setup differs.\n"),
                Comparison::Compared(delta) => {
                    text.push_str(&format!(
                        "Reported change: {:+.3} g total, {:+} s; total {} / time {}\n",
                        delta.total_filament_g,
                        delta.time_seconds,
                        format_percent(delta.total_filament_percent),
                        format_percent(delta.time_percent)
                    ));
                    if let Some(support) = delta.support_filament_g {
                        text.push_str(&format!(
                            "Support change: {support:+.3} g; {}\n",
                            format_percent(delta.support_filament_percent)
                        ));
                    } else {
                        text.push_str(
                            "Support comparison unavailable: one or both values missing.\n",
                        );
                    }
                }
            }
        }
    }
    Ok(text)
}

fn format_percent(value: Option<f64>) -> String {
    value.map_or("percentage unavailable".into(), |v| format!("{v:+.2}%"))
}
