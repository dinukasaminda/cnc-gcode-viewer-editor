//! Real egui events on a front grid with an occluded copy behind it.
use super::{button, state, Harness};
use crate::loader::{self, Input};
use crate::regions::Editor;
use crate::selection::{Operation, Selection};
use dpo_core::LengthUnit;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Vec2};
use std::fmt::Write;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub(super) fn grid() -> Harness {
    let mut text = String::new();
    for depth in [0., 5.] {
        for z in 0..=8 {
            for x in 0..=8 {
                writeln!(text, "v {} {depth} {}", x as f64 * 2.5, z as f64 * 2.5)
                    .expect("string write");
            }
        }
    }
    for offset in [0, 81] {
        for z in 0..8 {
            for x in 0..8 {
                let a = offset + z * 9 + x + 1;
                writeln!(
                    text,
                    "f {a} {} {}\nf {a} {} {}",
                    a + 1,
                    a + 10,
                    a + 10,
                    a + 9
                )
                .expect("string write");
            }
        }
    }
    let directory = tempfile::tempdir().expect("grid fixture directory");
    let path = directory.path().join("grid.obj");
    std::fs::write(&path, text).expect("grid source");
    let model = loader::load(
        Input::File(path, Some(LengthUnit::Millimetres)),
        &AtomicBool::new(false),
    )
    .expect("grid model");
    let mut h = Harness::new();
    h.app.regions = Editor::new(&model.project);
    h.app.model = Some(model);
    h.app.face_selection = Selection::new();
    h.app.fit_requested = true;
    h.click_text("4  Structural analysis");
    h.tool("Select");
    h.click_text("Face brush");
    h.click_text("Front");
    h
}

pub(super) fn point(h: &Harness, x: f32, z: f32) -> Pos2 {
    let rect = h.viewport();
    let matrix = h
        .app
        .camera
        .uniform((rect.width() / rect.height()) as f64, 0, None);
    // Fixture bounds [0,0,0]..[20,5,20], normalized with scale 10.
    let p = [(x - 10.) / 10., -0.25, (z - 10.) / 10.];
    let ndc: [f32; 2] =
        std::array::from_fn(|i| (0..3).map(|j| matrix[i][j] * p[j]).sum::<f32>() + matrix[i][3]);
    Pos2::new(
        rect.left() + (ndc[0] + 1.) * rect.width() / 2.,
        rect.top() + (1. - ndc[1]) * rect.height() / 2.,
    )
}

fn start(h: &mut Harness, at: Pos2) {
    h.frame(vec![Event::PointerMoved(at)]);
    h.frame(vec![button(at, PointerButton::Primary, true)]);
    assert!(h.app.face_selection.is_painting());
}

fn finish(h: &mut Harness) {
    h.finish_brush();
}

pub(super) fn cell_selected(h: &Harness, x: usize, z: usize) -> bool {
    let first = (z * 8 + x) * 2;
    h.app.face_selection.current.flags[first..first + 2]
        .iter()
        .any(|v| *v != 0)
}

#[test]
fn fast_motion_paints_intermediate_visible_cells_and_commits_one_undo() {
    let mut h = grid();
    let source = h.app.model.as_ref().expect("grid").mesh.clone();
    let camera = state(&h.app);
    let a = point(&h, 1., 6.);
    let b = point(&h, 19., 6.);
    start(&mut h, a);
    h.frame(vec![
        Event::PointerMoved(b),
        button(b, PointerButton::Primary, false),
    ]);
    assert!(
        h.app.face_selection.is_painting(),
        "long paths finish over multiple frames"
    );
    finish(&mut h);
    for x in 0..8 {
        assert!(cell_selected(&h, x, 2), "missed intermediate column {x}");
    }
    assert!(
        h.app.face_selection.current.flags[128..]
            .iter()
            .all(|v| *v == 0),
        "occluded grid must remain unpainted"
    );
    assert_eq!(state(&h.app), camera);
    assert!(Arc::ptr_eq(
        &source,
        &h.app.model.as_ref().expect("source").mesh
    ));
    assert!(!h.app.has_unsaved_project_changes());
    let selected = h.app.face_selection.current.flags.clone();
    h.click_text("Undo selection");
    assert_eq!(h.app.face_selection.current.count, 0);
    assert!(!h.app.face_selection.can_undo());
    h.click_text("Redo selection");
    assert_eq!(h.app.face_selection.current.flags, selected);
}

#[test]
fn multiple_pointer_moves_in_one_frame_retain_bends_not_shortcuts() {
    let mut h = grid();
    let a = point(&h, 1., 1.);
    let b = point(&h, 19., 1.);
    let c = point(&h, 19., 19.);
    h.frame(vec![Event::PointerMoved(a)]);
    h.frame(vec![
        button(a, PointerButton::Primary, true),
        Event::PointerMoved(b),
        Event::PointerMoved(c),
        button(c, PointerButton::Primary, false),
    ]);
    finish(&mut h);
    for i in 0..8 {
        assert!(cell_selected(&h, i, 0), "horizontal leg {i}");
        assert!(cell_selected(&h, 7, i), "vertical leg {i}");
    }
    assert!(
        !cell_selected(&h, 4, 4),
        "must not interpolate a shortcut from first to last event"
    );
}

