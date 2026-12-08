use super::{stack_interaction_tests, Harness};
use crate::app::stack_panel::Completed;
use crate::app::{JobResult, LeaveRequest, Pending};
use dpo_optimize::stack::{self, Method};
use eframe::egui::{self, RawInput};
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};

fn settle(h: &mut Harness) {
    for _ in 0..20 {
        h.frame(vec![]);
    }
}

// Modal/pop-up text is painted after the disabled background controls.
fn click_modal_text(h: &mut Harness, label: &str) {
    let pos = h
        .output
        .shapes
        .iter()
        .rev()
        .find_map(|shape| {
            if let egui::Shape::Text(text) = &shape.shape {
                let rect = egui::Rect::from_min_size(text.pos, text.galley.size());
                if text.galley.text() == label && shape.clip_rect.contains(rect.center()) {
                    return Some(rect.center());
                }
            }
            None
        })
        .expect("visible modal text");
    h.click(pos);
}

fn choose_new_method(h: &mut Harness, from: &str, to: &str) {
    h.scroll_to(from, 1.);
    h.click_text(from);
    h.click_text(to);
    stack_interaction_tests::add(h);
}

#[test]
fn editing_a_step_rebuilds_descendants_keeps_focus_and_exports_restorable_history() {
    let mut h = stack_interaction_tests::prepared();
    stack_interaction_tests::add(&mut h);
    stack_interaction_tests::add(&mut h);
    stack_interaction_tests::add(&mut h);
    let source = h.app.model.as_ref().expect("model").mesh.clone();
    let project = h.app.model.as_ref().expect("model").project.clone();
    let original = h.app.stack.steps.clone();
    h.click_text("1 · Height");
    h.wait_job();
    h.click_text("Edit selected step");
    settle(&mut h);
    click_modal_text(&mut h, "Lowest build height");
    click_modal_text(&mut h, "Least overhang area");
    h.app.stack.edit.as_mut().expect("draft").step.options.seed = 71;
    h.app
        .stack
        .edit
        .as_mut()
        .expect("draft")
        .step
        .options
        .overhang_angle_from_vertical_deg = 35.;
    h.frame(vec![]);
    assert_eq!(
        h.app.stack.steps, original,
        "draft leaves committed recipe unchanged"
    );
    h.click_text("Apply step changes");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert!(h.app.stack.edit.is_none());
    assert_eq!(h.app.stack.steps.len(), 3);
    assert_eq!(h.app.stack.steps[0].method, Method::LeastOverhang);
    assert_eq!(h.app.stack.steps[0].options.seed, 71);
    assert_eq!(
        h.app.stack.steps[0]
            .options
            .overhang_angle_from_vertical_deg,
        35.
    );
    assert_eq!(h.app.stack.steps[1..], original[1..]);
    assert_eq!(h.app.stack.selected, Some(0));
    assert_eq!(h.app.preview.as_ref().expect("focus").stack_step, Some(1));
    let report = h.app.stack.result.as_ref().expect("report").clone();
    assert_eq!(
        dpo_optimize::geometry_sha256(&h.app.preview.as_ref().expect("preview").mesh),
        report.steps[0]
            .selected
            .geometry_sha256
            .as_ref()
            .expect("hash")
            .as_str()
    );
    for pair in report.steps.windows(2) {
        assert_eq!(
            pair[0].selected.geometry_sha256.as_ref(),
            Some(&pair[1].input_geometry_sha256)
        );
    }
    assert!(Arc::ptr_eq(
        &source,
        &h.app.model.as_ref().expect("source").mesh
    ));
    assert_eq!(h.app.model.as_ref().expect("source").project, project);
    let temp = tempfile::tempdir().expect("temp");
    let out = temp.path().join("edited");
    h.click_text("6  Export");
    h.app.stack.out = out.display().to_string();
    h.scroll_to("Export stack + history", -1.);
    h.click_text("Export stack + history");
    h.wait_job();
    assert!(h.app.error.is_none());
    let restored = dpo_optimize::history::restore(
        &std::fs::read(out.join("stack.json")).expect("json"),
        &project,
        &source,
        |_, _| true,
    )
    .expect("restore edited recipe");
    assert_eq!(restored.report.id, report.id);
    assert_eq!(
        restored.report.output_geometry_sha256,
        report.output_geometry_sha256
    );
}

