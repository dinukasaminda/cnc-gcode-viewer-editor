//! Conservative operation preflight. This is not post-edit surface-distance validation.
use dpo_core::{Bounds, RegionMask, RegionMode, ValidationError};
use serde::Serialize;

mod clearance;
mod coverage;
pub use clearance::clearance_bounds;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationKind {
    ExteriorGeometry,
    InteriorGeometry,
    LocalProcessSettings,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Denial {
    pub region_id: Option<String>,
    pub reason: String,
}

/// All intersecting restrictions apply, regardless of input order. An operation must
/// be wholly covered by permitted boxes. Bounded union checks deny uncertain coverage
/// if their work/fragment limits are reached; tolerances never bridge a gap.
/// The caller must provide the complete swept/affected bounds, not just a centroid.
pub fn preflight(
    regions: &[RegionMask],
    affected_mm: Bounds,
    kind: OperationKind,
) -> Result<Vec<Denial>, ValidationError> {
    affected_mm.validate()?;
    let mut denials = Vec::new();
    let mut covered = false;
    for region in regions {
        region.validate()?;
        if !region.bounds_mm.intersects(&affected_mm) {
            continue;
        }
        let reason = if region.mode == RegionMode::FullyLocked {
            Some("fully locked region forbids all local changes")
        } else if !region.protected_features.is_empty()
            && kind != OperationKind::LocalProcessSettings
        {
            Some("protected feature forbids geometry changes")
        } else {
            match (region.mode, kind) {
                (RegionMode::ExteriorFrozen, OperationKind::ExteriorGeometry) => {
                    Some("exterior is frozen")
                }
                (
                    RegionMode::SlicerOnly,
                    OperationKind::ExteriorGeometry | OperationKind::InteriorGeometry,
                ) => Some("slicer-only region forbids mesh changes"),
                _ => None,
            }
        };
        if let Some(reason) = reason {
            denials.push(Denial {
                region_id: Some(region.id.clone()),
                reason: reason.into(),
            });
        } else if region.bounds_mm.contains(&affected_mm) {
            covered = true;
        }
    }
    if !covered && denials.is_empty() {
        // With no intersecting restrictions, every intersecting box permits this kind.
        let reason = match coverage::check(regions, affected_mm) {
            coverage::Coverage::Covered => None,
            coverage::Coverage::Uncovered => {
                Some("operation is not fully covered by authorized regions")
            }
            coverage::Coverage::LimitReached => {
                Some("region union coverage limit reached; permission cannot be established")
            }
        };
        if let Some(reason) = reason {
            denials.push(Denial {
                region_id: None,
                reason: reason.into(),
            });
        }
    }
    denials.sort_by(|a, b| a.region_id.cmp(&b.region_id).then(a.reason.cmp(&b.reason)));
    Ok(denials)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dpo_core::DEFAULT_BOUNDARY_TOLERANCE_MM;

    fn region(id: &str, mode: RegionMode) -> RegionMask {
        RegionMask {
            id: id.into(),
            bounds_mm: Bounds {
                min: [0.0; 3],
                max: [10.0; 3],
            },
            mode,
            boundary_tolerance_mm: DEFAULT_BOUNDARY_TOLERANCE_MM,
            protected_features: vec![],
        }
    }

    #[test]
    fn st02_u01_u05_overlap_never_weakens_locked_region() {
        for kind in [
            OperationKind::ExteriorGeometry,
            OperationKind::InteriorGeometry,
            OperationKind::LocalProcessSettings,
        ] {
            let mut regions = vec![
                region("edit", RegionMode::FullyEditable),
                region("lock", RegionMode::FullyLocked),
            ];
            let bounds = regions[0].bounds_mm;
            let forward = preflight(&regions, bounds, kind).unwrap();
            assert_eq!(forward.len(), 1);
            assert_eq!(forward[0].region_id.as_deref(), Some("lock"));
            regions.reverse();
            assert_eq!(forward, preflight(&regions, bounds, kind).unwrap());
        }
    }

    #[test]
    fn st02_u04_u06_permission_matrix() {
        use OperationKind::*;
        for (mode, expected) in [
            (RegionMode::FullyEditable, [true, true, true]),
            (RegionMode::ExteriorFrozen, [false, true, true]),
            (RegionMode::FullyLocked, [false, false, false]),
            (RegionMode::SlicerOnly, [false, false, true]),
        ] {
            let r = region("test", mode);
            for (kind, allowed) in [ExteriorGeometry, InteriorGeometry, LocalProcessSettings]
                .into_iter()
                .zip(expected)
            {
                assert_eq!(
                    preflight(std::slice::from_ref(&r), r.bounds_mm, kind)
                        .unwrap()
                        .is_empty(),
                    allowed
                );
            }
        }
    }

    #[test]
    fn protected_features_and_uncovered_space_fail_closed() {
        let mut r = region("screw", RegionMode::FullyEditable);
        r.protected_features.push("bore".into());
        assert!(
            !preflight(&[r.clone()], r.bounds_mm, OperationKind::InteriorGeometry)
                .unwrap()
                .is_empty()
        );
        assert!(
            !preflight(&[], r.bounds_mm, OperationKind::ExteriorGeometry)
                .unwrap()
                .is_empty()
        );
        r.protected_features.clear();
        let beyond = Bounds {
            min: [9.0; 3],
            max: [11.0; 3],
        };
        assert!(!preflight(&[r], beyond, OperationKind::ExteriorGeometry)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn st02_u09_boundary_touch_is_restricted() {
        let editable = region("editable", RegionMode::FullyEditable);
        let mut locked = region("lock", RegionMode::FullyLocked);
        locked.bounds_mm.min = [10.0; 3];
        locked.bounds_mm.max = [20.0; 3];
        assert!(!preflight(
            &[editable.clone(), locked],
            editable.bounds_mm,
            OperationKind::ExteriorGeometry
        )
        .unwrap()
        .is_empty());
    }
}
