use dpo_core::{LengthUnit, MeshFormat, Project, RegionMask, RegionMode, SourceAsset};
use dpo_io::{import_bytes, ImportLimits};
use dpo_mesh::{inspect, Mesh};
use dpo_optimize::{geometry_sha256, search, Outcome, ScreeningStatus, SearchOptions};

fn cuboid(size: [f64; 3]) -> Mesh {
    let mut mesh = import_bytes(
        include_bytes!("../../../tests/fixtures/synthetic/cube_20mm.obj"),
        MeshFormat::Obj,
        LengthUnit::Millimetres,
        ImportLimits::default(),
    )
    .unwrap();
    for point in &mut mesh.vertices_mm {
        for i in 0..3 {
            point[i] *= size[i] / 20.0;
        }
    }
    mesh
}

fn project(mesh: &Mesh) -> Project {
    Project {
        schema_version: dpo_core::SCHEMA_VERSION,
        face_sets: vec![],
        name: "Synthetic orientation test".into(),
        source: SourceAsset {
            original_name: "synthetic.obj".into(),
            sha256: "a".repeat(64),
            byte_length: 1,
            format: MeshFormat::Obj,
            input_units: LengthUnit::Millimetres,
        },
        regions: vec![RegionMask {
            id: "locked-part".into(),
            bounds_mm: inspect(mesh).unwrap().bounds_mm,
            mode: RegionMode::FullyLocked,
            boundary_tolerance_mm: 0.05,
            protected_features: vec!["interface".into()],
        }],
    }
}

fn options() -> SearchOptions {
    SearchOptions {
        build_envelope_mm: [180.; 3],
        max_candidates: 24,
        seed: 42,
        overhang_angle_from_vertical_deg: 45.,
        allow_reorientation: true,
    }
}

#[test]
fn saved_selections_preserve_geometry_permissions_and_validate_source_binding() {
    let mesh = cuboid([10., 20., 60.]);
    let mut project = project(&mesh);
    let baseline = search(&project, &mesh, options()).expect("baseline search");
    project.face_sets.push(dpo_core::FaceSet {
        name: "Mount".into(),
        geometry_sha256: geometry_sha256(&mesh),
        triangle_count: mesh.triangles.len() as u32,
        faces: vec![0, 3],
    });
    let report = search(&project, &mesh, options()).expect("annotated source search");
    assert_ne!(baseline.project_sha256, report.project_sha256);
    assert_eq!(report.input_project, project);
    assert_eq!(report.input_project.regions, baseline.input_project.regions);
    for (before, after) in baseline.candidates.iter().zip(&report.candidates) {
        assert_eq!(before.geometry_sha256, after.geometry_sha256);
        assert_eq!(before.dimensions_mm, after.dimensions_mm);
        assert_eq!(
            serde_json::to_value(before.proxy_metrics).expect("baseline metrics"),
            serde_json::to_value(after.proxy_metrics).expect("annotated metrics")
        );
    }
    project.face_sets[0].geometry_sha256 = "0".repeat(64);
    assert!(search(&project, &mesh, options())
        .expect_err("stale source set")
        .to_string()
        .contains("indexed source geometry"));
}

#[test]
fn st00_u04_st06_seeded_search_ids_order_and_budget_are_reproducible() {
    let mesh = cuboid([10., 20., 60.]);
    let project = project(&mesh);
    let first = search(&project, &mesh, options()).unwrap();
    let second = search(&project, &mesh, options()).unwrap();
    assert_eq!(
        serde_json::to_vec(&first).unwrap(),
        serde_json::to_vec(&second).unwrap()
    );
    assert_eq!(first.candidates.len(), 24);
    assert!(first.candidates[0].baseline);
    let short = search(
        &project,
        &mesh,
        SearchOptions {
            max_candidates: 4,
            ..options()
        },
    )
    .unwrap();
    assert_eq!(short.candidates.len(), 4);
    assert_eq!(
        short
            .candidates
            .iter()
            .map(|c| c.placement.rotation)
            .collect::<Vec<_>>(),
        first.candidates[..4]
            .iter()
            .map(|c| c.placement.rotation)
            .collect::<Vec<_>>()
    );
    let different_seed = search(
        &project,
        &mesh,
        SearchOptions {
            seed: 0,
            ..options()
        },
    )
    .unwrap();
    assert_ne!(first.run_id, different_seed.run_id);
    assert_ne!(
        first
            .candidates
            .iter()
            .map(|c| c.placement.rotation)
            .collect::<Vec<_>>(),
        different_seed
            .candidates
            .iter()
            .map(|c| c.placement.rotation)
            .collect::<Vec<_>>()
    );
}

