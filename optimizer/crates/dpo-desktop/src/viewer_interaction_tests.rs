use super::{state, Harness};
use crate::app::{JobResult, Pending};
use crate::loader::{self, Input};
use crate::scene::{self, Camera};
use dpo_core::LengthUnit;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, RawInput, Vec2};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

#[test]
fn click_selects_nearest_face_and_blank_viewport_clears_it() {
    let mut h = Harness::new();
    let source = h.app.model.as_ref().unwrap().mesh.clone();
    h.click_text("Front");
    h.click(h.viewport().center());
    assert!(h.app.selected.is_some());
    let face = h.app.selected.unwrap();
    assert!(face < source.triangles.len());
    assert_eq!(
        scene::face_info(&source, face).0,
        [0., -1., 0.],
        "front-most cube face"
    );
    h.click(h.viewport().left_top() + Vec2::splat(5.));
    assert_eq!(h.app.selected, None);
    assert!(Arc::ptr_eq(&source, &h.app.model.as_ref().unwrap().mesh));
}

#[test]
fn pointer_drag_orbits_and_pans_without_changing_selection_or_source() {
    let mut h = Harness::new();
    h.click(h.viewport().center());
    let selected = h.app.selected;
    let source = h.app.model.as_ref().unwrap().mesh.clone();
    let yaw = h.app.camera.yaw;
    h.drag(PointerButton::Primary, Vec2::new(60., 25.));
    assert_ne!(h.app.camera.yaw, yaw);
    assert_eq!(
        h.app.selected, selected,
        "drag must not turn into face click"
    );
    // Blender-style: a right drag pans, a middle drag orbits.
    let before = state(&h.app);
    h.drag(PointerButton::Secondary, Vec2::new(40., -20.));
    assert_ne!(h.app.camera.pan, [before[3], before[4]]);
    assert_eq!(h.app.camera.yaw, before[0]);
    let before = state(&h.app);
    h.drag(PointerButton::Middle, Vec2::new(40., -20.));
    assert_ne!(h.app.camera.yaw, before[0]);
    assert_eq!(h.app.camera.pan, [before[3], before[4]]);
    assert!(Arc::ptr_eq(&source, &h.app.model.as_ref().unwrap().mesh));
}

#[test]
fn keyboard_camera_controls_only_apply_to_the_focused_viewport() {
    let mut h = Harness::new();
    h.click(h.viewport().center());
    let yaw = h.app.camera.yaw;
    h.key(Key::ArrowRight);
    assert_ne!(h.app.camera.yaw, yaw);
    let zoom = h.app.camera.zoom;
    h.key(Key::Plus);
    assert!(h.app.camera.zoom > zoom);
    h.app.path = "input-path".into();
    h.frame(vec![]);
    h.click_text("input-path");
    let before = state(&h.app);
    h.key(Key::ArrowLeft);
    h.key(Key::F);
    h.key(Key::Plus);
    h.frame(vec![Event::Text("f".into())]);
    assert_eq!(
        state(&h.app),
        before,
        "editing paths must not change the camera"
    );
    assert!(h.app.path.contains('f'));
    h.click(h.viewport().center());
    h.key(Key::F);
    assert_eq!(h.app.camera.pan, [0.; 2]);
    assert_eq!(h.app.camera.yaw, Camera::default().yaw);
}

#[test]
fn toolbar_modes_bounds_and_views_respond_to_real_clicks() {
    let mut h = Harness::new();
    for (label, mode) in [
        ("Solid", 0),
        ("Wireframe", 2),
        ("Normals", 3),
        ("Solid + edges", 1),
    ] {
        h.click_text(label);
        assert_eq!(h.app.mode, mode);
    }
    h.click_text("Bounds");
    assert!(!h.app.bounds);
    h.click_text("Front");
    assert_eq!(h.app.camera.pitch, 0.);
    h.click_text("Top");
    assert_eq!(h.app.camera.pitch, std::f64::consts::FRAC_PI_2);
    h.click_text("Fit / F");
    assert_eq!(h.app.camera.yaw, Camera::default().yaw);
    assert_eq!(h.app.camera.pitch, Camera::default().pitch);
}

#[test]
fn drop_requires_obj_unit_confirmation_and_3mf_uses_embedded_units() {
    let mut h = Harness::new();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/synthetic");
    h.app.units = Some(LengthUnit::Inches);
    let original = h.app.model.as_ref().unwrap().mesh.clone();
    h.raw(RawInput {
        dropped_files: vec![egui::DroppedFile {
            path: Some(root.join("cube_20mm.obj")),
            ..Default::default()
        }],
        ..Default::default()
    });
    assert_eq!(h.app.units, None);
    h.click_text("Load model");
    assert!(h.app.pending.is_none());
    assert!(Arc::ptr_eq(&original, &h.app.model.as_ref().unwrap().mesh));
    h.click_text("Choose input units");
    h.click_text("Centimetres (cm)");
    assert_eq!(h.app.units, Some(LengthUnit::Centimetres));
    h.click_text("Load model");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert_eq!(
        h.app.model.as_ref().unwrap().report.dimensions_mm,
        [200.; 3]
    );
    h.raw(RawInput {
        dropped_files: vec![egui::DroppedFile {
            path: Some(root.join("cube_20mm.3mf")),
            ..Default::default()
        }],
        ..Default::default()
    });
    h.click_text("Load model");
    h.wait_job();
    assert!(h.app.error.is_none());
    assert_eq!(h.app.model.as_ref().unwrap().report.dimensions_mm, [20.; 3]);
}

