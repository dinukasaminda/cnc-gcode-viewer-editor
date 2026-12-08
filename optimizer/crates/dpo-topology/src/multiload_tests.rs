use crate::case_solver::Cases;
use crate::load_study::{Mode, Selection, Weight, WeightedCase};
use crate::{element, solver, Error, Grid, Problem, Settings};
use dpo_core::{LoadCase, LoadKind};

const NEVER: &(dyn Fn() -> bool + Sync) = &|| false;

fn settings() -> Settings {
    Settings {
        voxel_mm: 2.,
        min_member_mm: 2.,
        max_iterations: 3,
        volume_fraction: 0.4,
        ..Settings::default()
    }
}

fn opposite(case: &LoadCase) -> LoadCase {
    let mut other = case.clone();
    other.name = "Opposite".into();
    other.loads[0].applied = LoadKind::Force {
        newtons: [0., 0., 10.],
    };
    other
}

#[test]
fn opposite_loads_do_not_cancel_and_uniform_weight_scaling_preserves_the_design() {
    let (mesh, sets, case) = crate::tests::plate();
    let other = opposite(&case);
    let problem = Problem {
        mesh: &mesh,
        face_sets: &sets,
        load_case: &case,
        regions: &[],
        settings: settings(),
    };
    let single = crate::optimize(&problem, |_| true, NEVER).expect("single");
    for scale in [1., 10.] {
        let cases = [
            WeightedCase {
                case: &case,
                weight: 3. * scale,
            },
            WeightedCase {
                case: &other,
                weight: scale,
            },
        ];
        let result = crate::optimize_weighted(&problem, &cases, |_| true, NEVER).expect("weighted");
        assert!(result.compliance_nmm > 0.);
        assert!((result.compliance_nmm / single.compliance_nmm - 1.).abs() < 1e-7);
        for (a, b) in result.density.iter().zip(&single.density) {
            assert!((a - b).abs() < 1e-6);
        }
        assert_eq!(result.load_cases.len(), 2);
        assert_eq!(result.load_cases[0].normalized_weight, 0.75);
        assert_eq!(result.load_cases[1].normalized_weight, 0.25);
        assert!((result.volume_fraction - 0.4).abs() < 0.001);
        let mean: f64 = result
            .load_cases
            .iter()
            .map(|c| c.normalized_weight * c.compliance_nmm)
            .sum();
        assert_eq!(mean, result.compliance_nmm);
    }
}

#[test]
fn each_case_keeps_its_own_supports_and_reports_final_state_estimates() {
    let (mesh, sets, case) = crate::tests::plate();
    let mut reverse = case.clone();
    reverse.name = "Other mount".into();
    reverse.fixed = vec!["Tip".into()];
    reverse.loads[0].face_set = "Wall".into();
    reverse.loads[0].applied = LoadKind::Force {
        newtons: [2., 0., -20.],
    };
    let cases = [
        WeightedCase {
            case: &case,
            weight: 1.,
        },
        WeightedCase {
            case: &reverse,
            weight: 3.,
        },
    ];
    let settings = settings();
    let problem = Problem {
        mesh: &mesh,
        face_sets: &sets,
        load_case: &case,
        regions: &[],
        settings,
    };
    let result =
        crate::optimize_weighted(&problem, &cases, |_| true, NEVER).expect("independent supports");
    let grid = &result.grid;
    let scale: Vec<_> = result
        .density
        .iter()
        .map(|r| {
            settings.voxel_mm
                * settings.material.youngs_modulus_mpa
                * (1e-6 + f64::from(*r).powi(3) * (1. - 1e-6))
        })
        .collect();
    let ke = element::unit_stiffness(settings.material.poissons_ratio);
    let dofs = solver::dof_table(grid);
    for (i, entry) in cases.iter().enumerate() {
        let mut independent = Cases::new(grid, &problem, &[*entry], NEVER).expect("one case");
        let eval = independent
            .solve(grid, &ke, &dofs, &scale, NEVER)
            .expect("solve returned densities");
        assert!((eval.compliance / result.load_cases[i].compliance_nmm - 1.).abs() < 1e-5);
        assert!(result.load_cases[i].max_displacement_mm > 0.);
    }
    let max = result
        .load_cases
        .iter()
        .map(|c| c.max_displacement_mm)
        .fold(0., f64::max);
    assert_eq!(result.max_displacement_mm, max);
}

