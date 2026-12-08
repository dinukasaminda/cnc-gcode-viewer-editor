use super::{button, state, Harness};
use crate::app::Pending;
use crate::scene;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Vec2};
use std::sync::{mpsc, Arc};

#[test]
fn surface_selection_ui_grows_highlights_and_saves_its_conservative_box() {
    let mut h = Harness::new();
    let source = h.app.model.as_ref().unwrap().mesh.clone();
    let project = h.app.model.as_ref().unwrap().project.clone();
    h.click_text("4  Structural analysis");
    h.tool("Select");
    h.click_text("Surface patch");
    h.click_text("Front");
    h.click(h.viewport().center());
    assert_eq!(h.app.face_selection.current.count, 2);
    assert_eq!(h.app.face_selection.current.area_mm2, 400.);
    let selected_box = h.app.face_selection.current.bounds.unwrap();
    assert_eq!(selected_box.size(), [20., 0., 20.]);
    assert_eq!(
        h.app.model.as_ref().unwrap().project,
        project,
        "selection alone never authorizes edits"
    );
    assert!(!h.app.has_unsaved_project_changes());
    h.tool("Regions");
    h.scroll_to("Add selection box", -1.);
    h.tool("Regions");
    h.click_text("Add selection box");
    let region = h
        .app
        .model
        .as_ref()
        .unwrap()
        .project
        .regions
        .last()
        .unwrap();
    assert_eq!(region.bounds_mm, selected_box);
    assert_eq!(region.mode, dpo_core::RegionMode::FullyLocked);
    assert!(h.app.has_unsaved_project_changes());
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("selected-surface.dpo");
    h.app.project_out = path.display().to_string();
    h.click_text("6  Export");
    h.tool("Project");
    h.scroll_to("Save project copy", -1.);
    h.tool("Project");
    h.click_text("Save project copy");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    let (loaded, mesh) = dpo_io::load_project(&path, dpo_io::ImportLimits::default()).unwrap();
    assert_eq!(loaded.regions.last().unwrap().bounds_mm, selected_box);
    assert_eq!(mesh.vertices_mm, source.vertices_mm);
    assert_eq!(mesh.triangles, source.triangles);
}

#[test]
fn selection_add_remove_undo_and_drag_use_real_viewport_events() {
    let mut h = Harness::new();
    h.click_text("4  Structural analysis");
    h.tool("Select");
    h.click_text("Surface patch");
    h.click_text("Front");
    h.click(h.viewport().center());
    assert_eq!(h.app.face_selection.current.count, 2);
    h.click_text("Top");
    h.click_text("Add");
    h.click(h.viewport().center());
    assert_eq!(h.app.face_selection.current.count, 4);
    h.click_text("Remove");
    h.click(h.viewport().center());
    assert_eq!(h.app.face_selection.current.count, 2);
    h.click_text("Undo selection");
    assert_eq!(h.app.face_selection.current.count, 4);
    h.click_text("Redo selection");
    assert_eq!(h.app.face_selection.current.count, 2);
    let flags = h.app.face_selection.current.flags.clone();
    h.drag(PointerButton::Primary, Vec2::new(55., 25.));
    assert!(Arc::ptr_eq(&flags, &h.app.face_selection.current.flags));
    h.click_text("Clear face set");
    assert_eq!(h.app.face_selection.current.count, 0);
    h.click_text("Undo selection");
    assert_eq!(h.app.face_selection.current.count, 2);
    assert!(!h.app.has_unsaved_project_changes());
    h.click_text("Replace");
    h.click_text("Connected shell");
    h.scroll_to("Select from inspected face", -1.);
    h.click_text("Select from inspected face");
    assert_eq!(h.app.face_selection.current.count, 12);
    assert_eq!(h.app.face_selection.current.area_mm2, 2400.);
}

