//! Saved source selections through actual desktop UI and project workers.
use super::Harness;
use crate::app::{LeaveRequest, Pending};
use crate::selection::Operation;
use eframe::egui::{self, RawInput};
use std::sync::{mpsc, Arc};

fn selected_cube() -> Harness {
    let mut h = Harness::new();
    h.click_text("4  Structural analysis");
    h.tool("Select");
    h.click_text("Surface patch");
    h.click_text("Front");
    h.click(h.viewport().center());
    assert_eq!(h.app.face_selection.current.count, 2);
    h.tool("Face sets");
    h.app.face_sets.name = "Mount".into();
    h.frame(vec![]);
    h.scroll_to("Store face set", -1.);
    h
}

#[test]
fn store_recall_save_and_reopen_keep_exact_faces_without_changing_permissions() {
    let mut h = selected_cube();
    let selected = h.app.face_selection.current.flags.clone();
    let model = h.app.model.as_ref().expect("cube");
    let source = model.mesh.clone();
    let permissions = model.project.regions.clone();
    h.click_text("Store face set");
    assert!(h.app.has_unsaved_project_changes());
    assert_eq!(
        h.app.model.as_ref().expect("cube").project.face_sets.len(),
        1
    );
    h.app
        .face_selection
        .apply(&source, &[], Operation::Replace)
        .expect("clear temporary set");
    h.frame(vec![]);
    h.scroll_to("Recall Mount", -1.);
    h.click_text("Recall Mount");
    assert_eq!(h.app.face_selection.current.flags, selected);
    assert_eq!(
        h.app.model.as_ref().expect("cube").project.regions,
        permissions
    );
    let temp = tempfile::tempdir().expect("save directory");
    let path = temp.path().join("sets.dpo");
    h.app.project_out = path.display().to_string();
    h.click_text("6  Export");
    h.tool("Project");
    h.scroll_to("Save project copy", -1.);
    h.tool("Project");
    h.click_text("Save project copy");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert!(!h.app.has_unsaved_project_changes());
    let (saved, mesh) =
        dpo_io::load_project(&path, dpo_io::ImportLimits::default()).expect("stored project");
    assert_eq!(saved.regions, permissions);
    assert_eq!(mesh.triangles, source.triangles);
    h.click_text("1  Model");
    h.app.path = path.display().to_string();
    h.frame(vec![]);
    h.click_text("Load model");
    h.wait_job();
    assert_eq!(
        h.app.face_selection.current.count, 0,
        "reopening must not automatically activate a set"
    );
    assert_eq!(h.app.model.as_ref().expect("reopened").project, saved);
    assert!(!h.app.has_unsaved_project_changes());
    h.click_text("4  Structural analysis");
    h.scroll_to("Recall Mount", -1.);
    h.click_text("Recall Mount");
    assert_eq!(h.app.face_selection.current.flags, selected);
    assert!(
        !h.app.has_unsaved_project_changes(),
        "recall changes only the transient selection"
    );
    h.tool("Select");
    h.scroll_to("Undo selection", 1.);
    h.click_text("Undo selection");
    assert_eq!(h.app.face_selection.current.count, 0);
    h.tool("Face sets");
    h.scroll_to("Remove Mount", -1.);
    h.click_text("Remove Mount");
    assert!(h
        .app
        .model
        .as_ref()
        .expect("reopened")
        .project
        .face_sets
        .is_empty());
    assert!(h.app.has_unsaved_project_changes());
    h.click_text("Undo saved face set");
    assert!(!h.app.has_unsaved_project_changes());
    assert_eq!(h.app.model.as_ref().expect("restored").project, saved);
}

#[test]
fn stored_sets_protect_close_and_replacement_and_cannot_change_during_jobs() {
    let mut h = selected_cube();
    h.click_text("Store face set");
    let project = h.app.model.as_ref().expect("cube").project.clone();
    let flags = h.app.face_selection.current.flags.clone();
    let (tx, rx) = mpsc::channel();
    h.app.pending = Some(Pending {
        receiver: rx,
        cancel: None,
        label: "test",
    });
    h.frame(vec![]);
    h.scroll_to("Remove Mount", -1.);
    h.click_text("Remove Mount");
    h.click_text("Recall Mount");
    assert_eq!(h.app.model.as_ref().expect("cube").project, project);
    assert!(Arc::ptr_eq(&flags, &h.app.face_selection.current.flags));
    tx.send(Err("controlled failure".into()))
        .expect("worker result");
    h.wait_job();
    let mut input = RawInput::default();
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .expect("root viewport")
        .events
        .push(egui::ViewportEvent::Close);
    h.raw(input);
    assert!(matches!(h.app.leave_request, Some(LeaveRequest::Close)));
    h.frame(vec![]);
    h.click_text("Keep working");
    assert_eq!(h.app.model.as_ref().expect("retained").project, project);
    h.click_text("1  Model");
    h.click_text("Try sample");
    assert!(matches!(h.app.leave_request, Some(LeaveRequest::Load(_))));
    h.click_text("Keep working");
    assert_eq!(h.app.model.as_ref().expect("retained").project, project);
    h.click_text("Try sample");
    h.click_text("Discard changes and continue");
    h.wait_job();
    assert!(h
        .app
        .model
        .as_ref()
        .expect("new source")
        .project
        .face_sets
        .is_empty());
    assert!(!h.app.has_unsaved_project_changes());
}

#[test]
fn storing_sets_invalidates_old_search_provenance_and_duplicate_names_do_not_overwrite() {
    let mut h = selected_cube();
    h.app.start_optimization(&h.ctx.clone());
    h.wait_job();
    assert!(h.app.optimizer.result.is_some());
    let mesh = h.app.model.as_ref().expect("cube").mesh.clone();
    h.app
        .face_selection
        .apply(&mesh, &[0, 1], Operation::Replace)
        .expect("new selection");
    h.frame(vec![]);
    h.scroll_to("Store face set", -1.);
    h.click_text("Store face set");
    assert!(h.app.optimizer.result.is_none(), "project hash changed");
    let saved = h
        .app
        .model
        .as_ref()
        .expect("cube")
        .project
        .face_sets
        .clone();
    h.app.face_sets.name = "Mount".into();
    h.app
        .face_selection
        .apply(&mesh, &[2, 3], Operation::Replace)
        .expect("different selection");
    h.frame(vec![]);
    h.click_text("Store face set");
    assert!(h
        .app
        .error
        .as_ref()
        .expect("duplicate error")
        .contains("duplicate"));
    assert_eq!(h.app.model.as_ref().expect("cube").project.face_sets, saved);
    h.click_text("Undo saved face set");
    assert!(
        h.app
            .model
            .as_ref()
            .expect("cube")
            .project
            .face_sets
            .is_empty(),
        "failed store creates no undo entry"
    );
}
