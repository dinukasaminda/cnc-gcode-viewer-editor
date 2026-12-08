use super::Harness;
use crate::app::stack_panel::Completed;
use crate::app::{JobResult, LeaveRequest, Pending};
use crate::loader::{self, Input};
use dpo_optimize::stack;
use eframe::egui::Vec2;
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};

pub(super) fn prepared() -> Harness {
    let mut h = Harness::new();
    let model = loader::load(Input::Demo, &AtomicBool::new(false)).expect("demo");
    h.app.regions = crate::regions::Editor::new(&model.project);
    h.app.model = Some(model);
    h.frame(vec![]);
    h.click_text("2  Optimization");
    h.click_text("Allow whole-part rotation");
    h
}

pub(super) fn add(h: &mut Harness) {
    h.tool("History");
    h.scroll_to("Add optimization step", -1.);
    h.tool("History");
    h.click_text("Add optimization step");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
}

#[test]
fn timeline_add_preview_export_and_remove_rebuilds_dependent_states() {
    let mut h = prepared();
    let source = h.app.model.as_ref().expect("model").mesh.clone();
    let project = h.app.model.as_ref().expect("model").project.clone();
    add(&mut h);
    assert_eq!(h.app.stack.steps.len(), 1);
    h.tool("History");
    h.scroll_to("Lowest build height", 1.);
    h.tool("History");
    h.click_text("Lowest build height");
    h.click_text("Least overhang area");
    add(&mut h);
    assert_eq!(h.app.stack.steps.len(), 2);
    assert_eq!(h.app.preview.as_ref().expect("preview").stack_step, Some(2));
    let report = h.app.stack.result.as_ref().expect("result").clone();
    h.click_text("1 · Height");
    h.wait_job();
    assert_eq!(h.app.preview.as_ref().expect("prefix").stack_step, Some(1));
    assert_eq!(
        h.app.stack.steps.len(),
        2,
        "preview must not truncate history"
    );
    h.click_text("Show original");
    assert!(h.app.preview.is_none());
    h.click_text("Show optimized");
    assert_eq!(h.app.preview.as_ref().expect("toggle").stack_step, Some(1));
    h.click_text("Section analysis");
    h.click_text("6  Export");
    let temp = tempfile::tempdir().expect("temp");
    let out = temp.path().join("stack");
    h.app.stack.out = out.display().to_string();
    h.scroll_to("Export stack + history", -1.);
    h.click_text("Export stack + history");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert!(!h.app.stack.unsaved());
    let imported = dpo_io::import_file(
        &out.join("stack.obj"),
        dpo_core::LengthUnit::Millimetres,
        dpo_io::ImportLimits::default(),
    )
    .expect("exported mesh");
    assert_eq!(
        dpo_optimize::geometry_sha256(&imported.mesh),
        report.output_geometry_sha256
    );
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("stack.json")).expect("file"))
            .expect("json");
    assert_eq!(json["history"]["steps"].as_array().expect("steps").len(), 2);
    assert_eq!(
        json["history"]["input_project"],
        serde_json::to_value(&project).expect("project")
    );
    h.click_text("Export stack + history");
    h.wait_job();
    assert!(h.app.error.is_some(), "cannot overwrite export");
    h.click_text("Remove selected step");
    h.wait_job();
    assert!(h.app.error.is_none());
    assert_eq!(h.app.stack.steps.len(), 1);
    let remaining = h.app.stack.result.as_ref().expect("remaining");
    assert_eq!(
        remaining.steps[0].input_geometry_sha256,
        h.app.model.as_ref().expect("model").geometry_sha256
    );
    assert_eq!(h.app.stack.steps[0].method, stack::Method::LeastOverhang);
    assert!(h.app.stack.unsaved());
    h.click_text("Remove selected step");
    h.wait_job();
    assert!(h.app.stack.steps.is_empty());
    assert!(!h.app.stack.unsaved(), "no remaining history to lose");
    assert!(h.app.preview.is_none());
    assert!(h.app.section_open);
    assert!(Arc::ptr_eq(
        &source,
        &h.app.model.as_ref().expect("model").mesh
    ));
    assert_eq!(h.app.model.as_ref().expect("model").project, project);
}

