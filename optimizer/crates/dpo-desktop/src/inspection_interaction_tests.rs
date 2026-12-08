//! Inspection stage: symmetry checks and the display-only turntable showroom.
use super::Harness;
use crate::app::Panel;
use crate::showroom::{Backdrop, TableFinish, IDENTITY};
use dpo_mesh::symmetry::Axis;
use eframe::egui::{Color32, Vec2};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn wait_symmetry(h: &mut Harness) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while h.app.symmetry.running() {
        assert!(Instant::now() < deadline, "symmetry check timed out");
        std::thread::sleep(Duration::from_millis(2));
        h.frame(vec![]);
    }
    h.frame(vec![]);
}

fn max_deviation(h: &Harness) -> f64 {
    h.app
        .symmetry
        .result
        .as_ref()
        .expect("completed symmetry check")
        .report
        .max_deviation_mm
}

#[test]
fn symmetry_check_colours_faces_and_goes_stale_when_the_plane_changes() {
    let mut h = Harness::new();
    let source = h.app.model.as_ref().unwrap().mesh.clone();
    let vertices = source.vertices_mm.clone();
    let center = dpo_mesh::symmetry::bounds_center_mm(&source, Axis::X).expect("valid cube");
    h.click_text("3  Inspection");
    assert!(h.app.panel == Some(Panel::Inspect));
    h.click_text("Check symmetry");
    wait_symmetry(&mut h);
    h.text("Symmetric within tolerance");
    assert!(max_deviation(&h) < 1e-6);
    let report = &h.app.symmetry.result.as_ref().unwrap().report;
    assert!((report.plane.offset_mm - center).abs() < 1e-9);
    let overlay = h
        .app
        .deviation_overlay()
        .expect("heatmap for current result");
    let (deviation, tolerance) = (overlay.values, overlay.scale);
    assert_eq!(deviation.len(), source.triangles.len());
    assert_eq!(tolerance, 0.1);
    h.click_text("Highlight worst face");
    assert!(h.app.selected.is_some());

    h.click_text("Bounding-box centre");
    h.click_text("Custom offset (mm)");
    h.text("Geometry or plane settings changed. Run the check again.");
    assert!(
        h.app.deviation_overlay().is_none(),
        "stale heatmaps are hidden"
    );
    h.app.symmetry.settings.custom_offset_mm = center + 4.;
    h.click_text("Check symmetry");
    wait_symmetry(&mut h);
    h.text("Asymmetric beyond tolerance");
    assert!((max_deviation(&h) - 8.).abs() < 1e-6);
    // Tolerance only reclassifies; it does not invalidate the measurement.
    h.app.symmetry.tolerance_mm = 10.;
    h.frame(vec![]);
    h.text("Symmetric within tolerance");
    assert!(h.app.deviation_overlay().is_some());

    h.click_text("▶");
    assert!(h.app.panel == Some(Panel::Structure));
    assert!(
        h.app.deviation_overlay().is_none(),
        "overlay belongs to Inspection"
    );
    assert!(Arc::ptr_eq(&source, &h.app.model.as_ref().unwrap().mesh));
    assert_eq!(source.vertices_mm, vertices);
    assert!(!h.app.has_unsaved_project_changes());
}

#[test]
fn turntable_plays_pauses_and_only_rotates_the_inspection_display() {
    let mut h = Harness::new();
    h.click_text("3  Inspection");
    assert!(h.app.showroom_active());
    h.click_text("Turntable");
    h.click_text("Play turntable");
    for _ in 0..30 {
        h.frame(vec![]);
    }
    let angle = h.app.showroom.angle_rad;
    assert!(angle > 0.1, "turntable advanced to {angle}");
    let scene = h.app.model.as_ref().unwrap().scene.clone();
    let table_spin = h.app.presentation(&scene)[3][3];
    assert!(
        (f64::from(table_spin) - angle).abs() < 1e-6,
        "table turns with the model"
    );
    assert_ne!(h.app.model_rotation(), IDENTITY);
    h.click_text("Pause");
    let paused = h.app.showroom.angle_rad;
    for _ in 0..10 {
        h.frame(vec![]);
    }
    assert_eq!(h.app.showroom.angle_rad, paused);
    h.click_text("Reset angle");
    assert_eq!(h.app.showroom.angle_rad, 0.);
    h.click_text("Step 45°");
    assert!((h.app.showroom.angle_rad.to_degrees() - 45.).abs() < 1e-9);

    h.click_text("Z · vertical turntable");
    h.click_text("X · tumble above the table");
    assert_eq!(h.app.showroom.axis, Axis::X);
    assert_eq!(h.app.showroom.angle_rad, 0., "a new axis starts upright");
    h.click_text("Play turntable");
    h.click_text("Section analysis");
    assert!(h.app.panel == Some(Panel::Inspect), "tools keep the stage");
    for _ in 0..10 {
        h.frame(vec![]);
    }
    assert!(h.app.showroom.angle_rad > 0.);
    h.click_text("Close section panel");

    h.click_text("◀");
    assert!(h.app.panel == Some(Panel::Optimize));
    assert!(!h.app.showroom_active());
    assert_eq!(
        h.app.model_rotation(),
        IDENTITY,
        "other stages stay unrotated"
    );
    let kept = h.app.showroom.angle_rad;
    for _ in 0..10 {
        h.frame(vec![]);
    }
    assert_eq!(h.app.showroom.angle_rad, kept, "animation pauses off-stage");
    h.click_text("3  Inspection");
    assert_eq!(
        h.app.showroom.axis,
        Axis::X,
        "settings persist across stages"
    );
}