#[test]
fn bad_load_and_existing_export_preserve_model_selection_and_files() {
    let mut h = Harness::new();
    h.click(h.viewport().center());
    let selected = h.app.selected;
    let original = h.app.model.as_ref().unwrap().mesh.clone();
    let temp = tempfile::tempdir().unwrap();
    h.app.path = temp.path().join("missing.obj").display().to_string();
    h.app.units = Some(LengthUnit::Millimetres);
    h.frame(vec![]);
    h.click_text("Load model");
    h.wait_job();
    assert!(h.app.error.is_some());
    assert_eq!(h.app.selected, selected);
    assert!(Arc::ptr_eq(&original, &h.app.model.as_ref().unwrap().mesh));
    h.app.error = None;
    let target = temp.path().join("existing.obj");
    std::fs::write(&target, b"existing user's file").unwrap();
    h.app.export_path = target.display().to_string();
    h.click_text("6  Export");
    h.frame(vec![]);
    h.click_text("Export OBJ in mm");
    h.wait_job();
    assert!(h.app.error.is_some());
    assert_eq!(std::fs::read(target).unwrap(), b"existing user's file");
    assert_eq!(h.app.selected, selected);
    assert!(Arc::ptr_eq(&original, &h.app.model.as_ref().unwrap().mesh));
}

#[test]
fn scroll_zoom_is_confined_to_viewport_and_preserves_source() {
    let mut h = Harness::new();
    let source = h.app.model.as_ref().unwrap().mesh.clone();
    let zoom = h.app.camera.zoom;
    let scroll = || Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::new(0., 120.),
        modifiers: Modifiers::NONE,
    };
    h.frame(vec![Event::PointerMoved(h.viewport().center()), scroll()]);
    for _ in 0..20 {
        h.frame(vec![]);
    }
    assert!(h.app.camera.zoom > zoom);
    h.frame(vec![Event::PointerMoved(h.text("Open a model").center())]);
    let zoom = h.app.camera.zoom;
    h.frame(vec![scroll()]);
    for _ in 0..20 {
        h.frame(vec![]);
    }
    assert_eq!(h.app.camera.zoom, zoom);
    assert!(Arc::ptr_eq(&source, &h.app.model.as_ref().unwrap().mesh));
}

#[test]
fn cancel_button_retains_model_while_pending_and_discards_completed_work() {
    let mut h = Harness::new();
    let source = h.app.model.as_ref().unwrap().mesh.clone();
    let selected = h.app.selected;
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    h.app.pending = Some(Pending {
        receiver: rx,
        cancel: Some(cancel.clone()),
        label: "load",
    });
    h.frame(vec![]);
    // A second job cannot replace the active receiver; camera interaction remains responsive.
    h.click_text("Try sample");
    assert!(h
        .app
        .pending
        .as_ref()
        .is_some_and(|p| Arc::ptr_eq(p.cancel.as_ref().unwrap(), &cancel)));
    let yaw = h.app.camera.yaw;
    h.drag(PointerButton::Primary, Vec2::new(40., 0.));
    assert_ne!(h.app.camera.yaw, yaw);
    h.click_text("Cancel load");
    assert!(cancel.load(Ordering::Relaxed));
    assert!(
        h.app.pending.is_some(),
        "do not accumulate abandoned workers"
    );
    let replacement = loader::load(Input::Demo, &AtomicBool::new(false)).unwrap();
    tx.send(Ok(JobResult::Loaded(Box::new(replacement))))
        .unwrap();
    h.wait_job();
    assert!(h.app.status.contains("cancelled"));
    assert_eq!(h.app.selected, selected);
    assert!(Arc::ptr_eq(&source, &h.app.model.as_ref().unwrap().mesh));
}

#[test]
fn export_button_writes_original_geometry_after_camera_changes() {
    let mut h = Harness::new();
    let source = h.app.model.as_ref().unwrap().mesh.clone();
    h.drag(PointerButton::Primary, Vec2::new(70., 40.));
    h.drag(PointerButton::Secondary, Vec2::new(20., 10.));
    let temp = tempfile::tempdir().unwrap();
    let target = temp.path().join("copy.obj");
    h.app.export_path = target.display().to_string();
    h.click_text("6  Export");
    h.frame(vec![]);
    h.click_text("Export OBJ in mm");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    let copy = dpo_io::import_file(
        &target,
        LengthUnit::Millimetres,
        dpo_io::ImportLimits::default(),
    )
    .unwrap();
    assert_eq!(copy.mesh.vertices_mm, source.vertices_mm);
    assert_eq!(copy.mesh.triangles, source.triangles);
    assert!(Arc::ptr_eq(&source, &h.app.model.as_ref().unwrap().mesh));
}
