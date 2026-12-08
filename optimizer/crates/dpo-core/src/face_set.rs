//! Named source-face selections. These are annotations, not edit permissions.
use crate::ValidationError;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MAX_FACE_SETS: usize = 16;
pub const MAX_FACE_REFERENCES: usize = 250_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaceSet {
    pub name: String,
    /// Hash of ordered, indexed millimetre geometry, not of a viewport copy.
    pub geometry_sha256: String,
    pub triangle_count: u32,
    /// Strictly increasing zero-based source triangle indices.
    pub faces: Vec<u32>,
}

impl FaceSet {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.name.is_empty()
            || self.name.trim() != self.name
            || self.name.len() > 128
            || self.name.chars().any(char::is_control)
        {
            return Err(ValidationError("face-set name must be trimmed, nonempty and at most 128 bytes without control characters".into()));
        }
        if self.geometry_sha256.len() != 64
            || !self
                .geometry_sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(ValidationError("invalid face-set geometry SHA-256".into()));
        }
        if self.faces.is_empty()
            || self.faces.len() > MAX_FACE_REFERENCES
            || self.faces.iter().any(|face| *face >= self.triangle_count)
            || self.faces.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(ValidationError(
                "face-set indices must be nonempty, bounded, sorted and unique".into(),
            ));
        }
        Ok(())
    }
}

pub fn validate_face_sets(sets: &[FaceSet]) -> Result<(), ValidationError> {
    if sets.len() > MAX_FACE_SETS {
        return Err(ValidationError(
            "project exceeds the 16 saved face-set limit".into(),
        ));
    }
    let mut names = HashSet::new();
    let mut remaining = MAX_FACE_REFERENCES;
    for set in sets {
        set.validate()?;
        if !names.insert(&set.name) {
            return Err(ValidationError(format!(
                "duplicate face-set name: {}",
                set.name
            )));
        }
        remaining = remaining.checked_sub(set.faces.len()).ok_or_else(|| {
            ValidationError("project exceeds 250000 saved face references".into())
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set() -> FaceSet {
        FaceSet {
            name: "Mount".into(),
            geometry_sha256: "a".repeat(64),
            triangle_count: 12,
            faces: vec![0, 3, 11],
        }
    }

    #[test]
    fn saved_selection_contract_rejects_unknown_fields_invalid_indices_and_identity() {
        let original = set();
        original.validate().expect("valid set");
        let bytes = serde_json::to_vec(&original).expect("serialize");
        assert_eq!(
            serde_json::from_slice::<FaceSet>(&bytes).expect("deserialize"),
            original
        );
        for faces in [vec![], vec![3, 3], vec![3, 0], vec![12], vec![u32::MAX]] {
            assert!(FaceSet { faces, ..set() }.validate().is_err());
        }
        for name in ["", " mount", "mount\n", &"x".repeat(129)] {
            assert!(FaceSet {
                name: name.into(),
                ..set()
            }
            .validate()
            .is_err());
        }
        assert!(FaceSet {
            geometry_sha256: "A".repeat(64),
            ..set()
        }
        .validate()
        .is_err());
        let mut unknown = serde_json::to_value(original).expect("json value");
        unknown["permission"] = "fully_editable".into();
        assert!(
            serde_json::from_value::<FaceSet>(unknown).is_err(),
            "annotations must not accept permission fields"
        );
    }

    #[test]
    fn collection_limits_and_duplicate_names_fail_closed_at_the_boundary() {
        let mut sets: Vec<_> = (0..MAX_FACE_SETS)
            .map(|i| FaceSet {
                name: format!("Set {i}"),
                ..set()
            })
            .collect();
        validate_face_sets(&sets).expect("16 sets");
        sets.push(FaceSet {
            name: "Extra".into(),
            ..set()
        });
        assert!(validate_face_sets(&sets).is_err());
        assert!(validate_face_sets(&[set(), set()]).is_err());
        let large = FaceSet {
            triangle_count: MAX_FACE_REFERENCES as u32,
            faces: (0..MAX_FACE_REFERENCES as u32).collect(),
            ..set()
        };
        validate_face_sets(std::slice::from_ref(&large)).expect("exact reference budget");
        assert!(validate_face_sets(&[
            large,
            FaceSet {
                name: "Extra".into(),
                faces: vec![0],
                ..set()
            }
        ])
        .is_err());
    }
}
