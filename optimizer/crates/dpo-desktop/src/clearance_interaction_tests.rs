use super::Harness;
use crate::app::{Panel, Pending};
use crate::selection::Operation;
use dpo_core::RegionMode;
use dpo_regions::OperationKind;
use eframe::egui::Vec2;
use std::sync::{mpsc, Arc};

fn select_surface(h: &mut Harness) {
    h.click_text("4  Structural analysis");
    h.tool("Select");
    h.click_text("Surface patch");
    h.click_text("Front");
    h.click(h.viewport().center());
    assert_eq!(h.app.face_selection.current.count, 2);
    settle(h);
}

fn settle(h: &mut Harness) {
    // Let collapsing-panel and scroll animations finish before pointer targeting.
    for _ in 0..20 {
        h.frame(vec![]);
    }
}

#[test]
fn clearance_creation_undo_save_reopen_preserves_source_and_blocks_local_changes() {
    let mut h = Harness::new();
    let source = h.app.model.as_ref().expect("model").mesh.clone();
    let bytes = h.app.model.as_ref().expect("model").source_bytes.clone();
    // Clearances must protect geometry even inside an otherwise editable model.
    h.app.regions.draft.as_mut().expect("draft").mode = RegionMode::FullyEditable;
    h.app
        .regions
        .apply(&mut h.app.model.as_mut().expect("model").project)
        .expect("apply");
    select_surface(&mut h);
    let bounds = h.app.face_selection.current.bounds.expect("surface");
    let before = h.app.model.as_ref().expect("model").project.clone();
    h.app.regions.clearance_margin_mm = [1., 2., 0.5];
    let expanded = dpo_regions::clearance_bounds(bounds, [1., 2., 0.5]).expect("margin");
    h.tool("Regions");
    h.scroll_to("Selection clearance", -1.);
    h.tool("Regions");
    h.click_text("Selection clearance");
    settle(&mut h);
    h.scroll_to("Add locked clearance box", -1.);
    h.click_text("Add locked clearance box");
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    let expected = h.app.model.as_ref().expect("model").project.clone();
    assert_eq!(expected.regions.len(), 2);
    assert_eq!(expected.regions[1].bounds_mm, expanded);
    assert_eq!(expected.regions[1].mode, RegionMode::FullyLocked);
    assert_eq!(expected.face_sets, before.face_sets);
    for kind in [
        OperationKind::ExteriorGeometry,
        OperationKind::InteriorGeometry,
        OperationKind::LocalProcessSettings,
    ] {
        let denials = dpo_regions::preflight(&expected.regions, bounds, kind).expect("preflight");
        assert!(denials
            .iter()
            .any(|d| d.region_id.as_deref() == Some("clearance-1")));
    }
    assert!(h.app.has_unsaved_project_changes());
    assert!(Arc::ptr_eq(
        &source,
        &h.app.model.as_ref().expect("model").mesh
    ));
    h.scroll_to("Undo region edit", 1.);
    h.click_text("Undo region edit");
    assert_eq!(h.app.model.as_ref().expect("model").project, before);
    h.click_text("Redo region edit");
    assert_eq!(h.app.model.as_ref().expect("model").project, expected);
    let temp = tempfile::tempdir().expect("project directory");
    let path = temp.path().join("clearance.dpo");
    h.app.project_out = path.display().to_string();
    h.click_text("6  Export");
    h.tool("Project");
    h.scroll_to("Save project copy", -1.);
    h.tool("Project");
    h.click_text("Save project copy");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert_eq!(
        std::fs::read(path.join("source.bin")).expect("source"),
        bytes.as_ref()
    );
    h.click_text("1  Model");
    h.app.path = path.display().to_string();
    h.frame(vec![]);
    h.click_text("Load model");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert_eq!(h.app.model.as_ref().expect("model").project, expected);
    assert_eq!(h.app.face_selection.current.count, 0);
    assert!(!h.app.has_unsaved_project_changes());
}

#[test]
fn clearance_controls_require_selection_and_block_drafts_jobs_and_previews() {
    let mut h = Harness::new();
    h.click_text("4  Structural analysis");
    h.tool("Regions");
    h.scroll_to("Selection clearance", -1.);
    h.tool("Regions");
    h.click_text("Selection clearance");
    settle(&mut h);
    h.scroll_to("Add locked clearance box", -1.);
    h.click_text("Add locked clearance box");
    assert_eq!(
        h.app.model.as_ref().expect("model").project.regions.len(),
        1
    );
    let mesh = h.app.model.as_ref().expect("model").mesh.clone();
    h.app
        .face_selection
        .apply(&mesh, &[0], Operation::Replace)
        .expect("selection");
    h.app.regions.draft.as_mut().expect("draft").id = "unapplied".into();
    h.frame(vec![]);
    h.scroll_to("Add locked clearance box", -1.);
    h.click_text("Add locked clearance box");
    assert_eq!(
        h.app.model.as_ref().expect("model").project.regions.len(),
        1
    );
    h.app
        .regions
        .select(Some(0), &h.app.model.as_ref().expect("model").project);
    let (tx, rx) = mpsc::channel();
    h.app.pending = Some(Pending {
        receiver: rx,
        cancel: None,
        label: "test job",
    });
    h.frame(vec![]);
    h.scroll_to("Add locked clearance box", -1.);
    h.click_text("Add locked clearance box");
    assert_eq!(
        h.app.model.as_ref().expect("model").project.regions.len(),
        1
    );
    tx.send(Err("test job ended".into()))
        .expect("job completion");
    h.wait_job();
    h.click_text("2  Optimization");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    h.click_text("Candidate 01 · Baseline · Pareto");
    h.wait_job();
    h.click_text("4  Structural analysis");
    assert!(h.app.preview.is_some());
    assert!(h.try_text("Selection clearance").is_none());
}

#[test]
fn clearance_is_independent_of_section_preview_and_invalidates_old_screening() {
    let mut h = Harness::new();
    h.click_text("2  Optimization");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    assert!(h.app.optimizer.result.is_some());
    select_surface(&mut h);
    h.click_text("Section analysis");
    h.screen = Vec2::new(850., 600.);
    settle(&mut h);
    h.tool("Regions");
    h.scroll_to("Selection clearance", -1.);
    h.tool("Regions");
    h.click_text("Selection clearance");
    settle(&mut h);
    h.scroll_to("Add locked clearance box", -1.);
    settle(&mut h);
    h.click_text("Add locked clearance box");
    assert!(h.app.section_open);
    assert!(h.app.panel == Some(Panel::Structure));
    assert!(h.app.optimizer.result.is_none());
    assert!(h.app.optimizer.chosen.is_none());
    assert!(h.app.cached_preview.is_none());
    assert_eq!(
        h.app.model.as_ref().expect("model").project.regions.len(),
        2
    );
    let saved_box = h.app.model.as_ref().expect("model").project.regions[1].clone();
    let mesh = h.app.model.as_ref().expect("model").mesh.clone();
    h.app
        .face_selection
        .apply(&mesh, &[], Operation::Replace)
        .expect("clear selection");
    h.frame(vec![]);
    assert_eq!(
        h.app.model.as_ref().expect("model").project.regions[1],
        saved_box
    );
}
