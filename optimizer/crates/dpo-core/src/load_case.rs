//! Structural load cases bound to named source-face selections (roadmap Phase 7).
//!
//! A case names face sets held fixed (mounting surfaces, screw contacts) and the
//! loads applied to other face sets. Directions are in the source model frame.
//! These are definitions only: no stress, deflection or safety-factor result.
use crate::ValidationError;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Standard gravity, m/s², used to turn a hanging mass into a weight.
pub const STANDARD_GRAVITY: f64 = 9.80665;
pub const MAX_LOAD_CASES: usize = 8;
pub const MAX_LOADS_PER_CASE: usize = 16;
/// Upper bound on any single force magnitude, in newtons.
pub const MAX_FORCE_N: f64 = 1.0e6;
/// Upper bound on a hanging mass, in kilograms (about 1 MN of weight).
pub const MAX_MASS_KG: f64 = MAX_FORCE_N / STANDARD_GRAVITY;
/// Upper bound on a pressure magnitude, in kilopascals (100 MPa).
pub const MAX_PRESSURE_KPA: f64 = 1.0e5;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LoadKind {
    /// A hanging mass; its weight acts along the case's gravity direction.
    Mass { kilograms: f64 },
    /// A total force in newtons, spread over the faces in proportion to area.
    Force { newtons: [f64; 3] },
    /// Uniform pressure in kilopascals pushing into each face (along −normal);
    /// negative values pull outward.
    Pressure { kilopascals: f64 },
}

