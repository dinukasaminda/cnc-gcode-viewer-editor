use super::{topology_interaction_tests, Harness};
use crate::loader::Input;
use dpo_topology::load_study::Mode;

fn two_cases() -> Harness {
    let mut h = topology_interaction_tests::loaded_cube();
    let mut second = h.app.loads.cases[0].clone();
    second.name = "Side load".into();
    second.loads[0].applied = dpo_core::LoadKind::Force {
        newtons: [0., 10., 0.],
    };
    h.app.loads.cases.push(second);
    h.frame(vec![]);
    h.click_text("Selected load case");
    h.click_text("Weighted load cases");
    for name in ["Tip load", "Side load"] {
        h.click_text("Add load case…");
        h.click_text(name);
    }
    h
}

#[test]
fn weighted_choices_survive_mode_switching_saving_and_legacy_reopening() {
    let mut h = two_cases();
    h.app.topology.loads.weights[1].weight = 3.;
    let expected = h.app.topology.loads.clone();
    h.click_text("Weighted load cases");
    h.click_text("Selected load case");
    h.click_text("Selected load case");
    h.click_text("Weighted load cases");
    assert_eq!(h.app.topology.loads, expected);
    let temp = tempfile::tempdir().expect("temp");
    let path = temp.path().join("weighted.dpo");
    h.app.project_out = path.display().to_string();
    h.app.save_project(&h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    h.app.topology.loads.weights[0].weight = 2.;
    assert!(h.app.has_unsaved_project_changes());
    h.app
        .start_load_now(Input::File(path.clone(), None), &h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert_eq!(h.app.topology.loads, expected);
    assert!(!h.app.has_unsaved_project_changes());
    let file = path.join("workspace.json");
    let mut json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).expect("read")).expect("json");
    json["state"]
        .as_object_mut()
        .expect("state")
        .remove("topology_loads");
    std::fs::write(&file, serde_json::to_vec(&json).expect("encode")).expect("write");
    h.app.start_load_now(Input::File(path, None), &h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert_eq!(h.app.topology.loads.mode, Mode::Selected);
    assert!(h.app.topology.loads.weights.is_empty());
}

#[test]
fn weighted_result_has_per_case_estimates_and_secondary_changes_make_it_stale() {
    let mut h = two_cases();
    let source = h.app.model.as_ref().expect("model").mesh.clone();
    h.app.topology.settings.voxel_mm = 2.;
    h.app.topology.settings.min_member_mm = 2.;
    h.app.topology.settings.volume_fraction = 0.9;
    h.app.topology.settings.max_iterations = 1;
    h.app.topology.loads.weights[1].weight = 3.;
    h.app.start_topology(&h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    let variant = h.app.selected_variant().expect("variant");
    assert_eq!(variant.outcome.load_cases.len(), 2);
    assert_eq!(variant.outcome.load_cases[1].name, "Side load");
    assert_eq!(variant.outcome.load_cases[1].normalized_weight, 0.75);
    h.frame(vec![]);
    h.scroll_to("Combined compliance is a normalized weighted mean; displacement is the largest across cases.", -1.);
    h.scroll_to("Extract smooth surface", -1.);
    h.click_text("Extract smooth surface");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    // Merely selecting another load case in Loads does not change a weighted study.
    h.app.loads.selected = 1;
    assert!(h
        .app
        .topology_loads_current(h.app.topology.result.as_ref().expect("ready")));
    // Editing the second included case must invalidate the complete result.
    h.app.loads.cases[1].loads[0].applied = dpo_core::LoadKind::Force {
        newtons: [0., 20., 0.],
    };
    assert!(!h
        .app
        .topology_loads_current(h.app.topology.result.as_ref().expect("ready")));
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
    // A missing case blocks rerun without replacing the last complete result.
    h.app.loads.cases[1].name = "Renamed".into();
    h.app.start_topology(&h.ctx);
    assert!(h.app.pending.is_none());
    assert!(h
        .app
        .error
        .as_ref()
        .expect("missing case")
        .contains("missing"));
    assert_eq!(
        h.app
            .selected_variant()
            .expect("retained")
            .outcome
            .load_cases
            .len(),
        2
    );
}

#[test]
fn weighted_list_is_editable_with_section_open_at_minimum_size() {
    let mut h = two_cases();
    h.screen = eframe::egui::vec2(850., 600.);
    h.frame(vec![]);
    h.click_text("Section analysis");
    assert!(h.viewport().width() > 100.);
    h.scroll_to("Remove case", 1.);
    h.click_text("Remove case");
    assert_eq!(h.app.topology.loads.weights.len(), 1);
    h.scroll_to("Remove case", 1.);
    h.click_text("Remove case");
    assert!(h.app.topology.loads.weights.is_empty());
    h.app.start_topology(&h.ctx);
    assert!(h.app.pending.is_none());
    assert!(h
        .app
        .error
        .as_ref()
        .expect("empty")
        .contains("at least one"));
    assert!(h.app.section_open);
}
