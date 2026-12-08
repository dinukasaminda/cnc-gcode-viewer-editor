use super::{topology_interaction_tests, Harness};
use crate::app::Panel;
use dpo_core::RegionMode;
use std::sync::atomic::Ordering;
use std::sync::Arc;

fn prepared() -> Harness {
    let mut h = topology_interaction_tests::loaded_cube();
    h.app.topology.settings.volume_fraction = 0.9;
    h.app.topology.settings.voxel_mm = 2.;
    h.app.topology.settings.max_iterations = 1;
    h.app.start_topology(&h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    h
}

fn extract(h: &mut Harness) {
    h.frame(vec![]);
    h.scroll_to("Extract smooth surface", -1.);
    h.click_text("Extract smooth surface");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert!(h.app.selected_variant().expect("variant").surface.is_some());
}

fn permit(h: &mut Harness) {
    let model = h.app.model.as_mut().expect("model");
    model.project.regions[0].mode = RegionMode::FullyEditable;
    h.app.regions = crate::regions::Editor::new(&model.project);
}

#[test]
fn surface_apply_respects_permissions_preserves_source_and_restores_imported_geometry() {
    let mut h = prepared();
    let source = h.app.model.as_ref().expect("model").mesh.clone();
    let bytes = h.app.model.as_ref().expect("model").source_bytes.clone();
    let sets = h
        .app
        .model
        .as_ref()
        .expect("model")
        .project
        .face_sets
        .clone();
    extract(&mut h);
    h.scroll_to("Use as Model geometry", -1.);
    h.click_text("Use as Model geometry");
    h.wait_job();
    assert!(h
        .app
        .error
        .as_ref()
        .expect("locked")
        .contains("permissions"));
    assert!(!h.app.model.as_ref().expect("model").base.modified());
    permit(&mut h);
    h.app.use_topology_model(&h.ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert!(h.app.panel == Some(Panel::Model));
    let model = h.app.model.as_ref().expect("model");
    assert!(model.base.modified());
    assert!(model.base.replacement.is_some());
    assert!(Arc::ptr_eq(&model.mesh, &source));
    assert!(Arc::ptr_eq(&model.source_bytes, &bytes));
    assert_eq!(model.project.face_sets, sets);
    assert!(model
        .engine_project()
        .expect("frame project")
        .face_sets
        .is_empty());
    assert!(h.app.has_unsaved_project_changes());
    let temp = tempfile::tempdir().expect("temp");
    let path = temp.path().join("topology.3mf");
    h.app.export_bodies_3mf(path.clone(), &h.ctx);
    h.wait_job();
    let imported =
        dpo_io::import_file_with_units(&path, None, Default::default()).expect("exported surface");
    assert_eq!(
        imported.mesh.triangles.len(),
        h.app
            .model
            .as_ref()
            .expect("model")
            .frame_mesh()
            .triangles
            .len()
    );
    h.app.request_orientation(
        dpo_optimize::orientation::ManualOrientation {
            rotation_deg: [0., 0., 90.],
        },
        &h.ctx,
    );
    h.wait_job();
    assert!(h
        .app
        .model
        .as_ref()
        .expect("model")
        .base
        .replacement
        .is_some());
    h.frame(vec![]);
    h.tool("Bodies");
    h.scroll_to("Restore imported geometry", -1.);
    h.tool("Bodies");
    h.click_text("Restore imported geometry");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert!(!h.app.model.as_ref().expect("model").base.modified());
    assert_eq!(h.app.model.as_ref().expect("model").project.face_sets, sets);
}

#[test]
fn failed_cancelled_and_stale_jobs_keep_previous_surface_and_model() {
    let mut h = prepared();
    extract(&mut h);
    let surface = h
        .app
        .selected_variant()
        .expect("variant")
        .surface
        .clone()
        .expect("surface");
    h.app.start_topology_surface(&h.ctx);
    h.app
        .pending
        .as_ref()
        .expect("job")
        .cancel
        .as_ref()
        .expect("cancel")
        .store(true, Ordering::Relaxed);
    h.wait_job();
    assert!(Arc::ptr_eq(
        &surface,
        h.app
            .selected_variant()
            .expect("variant")
            .surface
            .as_ref()
            .expect("retained")
    ));
    h.app.start_topology_surface(&h.ctx);
    h.app.topology.settings.volume_fraction = 0.8;
    h.wait_job();
    assert!(h.app.error.as_ref().expect("stale").contains("stale"));
    h.app.topology.settings.volume_fraction = 0.9;
    permit(&mut h);
    h.app.use_topology_model(&h.ctx);
    h.app.model.as_mut().expect("model").project.regions[0].mode = RegionMode::FullyLocked;
    h.wait_job();
    assert!(h.app.error.as_ref().expect("stale").contains("stale"));
    assert!(!h.app.model.as_ref().expect("model").base.modified());
    permit(&mut h);
    h.app.use_topology_model(&h.ctx);
    h.app
        .pending
        .as_ref()
        .expect("job")
        .cancel
        .as_ref()
        .expect("cancel")
        .store(true, Ordering::Relaxed);
    h.wait_job();
    assert!(!h.app.model.as_ref().expect("model").base.modified());
    h.app.model.as_mut().expect("model").project.face_sets[0].name = "Changed binding".into();
    h.app.use_topology_model(&h.ctx);
    assert!(h.app.pending.is_none());
}

#[test]
fn history_and_body_drafts_block_replacement_and_surface_controls_fit_with_sections() {
    let mut h = prepared();
    extract(&mut h);
    permit(&mut h);
    h.app.bodies.list.push(h.app.bodies.draft.feature());
    h.app.use_topology_model(&h.ctx);
    assert!(h.app.pending.is_none());
    assert!(h.app.error.as_ref().expect("body draft").contains("bodies"));
    h.app.bodies.list.clear();
    h.app.stack.steps.push(dpo_optimize::stack::Step {
        method: dpo_optimize::stack::Method::LowestHeight,
        options: h.app.optimizer.options.clone(),
    });
    h.app.use_topology_model(&h.ctx);
    assert!(h.app.pending.is_none());
    assert!(h.app.error.as_ref().expect("history").contains("history"));
    h.app.stack.steps.clear();
    h.app.error = None;
    h.screen = eframe::egui::Vec2::new(850., 600.);
    h.click_text("Section analysis");
    for _ in 0..20 {
        h.frame(vec![]);
    }
    h.scroll_to("Use as Model geometry", -1.);
    assert!(h.viewport().width() > 100. && h.viewport().height() > 100.);
}
