use super::{manual_interaction_tests, Harness};
use crate::app::{manual_export, manual_panel, manual_restore};
use dpo_core::RegionMode;
use dpo_optimize::{manual, manual_results};
use eframe::egui::Vec2;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;

fn prepared() -> Harness {
    let mut h = Harness::new();
    let model = h.app.model.as_mut().expect("model");
    model.project.regions[0].mode = RegionMode::SlicerOnly;
    h.app.regions = crate::regions::Editor::new(&model.project);
    h.click_text("5  Printer parameters");
    h
}

fn fixture(path: &Path) {
    let mut h = prepared();
    h.app.manual.request.slicer = manual::Slicer::CrealityPrint;
    h.app.manual.request.printer = manual_panel::printer(true);
    h.app.manual.request.material = "Custom PETG blend".into();
    manual_interaction_tests::generate(&mut h);
    let mut records = vec![None; 4];
    for (index, mass) in [(0, 100.), (1, 80.)] {
        records[index] = Some(manual_results::Observation {
            slicer_version: "User version 1".into(),
            comparison_setup: "same setup".into(),
            source_reference: "missing/user-project.gcode".into(),
            total_filament_g: mass,
            support_filament_g: Some(5.),
            time_seconds: 3671 - index as u64 * 100,
            matches_plan_and_setup: true,
        });
    }
    manual_export::write_new(path, h.app.manual.plan.as_ref().expect("plan"), 1, &records)
        .expect("export");
}

fn review(h: &mut Harness, path: &Path) {
    h.scroll_to("Reopen parameter report", 1.);
    h.click_text("Reopen parameter report");
    for _ in 0..20 {
        h.frame(vec![]);
    }
    h.app.manual.restore.path = path.display().to_string();
    h.frame(vec![]);
    h.scroll_to("Review parameter report", -1.);
    h.click_text("Review parameter report");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert!(h.app.manual.restore.ready.is_some());
    for _ in 0..20 {
        h.frame(vec![]);
    }
}

fn confirm_and_restore(h: &mut Harness) {
    for _ in 0..20 {
        h.frame(vec![]);
    }
    h.scroll_to("Replace current parameter worksheet", -1.);
    h.click_text("Replace current parameter worksheet");
    h.scroll_to("Restore parameter report", -1.);
    h.click_text("Restore parameter report");
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
}

#[test]
fn review_restore_edit_and_reexport_preserve_source_stack_and_reported_evidence() {
    let temp = tempfile::tempdir().expect("temp");
    let folder = temp.path().join("original");
    fixture(&folder);
    let path = folder.join("parameters.json");
    let bytes = std::fs::read(&path).expect("report");
    let mut h = prepared();
    let source = h.app.model.as_ref().expect("model").mesh.clone();
    let project = h.app.model.as_ref().expect("model").project.clone();
    let request = h.app.manual.request.clone();
    let settings = h.app.optimizer.options.clone();
    h.app.start_stack(
        vec![dpo_optimize::stack::Step {
            method: dpo_optimize::stack::Method::LowestHeight,
            options: settings.clone(),
        }],
        true,
        &h.ctx,
    );
    h.wait_job();
    h.app.show_original();
    let stack = h.app.stack.result.clone().expect("stack");
    h.screen = Vec2::new(850., 600.);
    h.click_text("Section analysis");
    for _ in 0..20 {
        h.frame(vec![]);
    }
    review(&mut h, &path);
    assert_eq!(h.app.manual.request, request);
    assert!(h.app.manual.plan.is_none());
    h.app.restore_manual_report();
    assert!(h.app.error.is_some(), "replacement must be confirmed");
    confirm_and_restore(&mut h);
    assert!(h.app.manual_plan_current());
    assert_eq!(h.app.manual.request.material, "Custom PETG blend");
    assert_eq!(h.app.manual.request.slicer, manual::Slicer::CrealityPrint);
    assert_eq!(h.app.manual.chosen, 1);
    assert_eq!(h.app.manual.results.records.len(), 4);
    assert!(!h.app.manual.results.unsaved());
    assert_eq!(h.app.manual.results.drafts[0].hours, 1);
    assert_eq!(h.app.manual.results.drafts[0].minutes, 1);
    assert_eq!(h.app.manual.results.drafts[0].seconds, 11);
    assert_eq!(h.app.optimizer.options, settings);
    assert!(Arc::ptr_eq(
        &stack,
        h.app.stack.result.as_ref().expect("stack unchanged")
    ));
    assert_eq!(h.app.model.as_ref().expect("model").project, project);
    assert!(Arc::ptr_eq(
        &source,
        &h.app.model.as_ref().expect("model").mesh
    ));
    assert!(
        h.viewport().width() > 100. && h.viewport().height() > 100.,
        "viewport {:?}",
        h.viewport()
    );
    assert!(h.app.section_open);
    h.scroll_to("Custom material", -1.);
    assert!(h.try_text("Custom material / filament preset").is_some());
    h.scroll_to("Reported slicer results", -1.);
    h.click_text("Reported slicer results");
    for _ in 0..20 {
        h.frame(vec![]);
    }
    h.app.manual.results.drafts[1].total = 75.;
    h.scroll_to("Record slicer result", -1.);
    h.click_text("Record slicer result");
    assert!(h.app.manual.results.unsaved());
    h.click_text("6  Export");
    h.app.manual.out = temp.path().join("edited").display().to_string();
    h.tool("Lists");
    h.scroll_to("Export parameter list", -1.);
    h.tool("Lists");
    h.click_text("Export parameter list");
    h.wait_job();
    assert!(h.app.error.is_none());
    assert!(!h.app.manual.results.unsaved());
    let saved = std::fs::read(temp.path().join("edited/parameters.json")).expect("new report");
    let restored = dpo_optimize::manual_restore::restore(&saved, &project, &source, || true)
        .expect("reopen edited");
    assert_eq!(
        restored.observations[1]
            .as_ref()
            .expect("record")
            .total_filament_g,
        75.
    );
    assert_eq!(std::fs::read(path).expect("original"), bytes);
}

