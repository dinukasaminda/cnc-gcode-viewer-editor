use dpo_core::{LengthUnit, MeshFormat, Project, RegionMask, RegionMode, SourceAsset};
use dpo_mesh::Mesh;
use dpo_optimize::stack::{self, Method, Step};
use dpo_optimize::SearchOptions;

fn fixture() -> (Project, Mesh) {
    let bytes = include_bytes!("../../../tests/fixtures/synthetic/cube_20mm.obj");
    let mut mesh = dpo_io::import_bytes(
        bytes,
        MeshFormat::Obj,
        LengthUnit::Millimetres,
        dpo_io::ImportLimits::default(),
    )
    .expect("cube");
    for p in &mut mesh.vertices_mm {
        p[0] *= 0.5;
        p[2] *= 3.;
    }
    let project = Project {
        schema_version: dpo_core::SCHEMA_VERSION,
        name: "Stack fixture".into(),
        source: SourceAsset {
            original_name: "cuboid.obj".into(),
            sha256: "a".repeat(64),
            byte_length: 1,
            format: MeshFormat::Obj,
            input_units: LengthUnit::Millimetres,
        },
        regions: vec![RegionMask {
            id: "locked".into(),
            mode: RegionMode::FullyLocked,
            bounds_mm: dpo_mesh::inspect(&mesh).expect("bounds").bounds_mm,
            boundary_tolerance_mm: 0.05,
            protected_features: vec!["mount".into()],
        }],
        face_sets: vec![dpo_core::FaceSet {
            name: "Mount".into(),
            geometry_sha256: dpo_optimize::geometry_sha256(&mesh),
            triangle_count: 12,
            faces: vec![0, 3],
        }],
    };
    (project, mesh)
}

fn step(method: Method) -> Step {
    Step {
        method,
        options: SearchOptions {
            build_envelope_mm: [180.; 3],
            max_candidates: 24,
            seed: 42,
            overhang_angle_from_vertical_deg: 45.,
            allow_reorientation: true,
        },
    }
}

#[test]
fn sequential_stack_replays_exactly_and_preserves_source_annotations() {
    let (project, source) = fixture();
    let source_hash = dpo_optimize::geometry_sha256(&source);
    let recipe = [
        step(Method::LowestHeight),
        step(Method::LeastOverhang),
        step(Method::LargestBedContact),
    ];
    let result = stack::evaluate(&project, &source, &recipe, |_, _| true).expect("stack");
    assert_eq!(result.report.input_project, project);
    assert_eq!(result.report.source_geometry_sha256, source_hash);
    let mut replay = source.clone();
    for record in &result.report.steps {
        assert_eq!(
            record.input_geometry_sha256,
            dpo_optimize::geometry_sha256(&replay)
        );
        replay = record
            .selected
            .placement
            .apply_mesh(&replay)
            .expect("placement");
        assert_eq!(
            record.selected.geometry_sha256,
            Some(dpo_optimize::geometry_sha256(&replay))
        );
        assert_eq!(record.selected.max_edge_length_change_mm, Some(0.));
    }
    assert_eq!(
        dpo_optimize::geometry_sha256(&replay),
        result.report.output_geometry_sha256
    );
    assert_eq!(dpo_optimize::geometry_sha256(&source), source_hash);
    assert_eq!(result.mesh.triangles, source.triangles);
    assert_eq!(
        dpo_mesh::inspect(&result.mesh).expect("output").volume_mm3,
        dpo_mesh::inspect(&source).expect("source").volume_mm3
    );
    let repeated = stack::evaluate(&project, &source, &recipe, |_, _| true).expect("repeat");
    assert_eq!(
        serde_json::to_vec(&result.report).expect("json"),
        serde_json::to_vec(&repeated.report).expect("json")
    );
}

#[test]
fn objective_has_known_height_and_repetition_does_not_invent_more_improvement() {
    let (project, mesh) = fixture();
    let result = stack::evaluate(
        &project,
        &mesh,
        &[step(Method::LowestHeight), step(Method::LowestHeight)],
        |_, _| true,
    )
    .expect("stack");
    assert_eq!(
        result.report.steps[0]
            .selected
            .proxy_metrics
            .expect("metrics")
            .build_height_mm,
        10.
    );
    assert!(result.report.steps[1].selected.baseline);
    assert_eq!(
        result.report.steps[0].selected.geometry_sha256,
        result.report.steps[1].selected.geometry_sha256
    );
    let contact = stack::evaluate(
        &project,
        &mesh,
        &[step(Method::LargestBedContact)],
        |_, _| true,
    )
    .expect("contact");
    assert_eq!(
        contact.report.steps[0]
            .selected
            .proxy_metrics
            .expect("metrics")
            .bed_contact_area_mm2,
        1200.
    );
}

#[test]
fn deletion_recomputes_descendants_and_prefix_preview_does_not_mutate_recipe() {
    let (project, mesh) = fixture();
    let mut limited = step(Method::LeastOverhang);
    limited.options.max_candidates = 1;
    let recipe = [step(Method::LowestHeight), limited.clone()];
    let full = stack::evaluate(&project, &mesh, &recipe, |_, _| true).expect("full");
    let prefix = stack::evaluate(&project, &mesh, &recipe[..1], |_, _| true).expect("prefix");
    assert_eq!(
        prefix.report.output_geometry_sha256,
        full.report.steps[1].input_geometry_sha256
    );
    let removed = stack::evaluate(&project, &mesh, &[limited], |_, _| true).expect("removed");
    assert_ne!(
        removed.report.output_geometry_sha256,
        full.report.output_geometry_sha256
    );
    assert_eq!(
        removed.report.steps[0]
            .selected
            .proxy_metrics
            .expect("metrics")
            .build_height_mm,
        60.
    );
    let empty = stack::evaluate(&project, &mesh, &[], |_, _| true).expect("empty");
    assert_eq!(
        empty.report.output_geometry_sha256,
        dpo_optimize::geometry_sha256(&mesh)
    );
}

#[test]
fn cancellation_limits_invalid_bindings_and_nonfitting_steps_fail_closed() {
    let (mut project, mesh) = fixture();
    let recipe = vec![step(Method::LowestHeight); stack::MAX_STEPS + 1];
    assert!(stack::evaluate(&project, &mesh, &recipe, |_, _| true).is_err());
    assert!(matches!(
        stack::evaluate(&project, &mesh, &recipe[..2], |done, _| done < 1),
        Err(dpo_optimize::Error::Cancelled)
    ));
    let mut denied = step(Method::LowestHeight);
    denied.options.build_envelope_mm = [1.; 3];
    assert!(stack::evaluate(
        &project,
        &mesh,
        &[step(Method::LowestHeight), denied],
        |_, _| true
    )
    .is_err());
    project.face_sets[0].geometry_sha256 = "0".repeat(64);
    assert!(stack::evaluate(&project, &mesh, &recipe[..1], |_, _| true).is_err());
}

#[test]
fn without_whole_part_permission_only_baseline_placement_runs() {
    let (project, mesh) = fixture();
    let mut request = step(Method::LowestHeight);
    request.options.allow_reorientation = false;
    let result = stack::evaluate(&project, &mesh, &[request], |_, _| true).expect("baseline");
    assert_eq!(result.report.steps[0].candidates_evaluated, 1);
    assert_eq!(
        result.report.steps[0]
            .selected
            .proxy_metrics
            .expect("metrics")
            .build_height_mm,
        60.
    );
}

#[path = "stack/history_restore.rs"]
mod history_restore;
