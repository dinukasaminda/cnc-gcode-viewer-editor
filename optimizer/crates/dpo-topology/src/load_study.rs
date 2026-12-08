//! Named weighted load selection and independent load-case solves.
//! Objective: sum(w_i C_i) / sum(w_i); forces are never combined across cases.
use crate::{Error, MAX_LOAD_CASES};
use dpo_core::LoadCase;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Selected,
    Weighted,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weight {
    pub case_name: String,
    /// Relative importance, not a multiplier on force. Normalized for solving.
    pub weight: f64,
}

/// Empty weighted drafts are savable, but cannot run. Named references must
/// still resolve while disabled, so renames/removals never silently rebind them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub mode: Mode,
    pub weights: Vec<Weight>,
}

#[derive(Clone, Copy)]
pub struct WeightedCase<'a> {
    pub case: &'a LoadCase,
    pub weight: f64,
}

pub(crate) fn validate_weight(weight: f64) -> Result<(), Error> {
    if !weight.is_finite() || !(0.001..=1000.).contains(&weight) {
        return Err(Error::Request(
            "load weights must be finite and within 0.001–1000".into(),
        ));
    }
    Ok(())
}

impl Selection {
    pub fn validate(&self, cases: &[LoadCase]) -> Result<(), Error> {
        if self.weights.len() > MAX_LOAD_CASES || cases.len() > MAX_LOAD_CASES {
            return Err(Error::Request(format!(
                "at most {MAX_LOAD_CASES} load cases are supported"
            )));
        }
        for (i, entry) in self.weights.iter().enumerate() {
            validate_weight(entry.weight)?;
            if self.weights[..i]
                .iter()
                .any(|w| w.case_name == entry.case_name)
            {
                return Err(Error::Request(format!(
                    "duplicate weighted load case '{}'",
                    entry.case_name
                )));
            }
            if cases.iter().filter(|c| c.name == entry.case_name).count() != 1 {
                return Err(Error::Request(format!("weighted load case '{}' is missing or ambiguous; remove it and choose an existing case", entry.case_name)));
            }
        }
        Ok(())
    }

    pub fn resolve<'a>(
        &self,
        cases: &'a [LoadCase],
        selected: usize,
    ) -> Result<Vec<WeightedCase<'a>>, Error> {
        self.validate(cases)?;
        match self.mode {
            Mode::Selected => cases
                .get(selected)
                .map(|case| vec![WeightedCase { case, weight: 1. }])
                .ok_or_else(|| Error::Request("define and select a load case first".into())),
            Mode::Weighted if self.weights.is_empty() => {
                Err(Error::Request("add at least one weighted load case".into()))
            }
            Mode::Weighted => self
                .weights
                .iter()
                .map(|w| {
                    let case = cases
                        .iter()
                        .find(|c| c.name == w.case_name)
                        .ok_or_else(|| {
                            Error::Request(format!("missing load case '{}'", w.case_name))
                        })?;
                    Ok(WeightedCase {
                        case,
                        weight: w.weight,
                    })
                })
                .collect(),
        }
    }
}

/// Estimates for each independently solved case on the final density field.
#[derive(Clone, Debug)]
pub struct CaseResult {
    pub name: String,
    pub normalized_weight: f64,
    pub compliance_nmm: f64,
    pub max_displacement_mm: f64,
}
