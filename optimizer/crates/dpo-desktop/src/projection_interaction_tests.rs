use super::{topology_interaction_tests, Harness};
use crate::loader::Input;
use dpo_topology::projection::Method;

fn choose(h: &mut Harness, current: &str, next: &str) {
    h.frame(vec![]);
    h.scroll_to(current, -1.);
    h.click_text(current);
    h.click_text(next);
}

#[test]
fn projection_dropdown_preserves_custom_values_and_project_copies_restore_them() {
    let mut h = topology_interaction_tests::loaded_cube();
    choose(&mut h, "Off (density filter only)", "Smooth Heaviside");
    assert_eq!(
        h.app.topology.settings.projection.method,
        Method::SmoothHeaviside
    );
    h.app.topology.settings.projection.sharpness = 6.;
    h.app.topology.settings.projection.threshold = 0.63;
    choose(&mut h, "Smooth Heaviside", "Off (density filter only)");
    choose(&mut h, "Off (density filter only)", "Smooth Heaviside");
    let expected = h.app.topology.settings.projection;
    assert_eq!(expected.sharpness, 6.);
    assert_eq!(expected.threshold, 0.63);
    let temp = tempfile::tempdir().expect("temp");
    let path = temp.path().join("projection.dpo");
    h.app.project_out = path.display().to_string();
    h.app.save_project(&h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    h.app.topology.settings.projection.threshold = 0.2;
    assert!(h.app.has_unsaved_project_changes());
    h.app
        .start_load_now(Input::File(path.clone(), None), &h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert_eq!(h.app.topology.settings.projection, expected);
    assert!(!h.app.has_unsaved_project_changes());
    // Existing workspace sidecars have no projection field: they reopen disabled.
    let file = path.join("workspace.json");
    let mut json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).expect("read")).expect("json");
    json["state"]["topology"]
        .as_object_mut()
        .expect("settings")
        .remove("projection");
    std::fs::write(&file, serde_json::to_vec(&json).expect("encode")).expect("write");
    h.app.start_load_now(Input::File(path, None), &h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert_eq!(h.app.topology.settings.projection.method, Method::Off);
}

#[test]
fn projected_variant_reports_actual_sharpness_and_changes_make_surface_application_stale() {
    let mut h = topology_interaction_tests::loaded_cube();
    choose(&mut h, "Off (density filter only)", "Smooth Heaviside");
    h.app.topology.settings.volume_fraction = 0.9;
    h.app.topology.settings.voxel_mm = 2.;
    h.app.topology.settings.max_iterations = 1;
    h.app.start_topology(&h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    let result = h.app.selected_variant().expect("variant");
    assert_eq!(result.outcome.projection_beta, 1.);
    assert!(!result.outcome.converged);
    h.frame(vec![]);
    h.scroll_to("Extract smooth surface", -1.);
    h.click_text("Extract smooth surface");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert!(h.app.selected_variant().expect("variant").surface.is_some());
    h.app.topology.settings.projection.threshold = 0.6;
    h.app.use_topology_model(&h.ctx);
    assert!(h.app.pending.is_none());
    assert!(h
        .app
        .error
        .as_ref()
        .expect("stale")
        .contains("inputs changed"));
    assert!(h
        .app
        .selected_variant()
        .expect("retained variant")
        .surface
        .is_some());
}
