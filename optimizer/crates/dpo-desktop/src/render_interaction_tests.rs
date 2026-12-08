//! View cube navigation and still-render content selection (GPU readback is native-only).
use super::{button, Harness};
use crate::app::Panel;
use crate::view_cube;
use eframe::egui::{Event, PointerButton, Vec2};
use std::path::PathBuf;

#[test]
fn view_cube_clicks_snap_the_camera_and_drags_orbit_without_picking() {
    let mut h = Harness::new();
    h.app.selected = None;
    let cube = view_cube::widget_rect(h.viewport());
    // From the default oblique view the widget centre is the nearest cube corner.
    h.click(cube.center());
    let toward = h.app.camera.basis()[2];
    assert!(
        toward
            .iter()
            .all(|v| (v.abs() - 3_f64.sqrt().recip()).abs() < 1e-9),
        "snapped to an isometric corner: {toward:?}"
    );
    h.click_text("Right");
    let toward = h.app.camera.basis()[2];
    assert!(
        (toward[0] - 1.).abs() < 1e-9,
        "snapped to the +X face: {toward:?}"
    );
    assert!(
        h.app.selected.is_none(),
        "cube clicks never pick model faces"
    );
    let yaw = h.app.camera.yaw;
    let start = cube.center();
    h.frame(vec![Event::PointerMoved(start)]);
    h.frame(vec![button(start, PointerButton::Primary, true)]);
    h.frame(vec![Event::PointerMoved(start + Vec2::new(20., 0.))]);
    h.frame(vec![Event::PointerMoved(start + Vec2::new(40., 0.))]);
    h.frame(vec![button(
        start + Vec2::new(40., 0.),
        PointerButton::Primary,
        false,
    )]);
    assert_ne!(h.app.camera.yaw, yaw, "dragging the cube orbits");
    assert!(h.app.selected.is_none());
    h.click_text("3  Inspection");
    assert!(view_cube::widget_rect(h.viewport()).width() > 0.);
}

#[test]
fn render_controls_queue_only_the_chosen_content() {
    let mut h = Harness::new();
    h.click_text("3  Inspection");
    let cube = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/synthetic/cube_20mm.obj");
    h.app.props.import_path = cube.display().to_string();
    h.app.props.start_import(&h.ctx.clone());
    while h.app.props.loading() {
        std::thread::sleep(std::time::Duration::from_millis(2));
        h.frame(vec![]);
    }
    assert_eq!(h.app.props.props.len(), 1);
    let dir = tempfile::tempdir().expect("render folder");
    let path = dir.path().join("model-only.png");
    h.app.props.props[0].in_render = false;
    h.app.still.settings.include_table = false;
    h.app.still.settings.background = crate::render_capture::BackgroundChoice::Transparent;
    h.click_text("Render");
    h.app.still.settings.name = "model-only.png".into();
    h.scroll_to("Save rendered image…", -1.);
    h.click_text("Save rendered image…");
    let dialog = h.app.file_dialog.as_mut().expect("location picker opened");
    assert_eq!(
        dialog.file_name, "model-only",
        "name proposed without extension"
    );
    dialog.navigate(dir.path());
    h.frame(vec![]);
    h.click_text("Save");
    assert!(h.app.file_dialog.is_none());
    assert_eq!(h.app.still.settings.path, path.display().to_string());
    assert!(h.app.still.error.is_none(), "{:?}", h.app.still.error);
    let request = h
        .app
        .still
        .request
        .as_ref()
        .expect("queued for the native GPU pass");
    assert!(h.app.render_busy());
    assert!(request.callback.show_model && !request.callback.show_table);
    assert!(
        request.callback.props.is_empty(),
        "excluded reference stays out"
    );
    assert!(request.callback.face_overlay.is_none() && !request.callback.show_bounds);
    assert!(h.app.panel == Some(Panel::Inspect));
    assert!(!path.exists(), "headless frames never write without a GPU");

    h.app.still.request = None;
    h.app.still.settings.include_model = false;
    assert!(h.app.queue_still_render().is_err(), "nothing selected");
    h.app.props.props[0].in_render = true;
    h.app.queue_still_render().expect("reference model only");
    h.app.still.request = None;
    std::fs::write(&path, b"existing").expect("occupy destination");
    assert!(
        h.app.queue_still_render().is_err(),
        "existing files are refused"
    );
    assert_eq!(std::fs::read(&path).expect("untouched"), b"existing");
}

#[test]
fn render_tool_lighting_can_be_soft_or_switched_off() {
    let mut h = Harness::new();
    let scene = h.app.model.as_ref().unwrap().scene.clone();
    h.click_text("3  Inspection");
    h.click_text("Render");
    h.click_text("Spotlight");
    h.click_text("Soft spread light");
    assert!(h.app.showroom.lighting == crate::showroom::Lighting::Soft);
    assert_eq!(h.app.mesh_callback(&scene, 1.5).presentation[6][0], 1.);
    h.click_text("Soft spread light");
    h.click_text("No extra light");
    assert_eq!(h.app.mesh_callback(&scene, 1.5).presentation[6][0], 2.);
    // The Showroom tool edits the same setting.
    h.click_text("Showroom");
    h.text("No extra light");
}
