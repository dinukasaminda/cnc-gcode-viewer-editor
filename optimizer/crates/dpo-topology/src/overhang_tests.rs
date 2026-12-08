use crate::density::{self, Mapping};
use crate::filter::Filter;
use crate::overhang::{BuildFilter, Direction, Method, Overhang};
use crate::projection::{self, Projection};
use crate::{ElementKind, Error, Grid, Problem, Settings};
use std::sync::atomic::{AtomicUsize, Ordering};

const NEVER: &(dyn Fn() -> bool + Sync) = &|| false;

fn enabled(direction: Direction) -> Overhang {
    Overhang {
        method: Method::Voxel45,
        direction,
    }
}

fn grid(cells: [usize; 3]) -> Grid {
    Grid {
        origin: [13., -20., 7.],
        voxel_mm: 1.,
        cells,
        kinds: vec![ElementKind::Design; cells.iter().product()],
    }
}

#[test]
fn all_six_directions_limit_support_in_source_coordinates_and_preserve_passive_cells() {
    for (direction, axis, positive) in [
        (Direction::PositiveX, 0, true),
        (Direction::NegativeX, 0, false),
        (Direction::PositiveY, 1, true),
        (Direction::NegativeY, 1, false),
        (Direction::PositiveZ, 2, true),
        (Direction::NegativeZ, 2, false),
    ] {
        let mut grid = grid([3; 3]);
        let a = (axis + 1) % 3;
        let b = (axis + 2) % 3;
        let index = |layer: usize, u, v| {
            let mut p = [0; 3];
            p[axis] = if positive { layer } else { 2 - layer };
            p[a] = u;
            p[b] = v;
            grid.element(p[0], p[1], p[2])
        };
        let base = index(0, 1, 1);
        let cross = index(1, 2, 1);
        let corner = index(1, 2, 2);
        let kept = index(1, 0, 0);
        let hole = index(1, 0, 1);
        let mut x = vec![0.9; 27];
        for u in 0..3 {
            for v in 0..3 {
                x[index(0, u, v)] = 0.;
            }
        }
        x[base] = 0.7;
        grid.kinds[hole] = ElementKind::Void;
        grid.kinds[kept] = ElementKind::Solid;
        let filter = BuildFilter::new(&grid, enabled(direction), NEVER)
            .expect("filter")
            .expect("enabled");
        filter.apply(&grid, &mut x, NEVER).expect("forward");
        assert_eq!(x[base], 0.7, "bed stays unchanged");
        assert_eq!(x[cross], 0.7, "45-degree axial neighbour");
        assert_eq!(x[corner], 0., "diagonal lateral jump exceeds 45 degrees");
        assert_eq!(x[hole], 0.);
        assert_eq!(x[kept], 1.);
        let audit = filter.audit(&grid, &x, NEVER).expect("audit");
        assert_eq!(audit.unsupported_design_voxels, 0);
        assert_eq!(
            audit.unsupported_kept_voxels, 1,
            "immutable exception reported"
        );
    }
}

#[test]
fn floating_design_is_removed_and_volume_infeasibility_is_explicit() {
    let mut grid = grid([2, 2, 3]);
    grid.kinds[..4].fill(ElementKind::Void);
    let mapping = Mapping {
        grid: &grid,
        filter: Filter::new(&grid, 1., NEVER).expect("filter"),
        projection: Projection::default(),
        overhang: BuildFilter::new(&grid, enabled(Direction::PositiveZ), NEVER)
            .expect("build filter"),
        cancelled: NEVER,
    };
    let mut x = vec![0.8; 12];
    let (density, _) = mapping.evaluate(&x, 0.).expect("map");
    assert!(density.iter().all(|v| *v == 0.));
    assert!(
        matches!(mapping.balance_volume(&mut x, 0., 0.4), Err(Error::Request(message)) if message.contains("infeasible"))
    );
    assert_eq!(x, vec![0.8; 12], "failed balancing is transactional");
}