#[test]
fn selection_is_disabled_during_jobs_and_clears_on_geometry_changes() {
    let mut h = Harness::new();
    h.click_text("4  Structural analysis");
    h.tool("Select");
    h.click_text("Connected shell");
    h.click(h.viewport().center());
    assert_eq!(h.app.face_selection.current.count, 12);
    let selected = h.app.face_selection.current.flags.clone();
    let (tx, rx) = mpsc::channel();
    h.app.pending = Some(Pending {
        receiver: rx,
        cancel: None,
        label: "load",
    });
    h.frame(vec![]);
    h.click_text("Clear face set");
    h.click(h.viewport().left_top() + Vec2::splat(5.));
    assert!(Arc::ptr_eq(&selected, &h.app.face_selection.current.flags));
    tx.send(Err("test load failure".into())).unwrap();
    h.wait_job();
    assert!(Arc::ptr_eq(&selected, &h.app.face_selection.current.flags));
    h.click_text("1  Model");
    h.click_text("Try sample");
    h.wait_job();
    assert_eq!(h.app.face_selection.current.count, 0);
    assert!(!h.app.face_selection.can_undo());
    h.click_text("4  Structural analysis");
    h.tool("Mesh");
    h.click_text("overhang_ledge · 20 faces");
    h.tool("Select");
    h.click_text("Select from inspected face");
    assert_eq!(h.app.face_selection.current.count, 1);
    h.click_text("2  Optimization");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    assert_eq!(h.app.face_selection.current.count, 0);
    let report = h.app.optimizer.result.as_ref().unwrap();
    let label = format!(
        "Candidate 01 · Baseline{}",
        if report.candidates[0].on_proxy_pareto_front {
            " · Pareto"
        } else {
            ""
        }
    );
    h.click_text(&label);
    h.wait_job();
    h.click_text("4  Structural analysis");
    h.click(h.viewport().center());
    assert_eq!(
        h.app.face_selection.current.count, 0,
        "candidate inspection must not create source selection"
    );
}

#[test]
fn selection_modifier_clicks_override_replace_without_changing_the_tool() {
    let mut h = Harness::new();
    h.click_text("4  Structural analysis");
    h.tool("Select");
    h.click_text("Surface patch");
    h.click_text("Front");
    h.click(h.viewport().center());
    assert_eq!(h.app.face_selection.current.count, 2);
    h.click_text("Top");
    for (modifiers, expected) in [(Modifiers::SHIFT, 4), (Modifiers::ALT, 2)] {
        let pos = h.viewport().center();
        h.raw(RawInput {
            modifiers,
            events: vec![Event::PointerMoved(pos)],
            ..Default::default()
        });
        for pressed in [true, false] {
            h.raw(RawInput {
                modifiers,
                events: vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers,
                }],
                ..Default::default()
            });
        }
        h.frame(vec![]);
        assert_eq!(h.app.face_selection.current.count, expected);
        assert!(h.app.face_selection.operation == crate::selection::Operation::Replace);
    }
}

fn front_face_points(h: &Harness) -> [Pos2; 2] {
    let model = h.app.model.as_ref().unwrap();
    let rect = h.viewport();
    let matrix = h
        .app
        .camera
        .uniform((rect.width() / rect.height()) as f64, 0, None);
    let faces: Vec<_> = (0..model.mesh.triangles.len())
        .filter(|i| scene::face_info(&model.mesh, *i).0 == [0., -1., 0.])
        .collect();
    assert_eq!(faces.len(), 2);
    std::array::from_fn(|i| {
        let points = model.scene.triangles[faces[i]].map(|v| model.scene.positions[v]);
        let center: [f32; 3] =
            std::array::from_fn(|axis| points.iter().map(|p| p[axis]).sum::<f32>() / 3.);
        let ndc: [f32; 2] = std::array::from_fn(|axis| {
            (0..3).map(|j| matrix[axis][j] * center[j]).sum::<f32>() + matrix[axis][3]
        });
        Pos2::new(
            rect.left() + (ndc[0] + 1.) * rect.width() / 2.,
            rect.top() + (1. - ndc[1]) * rect.height() / 2.,
        )
    })
}

