use crate::density::{self, Mapping};
use crate::filter::Filter;
use crate::grid::{ElementKind, Grid};
use crate::projection::{Method, Projection};
use crate::{Error, Problem, Settings};
use std::sync::atomic::{AtomicUsize, Ordering};

const NEVER: &(dyn Fn() -> bool + Sync) = &|| false;
fn projection(beta: f64) -> Projection {
    Projection {
        method: Method::SmoothHeaviside,
        sharpness: beta,
        threshold: 0.5,
    }
}

#[test]
fn projection_endpoints_monotonicity_sharpening_and_derivatives() {
    for eta in [0.1, 0.5, 0.9] {
        for beta in [1., 4., 16.] {
            let p = Projection {
                threshold: eta,
                ..projection(beta)
            };
            assert_eq!(p.value(0., beta).0, 0.);
            assert!((p.value(1., beta).0 - 1.).abs() < 1e-12);
            let mut previous = 0.;
            for i in 1..100 {
                let x = i as f64 / 100.;
                let (v, derivative) = p.value(x, beta);
                assert!((previous..=1.).contains(&v));
                let finite = (p.value(x + 1e-6, beta).0 - p.value(x - 1e-6, beta).0) / 2e-6;
                assert!((finite - derivative).abs() < 2e-8, "{x}, {beta}, {eta}");
                previous = v;
            }
        }
    }
    let p = projection(8.);
    assert!(p.value(0.2, 8.).0 < p.value(0.2, 1.).0);
    assert!(p.value(0.8, 8.).0 > p.value(0.8, 1.).0);
    assert_eq!(p.value(0.23, 0.), (0.23, 1.));
}

#[test]
fn composed_volume_and_objective_gradients_match_finite_differences_with_passive_cells() {
    let mut grid = Grid {
        origin: [0.; 3],
        voxel_mm: 1.,
        cells: [4, 3, 2],
        kinds: vec![ElementKind::Design; 24],
    };
    grid.kinds[0] = ElementKind::Solid;
    grid.kinds[3] = ElementKind::Void;
    let mapping = Mapping {
        grid: &grid,
        filter: Filter::new(&grid, 1.6, NEVER).expect("filter"),
        projection: projection(4.),
        overhang: None,
        cancelled: NEVER,
    };
    let x: Vec<_> = grid
        .kinds
        .iter()
        .enumerate()
        .map(|(i, k)| match k {
            ElementKind::Solid => 1.,
            ElementKind::Void => 0.,
            _ => 0.2 + i as f64 / 50.,
        })
        .collect();
    let (physical, derivatives) = mapping.evaluate(&x, 4.).expect("map");
    assert_eq!(physical[0], 1.);
    assert_eq!(physical[3], 0.);
    for quadratic in [false, true] {
        let g: Vec<_> = physical
            .iter()
            .map(|v| if quadratic { 2. * v } else { 1. })
            .collect();
        let analytic = mapping.gradient(&g, &derivatives).expect("gradient");
        let objective = |v: &[f64]| {
            v.iter()
                .enumerate()
                .filter(|(i, _)| grid.kinds[*i] == ElementKind::Design)
                .map(|(_, v)| if quadratic { v * v } else { *v })
                .sum::<f64>()
        };
        for i in 0..x.len() {
            if grid.kinds[i] != ElementKind::Design {
                continue;
            }
            let mut plus = x.clone();
            plus[i] += 1e-6;
            let mut minus = x.clone();
            minus[i] -= 1e-6;
            let finite = (objective(&mapping.evaluate(&plus, 4.).expect("plus").0)
                - objective(&mapping.evaluate(&minus, 4.).expect("minus").0))
                / 2e-6;
            assert!(
                (analytic[i] - finite).abs() < 1e-7,
                "{i}: {} vs {finite}",
                analytic[i]
            );
        }
    }
}

#[test]
fn projection_solve_preserves_volume_passive_cells_symmetry_and_reduces_grayness() {
    let (mesh, sets, case) = crate::tests::plate();
    let mut problem = Problem {
        mesh: &mesh,
        face_sets: &sets,
        load_case: &case,
        regions: &[],
        settings: Settings {
            voxel_mm: 1.,
            min_member_mm: 1.5,
            volume_fraction: 0.4,
            max_iterations: 80,
            ..Settings::default()
        },
    };
    let baseline = crate::optimize(&problem, |_| true, NEVER).expect("off");
    problem.settings.projection = projection(8.);
    let mut reports = Vec::new();
    let result = crate::optimize(
        &problem,
        |p| {
            reports.push(p);
            true
        },
        NEVER,
    )
    .expect("projected");
    assert_eq!(result.projection_beta, 8.);
    assert!(
        (result.volume_fraction - 0.4).abs() < 0.001,
        "{}",
        result.volume_fraction
    );
    assert!(
        result.grayness < baseline.grayness,
        "{} vs {}",
        result.grayness,
        baseline.grayness
    );
    assert!(reports.iter().any(|p| p.projection_beta == 1.));
    assert!(reports.iter().any(|p| p.projection_beta == 8.));
    for (e, kind) in result.grid.kinds.iter().enumerate() {
        match kind {
            ElementKind::Solid => assert_eq!(result.density[e], 1.),
            ElementKind::Void => assert_eq!(result.density[e], 0.),
            _ => {}
        }
        let [i, j, k] = result.grid.ijk(e);
        let mirror = result.grid.element(i, 9 - j, k);
        assert!((result.density[e] - result.density[mirror]).abs() < 1e-3);
    }
    let density: Vec<_> = result.density.iter().map(|v| f64::from(*v)).collect();
    assert!((density::design_mean(&result.grid, &density) - result.volume_fraction).abs() < 1e-7);
    assert!(result.compliance_nmm.is_finite() && result.max_displacement_mm > 0.);
}

