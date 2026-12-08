//! Inspection reference models: import, viewport drag/click, drop and isolation.
use super::{button, Harness};
use crate::app::Panel;
use crate::props_gltf::tests::{cube_binary, glb};
use eframe::egui::{Event, PointerButton, Pos2, Vec2};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn cube_obj() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/synthetic/cube_20mm.obj")
}

fn import(h: &mut Harness, path: &std::path::Path) {
    if h.try_text("References").is_some() {
        h.click_text("References");
    }
    h.app.props.import_path = path.display().to_string();
    h.scroll_to("Import reference model", -1.);
    h.click_text("Import reference model");
    let deadline = Instant::now() + Duration::from_secs(10);
    while h.app.props.loading() {
        assert!(Instant::now() < deadline, "reference import timed out");
        std::thread::sleep(Duration::from_millis(2));
        h.frame(vec![]);
    }
    h.frame(vec![]);
}

/// Screen position of a reference model's bounds centre in the current view.
fn prop_screen(h: &Harness, index: usize) -> Pos2 {
    let model = h.app.model.as_ref().expect("model");
    let (lo, hi) = h.app.props.props[index].world_bounds();
    let centre: [f64; 3] = std::array::from_fn(|i| (lo[i] + hi[i]) / 2.);
    let p = crate::props::to_display(&model.scene, centre);
    let rect = h.viewport();
    let rows = h.app.view_uniform(rect.aspect_ratio() as f64);
    let clip =
        |r: [f32; 4]| r[0] as f64 * p[0] + r[1] as f64 * p[1] + r[2] as f64 * p[2] + r[3] as f64;
    rect.center()
        + Vec2::new(
            (clip(rows[0]) * rect.width() as f64 / 2.) as f32,
            (-clip(rows[1]) * rect.height() as f64 / 2.) as f32,
        )
}

fn drag_from(h: &mut Harness, start: Pos2, delta: Vec2) {
    h.frame(vec![Event::PointerMoved(start)]);
    h.frame(vec![button(start, PointerButton::Primary, true)]);
    h.frame(vec![Event::PointerMoved(start + delta * 0.5)]);
    h.frame(vec![Event::PointerMoved(start + delta)]);
    h.frame(vec![button(start + delta, PointerButton::Primary, false)]);
    h.frame(vec![]);
}

#[test]
fn reference_models_import_display_only_in_inspection_and_never_touch_the_source() {
    let mut h = Harness::new();
    let source = h.app.model.as_ref().unwrap().mesh.clone();
    let vertices = source.vertices_mm.clone();
    h.click_text("3  Inspection");
    import(&mut h, &cube_obj());
    assert!(h.app.props.error.is_none(), "{:?}", h.app.props.error);
    assert_eq!(h.app.props.props.len(), 1);
    h.text("cube_20mm.obj · 12 faces");
    let scene = h.app.model.as_ref().unwrap().scene.clone();
    assert_eq!(h.app.prop_draws(&scene).len(), 1);
    assert_eq!(h.app.prop_points(&scene).len(), 8);
    h.scroll_to("Duplicate", -1.);
    h.click_text("Duplicate");
    assert_eq!(h.app.props.props.len(), 2);
    h.click_text("Remove");
    assert_eq!(h.app.props.props.len(), 1);

    h.click_text("▶");
    assert!(h.app.panel == Some(Panel::Structure));
    assert!(
        h.app.prop_draws(&scene).is_empty(),
        "other stages hide references"
    );
    assert!(h.app.prop_points(&scene).is_empty());
    h.click_text("6  Export");
    let dir = tempfile::tempdir().expect("export directory");
    let out = dir.path().join("whole-source.obj");
    h.app.export_path = out.display().to_string();
    h.frame(vec![]);
    h.click_text("Export OBJ in mm");
    h.wait_job();
    let exported = dpo_io::import_file(&out, dpo_core::LengthUnit::Millimetres, Default::default())
        .expect("exported source");
    assert_eq!(
        exported.mesh.triangles.len(),
        source.triangles.len(),
        "references never export"
    );
    assert!(Arc::ptr_eq(&source, &h.app.model.as_ref().unwrap().mesh));
    assert_eq!(source.vertices_mm, vertices);
    assert!(!h.app.has_unsaved_project_changes());
}

#[test]
fn dragging_a_reference_model_slides_it_while_empty_space_still_orbits() {
    let mut h = Harness::new();
    h.click_text("3  Inspection");
    h.app.showroom.enabled = false;
    import(&mut h, &cube_obj());
    h.app.fit_requested = true;
    h.frame(vec![]);
    h.frame(vec![]);
    let camera = (h.app.camera.yaw, h.app.camera.pitch);
    let before = h.app.props.props[0].placement.position_mm;
    let start = prop_screen(&h, 0);
    assert!(h.viewport().contains(start));
    h.app.props.selected = None;
    drag_from(&mut h, start, Vec2::new(30., 10.));
    let after = h.app.props.props[0].placement.position_mm;
    assert_eq!(
        h.app.props.selected,
        Some(0),
        "pressing a reference selects it"
    );
    assert_eq!(
        (h.app.camera.yaw, h.app.camera.pitch),
        camera,
        "camera unchanged"
    );
    assert!((after[0] - before[0]).abs() + (after[1] - before[1]).abs() > 1.);
    assert_eq!(after[2], before[2], "plain drag keeps the height");
    assert!(h.app.props.dragging.is_none());

    let corner = h.viewport().left_top() + Vec2::new(15., 15.);
    drag_from(&mut h, corner, Vec2::new(40., 0.));
    assert_ne!(h.app.camera.yaw, camera.0, "empty space orbits");
    assert_eq!(h.app.props.props[0].placement.position_mm, after);

    h.app.props.selected = None;
    h.click(prop_screen(&h, 0));
    assert_eq!(
        h.app.props.selected,
        Some(0),
        "clicking a reference selects it"
    );
    assert!(h.app.selected.is_none());
}

#[test]
fn drop_onto_model_rests_on_the_cube_and_glb_materials_are_kept() {
    let mut h = Harness::new();
    h.click_text("3  Inspection");
    let dir = tempfile::tempdir().expect("temporary directory");
    let path = dir.path().join("remote.glb");
    let (document, bin) = cube_binary(true);
    std::fs::write(&path, glb(&document, &bin)).expect("write glb");
    import(&mut h, &path);
    assert!(h.app.props.error.is_none(), "{:?}", h.app.props.error);
    let prop = &h.app.props.props[0];
    assert!(prop.use_materials && prop.geometry.parts[0].texture.is_some());
    h.scroll_to("Use file materials and textures", -1.);
    let top = {
        let scene = &h.app.model.as_ref().unwrap().scene;
        scene.center_mm[2] + scene.half_extent[2] as f64 * scene.scale_mm
    };
    let centre = h.app.model.as_ref().unwrap().scene.center_mm;
    h.app.props.props[0].placement.position_mm = [centre[0], centre[1], top + 40.];
    h.app.props.props[0].placement.scale = 0.05;
    h.scroll_to("Drop onto model", -1.);
    h.click_text("Drop onto model");
    let rest = h.app.props.props[0].world_bounds().0[2];
    assert!(
        (rest - top).abs() < 1e-6,
        "rests on the top face: {rest} vs {top}"
    );
    assert!(h.app.status.contains("display only"));
}
