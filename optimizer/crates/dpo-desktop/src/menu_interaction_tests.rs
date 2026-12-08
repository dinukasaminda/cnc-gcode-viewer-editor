//! File menu flows, Inspection tool strip, generated shapes and model highlight colour.
use super::Harness;
use crate::app::Panel;
use crate::file_dialog::Purpose;
use crate::props::ShapeKind;
use std::path::PathBuf;
use std::sync::Arc;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/synthetic")
}

/// Opens File → `item`, then confirms the browser at `dir` with `file`.
fn via_menu(h: &mut Harness, item: &str, dir: &std::path::Path, file: &str) {
    h.click_text("File");
    h.click_text(item);
    let dialog = h.app.file_dialog.as_mut().expect("file browser opened");
    dialog.navigate(dir);
    if dialog.purpose.saving() {
        dialog.file_name = file.into();
    }
    h.frame(vec![]);
    if !h
        .app
        .file_dialog
        .as_ref()
        .expect("browser")
        .purpose
        .saving()
    {
        h.click_text(file);
        // STL/OBJ need units; the Model sidebar has a same-named dropdown, so
        // choose through the browser's own state when it still lacks them.
        let dialog = h.app.file_dialog.as_mut().expect("browser");
        if dialog.units.is_none() {
            dialog.units = Some(dpo_core::LengthUnit::Millimetres);
        }
        h.frame(vec![]);
    }
    let label = if h
        .app
        .file_dialog
        .as_ref()
        .expect("browser")
        .purpose
        .saving()
    {
        "Save"
    } else {
        "Open"
    };
    h.click_text(label);
    assert!(
        h.app.file_dialog.is_none(),
        "browser closes after confirming: {:?} {:?}",
        h.app
            .file_dialog
            .as_ref()
            .map(|d| (&d.error, &d.selected, &d.units)),
        h.app.error
    );
}

#[test]
fn file_menu_opens_3mf_saves_projects_and_exports_without_overwriting() {
    let mut h = Harness::new();
    h.click_text("File");
    h.click_text("Open sample model");
    h.wait_job();
    assert_eq!(
        h.app.model.as_ref().unwrap().source.original_name,
        "Synthetic overhang ledge"
    );
    via_menu(
        &mut h,
        "Open model or project…",
        &fixtures(),
        "cube_20mm.3mf",
    );
    h.wait_job();
    let model = h.app.model.as_ref().expect("opened through the menu");
    assert_eq!(model.mesh.triangles.len(), 12);
    assert!(h.app.panel == Some(Panel::Model));

    let dir = tempfile::tempdir().expect("output folder");
    via_menu(&mut h, "Save project copy…", dir.path(), "cube copy");
    h.wait_job();
    assert!(
        dir.path().join("cube copy.dpo").is_dir(),
        "{:?}",
        h.app.error
    );
    via_menu(
        &mut h,
        "Export original geometry (OBJ)…",
        dir.path(),
        "cube",
    );
    h.wait_job();
    assert!(dir.path().join("cube.obj").is_file());

    // Existing names are refused inside the browser before any action runs.
    h.click_text("File");
    h.click_text("Export original geometry (OBJ)…");
    let dialog = h.app.file_dialog.as_mut().expect("browser");
    dialog.navigate(dir.path());
    dialog.file_name = "cube".into();
    h.frame(vec![]);
    h.click_text("Save");
    assert!(
        h.app.file_dialog.is_some(),
        "stays open on an existing name"
    );
    h.text(&format!(
        "{} already exists; choose a new name",
        dir.path().join("cube.obj").display()
    ));
    h.click_text("Cancel");
    assert!(
        h.app.file_dialog.is_none(),
        "{:?}",
        h.app.file_dialog.as_ref().map(|d| (&d.error, &d.file_name))
    );

    via_menu(&mut h, "Render image…", dir.path(), "view");
    assert!(h.app.render_busy(), "render queued for the native GPU pass");
    assert!(!dir.path().join("view.png").exists());
}

