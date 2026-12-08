use super::fixture;
use dpo_optimize::{manual, manual_restore, manual_results};
use manual_results::Observation;
use serde_json::{json, Value};

fn observation(mass: f64, time_seconds: u64) -> Observation {
    Observation {
        slicer_version: "user-version".into(),
        comparison_setup: "same orientation and presets".into(),
        source_reference: "/missing/user-reference.gcode".into(),
        total_filament_g: mass,
        support_filament_g: Some(mass / 10.),
        time_seconds,
        matches_plan_and_setup: true,
    }
}

fn bundle(plan: &manual::Plan) -> Value {
    let records = vec![
        Some(observation(100., 3600)),
        Some(observation(80., 3000)),
        None,
        None,
    ];
    json!({"selected_trial": 1, "plan": plan, "reported_slicer_results": manual_results::report(plan, &records).expect("report")})
}

#[test]
fn reopens_fractional_settings_and_observations_without_references_or_policy_changes() {
    let (project, mesh, mut request) = fixture();
    request.material = "Custom PETG blend".into();
    request.baseline.layer_height_mm = 0.2034567890123456;
    request.trial_layer_height_mm = 0.2545678901234567;
    let plan = manual::generate(&project, &mesh, request).expect("plan");
    let value = bundle(&plan);
    let bytes = serde_json::to_vec_pretty(&value).expect("json");
    let restored = manual_restore::restore(&bytes, &project, &mesh, || true).expect("restore");
    assert_eq!(
        serde_json::to_value(&restored.plan).expect("plan"),
        value["plan"]
    );
    assert_eq!(restored.selected_trial, 1);
    assert_eq!(
        restored.observations[1]
            .as_ref()
            .expect("record")
            .total_filament_g,
        80.
    );
    let report =
        manual_results::report(&restored.plan, &restored.observations).expect("comparisons");
    assert!(!report.verified_by_application);
    assert_eq!(
        serde_json::to_value(report).expect("json"),
        value["reported_slicer_results"]
    );
    assert_eq!(restored.plan.input_project, project);
    assert_eq!(
        dpo_mesh::geometry_sha256(&mesh),
        plan.source_geometry_sha256
    );
}

#[test]
fn rejects_modified_trials_permissions_metrics_results_and_unknown_fields() {
    let (project, mesh, request) = fixture();
    let plan = manual::generate(&project, &mesh, request).expect("plan");
    let original = bundle(&plan);
    for (pointer, replacement) in [
        ("/selected_trial", json!(4)),
        ("/plan/schema_version", json!(2)),
        ("/plan/source_geometry_sha256", json!("stale")),
        ("/plan/fits_envelope_after_translation", json!(false)),
        ("/plan/policy_denials", json!(["bypass"])),
        ("/plan/trials/1/parameters/infill_percent", json!(99)),
        ("/plan/slicer_metrics", json!({"time":10})),
        ("/plan/structural_results", json!({"safe":true})),
        ("/reported_slicer_results/schema_version", json!(2)),
        (
            "/reported_slicer_results/evidence",
            json!("physical_measurements"),
        ),
        (
            "/reported_slicer_results/verified_by_application",
            json!(true),
        ),
        (
            "/reported_slicer_results/observations/0/matches_plan_and_setup",
            json!(false),
        ),
        (
            "/reported_slicer_results/observations/0/support_filament_g",
            json!(101),
        ),
        (
            "/reported_slicer_results/observations/0/time_seconds",
            json!(31_536_001_u64),
        ),
        (
            "/reported_slicer_results/observations/0/source_reference",
            json!("bad\nreference"),
        ),
        ("/reported_slicer_results/observations", json!([])),
        ("/reported_slicer_results/comparisons", json!([])),
    ] {
        let mut changed = original.clone();
        *changed.pointer_mut(pointer).expect("field") = replacement;
        assert!(
            manual_restore::restore(
                &serde_json::to_vec(&changed).expect("json"),
                &project,
                &mesh,
                || true
            )
            .is_err(),
            "accepted {pointer}"
        );
    }
    for pointer in [
        "",
        "/plan",
        "/plan/request",
        "/reported_slicer_results",
        "/reported_slicer_results/observations/0",
    ] {
        let mut changed = original.clone();
        changed
            .pointer_mut(pointer)
            .expect("object")
            .as_object_mut()
            .expect("object")
            .insert("unknown".into(), json!(true));
        assert!(manual_restore::restore(
            &serde_json::to_vec(&changed).expect("json"),
            &project,
            &mesh,
            || true
        )
        .is_err());
    }
}

#[test]
fn rejects_changed_source_and_project_and_checks_cancellation_at_each_phase() {
    let (project, mesh, request) = fixture();
    let plan = manual::generate(&project, &mesh, request).expect("plan");
    let bytes = serde_json::to_vec(&bundle(&plan)).expect("json");
    let mut changed = project.clone();
    changed.regions[0].mode = dpo_core::RegionMode::FullyLocked;
    assert!(matches!(
        manual_restore::restore(&bytes, &changed, &mesh, || true),
        Err(manual_restore::Error::SourceMismatch)
    ));
    let mut source = mesh.clone();
    source.vertices_mm[0][0] += 0.01;
    assert!(matches!(
        manual_restore::restore(&bytes, &project, &source, || true),
        Err(manual_restore::Error::SourceMismatch)
    ));
    for stop in 0..3 {
        let mut phase = 0;
        assert!(matches!(
            manual_restore::restore(&bytes, &project, &mesh, || {
                let proceed = phase != stop;
                phase += 1;
                proceed
            }),
            Err(manual_restore::Error::Cancelled)
        ));
    }
    assert!(matches!(
        manual_restore::restore(
            &vec![b' '; manual_restore::MAX_REPORT_BYTES + 1],
            &project,
            &mesh,
            || true
        ),
        Err(manual_restore::Error::TooLarge)
    ));
    assert!(manual_restore::restore(b"{", &project, &mesh, || true).is_err());
}

#[test]
fn baseline_only_reports_and_different_comparison_setups_remain_explicit() {
    let (mut project, mesh, request) = fixture();
    project.regions[0].mode = dpo_core::RegionMode::FullyLocked;
    let plan = manual::generate(&project, &mesh, request.clone()).expect("locked baseline");
    let value = json!({"selected_trial":0, "plan":plan, "reported_slicer_results": manual_results::report(&plan, &[None]).expect("empty results")});
    let restored = manual_restore::restore(
        &serde_json::to_vec(&value).expect("json"),
        &project,
        &mesh,
        || true,
    )
    .expect("baseline");
    assert_eq!(restored.plan.trials.len(), 1);
    assert_eq!(restored.observations, vec![None]);
    project.regions[0].mode = dpo_core::RegionMode::SlicerOnly;
    let plan = manual::generate(&project, &mesh, request).expect("trials");
    let mut other = observation(1., 100);
    other.comparison_setup = "different orientation".into();
    let records = vec![Some(observation(10., 200)), Some(other), None, None];
    let value = json!({"selected_trial":1, "plan":plan, "reported_slicer_results": manual_results::report(&plan, &records).expect("report")});
    let restored = manual_restore::restore(
        &serde_json::to_vec(&value).expect("json"),
        &project,
        &mesh,
        || true,
    )
    .expect("report");
    let text = manual_results::text(&restored.plan, &restored.observations).expect("text");
    assert!(text.contains("Comparison blocked"));
}
