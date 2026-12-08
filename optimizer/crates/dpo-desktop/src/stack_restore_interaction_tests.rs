use super::{stack_interaction_tests, Harness};
use crate::app::{stack_export, stack_restore, JobResult, Pending};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};

fn export_fixture(path: &Path) -> Harness {
    let mut h = stack_interaction_tests::prepared();
    stack_interaction_tests::add(&mut h);
    let model = h.app.model.as_ref().expect("model");
    stack_export::write_new(
        h.app.stack.result.as_ref().expect("report"),
        &model.mesh,
        path,
    )
    .expect("save history");
    h
}

fn review(h: &mut Harness, path: &Path) {
    h.tool("History");
    h.scroll_to("Reopen saved history", -1.);
    h.tool("History");
    h.click_text("Reopen saved history");
    for _ in 0..20 {
        h.frame(vec![]);
    }
    h.app.stack.restore.path = path.display().to_string();
    h.frame(vec![]);
    h.scroll_to("Review saved history", -1.);
    h.click_text("Review saved history");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert!(h.app.stack.restore.ready.is_some());
}

#[test]
fn history_reopens_in_new_session_only_after_review_and_remains_editable() {
    let temp = tempfile::tempdir().expect("temp");
    let folder = temp.path().join("export");
    let original = export_fixture(&folder);
    let report = original.app.stack.result.as_ref().expect("report");
    let source_json = std::fs::read(folder.join("stack.json")).expect("json");
    let standalone = temp.path().join("history-only.json");
    std::fs::write(&standalone, &source_json).expect("standalone recipe");
    let mut h = stack_interaction_tests::prepared();
    h.screen = eframe::egui::Vec2::new(850., 600.);
    h.click_text("Section analysis");
    for _ in 0..20 {
        h.frame(vec![]);
    }
    let source = h.app.model.as_ref().expect("model").mesh.clone();
    let project = h.app.model.as_ref().expect("model").project.clone();
    h.app.optimizer.options.allow_reorientation = false;
    h.app.optimizer.options.build_envelope_mm = [90.; 3];
    let options = h.app.optimizer.options.clone();
    review(&mut h, &standalone);
    assert!(
        h.app.stack.steps.is_empty(),
        "review does not mutate history"
    );
    assert!(h.app.preview.is_none());
    assert_eq!(h.app.optimizer.options, options);
    assert_eq!(
        h.app.stack.restore.ready.as_ref().expect("ready").sha256,
        dpo_io::sha256(&source_json)
    );
    h.scroll_to("Restore reviewed history", -1.);
    h.click_text("Restore reviewed history");
    assert!(h.app.error.is_none());
    assert!(h.app.stack_current());
    assert!(h.app.section_open);
    assert!(h.viewport().width() > 100. && h.viewport().height() > 100.);
    assert!(!h.app.stack.unsaved());
    assert_eq!(h.app.stack.result.as_ref().expect("restored").id, report.id);
    assert_eq!(h.app.preview.as_ref().expect("preview").stack_step, Some(1));
    assert_eq!(h.app.optimizer.options, report.steps[0].step.options);
    assert_eq!(h.app.model.as_ref().expect("model").project, project);
    assert!(Arc::ptr_eq(
        &source,
        &h.app.model.as_ref().expect("model").mesh
    ));
    for _ in 0..20 {
        h.frame(vec![]);
    }
    h.tool("History");
    h.scroll_to("Add optimization step", 1.);
    stack_interaction_tests::add(&mut h);
    assert_eq!(h.app.stack.steps.len(), 2);
    assert!(h.app.stack.unsaved());
    assert_eq!(
        std::fs::read(folder.join("stack.json")).expect("unchanged file"),
        source_json
    );
}

