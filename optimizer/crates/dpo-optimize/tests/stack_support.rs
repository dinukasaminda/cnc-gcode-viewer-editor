//! The support-mark stack objective on the synthetic C-bracket shelf.
use dpo_core::{LengthUnit, MeshFormat, Project, RegionMask, RegionMode, SourceAsset};
use dpo_mesh::Mesh;
use dpo_optimize::stack::{self, Method, Step};
use dpo_optimize::{overhang, support_landing, ScreeningStatus, SearchOptions};

fn shelf() -> (Project, Mesh) {
    let bytes = include_bytes!("../../../tests/fixtures/synthetic/support_shelf.obj");
    let mesh = dpo_io::import_bytes(
        bytes,
        MeshFormat::Obj,
        LengthUnit::Millimetres,
        dpo_io::ImportLimits::default(),
    )
    .expect("shelf");
    let project = Project {
        schema_version: dpo_core::SCHEMA_VERSION,
        name: "Support shelf".into(),
        source: SourceAsset {
            original_name: "support_shelf.obj".into(),
            sha256: "b".repeat(64),
            byte_length: bytes.len() as u64,
            format: MeshFormat::Obj,
            input_units: LengthUnit::Millimetres,
        },
        regions: vec![RegionMask {
            id: "locked".into(),
            mode: RegionMode::FullyLocked,
            bounds_mm: dpo_mesh::inspect(&mesh).expect("bounds").bounds_mm,
            boundary_tolerance_mm: 0.05,
            protected_features: vec![],
        }],
        face_sets: vec![],
    };
    (project, mesh)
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

fn marks(mesh: &Mesh) -> f64 {
    let map = overhang::overhang_map(mesh, 45., || false).expect("map");
    support_landing::support_landing(mesh, &map, None, || false)
        .expect("landing")
        .over_part_area_mm2
}

#[test]
fn support_marks_pick_the_first_pose_with_the_least_area_resting_on_the_part() {
    let (project, source) = shelf();
    assert!(
        (marks(&source) - 150.).abs() < 1e-9,
        "baseline marks the base"
    );
    let recipe = [Step {
        method: Method::FewestSupportMarks,
        options: options(),
    }];
    let result = stack::evaluate(&project, &source, &recipe, |_, _| true).expect("stack");
    // Independent reference: score every screened candidate, keep the first minimum.
    let search = dpo_optimize::search(&project, &source, options()).expect("search");
    let mut best: Option<(f64, String)> = None;
    for candidate in &search.candidates {
        if candidate.status != ScreeningStatus::Screened {
            continue;
        }
        let score = marks(&candidate.placement.apply_mesh(&source).expect("placed"));
        if best
            .as_ref()
            .is_none_or(|(b, _)| score < b - 1e-9 * b.abs().max(1.))
        {
            best = Some((score, candidate.id.clone()));
        }
    }
    let (score, id) = best.expect("a screened candidate");
    assert_eq!(score, 0.);
    assert_eq!(result.report.steps[0].selected.id, id);
    assert_eq!(marks(&result.mesh), 0.);
    let repeated = stack::evaluate(&project, &source, &recipe, |_, _| true).expect("repeat");
    assert_eq!(
        result.report.output_geometry_sha256,
        repeated.report.output_geometry_sha256
    );
    assert!(result
        .report
        .warnings
        .iter()
        .any(|w| w.contains("support marks")));
}

#[test]
fn support_mark_steps_serialize_and_cancel_without_partial_results() {
    let step = Step {
        method: Method::FewestSupportMarks,
        options: options(),
    };
    let json = serde_json::to_value(&step).expect("json");
    assert_eq!(json["method"], "fewest_support_marks");
    let back: Step = serde_json::from_value(json).expect("roundtrip");
    assert_eq!(back, step);
    assert_eq!(Method::ALL.len(), 4);
    assert_eq!(
        Method::FewestSupportMarks.label(),
        "Fewest support marks on part"
    );
    let (project, source) = shelf();
    // Allow screening, then cancel during support scoring.
    let mut calls = 0;
    let cancelled = stack::evaluate(&project, &source, &[step], |_, _| {
        calls += 1;
        calls < 30
    });
    assert!(matches!(cancelled, Err(dpo_optimize::Error::Cancelled)));
}