#[test]
fn replacement_consent_expires_when_inputs_records_or_drafts_change() {
    let temp = tempfile::tempdir().expect("temp");
    let folder = temp.path().join("saved");
    fixture(&folder);
    let mut h = prepared();
    manual_interaction_tests::generate(&mut h);
    let current = h.app.manual.plan.clone().expect("plan");
    review(&mut h, &folder.join("parameters.json"));
    for change in 0..3 {
        h.scroll_to("Replace current parameter worksheet", -1.);
        h.click_text("Replace current parameter worksheet");
        match change {
            0 => h.app.manual.request.material = "Changed input".into(),
            1 => h.app.manual.results.drafts[0].total += 1.,
            _ => {
                h.app.manual.results.records[0] =
                    h.app.manual.restore.ready.as_ref().expect("ready").records[0].clone()
            }
        }
        h.app.restore_manual_report();
        assert!(h
            .app
            .error
            .as_ref()
            .expect("confirmation")
            .contains("confirm"));
        assert!(Arc::ptr_eq(
            &current,
            h.app.manual.plan.as_ref().expect("retained")
        ));
        h.frame(vec![]);
    }
    confirm_and_restore(&mut h);
    assert_eq!(h.app.manual.request.material, "Custom PETG blend");
}

#[test]
fn cancelled_and_stale_reviews_keep_current_worksheet_and_can_retry() {
    let temp = tempfile::tempdir().expect("temp");
    let folder = temp.path().join("saved");
    fixture(&folder);
    let mut h = prepared();
    manual_interaction_tests::generate(&mut h);
    let current = h.app.manual.plan.clone().expect("plan");
    h.app.manual.restore.path = folder.join("parameters.json").display().to_string();
    h.app.start_manual_review(&h.ctx);
    h.app
        .pending
        .as_ref()
        .expect("worker")
        .cancel
        .as_ref()
        .expect("cancel")
        .store(true, Ordering::Relaxed);
    h.wait_job();
    assert!(h.app.manual.restore.ready.is_none());
    assert!(Arc::ptr_eq(
        &current,
        h.app.manual.plan.as_ref().expect("retained")
    ));
    h.app.start_manual_review(&h.ctx);
    let name = h.app.model.as_ref().expect("model").project.name.clone();
    h.app.model.as_mut().expect("model").project.name = "Changed".into();
    h.wait_job();
    assert!(h.app.error.as_ref().expect("stale").contains("stale"));
    assert!(h.app.manual.restore.ready.is_none());
    h.app.model.as_mut().expect("model").project.name = name;
    h.app.start_manual_review(&h.ctx);
    h.wait_job();
    assert!(h.app.manual.restore.ready.is_some());
    assert!(Arc::ptr_eq(
        &current,
        h.app.manual.plan.as_ref().expect("retained")
    ));
}

#[test]
fn changed_context_after_review_blocks_restore_and_preview_blocks_review() {
    let temp = tempfile::tempdir().expect("temp");
    let folder = temp.path().join("saved");
    fixture(&folder);
    let mut h = prepared();
    review(&mut h, &folder.join("parameters.json"));
    h.scroll_to("Replace current parameter worksheet", -1.);
    h.click_text("Replace current parameter worksheet");
    let original = h.app.model.as_ref().expect("model").project.clone();
    h.app.model.as_mut().expect("model").project.regions[0].mode = RegionMode::FullyLocked;
    h.app.restore_manual_report();
    assert!(h.app.error.as_ref().expect("stale").contains("stale"));
    assert!(h.app.manual.plan.is_none());
    h.app.model.as_mut().expect("model").project = original;
    h.app.start_stack(
        vec![dpo_optimize::stack::Step {
            method: dpo_optimize::stack::Method::LowestHeight,
            options: h.app.optimizer.options.clone(),
        }],
        true,
        &h.ctx,
    );
    h.wait_job();
    h.app.start_manual_review(&h.ctx);
    assert!(h.app.pending.is_none());
    assert!(h
        .app
        .error
        .as_ref()
        .expect("original needed")
        .contains("original"));
    assert!(h.app.manual.plan.is_none());
}

#[test]
fn invalid_or_oversized_files_never_replace_current_worksheet() {
    let temp = tempfile::tempdir().expect("temp");
    assert!(manual_restore::read_report(temp.path()).is_err());
    let path = temp.path().join("invalid.json");
    std::fs::write(&path, b"{\"plan\":null}").expect("write");
    let mut h = prepared();
    manual_interaction_tests::generate(&mut h);
    let current = h.app.manual.plan.clone().expect("plan");
    h.app.manual.restore.path = path.display().to_string();
    h.app.start_manual_review(&h.ctx);
    h.wait_job();
    assert!(h.app.error.is_some());
    assert!(h.app.manual.restore.ready.is_none());
    assert!(Arc::ptr_eq(
        &current,
        h.app.manual.plan.as_ref().expect("retained")
    ));
    let file = std::fs::File::create(&path).expect("file");
    file.set_len(dpo_optimize::manual_restore::MAX_REPORT_BYTES as u64 + 1)
        .expect("size");
    assert!(manual_restore::read_report(&path).is_err());
}