#[test]
fn repeated_methods_append_at_end_and_unsaved_history_is_protected_at_minimum_size() {
    let mut h = prepared();
    h.screen = Vec2::new(850., 600.);
    h.click_text("Section analysis");
    for _ in 0..20 {
        h.frame(vec![]);
    }
    add(&mut h);
    add(&mut h);
    h.click_text("1 · Height");
    h.wait_job();
    add(&mut h);
    assert_eq!(h.app.stack.steps.len(), 3);
    assert_eq!(h.app.preview.as_ref().expect("latest").stack_step, Some(3));
    assert!(h.viewport().width() > 100. && h.viewport().height() > 100.);
    h.click_text("1  Model");
    h.scroll_to("Try sample", 1.);
    h.click_text("Try sample");
    assert!(matches!(h.app.leave_request, Some(LeaveRequest::Load(_))));
    h.click_text("Keep working");
    assert_eq!(h.app.stack.steps.len(), 3);
    h.click_text("0 · Source");
    assert!(h.app.preview.is_none());
    assert!(h.app.stack.selected.is_none());
}

#[test]
fn failed_cancelled_and_stale_replays_keep_the_previous_history() {
    let mut h = prepared();
    add(&mut h);
    let original = h.app.stack.result.as_ref().expect("history").clone();
    h.app.optimizer.options.build_envelope_mm = [1.; 3];
    h.frame(vec![]);
    assert!(!h.app.stack_current());
    h.scroll_to("Rebuild stack for current settings", -1.);
    h.click_text("Rebuild stack for current settings");
    h.wait_job();
    assert!(h.app.error.is_some());
    assert!(Arc::ptr_eq(
        &original,
        h.app.stack.result.as_ref().expect("retained")
    ));
    h.app.optimizer.options.build_envelope_mm = [180.; 3];
    let model = h.app.model.as_ref().expect("model");
    let empty = stack::evaluate(&model.project, &model.mesh, &[], |_, _| true).expect("empty");
    let (tx, rx) = mpsc::channel();
    tx.send(Ok(JobResult::Stacked(Box::new(Completed {
        report: Arc::new(empty.report),
        preview: None,
        transition: crate::app::stack_undo::Transition::Commit,
    }))))
    .expect("send");
    h.app.pending = Some(Pending {
        receiver: rx,
        cancel: Some(Arc::new(AtomicBool::new(true))),
        label: "history rebuild",
    });
    h.frame(vec![]);
    assert!(Arc::ptr_eq(
        &original,
        h.app.stack.result.as_ref().expect("cancel retained")
    ));
    h.app.model.as_mut().expect("model").project.name = "Changed project".into();
    h.app.accept_stack(Completed {
        report: original.clone(),
        preview: None,
        transition: crate::app::stack_undo::Transition::Commit,
    });
    assert!(h.app.error.as_ref().expect("stale").contains("stale"));
    assert!(Arc::ptr_eq(
        &original,
        h.app.stack.result.as_ref().expect("stale retained")
    ));
    assert!(!h.app.stack_current());
}

#[test]
fn support_mark_objective_turns_the_shelf_so_no_columns_rest_on_it() {
    let mut h = Harness::new();
    let shelf = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/synthetic/support_shelf.obj");
    let input = Input::File(shelf, Some(dpo_core::LengthUnit::Millimetres));
    let model = loader::load(input, &AtomicBool::new(false)).expect("shelf");
    h.app.regions = crate::regions::Editor::new(&model.project);
    h.app.model = Some(model);
    h.frame(vec![]);
    h.click_text("2  Optimization");
    h.click_text("Allow whole-part rotation");
    h.tool("History");
    h.scroll_to("Lowest build height", 1.);
    h.tool("History");
    h.click_text("Lowest build height");
    h.click_text("Fewest support marks on part");
    add(&mut h);
    assert_eq!(
        h.app.stack.steps[0].method,
        stack::Method::FewestSupportMarks
    );
    h.text("1 · Marks");
    let placed = h.app.preview.as_ref().expect("stack output").mesh.clone();
    let marks = |mesh: &dpo_mesh::Mesh| {
        let map = dpo_optimize::overhang::overhang_map(mesh, 45., || false).expect("map");
        dpo_optimize::support_landing::support_landing(mesh, &map, None, || false)
            .expect("landing")
            .over_part_area_mm2
    };
    let source = h.app.model.as_ref().expect("model").mesh.clone();
    assert!((marks(&source) - 150.).abs() < 1e-9);
    assert_eq!(marks(&placed), 0., "no column rests on the part");
}