impl LoadKind {
    fn validate(&self) -> Result<(), ValidationError> {
        let ok = match *self {
            Self::Mass { kilograms } => {
                kilograms.is_finite() && kilograms > 0. && kilograms <= MAX_MASS_KG
            }
            Self::Force { newtons } => {
                let magnitude = newtons.iter().map(|v| v * v).sum::<f64>().sqrt();
                newtons.iter().all(|v| v.is_finite()) && magnitude > 0. && magnitude <= MAX_FORCE_N
            }
            Self::Pressure { kilopascals } => {
                kilopascals.is_finite()
                    && kilopascals != 0.
                    && kilopascals.abs() <= MAX_PRESSURE_KPA
            }
        };
        if ok {
            Ok(())
        } else {
            Err(ValidationError(format!(
                "load must be finite, nonzero and within limits ({MAX_MASS_KG:.0} kg, {MAX_FORCE_N:.0} N, {MAX_PRESSURE_KPA:.0} kPa)"
            )))
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Load {
    /// Name of the face set the load is applied to.
    pub face_set: String,
    pub applied: LoadKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoadCase {
    pub name: String,
    /// Direction gravity acts in, in the source frame; normalized when used.
    pub gravity: [f64; 3],
    /// Face sets held fixed.
    pub fixed: Vec<String>,
    pub loads: Vec<Load>,
}

impl LoadCase {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            gravity: [0., 0., -1.],
            fixed: Vec::new(),
            loads: Vec::new(),
        }
    }

    /// Unit gravity direction.
    pub fn gravity_unit(&self) -> Result<[f64; 3], ValidationError> {
        let length = self.gravity.iter().map(|v| v * v).sum::<f64>().sqrt();
        if !length.is_finite() || length < 1e-9 {
            return Err(ValidationError(
                "gravity direction must be finite and nonzero".into(),
            ));
        }
        Ok(self.gravity.map(|v| v / length))
    }

    /// Checks names, limits and that every referenced face set exists in `face_sets`.
    pub fn validate(&self, face_sets: &[&str]) -> Result<(), ValidationError> {
        self.validate_draft(face_sets)?;
        if self.fixed.is_empty() {
            return Err(ValidationError(format!(
                "load case '{}' needs at least one fixed face set",
                self.name
            )));
        }
        if self.loads.is_empty() {
            return Err(ValidationError(format!(
                "load case '{}' needs 1 to {MAX_LOADS_PER_CASE} loads",
                self.name
            )));
        }
        Ok(())
    }

    /// Validate editable inputs for persistence; supports/loads may be unfinished.
    /// Solvers must still call `validate` before evaluating this case.
    pub fn validate_draft(&self, face_sets: &[&str]) -> Result<(), ValidationError> {
        validate_name(&self.name, "load case")?;
        self.gravity_unit()?;
        if self.loads.len() > MAX_LOADS_PER_CASE || self.fixed.len() > face_sets.len() {
            return Err(ValidationError(
                "load case reference budget exceeded".into(),
            ));
        }
        let known: HashSet<&str> = face_sets.iter().copied().collect();
        let mut used = HashSet::new();
        let names = self
            .fixed
            .iter()
            .map(String::as_str)
            .chain(self.loads.iter().map(|l| l.face_set.as_str()));
        for name in names {
            if !known.contains(name) {
                return Err(ValidationError(format!(
                    "load case '{}' refers to missing face set '{name}'",
                    self.name
                )));
            }
            if !used.insert(name) {
                return Err(ValidationError(format!(
                    "face set '{name}' is used more than once in load case '{}'",
                    self.name
                )));
            }
        }
        for load in &self.loads {
            load.applied.validate()?;
        }
        Ok(())
    }
}

fn validate_name(name: &str, what: &str) -> Result<(), ValidationError> {
    if name.is_empty()
        || name.trim() != name
        || name.len() > 128
        || name.chars().any(char::is_control)
    {
        return Err(ValidationError(format!(
            "{what} name must be trimmed, nonempty and at most 128 bytes without control characters"
        )));
    }
    Ok(())
}

/// Validates a list of cases: bounded count, unique names, each case valid.
pub fn validate_load_cases(cases: &[LoadCase], face_sets: &[&str]) -> Result<(), ValidationError> {
    validate_load_case_drafts(cases, face_sets)?;
    cases.iter().try_for_each(|case| case.validate(face_sets))
}

/// Validate bounded, uniquely named editable cases without requiring solver readiness.
pub fn validate_load_case_drafts(
    cases: &[LoadCase],
    face_sets: &[&str],
) -> Result<(), ValidationError> {
    if cases.len() > MAX_LOAD_CASES {
        return Err(ValidationError(format!(
            "at most {MAX_LOAD_CASES} load cases are supported"
        )));
    }
    let mut names = HashSet::new();
    for case in cases {
        case.validate_draft(face_sets)?;
        if !names.insert(case.name.as_str()) {
            return Err(ValidationError(format!(
                "duplicate load case name '{}'",
                case.name
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hook() -> LoadCase {
        LoadCase {
            name: "Coat".into(),
            gravity: [0., 0., -2.],
            fixed: vec!["Wall plate".into()],
            loads: vec![Load {
                face_set: "Hook tip".into(),
                applied: LoadKind::Mass { kilograms: 2.5 },
            }],
        }
    }

    const SETS: [&str; 3] = ["Wall plate", "Hook tip", "Shelf"];

    #[test]
    fn valid_cases_roundtrip_with_tagged_loads() {
        let case = hook();
        case.validate(&SETS).expect("valid");
        assert_eq!(case.gravity_unit().expect("unit"), [0., 0., -1.]);
        let json = serde_json::to_value(&case).expect("json");
        assert_eq!(
            json["loads"][0],
            serde_json::json!({"face_set": "Hook tip", "applied": {"kind": "mass", "kilograms": 2.5}})
        );
        let back: LoadCase = serde_json::from_value(json).expect("parse");
        assert_eq!(back, case);
        let mut extra = serde_json::to_value(&case).expect("json");
        extra["solver"] = serde_json::json!("fea");
        assert!(serde_json::from_value::<LoadCase>(extra).is_err());
        validate_load_cases(
            &[
                case.clone(),
                LoadCase {
                    name: "Other".into(),
                    ..case
                },
            ],
            &SETS,
        )
        .expect("two cases");
    }

    #[test]
    fn missing_reused_and_out_of_range_references_fail() {
        let mut no_fixed = hook();
        no_fixed.fixed.clear();
        let mut missing = hook();
        missing.loads[0].face_set = "Gone".into();
        let mut reused = hook();
        reused.loads[0].face_set = "Wall plate".into();
        let mut zero_gravity = hook();
        zero_gravity.gravity = [0.; 3];
        let mut name = hook();
        name.name = " padded".into();
        for case in [no_fixed, missing, reused, zero_gravity, name] {
            assert!(case.validate(&SETS).is_err(), "{case:?}");
        }
        for kind in [
            LoadKind::Mass { kilograms: 0. },
            LoadKind::Mass {
                kilograms: f64::NAN,
            },
            LoadKind::Mass { kilograms: 1e9 },
            LoadKind::Force { newtons: [0.; 3] },
            LoadKind::Force {
                newtons: [f64::INFINITY, 0., 0.],
            },
            LoadKind::Force {
                newtons: [2e6, 0., 0.],
            },
            LoadKind::Pressure { kilopascals: 0. },
            LoadKind::Pressure { kilopascals: -2e5 },
        ] {
            let mut case = hook();
            case.loads[0].applied = kind;
            assert!(case.validate(&SETS).is_err(), "{kind:?}");
        }
        let case = hook();
        assert!(validate_load_cases(&[case.clone(), case], &SETS).is_err());
        assert!(validate_load_cases(&vec![hook(); MAX_LOAD_CASES + 1], &SETS).is_err());
    }
}
