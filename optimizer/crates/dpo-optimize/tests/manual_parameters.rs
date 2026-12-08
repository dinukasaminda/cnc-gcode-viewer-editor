use dpo_core::{
    LengthUnit, MeshFormat, PrinterProfile, Project, RegionMask, RegionMode, SourceAsset,
};
use dpo_optimize::manual::{self, InfillPattern, Parameters, Request, Slicer};

#[test]
fn stale_named_face_bindings_cannot_produce_a_manual_plan() {
    let (mut project, mesh, request) = fixture();
    project.face_sets.push(dpo_core::FaceSet {
        name: "Mount".into(),
        geometry_sha256: "0".repeat(64),
        triangle_count: mesh.triangles.len() as u32,
        faces: vec![0],
    });
    assert!(manual::generate(&project, &mesh, request).is_err());
}

fn fixture() -> (Project, dpo_mesh::Mesh, Request) {
    let bytes = include_bytes!("../../../tests/fixtures/synthetic/cube_20mm.obj");
    let mesh = dpo_io::import_bytes(
        bytes,
        MeshFormat::Obj,
        LengthUnit::Millimetres,
        dpo_io::ImportLimits::default(),
    )
    .expect("cube");
    let project = Project {
        schema_version: dpo_core::SCHEMA_VERSION,
        name: "Manual parameters".into(),
        face_sets: vec![],
        source: SourceAsset {
            original_name: "cube.obj".into(),
            sha256: dpo_io::sha256(bytes),
            byte_length: bytes.len() as u64,
            format: MeshFormat::Obj,
            input_units: LengthUnit::Millimetres,
        },
        regions: vec![RegionMask {
            id: "slicer-only".into(),
            mode: RegionMode::SlicerOnly,
            bounds_mm: dpo_mesh::inspect(&mesh).expect("inspect").bounds_mm,
            boundary_tolerance_mm: 0.05,
            protected_features: vec![],
        }],
    };
    let request = Request {
        printer: PrinterProfile {
            schema_version: 1,
            name: "Synthetic printer".into(),
            revision: "1".into(),
            build_envelope_mm: [180.; 3],
            nozzle_diameter_mm: 0.4,
            layer_height_range_mm: [0.1, 0.3],
        },
        slicer: Slicer::BambuStudio,
        material: "PLA".into(),
        baseline: Parameters {
            layer_height_mm: 0.2,
            wall_loops: 3,
            top_shell_layers: 5,
            bottom_shell_layers: 3,
            infill_percent: 20,
            infill_pattern: InfillPattern::Gyroid,
            enable_support: true,
        },
        trial_infill_percent: 10,
        trial_layer_height_mm: 0.24,
    };
    (project, mesh, request)
}

#[test]
fn manual_trials_are_deterministic_unranked_and_preserve_geometry_and_baseline() {
    let (project, mesh, request) = fixture();
    let hash = dpo_mesh::geometry_sha256(&mesh);
    let a = manual::generate(&project, &mesh, request.clone()).expect("plan");
    let b = manual::generate(&project, &mesh, request.clone()).expect("repeat");
    assert_eq!(
        serde_json::to_vec(&a).expect("json"),
        serde_json::to_vec(&b).expect("json")
    );
    assert_eq!(a.trials.len(), 4);
    assert_eq!(a.trials[0].parameters, request.baseline);
    assert_eq!(a.trials[1].parameters.infill_percent, 10);
    assert_eq!(a.trials[1].parameters.layer_height_mm, 0.2);
    assert_eq!(a.trials[2].parameters.infill_percent, 20);
    assert_eq!(a.trials[3].parameters.layer_height_mm, 0.24);
    for t in &a.trials {
        assert_eq!(t.parameters.wall_loops, 3);
        assert_eq!(t.parameters.top_shell_layers, 5);
        assert_eq!(t.parameters.bottom_shell_layers, 3);
        assert!(t.parameters.enable_support);
    }
    assert_eq!(a.input_project, project);
    assert_eq!(dpo_mesh::geometry_sha256(&mesh), hash);
    assert!(a.slicer_metrics.is_none());
    assert!(a.structural_results.is_none());
}