#[test]
fn brush_drag_paints_visible_faces_without_orbit_and_undoes_as_one_stroke() {
    let mut h = Harness::new();
    h.click_text("4  Structural analysis");
    h.tool("Select");
    h.click_text("Face brush");
    h.click_text("Front");
    let [a, b] = front_face_points(&h);
    let camera = state(&h.app);
    let source = h.app.model.as_ref().unwrap().mesh.clone();
    h.frame(vec![Event::PointerMoved(a)]);
    h.frame(vec![button(a, PointerButton::Primary, true)]);
    assert!(h.app.face_selection.is_painting());
    assert_eq!(h.app.face_selection.current.count, 1);
    h.frame(vec![Event::PointerMoved(b)]);
    h.frame(vec![button(b, PointerButton::Primary, false)]);
    h.finish_brush();
    assert_eq!(h.app.face_selection.current.count, 2);
    assert!(!h.app.face_selection.is_painting());
    assert_eq!(state(&h.app), camera);
    for (face, flag) in h.app.face_selection.current.flags.iter().enumerate() {
        if *flag != 0 {
            assert_eq!(
                scene::face_info(&source, face).0,
                [0., -1., 0.],
                "hidden faces must not be painted"
            );
        }
    }
    h.click_text("Undo selection");
    assert_eq!(h.app.face_selection.current.count, 0);
    assert!(
        !h.app.face_selection.can_undo(),
        "the whole stroke must be one operation"
    );
    h.click_text("Redo selection");
    assert_eq!(h.app.face_selection.current.count, 2);
    assert!(Arc::ptr_eq(&source, &h.app.model.as_ref().unwrap().mesh));
    assert!(!h.app.has_unsaved_project_changes());
    h.drag(PointerButton::Secondary, Vec2::new(40., 20.));
    assert_ne!(h.app.camera.yaw, camera[0]);
    let yaw = h.app.camera.yaw;
    h.drag(PointerButton::Middle, Vec2::new(30., 15.));
    assert_ne!(h.app.camera.yaw, yaw, "a middle drag orbits while painting");
    assert_eq!(h.app.face_selection.current.count, 2);
}

#[test]
fn brush_escape_restores_previous_set_and_release_outside_commits_once() {
    let mut h = Harness::new();
    h.click_text("4  Structural analysis");
    h.tool("Select");
    h.click_text("Connected shell");
    h.click_text("Front");
    h.click(h.viewport().center());
    assert_eq!(h.app.face_selection.current.count, 12);
    h.click_text("Face brush");
    let [a, _] = front_face_points(&h);
    h.frame(vec![Event::PointerMoved(a)]);
    h.frame(vec![button(a, PointerButton::Primary, true)]);
    assert_eq!(h.app.face_selection.current.count, 1);
    h.key(Key::Escape);
    assert_eq!(h.app.face_selection.current.count, 12);
    assert!(!h.app.face_selection.is_painting());
    h.frame(vec![button(a, PointerButton::Primary, false)]);
    assert_eq!(h.app.face_selection.current.count, 12);
    h.frame(vec![Event::PointerMoved(a)]);
    h.frame(vec![button(a, PointerButton::Primary, true)]);
    let outside = Pos2::new(5., 5.);
    h.frame(vec![Event::PointerMoved(outside)]);
    h.frame(vec![button(outside, PointerButton::Primary, false)]);
    h.frame(vec![]);
    assert!(!h.app.face_selection.is_painting());
    assert_eq!(h.app.face_selection.current.count, 1);
    h.click_text("Undo selection");
    assert_eq!(h.app.face_selection.current.count, 12);
    h.click_text("Remove");
    h.click(a);
    assert_eq!(h.app.face_selection.current.count, 11);
}

#[test]
fn brush_handles_fast_clicks_focus_loss_and_strokes_started_outside() {
    let mut h = Harness::new();
    h.click_text("4  Structural analysis");
    h.tool("Select");
    h.click_text("Face brush");
    h.click_text("Front");
    let [a, _] = front_face_points(&h);
    h.frame(vec![Event::PointerMoved(a)]);
    h.frame(vec![
        button(a, PointerButton::Primary, true),
        button(a, PointerButton::Primary, false),
    ]);
    h.frame(vec![]);
    assert_eq!(h.app.face_selection.current.count, 1);
    assert!(!h.app.face_selection.is_painting());
    h.click_text("Undo selection");
    assert_eq!(h.app.face_selection.current.count, 0);
    h.frame(vec![Event::PointerMoved(a)]);
    h.frame(vec![button(a, PointerButton::Primary, true)]);
    assert_eq!(h.app.face_selection.current.count, 1);
    h.focused = false;
    h.frame(vec![]);
    assert!(!h.app.face_selection.is_painting());
    assert_eq!(h.app.face_selection.current.count, 0);
    h.focused = true;
    h.frame(vec![button(a, PointerButton::Primary, false)]);
    h.frame(vec![]);
    let outside = Pos2::new(5., 5.);
    h.frame(vec![Event::PointerMoved(outside)]);
    h.frame(vec![button(outside, PointerButton::Primary, true)]);
    h.frame(vec![Event::PointerMoved(a)]);
    h.frame(vec![button(a, PointerButton::Primary, false)]);
    h.frame(vec![]);
    assert_eq!(h.app.face_selection.current.count, 0);
}
