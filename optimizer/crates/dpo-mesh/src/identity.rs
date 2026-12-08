//! Stable source geometry identity for reports and persistent face selections.
use crate::Mesh;
use dpo_core::{FaceSet, ValidationError};
use sha2::{Digest, Sha256};

/// Hashes ordered indexed mm geometry, normalizing negative zero. Names are excluded.
/// This is the original optimizer hash format, unchanged for existing reports.
pub fn geometry_sha256(mesh: &Mesh) -> String {
    let mut digest = Sha256::new();
    digest.update(b"dpo-indexed-geometry-v1");
    digest.update((mesh.vertices_mm.len() as u64).to_le_bytes());
    digest.update((mesh.triangles.len() as u64).to_le_bytes());
    for value in mesh.vertices_mm.iter().flatten() {
        digest.update((if *value == 0.0 { 0.0 } else { *value }).to_le_bytes());
    }
    for index in mesh.triangles.iter().flatten() {
        digest.update((*index as u64).to_le_bytes());
    }
    format!("{:x}", digest.finalize())
}

/// Rejects stale or out-of-range selections; never guesses a remeshing correspondence.
pub fn validate_face_sets(mesh: &Mesh, sets: &[FaceSet]) -> Result<(), ValidationError> {
    dpo_core::validate_face_sets(sets)?;
    if sets.is_empty() {
        return Ok(());
    }
    mesh.validate()?;
    let hash = geometry_sha256(mesh);
    for set in sets {
        if set.geometry_sha256 != hash || set.triangle_count as usize != mesh.triangles.len() {
            return Err(ValidationError(format!(
                "face set '{}' does not match the indexed source geometry",
                set.name
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plane() -> Mesh {
        Mesh::single_object(
            vec![[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.]],
            vec![[0, 1, 2], [0, 2, 3]],
        )
    }

    #[test]
    fn geometry_identity_keeps_zero_and_label_compatibility_but_detects_index_changes() {
        let original = plane();
        let hash = geometry_sha256(&original);
        assert_eq!(
            hash, "faee3ab568bcbfd4db643b8a3bec42c0ab01e3d21662ac8d64678b7b5980a0d0",
            "indexed-geometry-v1 byte format is stable"
        );
        let mut changed = original.clone();
        changed.vertices_mm[0][0] = -0.;
        changed.objects[0].name = "Renamed object".into();
        assert_eq!(geometry_sha256(&changed), hash);
        changed.triangles.swap(0, 1);
        assert_ne!(geometry_sha256(&changed), hash);
        changed = original;
        changed.vertices_mm[0][0] = 0.1;
        assert_ne!(geometry_sha256(&changed), hash);
    }

    #[test]
    fn bound_sets_reject_changed_geometry_count_or_order() {
        let mesh = plane();
        let sets = vec![FaceSet {
            name: "Triangle".into(),
            geometry_sha256: geometry_sha256(&mesh),
            triangle_count: 2,
            faces: vec![0],
        }];
        validate_face_sets(&mesh, &sets).expect("bound set");
        let mut swapped = mesh.clone();
        swapped.triangles.swap(0, 1);
        assert!(validate_face_sets(&swapped, &sets).is_err());
        let mut wrong_count = sets.clone();
        wrong_count[0].triangle_count = 3;
        assert!(validate_face_sets(&mesh, &wrong_count).is_err());
    }
}
