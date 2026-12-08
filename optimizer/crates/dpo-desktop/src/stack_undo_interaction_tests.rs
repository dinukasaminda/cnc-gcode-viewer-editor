use super::{stack_interaction_tests, Harness};
use crate::app::stack_edit;
use crate::app::stack_undo::Direction;
use crate::app::{stack_export, JobResult};
use dpo_optimize::stack::{Method, Step};
use eframe::egui::Vec2;
use std::sync::atomic::Ordering;
use std::sync::Arc;

fn navigate(h: &mut Harness, label: &str) {
    h.frame(vec![]);
    h.click_text(label);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
}

fn id(h: &Harness) -> String {
    h.app.stack.result.as_ref().expect("history").id.clone()
}

fn replace_seed(h: &mut Harness, seed: u64) {
    let mut options = h.app.optimizer.options.clone();
    options.seed = seed;
    h.app.start_stack(
        vec![Step {
            method: Method::LowestHeight,
            options,
        }],
        true,
        &h.ctx,
    );
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
}

#[test]
fn undo_first_add_and_redo_restore_source_and_saved_status_at_minimum_size() {
    let mut h = stack_interaction_tests::prepared();
    h.screen = Vec2::new(850., 600.);
    h.click_text("Section analysis");
    for _ in 0..20 {
        h.frame(vec![]);
    }
    let source = h.app.model.as_ref().expect("model").mesh.clone();
    let project = h.app.model.as_ref().expect("model").project.clone();
    stack_interaction_tests::add(&mut h);
    let first = id(&h);
    let temp = tempfile::tempdir().expect("temp");
    h.app.stack.out = temp.path().join("saved").display().to_string();
    h.click_text("6  Export");
    h.scroll_to("Export stack + history", -1.);
    h.click_text("Export stack + history");
    h.wait_job();
    assert!(!h.app.stack.unsaved());
    navigate(&mut h, "Undo stack");
    assert!(h.app.stack.steps.is_empty());
    assert!(h.app.preview.is_none());
    assert!(!h.app.can_navigate_stack(Direction::Undo));
    navigate(&mut h, "Redo stack");
    assert_eq!(id(&h), first);
    assert_eq!(h.app.stack.selected, Some(0));
    assert!(!h.app.stack.unsaved());
    assert!(h.app.section_open);
    assert!(h.viewport().width() > 100. && h.viewport().height() > 100.);
    assert!(Arc::ptr_eq(
        &source,
        &h.app.model.as_ref().expect("model").mesh
    ));
    assert_eq!(h.app.model.as_ref().expect("model").project, project);
}

#[test]
fn edit_move_and_remove_restore_full_recipe_and_intermediate_selection() {
    let mut h = stack_interaction_tests::prepared();
    stack_interaction_tests::add(&mut h);
    stack_interaction_tests::add(&mut h);
    h.click_text("1 · Height");
    h.wait_job();
    let original = id(&h);
    h.app.begin_stack_edit();
    h.app.stack.edit.as_mut().expect("draft").step.method = Method::LeastOverhang;
    assert!(!h.app.can_navigate_stack(Direction::Undo));
    h.app.apply_stack_edit(&h.ctx);
    h.wait_job();
    let edited = id(&h);
    navigate(&mut h, "Undo stack");
    assert_eq!(id(&h), original);
    assert_eq!(h.app.stack.selected, Some(0));
    assert_eq!(h.app.preview.as_ref().expect("prefix").stack_step, Some(1));
    navigate(&mut h, "Redo stack");
    assert_eq!(id(&h), edited);
    h.app.move_stack_step(stack_edit::Direction::Later, &h.ctx);
    h.wait_job();
    let moved = id(&h);
    assert_eq!(h.app.stack.selected, Some(1));
    navigate(&mut h, "Undo stack");
    assert_eq!(id(&h), edited);
    assert_eq!(h.app.stack.selected, Some(0));
    navigate(&mut h, "Redo stack");
    assert_eq!(id(&h), moved);
    assert_eq!(h.app.stack.selected, Some(1));
    h.click_text("Remove selected step");
    h.wait_job();
    assert_eq!(h.app.stack.steps.len(), 1);
    navigate(&mut h, "Undo stack");
    assert_eq!(id(&h), moved);
    assert_eq!(h.app.stack.selected, Some(1));
    let expected = h
        .app
        .stack
        .result
        .as_ref()
        .expect("report")
        .output_geometry_sha256
        .clone();
    assert_eq!(
        dpo_optimize::geometry_sha256(&h.app.preview.as_ref().expect("preview").mesh),
        expected
    );
}

#[test]
fn source_preview_and_no_op_rebuild_keep_redo_but_a_new_change_discards_it() {
    let mut h = stack_interaction_tests::prepared();
    stack_interaction_tests::add(&mut h);
    h.click_text("0 · Source");
    stack_interaction_tests::add(&mut h);
    navigate(&mut h, "Undo stack");
    assert_eq!(h.app.stack.steps.len(), 1);
    assert!(h.app.preview.is_none());
    assert!(h.app.stack.selected.is_none());
    h.click_text("1 · Height");
    h.wait_job();
    let recipe = h.app.stack.steps.clone();
    h.app.start_stack(recipe, true, &h.ctx);
    h.wait_job();
    assert!(h.app.can_navigate_stack(Direction::Redo));
    replace_seed(&mut h, 99);
    assert!(!h.app.can_navigate_stack(Direction::Redo));
    navigate(&mut h, "Undo stack");
    assert_ne!(h.app.stack.steps[0].options.seed, 99);
}