#[test]
fn weighted_compliance_sensitivity_matches_independent_finite_difference_solves() {
    let (mesh, sets, case) = crate::tests::plate();
    let mut other = opposite(&case);
    other.loads[0].applied = LoadKind::Force {
        newtons: [5., 3., 0.],
    };
    let cases = [
        WeightedCase {
            case: &case,
            weight: 2.,
        },
        WeightedCase {
            case: &other,
            weight: 1.,
        },
    ];
    let problem = Problem {
        mesh: &mesh,
        face_sets: &sets,
        load_case: &case,
        regions: &[],
        settings: settings(),
    };
    let grid = Grid::build(&problem, &cases, NEVER).expect("grid");
    let dofs = solver::dof_table(&grid);
    let ke = element::unit_stiffness(0.3);
    let evaluate = |rho: &[f64]| {
        let scale: Vec<_> = rho.iter().map(|r| 0.001 + r.powi(3) * 999.999).collect();
        Cases::new(&grid, &problem, &cases, NEVER)
            .expect("cases")
            .solve(&grid, &ke, &dofs, &scale, NEVER)
            .expect("solve")
    };
    let rho: Vec<_> = (0..grid.kinds.len())
        .map(|e| 0.4 + (e % 7) as f64 / 30.)
        .collect();
    let evaluated = evaluate(&rho);
    for e in [0, 10, 42, 80, 149] {
        let mut plus = rho.clone();
        plus[e] += 1e-4;
        let mut minus = rho.clone();
        minus[e] -= 1e-4;
        let finite = (evaluate(&plus).compliance - evaluate(&minus).compliance) / 2e-4;
        let analytic = -3. * rho[e].powi(2) * 999.999 * evaluated.energy[e];
        assert!(
            (finite - analytic).abs() / analytic.abs().max(1e-8) < 0.002,
            "{e}: {finite} vs {analytic}"
        );
    }
}

#[test]
fn invalid_weights_missing_cases_resource_limits_and_cancellation_are_rejected() {
    let (mesh, sets, case) = crate::tests::plate();
    let other = opposite(&case);
    let problem = Problem {
        mesh: &mesh,
        face_sets: &sets,
        load_case: &case,
        regions: &[],
        settings: settings(),
    };
    for weight in [0., -1., 1001., f64::NAN, f64::INFINITY] {
        assert!(crate::optimize_weighted(
            &problem,
            &[WeightedCase {
                case: &case,
                weight
            }],
            |_| true,
            NEVER
        )
        .is_err());
    }
    let entry = WeightedCase {
        case: &case,
        weight: 1.,
    };
    assert!(crate::optimize_weighted(&problem, &[], |_| true, NEVER).is_err());
    assert!(crate::optimize_weighted(&problem, &[entry; 9], |_| true, NEVER).is_err());
    assert!(crate::optimize_weighted(&problem, &[entry; 2], |_| true, NEVER).is_err());
    let cases = [
        entry,
        WeightedCase {
            case: &other,
            weight: 1.,
        },
    ];
    assert!(matches!(
        crate::optimize_weighted(&problem, &cases, |_| true, &|| true),
        Err(Error::Cancelled)
    ));
    assert!(matches!(
        crate::optimize_weighted(&problem, &cases, |_| false, NEVER),
        Err(Error::Cancelled)
    ));
    let enormous = Grid {
        cells: [400; 3],
        origin: [0.; 3],
        voxel_mm: 1.,
        kinds: Vec::new(),
    };
    assert!(
        matches!(Cases::new(&enormous, &problem, &cases, NEVER), Err(Error::Request(message)) if message.contains("budget"))
    );
    let selection = Selection {
        mode: Mode::Weighted,
        weights: vec![Weight {
            case_name: "Missing".into(),
            weight: 1.,
        }],
    };
    assert!(selection.resolve(&[case], 0).is_err());
}

#[test]
fn all_included_support_and_load_faces_contribute_solid_skin() {
    let (mesh, mut sets, case) = crate::tests::plate();
    let faces = mesh
        .triangles
        .iter()
        .enumerate()
        .filter(|(_, t)| t.iter().all(|v| mesh.vertices_mm[*v][2] == 4.))
        .map(|(f, _)| f as u32)
        .collect();
    sets.push(dpo_core::FaceSet {
        name: "Top".into(),
        geometry_sha256: dpo_mesh::geometry_sha256(&mesh),
        triangle_count: mesh.triangles.len() as u32,
        faces,
    });
    let mut other = opposite(&case);
    other.loads[0].face_set = "Top".into();
    let problem = Problem {
        mesh: &mesh,
        face_sets: &sets,
        load_case: &case,
        regions: &[],
        settings: Settings {
            voxel_mm: 1.,
            ..settings()
        },
    };
    let one = [WeightedCase {
        case: &case,
        weight: 1.,
    }];
    let both = [
        one[0],
        WeightedCase {
            case: &other,
            weight: 1.,
        },
    ];
    let single = Grid::build(&problem, &one, NEVER).expect("single grid");
    let multi = Grid::build(&problem, &both, NEVER).expect("union grid");
    assert!(multi.count(crate::ElementKind::Solid) > single.count(crate::ElementKind::Solid));
    for (e, kind) in single.kinds.iter().enumerate() {
        if *kind == crate::ElementKind::Solid {
            assert_eq!(multi.kinds[e], *kind);
        }
    }
}