#[test]
fn file_menu_imports_references_into_the_references_tool() {
    let mut h = Harness::new();
    via_menu(
        &mut h,
        "Import reference model…",
        &fixtures(),
        "cube_20mm.obj",
    );
    while h.app.props.loading() {
        std::thread::sleep(std::time::Duration::from_millis(2));
        h.frame(vec![]);
    }
    // The import completes after that frame's panels were drawn.
    h.frame(vec![]);
    assert!(h.app.panel == Some(Panel::Inspect));
    assert_eq!(h.app.props.props.len(), 1);
    h.text("cube_20mm.obj · 12 faces");
    assert!(h.app.file_dialog.is_none());
    h.app.open_file_dialog(Purpose::OpenBackdrop);
    assert!(h.app.file_dialog.is_some());
}

#[test]
fn tool_strip_shows_one_tool_and_shapes_resize_in_place() {
    let mut h = Harness::new();
    h.click_text("3  Inspection");
    h.text("Check symmetry");
    assert!(
        h.try_text("Play turntable").is_none(),
        "only the active tool is shown"
    );
    h.click_text("Turntable");
    h.text("Play turntable");
    assert!(h.try_text("Check symmetry").is_none());

    h.click_text("References");
    h.click_text("Add shape");
    h.app.props.new_shape.kind = ShapeKind::Cylinder;
    h.app.props.new_shape.size_mm = [30., 30., 12.];
    h.frame(vec![]);
    h.click_text("Add shape");
    assert_eq!(h.app.props.props.len(), 2);
    let cylinder = &h.app.props.props[1];
    assert_eq!(cylinder.label, "Cylinder Ø30×12 mm");
    let (lo, hi) = cylinder.world_bounds();
    assert!(((hi[0] - lo[0]) - 30.).abs() < 1e-6 && ((hi[2] - lo[2]) - 12.).abs() < 1e-6);
    let placement = cylinder.placement;
    let geometry = cylinder.geometry.clone();
    let mut spec = cylinder.shape.expect("generated shape");
    spec.size_mm[2] = 40.;
    h.app.props.props[1].resize(spec);
    let resized = &h.app.props.props[1];
    assert_eq!(resized.placement, placement, "resizing keeps the placement");
    assert!(
        !Arc::ptr_eq(&geometry, &resized.geometry),
        "geometry rebuilt"
    );
    assert_eq!(resized.label, "Cylinder Ø30×40 mm");
    assert!(((resized.world_bounds().1[2] - resized.world_bounds().0[2]) - 40.).abs() < 1e-6);
    let source = h.app.model.as_ref().unwrap().mesh.clone();
    assert_eq!(source.triangles.len(), 12, "shapes never join the source");
}

#[test]
fn model_highlight_colour_applies_only_in_inspection() {
    let mut h = Harness::new();
    let scene = h.app.model.as_ref().unwrap().scene.clone();
    h.click_text("3  Inspection");
    h.click_text("Showroom");
    assert!(h.app.mesh_callback(&scene, 1.5).model_color.is_none());
    h.click_text("Highlight model colour");
    let colour = h
        .app
        .mesh_callback(&scene, 1.5)
        .model_color
        .expect("highlight");
    assert!(colour[0] > colour[2], "default highlight is warm orange");
    h.click_text("▶");
    assert!(
        h.app.mesh_callback(&scene, 1.5).model_color.is_none(),
        "other stages keep the default"
    );
}

#[test]
fn highlight_colour_shows_in_showroom_after_a_symmetry_check() {
    let mut h = Harness::new();
    let scene = h.app.model.as_ref().unwrap().scene.clone();
    h.click_text("3  Inspection");
    h.click_text("Check symmetry");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while h.app.symmetry.running() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(2));
        h.frame(vec![]);
    }
    h.frame(vec![]);
    assert!(
        h.app.mesh_callback(&scene, 1.5).face_overlay.is_some(),
        "heatmap in Symmetry"
    );
    h.click_text("Showroom");
    let showroom = h.app.mesh_callback(&scene, 1.5);
    assert!(
        showroom.face_overlay.is_none(),
        "heatmap never hides the model colour elsewhere"
    );
    assert!(showroom.model_color.is_none());
    h.app.showroom.model_color = eframe::egui::Color32::from_rgb(40, 90, 230);
    h.click_text("Highlight model colour");
    let colour = h
        .app
        .mesh_callback(&scene, 1.5)
        .model_color
        .expect("highlight shown");
    assert!(colour[2] > colour[0], "the chosen blue is used: {colour:?}");
    h.click_text("Symmetry");
    assert!(
        h.app.mesh_callback(&scene, 1.5).face_overlay.is_some(),
        "heatmap returns in Symmetry"
    );
}
