use super::{fixture, step};
use dpo_optimize::history::{self, Error};
use dpo_optimize::stack::{self, Method, Report};
use serde_json::{json, Value};

fn bundle(report: &Report) -> Value {
    json!({"history": report, "artifact": {"path": "stack.obj", "sha256": "a".repeat(64), "byte_length": 42, "units": "millimetres"}})
}

#[test]
fn exported_recipe_roundtrips_with_original_policies_and_recomputed_results() {
    let (project, mesh) = fixture();
    let recipe = [step(Method::LowestHeight), step(Method::LeastOverhang)];
    let original = stack::evaluate(&project, &mesh, &recipe, |_, _| true).expect("original");
    let mut saved = bundle(&original.report);
    saved["history"]["application_version"] = json!("older-app-same-algorithms");
    saved["history"]["warnings"] = json!(["This untrusted text must not become an app warning"]);
    let bytes = serde_json::to_vec_pretty(&saved).expect("bytes");
    let restored = history::restore(&bytes, &project, &mesh, |_, _| true).expect("restore");
    assert_eq!(
        serde_json::to_value(&restored.report).expect("restored"),
        serde_json::to_value(&original.report).expect("original")
    );
    assert_eq!(restored.report.input_project, project);
    assert_eq!(restored.mesh.triangles, mesh.triangles);
}

#[test]
fn fractional_coordinates_settings_and_metrics_roundtrip_without_identity_drift() {
    let (mut project, mut mesh) = fixture();
    let mut request = step(Method::LowestHeight);
    request.options.max_candidates = 1;
    for i in 0..64 {
        let offset = f64::from_bits(1.1_f64.to_bits() + i * 125_371_381);
        mesh.vertices_mm[0][0] = offset;
        project.regions[0].bounds_mm = dpo_mesh::inspect(&mesh).expect("bounds").bounds_mm;
        project.face_sets[0].geometry_sha256 = dpo_optimize::geometry_sha256(&mesh);
        request.options.overhang_angle_from_vertical_deg =
            f64::from_bits(45.1_f64.to_bits() + i * 125_371_381);
        let original =
            stack::evaluate(&project, &mesh, &[request.clone()], |_, _| true).expect("original");
        let bytes = serde_json::to_vec_pretty(&bundle(&original.report)).expect("bytes");
        assert!(
            history::restore(&bytes, &project, &mesh, |_, _| true).is_ok(),
            "fractional case {i}"
        );
    }
}

#[test]
fn tampered_recipe_geometry_metrics_and_unknown_fields_are_rejected() {
    let (project, mesh) = fixture();
    let original = stack::evaluate(&project, &mesh, &[step(Method::LowestHeight)], |_, _| true)
        .expect("original");
    let saved = bundle(&original.report);
    for (pointer, value) in [
        ("/history/id", json!("0".repeat(64))),
        ("/history/output_geometry_sha256", json!("0".repeat(64))),
        (
            "/history/steps/0/input_geometry_sha256",
            json!("0".repeat(64)),
        ),
        ("/history/steps/0/candidates_evaluated", json!(2)),
        (
            "/history/steps/0/selected/proxy_metrics/build_height_mm",
            json!(999.),
        ),
        (
            "/history/steps/0/selected/placement/rotation/matrix/0/0",
            json!(99),
        ),
        ("/history/steps/0/step/options/seed", json!(9)),
        ("/artifact/path", json!("../../other.obj")),
        ("/artifact/units", json!("inches")),
    ] {
        let mut invalid = saved.clone();
        *invalid.pointer_mut(pointer).expect("field") = value;
        let bytes = serde_json::to_vec(&invalid).expect("bytes");
        assert!(
            history::restore(&bytes, &project, &mesh, |_, _| true).is_err(),
            "{pointer}"
        );
    }
    let mut invalid = saved;
    invalid["history"]["steps"][0]["step"]["options"]["unknown_option"] = json!(true);
    assert!(matches!(
        history::restore(
            &serde_json::to_vec(&invalid).expect("bytes"),
            &project,
            &mesh,
            |_, _| true
        ),
        Err(Error::Json(_))
    ));
}

#[test]
fn versions_source_policies_resource_limits_and_cancellation_fail_closed() {
    let (project, mesh) = fixture();
    let original = stack::evaluate(&project, &mesh, &[step(Method::LowestHeight)], |_, _| true)
        .expect("original");
    let saved = bundle(&original.report);
    for (field, value) in [
        ("schema_version", json!(2)),
        ("algorithm_version", json!("future")),
        ("orientation_algorithm_version", json!("future")),
    ] {
        let mut invalid = saved.clone();
        invalid["history"][field] = value;
        assert!(matches!(
            history::restore(
                &serde_json::to_vec(&invalid).expect("bytes"),
                &project,
                &mesh,
                |_, _| true
            ),
            Err(Error::Unsupported)
        ));
    }
    let bytes = serde_json::to_vec(&saved).expect("bytes");
    let mut other = project.clone();
    other.regions[0]
        .protected_features
        .push("new interface".into());
    assert!(matches!(
        history::restore(&bytes, &other, &mesh, |_, _| true),
        Err(Error::SourceMismatch)
    ));
    let mut changed_mesh = mesh.clone();
    changed_mesh.vertices_mm[0][0] += 0.1;
    assert!(matches!(
        history::restore(&bytes, &project, &changed_mesh, |_, _| true),
        Err(Error::SourceMismatch)
    ));
    assert!(matches!(
        history::restore(&bytes, &project, &mesh, |_, _| false),
        Err(Error::Replay(dpo_optimize::Error::Cancelled))
    ));
    assert!(matches!(
        history::restore(
            &vec![b' '; history::MAX_HISTORY_BYTES + 1],
            &project,
            &mesh,
            |_, _| true
        ),
        Err(Error::TooLarge)
    ));
    for count in [0, stack::MAX_STEPS + 1] {
        let mut invalid = saved.clone();
        invalid["history"]["steps"] = json!(vec![saved["history"]["steps"][0].clone(); count]);
        assert!(matches!(
            history::restore(
                &serde_json::to_vec(&invalid).expect("bytes"),
                &project,
                &mesh,
                |_, _| true
            ),
            Err(Error::Integrity(_))
        ));
    }
}