#[test]
fn st01_u06_all_24_rotations_preserve_shape_winding_and_protected_regions() {
    let mut mesh = cuboid([10., 20., 60.]);
    for point in &mut mesh.vertices_mm {
        for value in point {
            *value -= 123.25;
        }
    }
    let project = project(&mesh);
    let before_mesh = geometry_sha256(&mesh);
    let before_project = serde_json::to_vec(&project).unwrap();
    let run = search(&project, &mesh, options()).unwrap();
    let mut matrices = std::collections::HashSet::new();
    for candidate in &run.candidates {
        matrices.insert(serde_json::to_string(&candidate.placement.rotation).unwrap());
        assert_eq!(candidate.status, ScreeningStatus::Screened);
        let placed = candidate.placement.apply_mesh(&mesh).unwrap();
        let diagnostics = inspect(&placed).unwrap();
        assert_eq!(diagnostics.bounds_mm.min, [0.; 3]);
        assert_eq!(diagnostics.triangle_count, 12);
        assert!((diagnostics.volume_mm3.unwrap() - 12000.).abs() < 1e-8);
        assert!((diagnostics.surface_area_mm2 - 4000.).abs() < 1e-8);
        assert_eq!(diagnostics.inconsistent_winding_edges, 0);
        assert_eq!(candidate.max_edge_length_change_mm, Some(0.));
        assert_eq!(
            candidate.geometry_sha256.as_ref().unwrap(),
            &geometry_sha256(&placed)
        );
        assert!(candidate.slicer_metrics.is_none());
        assert!(candidate.structural_results.is_none());
    }
    assert_eq!(matrices.len(), 24);
    assert_eq!(before_mesh, geometry_sha256(&mesh));
    assert_eq!(before_project, serde_json::to_vec(&project).unwrap());
    assert_eq!(
        before_project,
        serde_json::to_vec(&run.input_project).unwrap()
    );
}

#[test]
fn st06_pareto_height_improvement_and_equal_cube_no_improvement() {
    let mesh = cuboid([10., 20., 60.]);
    let run = search(&project(&mesh), &mesh, options()).unwrap();
    assert_eq!(run.outcome, Outcome::ProxyTradeoffsFound);
    assert!(!run.candidates[0].on_proxy_pareto_front);
    assert!(run
        .candidates
        .iter()
        .filter(|c| c.on_proxy_pareto_front)
        .all(|c| {
            let m = c.proxy_metrics.unwrap();
            m.build_height_mm == 10. && m.overhang_area_proxy_mm2 == 0.
        }));
    let cube = cuboid([20.; 3]);
    let run = search(&project(&cube), &cube, options()).unwrap();
    assert_eq!(run.outcome, Outcome::NoProxyImprovement);
    assert_eq!(run.pareto_candidate_ids.len(), 24);
}

#[test]
fn ac08_bed_rejections_are_excluded_even_if_lower_height() {
    let mesh = cuboid([10., 20., 60.]);
    let run = search(
        &project(&mesh),
        &mesh,
        SearchOptions {
            build_envelope_mm: [10., 20., 60.],
            ..options()
        },
    )
    .unwrap();
    assert!(run
        .candidates
        .iter()
        .any(|c| c.status == ScreeningStatus::Rejected));
    assert!(run
        .candidates
        .iter()
        .filter(|c| c.status == ScreeningStatus::Rejected)
        .all(|c| {
            !c.on_proxy_pareto_front
                && !run.pareto_candidate_ids.contains(&c.id)
                && c.proxy_metrics.is_none()
        }));
    assert_eq!(run.outcome, Outcome::NoProxyImprovement);
    let run = search(
        &project(&mesh),
        &mesh,
        SearchOptions {
            build_envelope_mm: [5.; 3],
            ..options()
        },
    )
    .unwrap();
    assert_eq!(run.outcome, Outcome::NoFittingOrientation);
    assert!(run.pareto_candidate_ids.is_empty());
}

#[test]
fn orientation_can_fit_when_original_does_not() {
    let mesh = cuboid([60., 20., 10.]);
    let run = search(
        &project(&mesh),
        &mesh,
        SearchOptions {
            build_envelope_mm: [20., 60., 10.],
            ..options()
        },
    )
    .unwrap();
    assert_eq!(run.candidates[0].status, ScreeningStatus::Rejected);
    assert_eq!(run.outcome, Outcome::FittingOrientationsFound);
    assert!(!run.pareto_candidate_ids.is_empty());
}