#[test]
fn adjacent_moves_preserve_parameters_and_selection_at_minimum_window_size() {
    let mut h = stack_interaction_tests::prepared();
    stack_interaction_tests::add(&mut h);
    choose_new_method(&mut h, "Lowest build height", "Least overhang area");
    choose_new_method(&mut h, "Least overhang area", "Largest bed contact");
    let initial = h.app.stack.steps.clone();
    h.screen = egui::Vec2::new(850., 600.);
    h.click_text("Section analysis");
    settle(&mut h);
    h.click_text("Move later");
    assert!(h.app.pending.is_none(), "last step cannot move later");
    h.click_text("Move earlier");
    h.wait_job();
    assert!(h.app.error.is_none());
    assert_eq!(
        h.app.stack.steps,
        vec![initial[0].clone(), initial[2].clone(), initial[1].clone()]
    );
    assert_eq!(h.app.stack.selected, Some(1));
    assert_eq!(h.app.preview.as_ref().expect("focus").stack_step, Some(2));
    h.click_text("Move earlier");
    h.wait_job();
    assert_eq!(h.app.stack.selected, Some(0));
    h.click_text("Move earlier");
    assert!(h.app.pending.is_none());
    h.click_text("Move later");
    h.wait_job();
    assert_eq!(h.app.stack.selected, Some(1));
    assert_eq!(
        h.app.stack.steps,
        vec![initial[0].clone(), initial[2].clone(), initial[1].clone()]
    );
    assert!(h.viewport().width() > 100. && h.viewport().height() > 100.);
    assert!(h.app.section_open);
    h.click_text("Edit selected step");
    settle(&mut h);
    assert!(h.try_text("Edit optimization step 2").is_some());
    h.click_text("Discard step edit");
    assert!(h.app.stack.edit.is_none());
}

#[test]
fn failed_edits_and_moves_retain_history_and_leave_the_edit_retryable() {
    let mut h = stack_interaction_tests::prepared();
    h.app.optimizer.options.build_envelope_mm = [40., 30., 10.];
    stack_interaction_tests::add(&mut h);
    let old = h.app.stack.result.as_ref().expect("report").clone();
    h.click_text("Edit selected step");
    settle(&mut h);
    h.app
        .stack
        .edit
        .as_mut()
        .expect("draft")
        .step
        .options
        .max_candidates = 1;
    h.frame(vec![]);
    h.click_text("Apply step changes");
    h.wait_job();
    assert!(h
        .app
        .error
        .as_ref()
        .expect("no fitting original orientation")
        .contains("no fitting"));
    assert!(h.app.stack.edit.is_some());
    assert!(Arc::ptr_eq(
        &old,
        h.app.stack.result.as_ref().expect("retained")
    ));
    h.app
        .stack
        .edit
        .as_mut()
        .expect("draft")
        .step
        .options
        .max_candidates = 24;
    h.app.stack.edit.as_mut().expect("draft").step.options.seed = 10;
    settle(&mut h);
    h.click_text("Apply step changes");
    h.wait_job();
    assert!(h.app.error.is_none());
    assert!(h.app.stack.edit.is_none());
    h.app.optimizer.options.max_candidates = 1;
    settle(&mut h);
    h.tool("History");
    h.scroll_to("Add optimization step", 1.);
    stack_interaction_tests::add(&mut h);
    let before_move = h.app.stack.result.as_ref().expect("report").clone();
    h.click_text("Move earlier");
    h.wait_job();
    assert!(h.app.error.is_some());
    assert!(Arc::ptr_eq(
        &before_move,
        h.app.stack.result.as_ref().expect("retained")
    ));
    assert_eq!(h.app.stack.selected, Some(1));
}

#[test]
fn unapplied_edits_survive_close_warnings_cancellation_and_stale_results() {
    let mut h = stack_interaction_tests::prepared();
    stack_interaction_tests::add(&mut h);
    let old = h.app.stack.result.as_ref().expect("report").clone();
    h.app.stack.saved_id = Some(old.id.clone());
    h.click_text("Edit selected step");
    settle(&mut h);
    assert!(!h.app.stack.unsaved());
    h.app.stack.edit.as_mut().expect("draft").step.options.seed = 17;
    h.frame(vec![]);
    assert!(h.app.has_unsaved_project_changes());
    let mut input = RawInput::default();
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .expect("root")
        .events
        .push(egui::ViewportEvent::Close);
    h.raw(input);
    h.frame(vec![]);
    assert!(matches!(h.app.leave_request, Some(LeaveRequest::Close)));
    h.click_text("Keep working");
    assert!(h.app.stack.edit.is_some());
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
        &old,
        h.app.stack.result.as_ref().expect("retained")
    ));
    assert!(h.app.stack.edit.is_some());
    h.app.model.as_mut().expect("model").project.name = "changed".into();
    h.app.apply_stack_edit(&h.ctx);
    assert!(h.app.error.as_ref().expect("stale").contains("stale"));
    assert!(h.app.pending.is_none());
    assert!(h.app.stack.edit.is_some());
    settle(&mut h);
    h.click_text("Discard step edit");
    assert!(h.app.stack.edit.is_none());
    assert!(Arc::ptr_eq(
        &old,
        h.app.stack.result.as_ref().expect("retained")
    ));
}