#[test]
fn locked_overlap_uncovered_space_and_restrictive_boundaries_block_trials() {
    let (mut project, mesh, request) = fixture();
    for mode in [
        RegionMode::FullyEditable,
        RegionMode::ExteriorFrozen,
        RegionMode::SlicerOnly,
        RegionMode::FullyLocked,
    ] {
        project.regions[0].mode = mode;
        let plan = manual::generate(&project, &mesh, request.clone()).expect("plan");
        assert_eq!(
            plan.trials.len(),
            if mode == RegionMode::FullyLocked {
                1
            } else {
                4
            }
        );
    }
    project.regions[0].mode = RegionMode::SlicerOnly;
    let mut lock = project.regions[0].clone();
    lock.id = "locked-mount".into();
    lock.mode = RegionMode::FullyLocked;
    lock.bounds_mm.min = lock.bounds_mm.max;
    project.regions.push(lock);
    let plan = manual::generate(&project, &mesh, request.clone()).expect("locked boundary");
    assert_eq!(plan.trials.len(), 1);
    assert_eq!(
        plan.policy_denials[0].region_id.as_deref(),
        Some("locked-mount")
    );
    project.regions.clear();
    assert_eq!(
        manual::generate(&project, &mesh, request)
            .expect("uncovered")
            .trials
            .len(),
        1
    );
}

#[test]
fn invalid_requests_fail_and_equal_trials_are_deduplicated() {
    let (project, mesh, mut request) = fixture();
    for bad in [f64::NAN, 0., 0.4, 0.19] {
        request.trial_layer_height_mm = bad;
        assert!(manual::generate(&project, &mesh, request.clone()).is_err());
    }
    request.trial_layer_height_mm = request.baseline.layer_height_mm;
    request.trial_infill_percent = request.baseline.infill_percent;
    assert_eq!(
        manual::generate(&project, &mesh, request.clone())
            .expect("equal")
            .trials
            .len(),
        1
    );
    request.trial_infill_percent = 101;
    assert!(request.validate().is_err());
    request.trial_infill_percent = 10;
    request.baseline.wall_loops = 0;
    assert!(request.validate().is_err());
    request.baseline.wall_loops = 2;
    request.material = "\ninvalid".into();
    assert!(request.validate().is_err());
}

#[test]
fn manual_text_carries_target_material_source_and_explicit_evidence_limits() {
    let (project, mesh, mut request) = fixture();
    request.slicer = Slicer::CrealityPrint;
    request.material = "Custom PETG profile".into();
    request.printer.build_envelope_mm = [10.; 3];
    let plan = manual::generate(&project, &mesh, request).expect("plan");
    assert!(!plan.fits_envelope_after_translation);
    let text = manual::parameter_text(&plan, 1).expect("text");
    for expected in [
        "Creality Print",
        "Custom PETG profile",
        "Sparse infill density (%): 10 [20]",
        "No slicer is launched",
        "No print-time, mass, cost or strength improvement",
        &plan.source_geometry_sha256,
    ] {
        assert!(text.contains(expected), "missing {expected}");
    }
    assert!(manual::parameter_text(&plan, 4).is_err());
}

#[test]
fn reported_results_require_exact_trial_count_and_explicit_evidence_status() {
    use dpo_optimize::manual_results::{self, Comparison};
    let (project, mesh, request) = fixture();
    let plan = manual::generate(&project, &mesh, request).expect("plan");
    assert!(manual_results::report(&plan, &[]).is_err());
    assert!(manual_results::report(&plan, &[None]).is_err());
    let report = manual_results::report(&plan, &vec![None; plan.trials.len()]).expect("report");
    assert!(!report.verified_by_application);
    assert_eq!(report.evidence, "user_reported_slicer_estimates");
    assert!(report
        .comparisons
        .iter()
        .all(|v| matches!(v, Comparison::MissingBaseline)));
}

#[path = "manual_parameters/restore.rs"]
mod restore;
