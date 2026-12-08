use dpo_core::{Bounds, RegionMask, RegionMode, DEFAULT_BOUNDARY_TOLERANCE_MM};
use dpo_regions::OperationKind;

fn region(id: usize, min: [f64; 3], max: [f64; 3]) -> RegionMask {
    RegionMask {
        id: format!("region-{id}"),
        bounds_mm: Bounds { min, max },
        mode: RegionMode::FullyEditable,
        boundary_tolerance_mm: DEFAULT_BOUNDARY_TOLERANCE_MM,
        protected_features: vec![],
    }
}

fn permitted(regions: &[RegionMask], target: Bounds, kind: OperationKind) -> bool {
    dpo_regions::preflight(regions, target, kind)
        .expect("valid policies")
        .is_empty()
}

#[test]
fn adjacent_overlapping_and_tiled_boxes_cover_all_dimensions_in_any_order() {
    let target = Bounds {
        min: [-1.; 3],
        max: [1.; 3],
    };
    for axis in 0..3 {
        for overlap in [0., 0.25] {
            let mut left = region(0, target.min, target.max);
            left.bounds_mm.max[axis] = overlap;
            let mut right = region(1, target.min, target.max);
            right.bounds_mm.min[axis] = -overlap;
            for kind in [
                OperationKind::ExteriorGeometry,
                OperationKind::InteriorGeometry,
                OperationKind::LocalProcessSettings,
            ] {
                assert!(permitted(&[left.clone(), right.clone()], target, kind));
                assert!(permitted(&[right.clone(), left.clone()], target, kind));
            }
        }
    }
    let mut tiles = Vec::new();
    for i in 0..8 {
        let min = std::array::from_fn(|axis| if i & (1 << axis) == 0 { -1. } else { 0. });
        let max = min.map(|v| v + 1.);
        tiles.push(region(i, min, max));
    }
    assert!(permitted(&tiles, target, OperationKind::ExteriorGeometry));
    tiles.reverse();
    assert!(permitted(&tiles, target, OperationKind::ExteriorGeometry));
    tiles.pop();
    assert!(!permitted(&tiles, target, OperationKind::ExteriorGeometry));
}

#[test]
fn tiny_gaps_and_missing_boundaries_never_use_tolerance_as_permission() {
    let target = Bounds {
        min: [0.; 3],
        max: [2.; 3],
    };
    let left = region(0, target.min, [1., 2., 2.]);
    let mut right = region(1, [1_f64.next_up(), 0., 0.], target.max);
    right.boundary_tolerance_mm = 1000.;
    assert!(!permitted(
        &[left.clone(), right.clone()],
        target,
        OperationKind::ExteriorGeometry
    ));
    right.bounds_mm.min[0] = 1.;
    assert!(permitted(
        &[left.clone(), right.clone()],
        target,
        OperationKind::ExteriorGeometry
    ));
    right.bounds_mm.max[0] = 2_f64.next_down();
    assert!(!permitted(
        &[left, right],
        target,
        OperationKind::ExteriorGeometry
    ));
}

#[test]
fn planar_linear_and_point_operations_require_complete_closed_coverage() {
    for dimensions in 0..=3 {
        let target = Bounds {
            min: [0.; 3],
            max: std::array::from_fn(|axis| if axis < dimensions { 2. } else { 0. }),
        };
        let mut left = region(0, target.min, target.max);
        let mut right = region(1, target.min, target.max);
        if dimensions > 0 {
            left.bounds_mm.max[0] = 1.;
            right.bounds_mm.min[0] = 1.;
        }
        assert!(permitted(
            &[left.clone(), right.clone()],
            target,
            OperationKind::ExteriorGeometry
        ));
        assert!(!permitted(&[], target, OperationKind::ExteriorGeometry));
        if dimensions > 0 {
            right.bounds_mm.min[0] = 1_f64.next_up();
            assert!(!permitted(
                &[left, right],
                target,
                OperationKind::ExteriorGeometry
            ));
        }
    }
    let target = Bounds {
        min: [0.; 3],
        max: [2.; 3],
    };
    let plane = region(0, [1., 0., 0.], [1., 2., 2.]);
    assert!(!permitted(
        &[plane],
        target,
        OperationKind::ExteriorGeometry
    ));
}