#[test]
fn modifier_operation_is_captured_once_for_all_deferred_batches() {
    let mut h = grid();
    let mesh = h.app.model.as_ref().expect("grid").mesh.clone();
    h.app
        .face_selection
        .apply(&mesh, &[128], Operation::Replace)
        .expect("previous hidden selection");
    let a = point(&h, 1., 6.);
    let b = point(&h, 19., 6.);
    for modifiers in [Modifiers::SHIFT, Modifiers::ALT] {
        h.frame(vec![Event::PointerMoved(a)]);
        h.frame(vec![Event::PointerButton {
            pos: a,
            button: PointerButton::Primary,
            pressed: true,
            modifiers,
        }]);
        // Subsequent input carries no modifier; all batches must retain the
        // operation captured at press time rather than reverting to Replace.
        h.frame(vec![
            Event::PointerMoved(b),
            button(b, PointerButton::Primary, false),
        ]);
        finish(&mut h);
        assert_eq!(h.app.face_selection.current.flags[128], 1);
        assert!(h.app.face_selection.operation == Operation::Replace);
        if modifiers.shift {
            for x in 0..8 {
                assert!(cell_selected(&h, x, 2));
            }
        } else {
            assert_eq!(h.app.face_selection.current.count, 1);
        }
    }
    h.click_text("Undo selection");
    assert!(h.app.face_selection.current.count > 1);
    h.click_text("Undo selection");
    assert_eq!(h.app.face_selection.current.count, 1);
}

#[test]
fn camera_buttons_and_keyboard_stay_frozen_until_pending_path_is_finished() {
    let mut h = grid();
    let a = point(&h, 1., 1.);
    let b = point(&h, 19., 19.);
    let camera = state(&h.app);
    start(&mut h, a);
    let mut events: Vec<_> = (0..8)
        .map(|i| Event::PointerMoved(if i % 2 == 0 { b } else { a }))
        .collect();
    events.push(button(a, PointerButton::Primary, false));
    h.frame(events);
    h.key(Key::F);
    h.click_text("Top");
    assert!(h.app.face_selection.is_painting());
    assert_eq!(
        state(&h.app),
        camera,
        "queued points must use the original projection"
    );
    h.key(Key::Escape);
    assert_eq!(h.app.face_selection.current.count, 0);
    h.click_text("Top");
    assert_ne!(
        state(&h.app),
        camera,
        "camera controls return after cancellation"
    );
}

#[test]
fn viewport_excursion_breaks_the_path_before_reentry() {
    let mut h = grid();
    let a = point(&h, 1., 1.);
    let b = point(&h, 19., 19.);
    start(&mut h, a);
    h.frame(vec![
        Event::PointerMoved(Pos2::new(2., 2.)),
        Event::PointerMoved(b),
        button(b, PointerButton::Primary, false),
    ]);
    finish(&mut h);
    assert_eq!(h.app.face_selection.current.count, 2);
    assert!(!cell_selected(&h, 4, 4));
}

#[test]
fn pending_path_can_be_cancelled_by_escape_focus_resize_or_panel_change() {
    for trigger in 0..4 {
        let mut h = grid();
        let a = point(&h, 1., 1.);
        let b = point(&h, 19., 19.);
        let before = h.app.face_selection.current.flags.clone();
        start(&mut h, a);
        h.frame(vec![
            Event::PointerMoved(b),
            button(b, PointerButton::Primary, false),
        ]);
        assert!(h.app.face_selection.is_painting());
        match trigger {
            0 => h.key(Key::Escape),
            1 => {
                h.focused = false;
                h.frame(vec![]);
            }
            2 => {
                h.screen += Vec2::new(30., 0.);
                h.frame(vec![]);
            }
            _ => {
                h.app.panel = Some(crate::app::Panel::Model);
                h.frame(vec![]);
            }
        }
        assert!(!h.app.face_selection.is_painting());
        assert_eq!(h.app.face_selection.current.flags, before);
        assert!(!h.app.face_selection.can_undo());
        for _ in 0..4 {
            h.frame(vec![]);
        }
        assert_eq!(
            h.app.face_selection.current.flags, before,
            "cancelled queue cannot replay"
        );
    }
}

#[test]
fn queue_overflow_restores_selection_and_redo_without_publishing_partial_path() {
    let mut h = grid();
    let mesh = h.app.model.as_ref().expect("grid").mesh.clone();
    h.app
        .face_selection
        .apply(&mesh, &[0, 1], Operation::Replace)
        .expect("selection setup");
    h.app
        .face_selection
        .apply(&mesh, &[2], Operation::Add)
        .expect("redo setup");
    h.app.face_selection.undo();
    let before = h.app.face_selection.current.flags.clone();
    let a = point(&h, 1., 1.);
    let b = point(&h, 19., 19.);
    start(&mut h, a);
    h.frame(
        (0..100)
            .map(|i| Event::PointerMoved(if i % 2 == 0 { b } else { a }))
            .collect(),
    );
    assert!(!h.app.face_selection.is_painting());
    assert_eq!(h.app.face_selection.current.flags, before);
    assert!(h.app.face_selection.can_redo());
    assert!(h
        .app
        .error
        .as_ref()
        .expect("overflow error")
        .contains("pending-path limit"));
    h.frame(vec![button(a, PointerButton::Primary, false)]);
    assert_eq!(h.app.face_selection.current.flags, before);
}