#[test]
fn table_finish_and_backdrop_choices_preserve_custom_values() {
    let mut h = Harness::new();
    h.click_text("3  Inspection");
    h.click_text("Showroom");
    h.scroll_to("Gloss black", -1.);
    h.click_text("Gloss black");
    h.click_text("Custom colour");
    h.text("Table colour");
    h.app.showroom.custom_table = Color32::from_rgb(10, 120, 200);
    h.click_text("Custom colour");
    h.click_text("Matte white");
    assert!(h.app.showroom.table == TableFinish::White);
    assert!(h.try_text("Table colour").is_none());
    h.click_text("Matte white");
    h.click_text("Custom colour");
    assert_eq!(h.app.showroom.custom_table, Color32::from_rgb(10, 120, 200));

    h.scroll_to("Charcoal studio", -1.);
    h.click_text("Charcoal studio");
    h.click_text("White studio");
    assert!(h.app.showroom.backdrop == Backdrop::Studio);
    h.click_text("White studio");
    h.click_text("Custom image…");
    let dir = tempfile::tempdir().expect("temporary directory");
    let bad = dir.path().join("broken.png");
    std::fs::write(&bad, b"not an image").expect("write invalid image");
    h.app.showroom.image_path = bad.display().to_string();
    h.scroll_to("Load backdrop image", -1.);
    h.click_text("Load backdrop image");
    wait_image(&mut h);
    assert!(h.app.showroom.image_error.is_some());
    assert!(h.app.showroom.custom_image_name().is_none());

    let good = dir.path().join("wall.png");
    image::RgbImage::from_pixel(8, 4, image::Rgb([200, 40, 40]))
        .save(&good)
        .expect("write backdrop");
    h.app.showroom.image_path = good.display().to_string();
    h.click_text("Load backdrop image");
    wait_image(&mut h);
    assert!(h.app.showroom.image_error.is_none());
    assert_eq!(
        h.app.showroom.custom_image_name().as_deref(),
        Some("wall.png")
    );
    h.text("Showing wall.png");
    assert!(h.app.showroom.backdrop == Backdrop::Custom);
}

fn wait_image(h: &mut Harness) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while h.app.showroom.loading_image() {
        assert!(Instant::now() < deadline, "backdrop load timed out");
        std::thread::sleep(Duration::from_millis(2));
        h.frame(vec![]);
    }
    h.frame(vec![]);
}

#[test]
fn inspection_is_usable_at_minimum_size_and_reloading_clears_symmetry_results() {
    let mut h = Harness::new();
    h.screen = Vec2::new(850., 600.);
    h.frame(vec![]);
    h.click_text("3  Inspection");
    h.click_text("Section analysis");
    assert!(h.app.panel == Some(Panel::Inspect));
    assert!(
        h.viewport().width() > 100.,
        "two panels must leave a usable viewport"
    );
    h.text("Check symmetry");
    h.click_text("Check symmetry");
    wait_symmetry(&mut h);
    assert!(h.app.symmetry.result.is_some());
    h.app
        .start_load_now(crate::loader::Input::Demo, &h.ctx.clone());
    h.wait_job();
    assert!(
        h.app.symmetry.result.is_none(),
        "results never outlive their model"
    );
    assert!(h.app.deviation_overlay().is_none());
}
