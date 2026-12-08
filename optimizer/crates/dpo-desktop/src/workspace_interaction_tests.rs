use super::{topology_interaction_tests, Harness};
use crate::loader::{Input, OrientTask, Replacement};
use dpo_core::{BodyFeature, BodyOperation, BodyShape, RegionMode};
use dpo_optimize::orientation::ManualOrientation;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn editable() -> Harness {
    let mut h = topology_interaction_tests::loaded_cube();
    let model = h.app.model.as_mut().expect("model");
    model.project.regions[0].mode = RegionMode::FullyEditable;
    h.app.regions = crate::regions::Editor::new(&model.project);
    h
}
fn cut() -> BodyFeature {
    BodyFeature {
        name: "Square hole".into(),
        shape: BodyShape::Box {
            size_mm: [4., 4., 30.],
        },
        operation: BodyOperation::Subtract,
        center_mm: [10.; 3],
        rotation_deg: [0.; 3],
    }
}
fn save(h: &mut Harness, path: &std::path::Path) {
    h.app.project_out = path.display().to_string();
    h.app.save_project(&h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
}
fn reopen(h: &mut Harness, path: &std::path::Path) {
    h.app
        .start_load_now(Input::File(path.to_owned(), None), &h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
}

#[test]
fn saved_workspace_restores_generated_base_bodies_orientation_and_analysis_controls() {
    let mut h = editable();
    let model = h.app.model.as_mut().expect("model");
    let source = model.source_bytes.clone();
    let project = model.project.clone();
    let mut generated = (*model.mesh).clone();
    generated.vertices_mm.iter_mut().for_each(|p| p[2] *= 0.8);
    let replacement = Replacement {
        bounds: dpo_mesh::inspect(&generated).expect("bounds").bounds_mm,
        mesh: Arc::new(generated),
    };
    model.base = OrientTask::with_replacement(model, Some(replacement))
        .run(ManualOrientation::default(), &AtomicBool::new(false))
        .expect("base");
    h.app.bodies.list = vec![cut()];
    h.app.start_bodies(h.app.bodies.list.clone(), &h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    h.app.request_orientation(
        ManualOrientation {
            rotation_deg: [0., 0., 30.],
        },
        &h.ctx,
    );
    h.wait_job();
    h.app.topology.settings.volume_fraction = 0.65;
    h.app.topology.margin_mm = 23.;
    h.app.topology.sweep = crate::app::topology_panel::Sweep::Three;
    let state = h.app.workspace_stamp().state;
    let hash = h
        .app
        .model
        .as_ref()
        .expect("model")
        .base
        .geometry_sha256
        .clone();
    assert!(h.app.has_unsaved_project_changes());
    let temp = tempfile::tempdir().expect("temp");
    let path = temp.path().join("workspace.dpo");
    save(&mut h, &path);
    assert!(!h.app.has_unsaved_project_changes());
    h.app.loads.cases[0].name = "Unsaved rename".into();
    assert!(h.app.has_unsaved_project_changes());
    reopen(&mut h, &path);
    assert_eq!(h.app.workspace_stamp().state, state);
    assert!(!h.app.has_unsaved_project_changes());
    let model = h.app.model.as_ref().expect("model");
    assert_eq!(model.project, project);
    assert_eq!(model.source_bytes, source);
    assert_eq!(model.base.geometry_sha256, hash);
    assert_eq!(model.base.bodies, vec![cut()]);
    assert!(model.base.replacement.is_some());
    assert_eq!(h.app.bodies.list, model.base.bodies);
    assert!(h.app.bodies.hide_preview, "no phantom draft body on reopen");
    assert!(!h.app.source_faces_shown());
    assert!(
        h.app.topology.result.is_none(),
        "solver results are not restored"
    );
    // Reopened bases remain editable and can be restored all the way to the source.
    h.app.bodies.list.clear();
    h.app.start_bodies(vec![], &h.ctx);
    h.wait_job();
    h.app.set_panel(crate::app::Panel::Model);
    h.frame(vec![]);
    h.tool("Bodies");
    h.scroll_to("Restore imported geometry", -1.);
    h.tool("Bodies");
    h.click_text("Restore imported geometry");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert!(!h.app.model.as_ref().expect("model").base.modified());
    assert!(h.app.has_unsaved_project_changes());
}

#[test]
fn denied_or_corrupt_reopen_keeps_the_active_model_and_controls() {
    let mut h = editable();
    h.app.bodies.list = vec![cut()];
    h.app.start_bodies(vec![cut()], &h.ctx);
    h.wait_job();
    let temp = tempfile::tempdir().expect("temp");
    let path = temp.path().join("workspace.dpo");
    save(&mut h, &path);
    let original = h.app.model.as_ref().expect("model").base.mesh.clone();
    let state = h.app.workspace_stamp().state;
    let manifest_path = path.join("project.json");
    let manifest = std::fs::read(&manifest_path).expect("manifest");
    let mut project: dpo_core::Project = serde_json::from_slice(&manifest).expect("project");
    project.regions[0].mode = RegionMode::FullyLocked;
    std::fs::write(&manifest_path, serde_json::to_vec(&project).expect("json")).expect("write");
    h.app
        .start_load_now(Input::File(path.clone(), None), &h.ctx);
    h.wait_job();
    assert!(h
        .app
        .error
        .as_ref()
        .expect("denial")
        .contains("permissions"));
    assert!(Arc::ptr_eq(
        &original,
        &h.app.model.as_ref().expect("model").base.mesh
    ));
    assert_eq!(h.app.workspace_stamp().state, state);
    std::fs::write(&manifest_path, manifest).expect("restore manifest");
    std::fs::write(path.join("workspace.json"), b"{broken").expect("corrupt");
    h.app.start_load_now(Input::File(path, None), &h.ctx);
    h.wait_job();
    assert!(h.app.error.is_some());
    assert!(Arc::ptr_eq(
        &original,
        &h.app.model.as_ref().expect("model").base.mesh
    ));
    assert_eq!(h.app.workspace_stamp().state, state);
}

#[test]
fn unapplied_bodies_invalid_loads_and_failed_saves_remain_dirty() {
    let mut h = editable();
    let temp = tempfile::tempdir().expect("temp");
    let path = temp.path().join("workspace.dpo");
    h.app.bodies.list = vec![cut()];
    h.app.project_out = path.display().to_string();
    h.app.save_project(&h.ctx);
    assert!(h.app.pending.is_none());
    assert!(h.app.error.as_ref().expect("draft").contains("drafts"));
    assert!(!path.exists());
    assert!(h.app.has_unsaved_project_changes());
    h.app.bodies.list.clear();
    h.app.loads.cases[0].loads[0].face_set = "Deleted set".into();
    h.app.save_project(&h.ctx);
    h.wait_job();
    assert!(h
        .app
        .error
        .as_ref()
        .expect("stale set")
        .contains("missing face set"));
    assert!(!path.exists());
    assert!(h.app.has_unsaved_project_changes());
}

#[test]
fn edits_during_save_are_not_marked_saved() {
    let mut h = editable();
    let temp = tempfile::tempdir().expect("temp");
    let path = temp.path().join("workspace.dpo");
    h.app.project_out = path.display().to_string();
    h.app.save_project(&h.ctx);
    h.app.topology.settings.volume_fraction = 0.71;
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert!(h.app.has_unsaved_project_changes());
    reopen(&mut h, &path);
    assert_eq!(h.app.topology.settings.volume_fraction, 0.3);
    assert!(!h.app.has_unsaved_project_changes());
}

#[test]
fn cancelled_save_does_not_mark_workspace_clean() {
    let mut h = editable();
    let temp = tempfile::tempdir().expect("temp");
    h.app.project_out = temp.path().join("cancelled.dpo").display().to_string();
    h.app.save_project(&h.ctx);
    h.app
        .pending
        .as_ref()
        .expect("save pending")
        .cancel
        .as_ref()
        .expect("cancellable")
        .store(true, std::sync::atomic::Ordering::Relaxed);
    h.wait_job();
    assert!(h.app.status.contains("cancelled"));
    assert!(h.app.has_unsaved_project_changes());
}