#[test]
fn no_reorientation_without_explicit_permission() {
    let mesh = cuboid([10., 20., 60.]);
    let run = search(
        &project(&mesh),
        &mesh,
        SearchOptions {
            allow_reorientation: false,
            ..options()
        },
    )
    .unwrap();
    assert_eq!(run.candidates.len(), 1);
    assert_eq!(run.outcome, Outcome::NoProxyImprovement);
    assert_eq!(
        run.candidates[0].proxy_metrics.unwrap().build_height_mm,
        60.
    );
}

#[test]
fn invalid_inputs_and_open_baseline_are_errors() {
    let mesh = cuboid([10., 20., 60.]);
    let project = project(&mesh);
    for invalid in [
        SearchOptions {
            max_candidates: 0,
            ..options()
        },
        SearchOptions {
            max_candidates: 25,
            ..options()
        },
        SearchOptions {
            build_envelope_mm: [f64::NAN; 3],
            ..options()
        },
        SearchOptions {
            overhang_angle_from_vertical_deg: f64::INFINITY,
            ..options()
        },
        SearchOptions {
            overhang_angle_from_vertical_deg: 0.,
            ..options()
        },
        SearchOptions {
            overhang_angle_from_vertical_deg: 90.,
            ..options()
        },
    ] {
        assert!(search(&project, &mesh, invalid).is_err());
    }
    let mut open = mesh.clone();
    open.triangles.pop();
    open.objects[0].triangle_count -= 1;
    assert!(search(&project, &open, options())
        .unwrap_err()
        .to_string()
        .contains("repair"));
    let mut inverted = mesh.clone();
    for t in &mut inverted.triangles {
        t.swap(0, 1);
    }
    assert!(search(&project, &inverted, options()).is_err());
    let mut oversized = mesh.clone();
    oversized.triangles = vec![[0, 1, 2]; dpo_optimize::MAX_TRIANGLES + 1];
    assert!(search(&project, &oversized, options())
        .unwrap_err()
        .to_string()
        .contains("250000"));
}

#[test]
fn controlled_search_reports_progress_cancels_and_matches_cli_engine() {
    let mesh = cuboid([10., 20., 60.]);
    let project = project(&mesh);
    let original = geometry_sha256(&mesh);
    for stop in [0, 3, 24] {
        let mut progress = Vec::new();
        let result =
            dpo_optimize::search_with_control(&project, &mesh, options(), |done, total| {
                assert_eq!(total, 24);
                progress.push(done);
                done < stop
            });
        assert!(matches!(result, Err(dpo_optimize::Error::Cancelled)));
        assert_eq!(progress, (0..=stop).collect::<Vec<_>>());
        assert_eq!(geometry_sha256(&mesh), original);
    }
    let mut progress = Vec::new();
    let report = dpo_optimize::search_with_control(&project, &mesh, options(), |done, _| {
        progress.push(done);
        true
    })
    .unwrap();
    assert_eq!(progress, (0..=24).collect::<Vec<_>>());
    assert_eq!(
        serde_json::to_vec(&report).unwrap(),
        serde_json::to_vec(&search(&project, &mesh, options()).unwrap()).unwrap()
    );
}

#[test]
fn overhang_maps_reproduce_every_screened_candidate_proxy() {
    let mesh = import_bytes(
        include_bytes!("../../../tests/fixtures/synthetic/overhang_ledge.obj"),
        MeshFormat::Obj,
        LengthUnit::Millimetres,
        ImportLimits::default(),
    )
    .expect("ledge fixture");
    let report = search(&project(&mesh), &mesh, options()).expect("ledge search");
    let mut checked = 0;
    for candidate in &report.candidates {
        let Some(metrics) = candidate.proxy_metrics else {
            continue;
        };
        let placed = candidate
            .placement
            .apply_mesh(&mesh)
            .expect("placed candidate");
        let map = dpo_optimize::overhang::overhang_map(&placed, 45., || false).expect("map");
        let tolerance = 1e-9 * metrics.overhang_area_proxy_mm2.max(1.);
        assert!((map.overhang_area_mm2 - metrics.overhang_area_proxy_mm2).abs() <= tolerance);
        assert!(
            (map.bed_contact_area_mm2 - metrics.bed_contact_area_mm2).abs()
                <= 1e-9 * map.surface_area_mm2
        );
        checked += 1;
    }
    assert!(
        checked > 1,
        "baseline and reoriented candidates are compared"
    );
    // The baseline keeps its documented 200 mm² underside; some side placement removes it.
    assert!(report
        .candidates
        .iter()
        .filter_map(|c| c.proxy_metrics)
        .any(|m| m.overhang_area_proxy_mm2 == 0.));
}