#[test]
fn union_never_overrides_restrictive_modes_protected_features_or_invalid_input() {
    let target = Bounds {
        min: [0.; 3],
        max: [2.; 3],
    };
    let base = vec![
        region(0, [0.; 3], [1., 2., 2.]),
        region(1, [1., 0., 0.], [2.; 3]),
    ];
    for (mode, expected) in [
        (RegionMode::FullyEditable, [true, true, true]),
        (RegionMode::ExteriorFrozen, [false, true, true]),
        (RegionMode::SlicerOnly, [false, false, true]),
        (RegionMode::FullyLocked, [false, false, false]),
    ] {
        let mut regions = base.clone();
        for r in &mut regions {
            r.mode = mode;
        }
        for (kind, allow) in [
            OperationKind::ExteriorGeometry,
            OperationKind::InteriorGeometry,
            OperationKind::LocalProcessSettings,
        ]
        .into_iter()
        .zip(expected)
        {
            assert_eq!(permitted(&regions, target, kind), allow);
        }
    }
    let mut regions = base;
    // Even a locked box that only touches the operation must still block it.
    let mut lock = region(2, [2.; 3], [3.; 3]);
    lock.mode = RegionMode::FullyLocked;
    regions.push(lock);
    assert!(!permitted(
        &regions,
        target,
        OperationKind::ExteriorGeometry
    ));
    regions[2].mode = RegionMode::FullyEditable;
    regions[2].protected_features.push("mount".into());
    assert!(!permitted(
        &regions,
        target,
        OperationKind::InteriorGeometry
    ));
    assert!(permitted(
        &regions,
        target,
        OperationKind::LocalProcessSettings
    ));
    regions[2].bounds_mm.min[0] = f64::NAN;
    assert!(dpo_regions::preflight(&regions, target, OperationKind::ExteriorGeometry).is_err());
}

#[test]
fn deterministic_integer_boxes_match_an_independent_cell_and_boundary_oracle() {
    let target = Bounds {
        min: [0.; 3],
        max: [3.; 3],
    };
    let mut state = 37_u64;
    let mut random = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (state >> 32) as usize
    };
    for _ in 0..256 {
        let mut boxes = Vec::new();
        for id in 0..12 {
            let a: [f64; 3] = std::array::from_fn(|_| (random() % 4) as f64);
            let b: [f64; 3] = std::array::from_fn(|_| (random() % 4) as f64);
            boxes.push(region(
                id,
                std::array::from_fn(|i| a[i].min(b[i])),
                std::array::from_fn(|i| a[i].max(b[i])),
            ));
        }
        // Every box boundary is an integer; integer and half-integer points
        // represent every boundary, edge, corner and open cell of this arrangement.
        let expected = (0..7).all(|x| {
            (0..7).all(|y| {
                (0..7).all(|z| {
                    let point = [x as f64 / 2., y as f64 / 2., z as f64 / 2.];
                    boxes.iter().any(|r| {
                        r.bounds_mm.contains(&Bounds {
                            min: point,
                            max: point,
                        })
                    })
                })
            })
        });
        assert_eq!(
            permitted(&boxes, target, OperationKind::ExteriorGeometry),
            expected
        );
        boxes.reverse();
        assert_eq!(
            permitted(&boxes, target, OperationKind::ExteriorGeometry),
            expected
        );
    }
}

#[test]
fn excessive_union_inputs_fail_closed_but_single_box_proofs_still_work() {
    let target = Bounds {
        min: [0.; 3],
        max: [2.; 3],
    };
    let mut boxes: Vec<_> = (0..1025).map(|id| region(id, [0.; 3], [1.; 3])).collect();
    let denied = dpo_regions::preflight(&boxes, target, OperationKind::ExteriorGeometry)
        .expect("valid input");
    assert_eq!(denied.len(), 1);
    assert!(denied[0].reason.contains("coverage limit"));
    boxes.push(region(1025, target.min, target.max));
    assert!(permitted(&boxes, target, OperationKind::ExteriorGeometry));
}
