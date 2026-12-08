use super::Harness;
use crate::app::LeaveRequest;
use eframe::egui::{self, RawInput};
use std::sync::Arc;

#[test]
fn selection_preflight_uses_applied_box_union_and_preserves_source() {
    let mut h = Harness::new();
    let source = h.app.model.as_ref().expect("model").mesh.clone();
    h.click_text("4  Structural analysis");
    h.tool("Select");
    h.click_text("Surface patch");
    h.click_text("Front");
    h.click(h.viewport().center());
    let bounds = h
        .app
        .face_selection
        .current
        .bounds
        .expect("selected surface");
    let model = h.app.model.as_mut().expect("model");
    let mut left = model.project.regions[0].clone();
    left.mode = dpo_core::RegionMode::FullyEditable;
    left.bounds_mm = bounds;
    left.bounds_mm.max[0] = (bounds.min[0] + bounds.max[0]) / 2.;
    let mut right = left.clone();
    right.id = "right".into();
    right.bounds_mm.min[0] = left.bounds_mm.max[0];
    right.bounds_mm.max[0] = bounds.max[0];
    model.project.regions = vec![left, right];
    h.app.regions = crate::regions::Editor::new(&model.project);
    h.frame(vec![]);
    h.tool("Regions");
    h.scroll_to("Applied policy preflight for selection", -1.);
    h.tool("Regions");
    h.click_text("Applied policy preflight for selection");
    h.scroll_to("Exterior changes: permitted by box policies", -1.);
    h.text("Exterior changes: permitted by box policies");
    // An unapplied draft must never change the preview of applied permissions.
    h.app.regions.draft.as_mut().expect("draft").mode = dpo_core::RegionMode::FullyLocked;
    h.frame(vec![]);
    h.scroll_to("Exterior changes: permitted by box policies", -1.);
    let model = h.app.model.as_mut().expect("model");
    model.project.regions[1].bounds_mm.min[0] += 0.01;
    h.frame(vec![]);
    h.scroll_to("Exterior changes: blocked", -1.);
    h.text("Exterior changes: blocked");
    assert!(Arc::ptr_eq(
        &source,
        &h.app.model.as_ref().expect("model").mesh
    ));
}

#[test]
fn region_permissions_undo_save_reopen_and_search_preserve_source() {
    let mut h = Harness::new();
    let source = h.app.model.as_ref().unwrap().mesh.clone();
    let bytes = h.app.model.as_ref().unwrap().source_bytes.clone();
    h.click_text("2  Optimization");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    assert!(h.app.optimizer.result.is_some());
    h.click_text("4  Structural analysis");
    h.tool("Regions");
    h.scroll_to("Fully locked", -1.);
    h.tool("Regions");
    h.click_text("Fully locked");
    h.click_text("Slicer only");
    h.scroll_to("Apply region", -1.);
    h.click_text("Apply region");
    assert_eq!(
        h.app.model.as_ref().unwrap().project.regions[0].mode,
        dpo_core::RegionMode::SlicerOnly
    );
    assert!(h.app.optimizer.result.is_none());
    assert!(h.app.has_unsaved_project_changes());
    h.scroll_to("Undo region edit", 1.);
    h.click_text("Undo region edit");
    assert_eq!(
        h.app.model.as_ref().unwrap().project.regions[0].mode,
        dpo_core::RegionMode::FullyLocked
    );
    h.click_text("Redo region edit");
    let expected = h.app.model.as_ref().unwrap().project.clone();
    assert_eq!(expected.regions[0].mode, dpo_core::RegionMode::SlicerOnly);
    assert!(Arc::ptr_eq(&source, &h.app.model.as_ref().unwrap().mesh));
    let temp = tempfile::tempdir().unwrap();
    let project_path = temp.path().join("regions.dpo");
    h.app.project_out = project_path.display().to_string();
    h.click_text("6  Export");
    h.tool("Project");
    h.scroll_to("Save project copy", -1.);
    h.tool("Project");
    h.click_text("Save project copy");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert!(!h.app.has_unsaved_project_changes());
    assert_eq!(
        std::fs::read(project_path.join("source.bin"))
            .unwrap()
            .as_slice(),
        bytes.as_ref()
    );
    h.tool("Project");
    h.click_text("Save project copy");
    h.wait_job();
    assert!(h.app.error.is_some());
    assert_eq!(
        dpo_io::load_project(&project_path, dpo_io::ImportLimits::default())
            .unwrap()
            .0,
        expected
    );
    h.click_text("1  Model");
    h.click_text("Try sample");
    h.wait_job();
    assert_ne!(h.app.model.as_ref().unwrap().project, expected);
    h.app.path = project_path.display().to_string();
    h.app.units = None;
    h.frame(vec![]);
    h.click_text("Load model");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert_eq!(h.app.model.as_ref().unwrap().project, expected);
    assert_eq!(
        h.app.model.as_ref().unwrap().mesh.vertices_mm,
        source.vertices_mm
    );
    assert_eq!(h.app.model.as_ref().unwrap().source_bytes, bytes);
    assert!(!h.app.regions.can_undo());
    h.click_text("2  Optimization");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    assert_eq!(
        h.app.optimizer.result.as_ref().unwrap().input_project,
        expected
    );
}

