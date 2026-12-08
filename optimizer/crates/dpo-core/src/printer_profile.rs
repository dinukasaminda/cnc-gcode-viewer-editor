//! User-supplied single-nozzle rectangular printer constraints, not a slicer preset.
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const PRINTER_PROFILE_VERSION: u32 = 1;

#[derive(Debug, Error)]
#[error("invalid printer profile: {0}")]
pub struct PrinterProfileError(pub String);

/// Schema checks establish consistency only, not manufacturer approval or printability.
/// Units are explicit in field names. Limits describe this application's supported
/// input domain; they are not safe operating limits for any particular machine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrinterProfile {
    pub schema_version: u32,
    pub name: String,
    pub revision: String,
    /// Rectangular usable X/Y/Z extents; origin/keep-outs and bed shape are unsupported.
    pub build_envelope_mm: [f64; 3],
    pub nozzle_diameter_mm: f64,
    /// Inclusive user-declared [minimum, maximum]; not used by orientation screening.
    pub layer_height_range_mm: [f64; 2],
}

impl PrinterProfile {
    pub fn validate(&self) -> Result<(), PrinterProfileError> {
        if self.schema_version != PRINTER_PROFILE_VERSION {
            return Err(PrinterProfileError(format!(
                "unsupported schema version {}",
                self.schema_version
            )));
        }
        for (label, value) in [("name", &self.name), ("revision", &self.revision)] {
            if value.trim() != value
                || value.is_empty()
                || value.len() > 128
                || value.chars().any(char::is_control)
            {
                return Err(PrinterProfileError(format!("{label} must be trimmed, nonempty and at most 128 bytes without control characters")));
            }
        }
        if self
            .build_envelope_mm
            .iter()
            .any(|v| !v.is_finite() || !(1.0..=10_000.).contains(v))
        {
            return Err(PrinterProfileError(
                "build envelope axes must be 1–10000 mm".into(),
            ));
        }
        if !self.nozzle_diameter_mm.is_finite() || !(0.05..=5.).contains(&self.nozzle_diameter_mm) {
            return Err(PrinterProfileError(
                "nozzle diameter must be 0.05–5 mm".into(),
            ));
        }
        let [min, max] = self.layer_height_range_mm;
        if !min.is_finite()
            || !max.is_finite()
            || min <= 0.
            || min > max
            || max > self.nozzle_diameter_mm
        {
            return Err(PrinterProfileError("layer-height range must be finite, positive, ordered and no greater than the nozzle diameter".into()));
        }
        Ok(())
    }
}