#[test]
fn replacing_unexported_history_requires_consent_for_current_recipe() {
    let temp = tempfile::tempdir().expect("temp");
    let folder = temp.path().join("export");
    let mut h = export_fixture(&folder);
    stack_interaction_tests::add(&mut h);
    assert_eq!(h.app.stack.steps.len(), 2);
    let old = h.app.stack.result.as_ref().expect("report").clone();
    review(&mut h, &folder.join("stack.json"));
    h.scroll_to("Restore reviewed history", -1.);
    h.click_text("Restore reviewed history");
    assert!(Arc::ptr_eq(
        &old,
        h.app.stack.result.as_ref().expect("retained")
    ));
    h.scroll_to("Replace my unexported history", 1.);
    h.click_text("Replace my unexported history");
    // Consent is bound to the reviewed current recipe, not future changes.
    h.tool("History");
    h.scroll_to("Add optimization step", 1.);
    stack_interaction_tests::add(&mut h);
    h.app.restore_reviewed_history();
    assert!(h
        .app
        .error
        .as_ref()
        .expect("confirmation")
        .contains("Confirm replacement"));
    assert_eq!(h.app.stack.steps.len(), 3);
    h.frame(vec![]);
    h.frame(vec![]);
    h.scroll_to("Replace my unexported history", -1.);
    h.click_text("Replace my unexported history");
    assert_eq!(
        h.app.stack.restore.replace_id.as_deref(),
        h.app.stack.result.as_ref().map(|r| r.id.as_str())
    );
    h.scroll_to("Restore reviewed history", -1.);
    h.click_text("Restore reviewed history");
    assert_eq!(h.app.stack.steps.len(), 1);
    assert!(!h.app.stack.unsaved());
    assert!(h.app.error.is_none());
}

#[test]
fn cancelled_stale_and_invalid_reviews_preserve_current_history() {
    let temp = tempfile::tempdir().expect("temp");
    let folder = temp.path().join("export");
    let mut h = export_fixture(&folder);
    let old = h.app.stack.result.as_ref().expect("report").clone();
    review(&mut h, &folder.join("stack.json"));
    let ready = h.app.stack.restore.ready.take().expect("ready");
    let (tx, rx) = mpsc::channel();
    tx.send(Ok(JobResult::ReviewedHistory(Box::new(ready))))
        .expect("send");
    h.app.pending = Some(Pending {
        receiver: rx,
        cancel: Some(Arc::new(AtomicBool::new(true))),
        label: "history review",
    });
    h.frame(vec![]);
    assert!(h.app.stack.restore.ready.is_none());
    assert!(Arc::ptr_eq(
        &old,
        h.app.stack.result.as_ref().expect("cancelled retained")
    ));
    h.app.start_history_review(&h.ctx);
    h.wait_job();
    let ready = h.app.stack.restore.ready.take().expect("ready");
    h.app.model.as_mut().expect("model").project.name = "changed".into();
    h.app.accept_history_review(ready);
    assert!(h.app.stack.restore.ready.is_none());
    assert!(h.app.error.as_ref().expect("stale").contains("stale"));
    assert!(Arc::ptr_eq(
        &old,
        h.app.stack.result.as_ref().expect("stale retained")
    ));
    h.app
        .model
        .as_mut()
        .expect("model")
        .project
        .name
        .clone_from(&old.input_project.name);
    let invalid = temp.path().join("invalid.json");
    std::fs::write(&invalid, b"{}").expect("invalid");
    h.app.stack.restore.path = invalid.display().to_string();
    h.app.start_history_review(&h.ctx);
    h.wait_job();
    assert!(h.app.error.is_some());
    assert!(Arc::ptr_eq(
        &old,
        h.app.stack.result.as_ref().expect("invalid retained")
    ));
}

#[test]
fn history_file_reads_are_bounded_regular_and_read_only() {
    let temp = tempfile::tempdir().expect("temp");
    assert!(stack_restore::read_history(temp.path()).is_err());
    let oversized = temp.path().join("large.json");
    let file = std::fs::File::create(&oversized).expect("file");
    file.set_len(dpo_optimize::history::MAX_HISTORY_BYTES as u64 + 1)
        .expect("size");
    assert!(stack_restore::read_history(&oversized).is_err());
    assert_eq!(
        file.metadata().expect("metadata").len(),
        dpo_optimize::history::MAX_HISTORY_BYTES as u64 + 1
    );
}