#[test]
fn face_box_and_unsaved_replacement_controls_preserve_edits_until_confirmed() {
    let mut h = Harness::new();
    h.click_text("Front");
    h.click(h.viewport().center());
    let face = h.app.selected.unwrap();
    let expected = crate::regions::face_bounds(&h.app.model.as_ref().unwrap().mesh, face).unwrap();
    h.click_text("4  Structural analysis");
    h.tool("Regions");
    h.scroll_to("Add selected-face box", -1.);
    h.tool("Regions");
    h.click_text("Add selected-face box");
    assert_eq!(h.app.model.as_ref().unwrap().project.regions.len(), 2);
    let region = &h.app.model.as_ref().unwrap().project.regions[1];
    assert_eq!(region.bounds_mm, expected);
    assert_eq!(region.mode, dpo_core::RegionMode::FullyLocked);
    h.click_text("1  Model");
    h.click_text("Try sample");
    assert!(h.app.leave_request.is_some());
    assert!(h.app.pending.is_none());
    h.click_text("Keep working");
    assert!(h.app.has_unsaved_project_changes());
    assert_eq!(h.app.model.as_ref().unwrap().project.regions.len(), 2);
    // A failed replacement after discard confirmation must still retain the edited project.
    let temp = tempfile::tempdir().unwrap();
    h.app.path = temp.path().join("missing.dpo").display().to_string();
    h.frame(vec![]);
    h.click_text("Load model");
    h.click_text("Discard changes and continue");
    h.wait_job();
    assert!(h.app.error.is_some());
    assert!(h.app.has_unsaved_project_changes());
    assert_eq!(h.app.model.as_ref().unwrap().project.regions.len(), 2);
    h.click_text("Try sample");
    h.click_text("Discard changes and continue");
    h.wait_job();
    assert!(h.app.error.is_none());
    assert!(!h.app.has_unsaved_project_changes());
    assert_eq!(h.app.model.as_ref().unwrap().project.regions.len(), 1);
}

#[test]
fn unapplied_region_draft_blocks_search_save_and_candidate_export() {
    let mut h = Harness::new();
    h.click_text("2  Optimization");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    h.click_text("Candidate 01 · Baseline · Pareto");
    h.wait_job();
    // A draft created before a candidate preview cannot silently change the saved provenance.
    h.app.regions.draft.as_mut().unwrap().mode = dpo_core::RegionMode::FullyEditable;
    let temp = tempfile::tempdir().unwrap();
    h.app.optimizer.out = temp.path().join("candidate").display().to_string();
    h.app.project_out = temp.path().join("draft.dpo").display().to_string();
    h.click_text("6  Export");
    h.click_text("Export candidate + report");
    h.tool("Project");
    h.scroll_to("Save project copy", -1.);
    h.tool("Project");
    h.click_text("Save project copy");
    assert!(h.app.pending.is_none());
    assert!(!temp.path().join("candidate").exists());
    assert!(!temp.path().join("draft.dpo").exists());
    h.click_text("2  Optimization");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    assert!(h.app.pending.is_none());
    assert!(h.app.error.as_deref().unwrap().contains("Apply or revert"));
}

#[test]
fn closing_with_region_changes_requires_discard_and_keep_working_preserves_them() {
    let mut h = Harness::new();
    h.app.regions.draft.as_mut().unwrap().id = "draft-name".into();
    let mut input = RawInput::default();
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .events
        .push(egui::ViewportEvent::Close);
    h.raw(input);
    assert!(matches!(h.app.leave_request, Some(LeaveRequest::Close)));
    assert!(h.output.viewport_output[&egui::ViewportId::ROOT]
        .commands
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::CancelClose)));
    h.frame(vec![]);
    h.click_text("Keep working");
    assert!(h.app.leave_request.is_none());
    assert!(!h.app.allow_close);
    assert_eq!(h.app.regions.draft.as_ref().unwrap().id, "draft-name");
    let mut input = RawInput::default();
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .events
        .push(egui::ViewportEvent::Close);
    h.raw(input);
    h.frame(vec![]);
    h.click_text("Discard changes and continue");
    assert!(h.app.allow_close);
}