#[test]
fn cancelled_failed_and_stale_navigation_do_not_consume_checkpoints() {
    let mut h = stack_interaction_tests::prepared();
    stack_interaction_tests::add(&mut h);
    stack_interaction_tests::add(&mut h);
    let original = id(&h);
    h.app.navigate_stack(Direction::Undo, &h.ctx);
    h.app
        .pending
        .as_ref()
        .expect("worker")
        .cancel
        .as_ref()
        .expect("cancellation")
        .store(true, Ordering::Relaxed);
    h.wait_job();
    assert_eq!(id(&h), original);
    assert!(h.app.can_navigate_stack(Direction::Undo));
    assert!(!h.app.can_navigate_stack(Direction::Redo));

    // Inject a worker error after real dispatch to verify the transaction boundary.
    h.app.navigate_stack(Direction::Undo, &h.ctx);
    let (tx, rx) = std::sync::mpsc::channel::<Result<JobResult, String>>();
    tx.send(Err("Replay failed".into())).expect("send error");
    h.app.pending.as_mut().expect("worker").receiver = rx;
    h.wait_job();
    assert!(h.app.error.is_some());
    assert_eq!(id(&h), original);
    assert!(h.app.can_navigate_stack(Direction::Undo));

    h.app.navigate_stack(Direction::Undo, &h.ctx);
    h.app.optimizer.options.seed += 1;
    h.wait_job();
    assert!(h.app.error.as_ref().expect("stale").contains("stale"));
    assert_eq!(id(&h), original);
    assert!(h.app.can_navigate_stack(Direction::Undo));
    navigate(&mut h, "Undo stack");
    assert_eq!(h.app.stack.steps.len(), 1);
    navigate(&mut h, "Redo stack");
    assert_eq!(id(&h), original);
}

#[test]
fn project_and_source_changes_block_navigation_without_restoring_old_policies() {
    let mut h = stack_interaction_tests::prepared();
    stack_interaction_tests::add(&mut h);
    let project = h.app.model.as_ref().expect("model").project.clone();
    h.app.model.as_mut().expect("model").project.name = "New policy context".into();
    assert!(!h.app.can_navigate_stack(Direction::Undo));
    h.app.navigate_stack(Direction::Undo, &h.ctx);
    assert!(h.app.pending.is_none());
    assert_eq!(
        h.app.model.as_ref().expect("model").project.name,
        "New policy context"
    );
    h.app.model.as_mut().expect("model").project = project;
    // History binds to the base geometry it ran on (the source unless rotated or bodied).
    let hash = h
        .app
        .model
        .as_ref()
        .expect("model")
        .base
        .geometry_sha256
        .clone();
    h.app.model.as_mut().expect("model").base.geometry_sha256 = "changed".into();
    assert!(!h.app.can_navigate_stack(Direction::Undo));
    h.app.model.as_mut().expect("model").base.geometry_sha256 = hash;
    navigate(&mut h, "Undo stack");
    assert!(h.app.stack.steps.is_empty());
}

#[test]
fn history_restore_can_be_undone_with_previous_screening_settings() {
    let mut h = stack_interaction_tests::prepared();
    h.app.optimizer.options.build_envelope_mm = [90.; 3];
    h.app.optimizer.options.seed = 10;
    replace_seed(&mut h, 10);
    let saved = id(&h);
    let saved_options = h.app.optimizer.options.clone();
    let temp = tempfile::tempdir().expect("temp");
    let folder = temp.path().join("saved");
    stack_export::write_new(
        h.app.stack.result.as_ref().expect("report"),
        &h.app.model.as_ref().expect("model").mesh,
        &folder,
    )
    .expect("export");
    h.app.optimizer.options.build_envelope_mm = [180.; 3];
    h.app.optimizer.options.seed = 20;
    replace_seed(&mut h, 20);
    let previous = id(&h);
    let previous_options = h.app.optimizer.options.clone();
    h.app.stack.restore.path = folder.join("stack.json").display().to_string();
    h.app.start_history_review(&h.ctx);
    h.wait_job();
    assert_eq!(id(&h), previous);
    h.app.stack.restore.replace_id = Some(previous.clone());
    h.app.restore_reviewed_history();
    assert_eq!(id(&h), saved);
    assert_eq!(h.app.optimizer.options, saved_options);
    assert!(!h.app.stack.unsaved());
    navigate(&mut h, "Undo stack");
    assert_eq!(id(&h), previous);
    assert_eq!(h.app.optimizer.options, previous_options);
    assert!(h.app.stack.unsaved());
    navigate(&mut h, "Redo stack");
    assert_eq!(id(&h), saved);
    assert_eq!(h.app.optimizer.options, saved_options);
    assert!(!h.app.stack.unsaved());
}

#[test]
fn session_journal_retains_only_the_latest_32_changes() {
    let mut h = stack_interaction_tests::prepared();
    for seed in 0..36 {
        replace_seed(&mut h, seed);
    }
    for _ in 0..32 {
        assert!(h.app.can_navigate_stack(Direction::Undo));
        h.app.navigate_stack(Direction::Undo, &h.ctx);
        h.wait_job();
        assert!(h.app.error.is_none());
    }
    assert!(!h.app.can_navigate_stack(Direction::Undo));
    assert_eq!(h.app.stack.steps[0].options.seed, 3);
    for _ in 0..32 {
        h.app.navigate_stack(Direction::Redo, &h.ctx);
        h.wait_job();
        assert!(h.app.error.is_none());
    }
    assert_eq!(h.app.stack.steps[0].options.seed, 35);
    assert!(!h.app.can_navigate_stack(Direction::Redo));
}
