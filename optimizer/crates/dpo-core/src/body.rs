//! Primitive bodies added to (+) or cut from (−) a model, in the source frame.
//!
//! Sizes are millimetres regardless of the source file's unit, so the original
//! geometry keeps its scale. Hollow shapes are tubes open along their local Z.
use crate::{ValidationError, MAX_COORDINATE_MM};
use serde::{Deserialize, Serialize};

pub const MAX_BODY_FEATURES: usize = 16;
/// Smallest dimension or wall accepted, in millimetres.
pub const MIN_BODY_SIZE_MM: f64 = 0.05;
/// Largest dimension accepted, in millimetres.
pub const MAX_BODY_SIZE_MM: f64 = 5000.;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case", deny_unknown_fields)]
pub enum BodyShape {
    Box {
        size_mm: [f64; 3],
    },
    Cylinder {
        diameter_mm: f64,
        height_mm: f64,
    },
    Sphere {
        diameter_mm: f64,
    },
    /// A rectangular tube: the box with a through hole along Z leaving `wall_mm`.
    HollowBox {
        size_mm: [f64; 3],
        wall_mm: f64,
    },
    /// A round tube along Z.
    HollowCylinder {
        outer_diameter_mm: f64,
        inner_diameter_mm: f64,
        height_mm: f64,
    },
}

impl BodyShape {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Box { .. } => "Box",
            Self::Cylinder { .. } => "Cylinder",
            Self::Sphere { .. } => "Sphere",
            Self::HollowBox { .. } => "Hollow box",
            Self::HollowCylinder { .. } => "Hollow cylinder",
        }
    }

    pub fn validate(&self) -> Result<(), ValidationError> {
        let size = |v: f64| v.is_finite() && (MIN_BODY_SIZE_MM..=MAX_BODY_SIZE_MM).contains(&v);
        let ok = match *self {
            Self::Box { size_mm } => size_mm.iter().all(|v| size(*v)),
            Self::Cylinder {
                diameter_mm,
                height_mm,
            } => size(diameter_mm) && size(height_mm),
            Self::Sphere { diameter_mm } => size(diameter_mm),
            Self::HollowBox { size_mm, wall_mm } => {
                size_mm.iter().all(|v| size(*v))
                    && size(wall_mm)
                    && 2. * wall_mm + MIN_BODY_SIZE_MM <= size_mm[0].min(size_mm[1])
            }
            Self::HollowCylinder {
                outer_diameter_mm,
                inner_diameter_mm,
                height_mm,
            } => {
                size(outer_diameter_mm)
                    && size(inner_diameter_mm)
                    && size(height_mm)
                    && inner_diameter_mm + 2. * MIN_BODY_SIZE_MM <= outer_diameter_mm
            }
        };
        if ok {
            Ok(())
        } else {
            Err(ValidationError(format!(
                "{} sizes must be {MIN_BODY_SIZE_MM}–{MAX_BODY_SIZE_MM} mm, with walls thinner than half the outer size",
                self.label()
            )))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyOperation {
    /// Union: material is added.
    Add,
    /// Difference: material is cut away.
    Subtract,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyFeature {
    pub name: String,
    pub shape: BodyShape,
    pub operation: BodyOperation,
    /// Centre of the body in source-frame millimetres.
    pub center_mm: [f64; 3],
    /// Degrees about X, then Y, then Z, applied about the centre.
    pub rotation_deg: [f64; 3],
}

impl BodyFeature {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.name.is_empty()
            || self.name.trim() != self.name
            || self.name.len() > 128
            || self.name.chars().any(char::is_control)
        {
            return Err(ValidationError(
                "body name must be trimmed, nonempty and at most 128 bytes without control characters"
                    .into(),
            ));
        }
        self.shape.validate()?;
        if self
            .center_mm
            .iter()
            .any(|v| !v.is_finite() || v.abs() > MAX_COORDINATE_MM / 2.)
            || self
                .rotation_deg
                .iter()
                .any(|v| !v.is_finite() || v.abs() > 360.)
        {
            return Err(ValidationError(
                "body centre must be finite and in range, and rotations within ±360°".into(),
            ));
        }
        Ok(())
    }
}

pub fn validate_body_features(features: &[BodyFeature]) -> Result<(), ValidationError> {
    if features.len() > MAX_BODY_FEATURES {
        return Err(ValidationError(format!(
            "at most {MAX_BODY_FEATURES} bodies are supported"
        )));
    }
    features.iter().try_for_each(BodyFeature::validate)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tube() -> BodyFeature {
        BodyFeature {
            name: "Pipe".into(),
            shape: BodyShape::HollowCylinder {
                outer_diameter_mm: 10.,
                inner_diameter_mm: 6.,
                height_mm: 30.,
            },
            operation: BodyOperation::Add,
            center_mm: [10., 10., 25.],
            rotation_deg: [90., 0., 0.],
        }
    }

    #[test]
    fn bodies_roundtrip_with_tagged_shapes() {
        let body = tube();
        body.validate().expect("valid");
        let json = serde_json::to_value(&body).expect("json");
        assert_eq!(json["shape"]["shape"], "hollow_cylinder");
        assert_eq!(json["operation"], "add");
        let back: BodyFeature = serde_json::from_value(json.clone()).expect("parse");
        assert_eq!(back, body);
        let mut extra = json;
        extra["scale"] = serde_json::json!(2.);
        assert!(serde_json::from_value::<BodyFeature>(extra).is_err());
    }

    #[test]
    fn impossible_walls_sizes_and_placements_fail() {
        let shapes = [
            BodyShape::Box {
                size_mm: [10., 0., 10.],
            },
            BodyShape::Sphere {
                diameter_mm: f64::NAN,
            },
            BodyShape::Cylinder {
                diameter_mm: 1e6,
                height_mm: 5.,
            },
            BodyShape::HollowBox {
                size_mm: [10., 10., 10.],
                wall_mm: 5.,
            },
            BodyShape::HollowCylinder {
                outer_diameter_mm: 10.,
                inner_diameter_mm: 10.,
                height_mm: 5.,
            },
        ];
        for shape in shapes {
            assert!(shape.validate().is_err(), "{shape:?}");
        }
        let mut far = tube();
        far.center_mm[0] = f64::INFINITY;
        let mut spun = tube();
        spun.rotation_deg[2] = 720.;
        let mut unnamed = tube();
        unnamed.name = String::new();
        for body in [far, spun, unnamed] {
            assert!(body.validate().is_err(), "{body:?}");
        }
        assert!(validate_body_features(&vec![tube(); MAX_BODY_FEATURES + 1]).is_err());
    }
}