#[test]
fn filter_projection_and_build_chain_match_volume_and_objective_finite_differences() {
    let mut grid = grid([3, 3, 3]);
    grid.kinds[0] = ElementKind::Solid;
    grid.kinds[5] = ElementKind::Void;
    for direction in Direction::ALL {
        let mapping = Mapping {
            grid: &grid,
            filter: Filter::new(&grid, 1.3, NEVER).expect("filter"),
            projection: Projection {
                method: projection::Method::SmoothHeaviside,
                sharpness: 4.,
                threshold: 0.47,
            },
            overhang: BuildFilter::new(&grid, enabled(direction), NEVER).expect("build filter"),
            cancelled: NEVER,
        };
        let x: Vec<_> = (0..27)
            .map(|i| 0.18 + ((i * 17 + 3) % 31) as f64 / 50.)
            .collect();
        let (rho, derivatives) = mapping.evaluate(&x, 4.).expect("map");
        for quadratic in [false, true] {
            let objective = |values: &[f64]| -> f64 {
                values
                    .iter()
                    .enumerate()
                    .filter(|(e, _)| grid.kinds[*e] == ElementKind::Design)
                    .map(|(_, v)| if quadratic { v * v } else { *v })
                    .sum()
            };
            let g: Vec<_> = rho
                .iter()
                .enumerate()
                .map(|(e, r)| {
                    if grid.kinds[e] != ElementKind::Design {
                        0.
                    } else if quadratic {
                        2. * r
                    } else {
                        1.
                    }
                })
                .collect();
            let analytic = mapping.gradient(&g, &derivatives).expect("gradient");
            for e in 0..27 {
                if grid.kinds[e] != ElementKind::Design {
                    continue;
                }
                let mut plus = x.clone();
                plus[e] += 1e-6;
                let mut minus = x.clone();
                minus[e] -= 1e-6;
                let finite = (objective(&mapping.evaluate(&plus, 4.).expect("plus").0)
                    - objective(&mapping.evaluate(&minus, 4.).expect("minus").0))
                    / 2e-6;
                assert!(
                    (analytic[e] - finite).abs() < 2e-7,
                    "{direction:?} {e}: {} vs {finite}",
                    analytic[e]
                );
            }
        }
    }
}

#[test]
fn ties_share_sensitivity_symmetrically_and_cancellation_covers_each_pass() {
    let grid = grid([3, 3, 2]);
    let filter = BuildFilter::new(&grid, enabled(Direction::PositiveZ), NEVER)
        .expect("filter")
        .expect("enabled");
    let mut x = vec![0.4; 18];
    x[13] = 0.8;
    let tape = filter.apply(&grid, &mut x, NEVER).expect("apply");
    let mut objective = vec![0.; 18];
    objective[13] = 1.;
    let gradient = filter.gradient(&objective, &tape, NEVER).expect("gradient");
    for e in [1, 3, 4, 5, 7] {
        assert!((gradient[e] - 0.2).abs() < 1e-12);
    }
    assert_eq!(gradient[13], 0.);
    assert!(matches!(
        filter.apply(&grid, &mut x, &|| true),
        Err(Error::Cancelled)
    ));
    assert!(matches!(
        filter.gradient(&objective, &tape, &|| true),
        Err(Error::Cancelled)
    ));
    assert!(matches!(
        filter.audit(&grid, &x, &|| true),
        Err(Error::Cancelled)
    ));
    let polls = AtomicUsize::new(0);
    assert!(matches!(
        BuildFilter::new(&grid, enabled(Direction::PositiveZ), &|| polls
            .fetch_add(1, Ordering::Relaxed)
            > 0),
        Err(Error::Cancelled)
    ));
}

#[test]
fn optimization_uses_filtered_densities_and_meets_physical_volume_with_projection() {
    let (mesh, sets, case) = crate::tests::plate();
    for direction in [Direction::PositiveZ, Direction::PositiveX] {
        let problem = Problem {
            mesh: &mesh,
            face_sets: &sets,
            load_case: &case,
            regions: &[],
            settings: Settings {
                voxel_mm: 2.,
                min_member_mm: 2.,
                volume_fraction: 0.4,
                max_iterations: 12,
                overhang: enabled(direction),
                projection: Projection {
                    method: projection::Method::SmoothHeaviside,
                    sharpness: 2.,
                    threshold: 0.5,
                },
                ..Settings::default()
            },
        };
        let result = crate::optimize(&problem, |_| true, NEVER).expect("filtered solve");
        assert!(
            (result.volume_fraction - 0.4).abs() < 0.001,
            "{}",
            result.volume_fraction
        );
        assert_eq!(
            result
                .overhang_audit
                .expect("audit")
                .unsupported_design_voxels,
            0
        );
        assert!(result.compliance_nmm.is_finite() && result.compliance_nmm > 0.);
        let physical: Vec<_> = result.density.iter().map(|v| f64::from(*v)).collect();
        assert!(
            (density::design_mean(&result.grid, &physical) - result.volume_fraction).abs() < 1e-7
        );
        for (e, kind) in result.grid.kinds.iter().enumerate() {
            match kind {
                ElementKind::Solid => assert_eq!(physical[e], 1.),
                ElementKind::Void => assert_eq!(physical[e], 0.),
                ElementKind::Design => {}
            }
        }
        assert!(matches!(
            crate::optimize(&problem, |_| false, NEVER),
            Err(Error::Cancelled)
        ));
    }
}

#[test]
fn missing_legacy_setting_defaults_off_and_unknown_modes_are_rejected() {
    let mut json = serde_json::to_value(Settings::default()).expect("json");
    json.as_object_mut().expect("settings").remove("overhang");
    let legacy: Settings = serde_json::from_value(json.clone()).expect("legacy");
    assert_eq!(legacy.overhang, Overhang::default());
    json["overhang"] = serde_json::json!({"method":"magic", "direction":"positive_z"});
    assert!(serde_json::from_value::<Settings>(json).is_err());
}
