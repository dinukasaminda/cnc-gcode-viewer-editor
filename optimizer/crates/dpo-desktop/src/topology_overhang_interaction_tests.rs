use super::{topology_interaction_tests, Harness};
use crate::loader::Input;
use dpo_topology::overhang::{Direction, Method};

fn choose(h: &mut Harness, current: &str, next: &str) {
    h.frame(vec![]);
    h.scroll_to(current, -1.);
    h.click_text(current);
    h.click_text(next);
}

#[test]
fn direction_dropdown_retains_choice_and_workspace_copies_restore_it() {
    let mut h = topology_interaction_tests::loaded_cube();
    choose(&mut h, "Off (no overhang filter)", "Voxel support · 45°");
    choose(&mut h, "+Z", "−X");
    assert_eq!(
        h.app.topology.settings.overhang.direction,
        Direction::NegativeX
    );
    choose(&mut h, "Voxel support · 45°", "Off (no overhang filter)");
    assert!(h.try_text("Build direction (source)").is_none());
    choose(&mut h, "Off (no overhang filter)", "Voxel support · 45°");
    assert_eq!(
        h.app.topology.settings.overhang.direction,
        Direction::NegativeX
    );
    let expected = h.app.topology.settings.overhang;
    let temp = tempfile::tempdir().expect("temp");
    let path = temp.path().join("build-direction.dpo");
    h.app.project_out = path.display().to_string();
    h.app.save_project(&h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    h.app.topology.settings.overhang.method = Method::Off;
    assert!(h.app.has_unsaved_project_changes());
    h.app
        .start_load_now(Input::File(path.clone(), None), &h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert_eq!(h.app.topology.settings.overhang, expected);
    assert!(!h.app.has_unsaved_project_changes());
    let file = path.join("workspace.json");
    let mut json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).expect("read")).expect("json");
    json["state"]["topology"]
        .as_object_mut()
        .expect("settings")
        .remove("overhang");
    std::fs::write(&file, serde_json::to_vec(&json).expect("encode")).expect("write");
    h.app.start_load_now(Input::File(path, None), &h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert_eq!(h.app.topology.settings.overhang.method, Method::Off);
}

#[test]
fn filtered_result_reports_actual_support_and_direction_changes_invalidate_model_use() {
    let mut h = topology_interaction_tests::loaded_cube();
    choose(&mut h, "Off (no overhang filter)", "Voxel support · 45°");
    let source = h.app.model.as_ref().expect("model").mesh.clone();
    h.app.topology.settings.voxel_mm = 2.;
    h.app.topology.settings.min_member_mm = 2.;
    h.app.topology.settings.volume_fraction = 0.9;
    h.app.topology.settings.max_iterations = 1;
    h.app.start_topology(&h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    let result = h.app.selected_variant().expect("variant");
    let audit = result.outcome.overhang_audit.expect("audit");
    assert_eq!(audit.unsupported_design_voxels, 0);
    assert!((result.outcome.volume_fraction - 0.9).abs() < 0.001);
    let label = format!(
        "Voxel support +Z · physical material {:.1}% · {} unsupported design / {} kept voxels",
        result.outcome.volume_fraction * 100.,
        audit.unsupported_design_voxels,
        audit.unsupported_kept_voxels
    );
    h.frame(vec![]);
    h.scroll_to(&label, -1.);
    h.scroll_to("Extract smooth surface", -1.);
    h.click_text("Extract smooth surface");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    h.app.topology.settings.overhang.direction = Direction::NegativeZ;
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
        .expect("retained")
        .surface
        .is_some());
    assert!(std::sync::Arc::ptr_eq(
        &source,
        &h.app.model.as_ref().expect("model").mesh
    ));
}
