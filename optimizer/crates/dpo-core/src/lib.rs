//! Versioned domain contracts. Internal geometry uses millimetres.
mod body;
mod face_set;
mod load_case;
mod printer_profile;
pub use body::{
    validate_body_features, BodyFeature, BodyOperation, BodyShape, MAX_BODY_FEATURES,
    MAX_BODY_SIZE_MM, MIN_BODY_SIZE_MM,
};
pub use face_set::{validate_face_sets, FaceSet, MAX_FACE_REFERENCES, MAX_FACE_SETS};
pub use load_case::{
    validate_load_case_drafts, validate_load_cases, Load, LoadCase, LoadKind, MAX_FORCE_N,
    MAX_LOADS_PER_CASE, MAX_LOAD_CASES, MAX_MASS_KG, MAX_PRESSURE_KPA, STANDARD_GRAVITY,
};
pub use printer_profile::{PrinterProfile, PrinterProfileError, PRINTER_PROFILE_VERSION};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const SCHEMA_VERSION: u32 = 2;
pub const DEFAULT_BOUNDARY_TOLERANCE_MM: f64 = 0.05;
pub const MAX_COORDINATE_MM: f64 = 1.0e9;

#[derive(Debug, Error)]
#[error("invalid project data: {0}")]
pub struct ValidationError(pub String);

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LengthUnit {
    Millimetres,
    Centimetres,
    Metres,
    Inches,
    Microns,
    Feet,
}

impl LengthUnit {
    pub fn to_mm(self) -> f64 {
        match self {
            Self::Millimetres => 1.0,
            Self::Centimetres => 10.0,
            Self::Metres => 1000.0,
            Self::Inches => 25.4,
            Self::Microns => 0.001,
            Self::Feet => 304.8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bounds {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Bounds {
    pub fn validate(&self) -> Result<(), ValidationError> {
        for i in 0..3 {
            if !self.min[i].is_finite()
                || !self.max[i].is_finite()
                || self.min[i] > self.max[i]
                || self.min[i].abs() > MAX_COORDINATE_MM
                || self.max[i].abs() > MAX_COORDINATE_MM
            {
                return Err(ValidationError("invalid or out-of-range bounds".into()));
            }
        }
        Ok(())
    }

    pub fn size(&self) -> [f64; 3] {
        std::array::from_fn(|i| self.max[i] - self.min[i])
    }

    pub fn contains(&self, other: &Self) -> bool {
        (0..3).all(|i| self.min[i] <= other.min[i] && self.max[i] >= other.max[i])
    }

    /// Touching the boundary counts as overlap, conservatively protecting it.
    pub fn intersects(&self, other: &Self) -> bool {
        (0..3).all(|i| self.min[i] <= other.max[i] && self.max[i] >= other.min[i])
    }

    /// Envelope fit after translation only; does not imply collision-free placement.
    pub fn fits_envelope(&self, bed_mm: [f64; 3]) -> Result<bool, ValidationError> {
        self.validate()?;
        if bed_mm.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return Err(ValidationError(
                "bed dimensions must be finite and positive".into(),
            ));
        }
        Ok(self
            .size()
            .iter()
            .zip(bed_mm)
            .all(|(size, bed)| *size <= bed))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegionMode {
    FullyEditable,
    ExteriorFrozen,
    FullyLocked,
    SlicerOnly,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionMask {
    pub id: String,
    /// Spatial scope persists independently of triangle indices.
    pub bounds_mm: Bounds,
    pub mode: RegionMode,
    pub boundary_tolerance_mm: f64,
    /// Until feature geometry exists, protect this entire region for each named feature.
    pub protected_features: Vec<String>,
}

impl RegionMask {
    pub fn validate(&self) -> Result<(), ValidationError> {
        self.bounds_mm.validate()?;
        if self.id.trim().is_empty()
            || !self.boundary_tolerance_mm.is_finite()
            || self.boundary_tolerance_mm < 0.0
            || self
                .protected_features
                .iter()
                .any(|id| id.trim().is_empty())
        {
            return Err(ValidationError(
                "invalid region ID, feature or tolerance".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceAsset {
    pub original_name: String,
    pub sha256: String,
    pub byte_length: u64,
    pub format: MeshFormat,
    pub input_units: LengthUnit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeshFormat {
    Stl,
    Obj,
    #[serde(rename = "3mf")]
    ThreeMf,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub schema_version: u32,
    pub name: String,
    pub source: SourceAsset,
    pub regions: Vec<RegionMask>,
    pub face_sets: Vec<FaceSet>,
}

impl Project {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(ValidationError(format!(
                "unsupported schema version {}; expected {SCHEMA_VERSION}",
                self.schema_version
            )));
        }
        if self.name.trim().is_empty() || self.source.original_name.trim().is_empty() {
            return Err(ValidationError(
                "project and source names are required".into(),
            ));
        }
        if self.source.byte_length == 0
            || self.source.sha256.len() != 64
            || !self
                .source
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(ValidationError("invalid source length or SHA-256".into()));
        }
        let mut ids = std::collections::HashSet::new();
        validate_face_sets(&self.face_sets)?;
        for region in &self.regions {
            region.validate()?;
            if !ids.insert(&region.id) {
                return Err(ValidationError(format!(
                    "duplicate region ID: {}",
                    region.id
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn st00_u01_u03_schema_is_explicit_and_unknown_modes_fail() {
        assert!(serde_json::from_str::<Project>(r#"{"name":"old"}"#).is_err());
        assert!(serde_json::from_str::<RegionMode>(r#""almost_locked""#).is_err());
        let project = Project {
            schema_version: SCHEMA_VERSION + 1,
            name: "test".into(),
            source: SourceAsset {
                original_name: "cube.obj".into(),
                sha256: "a".repeat(64),
                byte_length: 1,
                format: MeshFormat::Obj,
                input_units: LengthUnit::Millimetres,
            },
            regions: vec![],
            face_sets: vec![],
        };
        assert!(project
            .validate()
            .unwrap_err()
            .to_string()
            .contains("unsupported schema"));
    }

    #[test]
    fn st00_u05_length_units_roundtrip() {
        for unit in [
            LengthUnit::Millimetres,
            LengthUnit::Centimetres,
            LengthUnit::Metres,
            LengthUnit::Inches,
            LengthUnit::Microns,
            LengthUnit::Feet,
        ] {
            assert_eq!(
                serde_json::from_str::<LengthUnit>(&serde_json::to_string(&unit).unwrap()).unwrap(),
                unit
            );
        }
        assert_eq!(LengthUnit::Inches.to_mm(), 25.4);
    }

    #[test]
    fn st01_u07_envelope_boundary_and_invalid_inputs() {
        let mut bounds = Bounds {
            min: [-90.0; 3],
            max: [90.0; 3],
        };
        assert!(bounds.fits_envelope([180.0; 3]).unwrap());
        bounds.max[0] += 0.000001;
        assert!(!bounds.fits_envelope([180.0; 3]).unwrap());
        assert!(bounds.fits_envelope([f64::NAN; 3]).is_err());
        bounds.min[0] = f64::NAN;
        assert!(bounds.validate().is_err());
    }
}