#[test]
fn short_runs_report_actual_beta_and_do_not_claim_full_convergence() {
    let (mesh, sets, case) = crate::tests::plate();
    let problem = Problem {
        mesh: &mesh,
        face_sets: &sets,
        load_case: &case,
        regions: &[],
        settings: Settings {
            voxel_mm: 2.,
            min_member_mm: 2.,
            max_iterations: 1,
            projection: projection(16.),
            ..Settings::default()
        },
    };
    let result = crate::optimize(&problem, |_| true, NEVER).expect("short solve");
    assert!(matches!(
        crate::optimize(&problem, |_| false, NEVER),
        Err(Error::Cancelled)
    ));
    assert_eq!(result.projection_beta, 1.);
    assert!(!result.converged);
    assert!((result.volume_fraction - 0.3).abs() < 0.001);
}

#[test]
fn filter_budget_cancellation_and_unattainable_volume_fail_explicitly() {
    let grid = Grid {
        origin: [0.; 3],
        voxel_mm: 1.,
        cells: [50; 3],
        kinds: vec![ElementKind::Design; 125000],
    };
    assert!(matches!(
        Filter::new(&grid, 1000., NEVER),
        Err(Error::Request(_))
    ));
    let polls = AtomicUsize::new(0);
    assert!(matches!(
        Filter::new(&grid, 1.5, &|| polls.fetch_add(1, Ordering::Relaxed) > 2),
        Err(Error::Cancelled)
    ));
    let grid = Grid {
        origin: [0.; 3],
        voxel_mm: 1.,
        cells: [2, 1, 1],
        kinds: vec![ElementKind::Solid, ElementKind::Design],
    };
    let mapping = Mapping {
        grid: &grid,
        filter: Filter::new(&grid, 10., NEVER).expect("small filter"),
        projection: projection(8.),
        overhang: None,
        cancelled: NEVER,
    };
    assert!(mapping.balance_volume(&mut [1., 0.3], 8., 0.05).is_err());
}

#[test]
fn projection_validation_and_legacy_settings_decode() {
    let original = Settings::default();
    let mut json = serde_json::to_value(original).expect("json");
    json.as_object_mut().expect("object").remove("projection");
    let legacy: Settings = serde_json::from_value(json).expect("older settings");
    assert_eq!(legacy.projection.method, Method::Off);
    for (sharpness, threshold) in [(0., 0.5), (17., 0.5), (8., 0.), (8., 1.), (f64::NAN, 0.5)] {
        let bad = Projection {
            sharpness,
            threshold,
            ..projection(8.)
        };
        assert!(bad.validate().is_err());
    }
}

#[test]
fn projected_compliance_chain_matches_finite_difference_fe_solves() {
    compliance_chain(crate::overhang::Overhang::default());
}

#[test]
fn build_filtered_compliance_chain_matches_finite_difference_fe_solves() {
    compliance_chain(crate::overhang::Overhang {
        method: crate::overhang::Method::Voxel45,
        direction: crate::overhang::Direction::PositiveZ,
    });
}

fn compliance_chain(overhang: crate::overhang::Overhang) {
    use crate::element;
    use crate::solver::{self, Operator};
    let (mut grid, loads) = crate::tests::bar([3, 2, 2], 1., [1., 0., -0.2]);
    grid.kinds.fill(ElementKind::Design);
    let mapping = Mapping {
        grid: &grid,
        filter: Filter::new(&grid, 1.5, NEVER).expect("filter"),
        projection: projection(4.),
        overhang: crate::overhang::BuildFilter::new(&grid, overhang, NEVER).expect("build filter"),
        cancelled: NEVER,
    };
    let dofs = solver::dof_table(&grid);
    let ke = element::unit_stiffness(0.3);
    let evaluate = |x: &[f64]| {
        let (physical, derivative) = mapping.evaluate(x, 4.).expect("densities");
        let scale: Vec<_> = physical
            .iter()
            .map(|rho| 0.001 + rho.powi(3) * 999.999)
            .collect();
        let op = Operator {
            grid: &grid,
            ke: &ke,
            dofs: &dofs,
            scale: &scale,
            mask: &loads.fixed,
        };
        let mut u = vec![0.; loads.forces.len()];
        solver::solve(&op, &loads.forces, &mut u, 1e-11, 10000, NEVER).expect("FE solve");
        let compliance: f64 = loads.forces.iter().zip(&u).map(|(f, u)| f * u).sum();
        let dc: Vec<_> = physical
            .iter()
            .enumerate()
            .map(|(e, rho)| -3. * rho.powi(2) * 999.999 * op.element_energy(e, &u))
            .collect();
        (
            compliance,
            mapping.gradient(&dc, &derivative).expect("chain"),
        )
    };
    let x: Vec<_> = (0..12).map(|i| 0.3 + i as f64 / 50.).collect();
    let (_, gradient) = evaluate(&x);
    for i in 0..x.len() {
        let mut plus = x.clone();
        plus[i] += 1e-5;
        let mut minus = x.clone();
        minus[i] -= 1e-5;
        let finite = (evaluate(&plus).0 - evaluate(&minus).0) / 2e-5;
        assert!(
            (finite - gradient[i]).abs() / finite.abs().max(1e-9) < 1e-5,
            "{i}: {finite} vs {}",
            gradient[i]
        );
    }
}
