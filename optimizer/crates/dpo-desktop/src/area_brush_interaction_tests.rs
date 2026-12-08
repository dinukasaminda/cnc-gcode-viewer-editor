//! Area brush UI and occlusion checks using the same front/hidden grid fixture.
use super::brush_interaction_tests::{cell_selected, grid, point};
use super::button;
use eframe::egui::{Event, Key, PointerButton, Shape};
use std::sync::Arc;

#[test]
fn area_preset_and_radius_cursor_cover_neighboring_visible_cells_with_one_undo() {
    let mut h = grid();
    let source = h.app.model.as_ref().expect("grid").mesh.clone();
    let project = h.app.model.as_ref().expect("grid").project.clone();
    h.click_text("Area");
    assert_eq!(h.app.face_selection.brush_radius_pixels, 16);
    h.text("Brush radius (px)");
    let center = point(&h, 10., 10.);
    h.frame(vec![Event::PointerMoved(center)]);
    assert!(
        h.output.shapes.iter().any(|shape| matches!(&shape.shape,
            Shape::Circle(circle) if circle.center == center && circle.radius == 16.
        )),
        "cursor must show the actual logical-pixel radius"
    );
    h.click(center);
    h.finish_brush();
    for (x, z) in [(3, 3), (3, 4), (4, 3), (4, 4)] {
        assert!(
            cell_selected(&h, x, z),
            "neighboring cell {x}, {z} must be covered"
        );
    }
    assert!(!cell_selected(&h, 1, 1));
    assert!(
        h.app.face_selection.current.flags[128..]
            .iter()
            .all(|v| *v == 0),
        "occluded copy remains untouched"
    );
    let area = h.app.face_selection.current.flags.clone();
    h.click_text("Undo selection");
    assert_eq!(h.app.face_selection.current.count, 0);
    assert!(!h.app.face_selection.can_undo());
    h.click_text("Redo selection");
    assert_eq!(h.app.face_selection.current.flags, area);
    h.click_text("Point");
    assert_eq!(h.app.face_selection.brush_radius_pixels, 0);
    h.click(center);
    h.finish_brush();
    assert_eq!(
        h.app.face_selection.current.count, 1,
        "point preset retains the precise single-ray behavior"
    );
    h.click_text("Undo selection");
    assert_eq!(h.app.face_selection.current.flags, area);
    assert!(Arc::ptr_eq(
        &source,
        &h.app.model.as_ref().expect("source").mesh
    ));
    assert_eq!(h.app.model.as_ref().expect("project").project, project);
    assert!(!h.app.has_unsaved_project_changes());
}

#[test]
fn area_drag_covers_both_sides_of_the_path_without_hidden_faces() {
    let mut h = grid();
    h.click_text("Area");
    let a = point(&h, 1., 10.);
    let b = point(&h, 19., 10.);
    h.frame(vec![Event::PointerMoved(a)]);
    h.frame(vec![button(a, PointerButton::Primary, true)]);
    h.frame(vec![
        Event::PointerMoved(b),
        button(b, PointerButton::Primary, false),
    ]);
    assert!(
        h.app.face_selection.is_painting(),
        "area samples must be deferred within the per-frame budget"
    );
    h.finish_brush();
    for x in 0..8 {
        assert!(cell_selected(&h, x, 3), "lower half of path in cell {x}");
        assert!(cell_selected(&h, x, 4), "upper half of path in cell {x}");
    }
    assert!(h.app.face_selection.current.flags[128..]
        .iter()
        .all(|v| *v == 0));
    let selected = h.app.face_selection.current.flags.clone();
    h.click_text("Remove");
    h.frame(vec![Event::PointerMoved(a)]);
    h.frame(vec![button(a, PointerButton::Primary, true)]);
    h.frame(vec![
        Event::PointerMoved(b),
        button(b, PointerButton::Primary, false),
    ]);
    h.finish_brush();
    assert_eq!(h.app.face_selection.current.count, 0);
    h.click_text("Undo selection");
    assert_eq!(h.app.face_selection.current.flags, selected);
}

#[test]
fn area_radius_is_locked_while_pending_and_escape_restores_previous_selection() {
    let mut h = grid();
    h.click_text("Area");
    let a = point(&h, 1., 10.);
    let b = point(&h, 19., 10.);
    let before = h.app.face_selection.current.flags.clone();
    h.frame(vec![Event::PointerMoved(a)]);
    h.frame(vec![button(a, PointerButton::Primary, true)]);
    h.frame(vec![
        Event::PointerMoved(b),
        button(b, PointerButton::Primary, false),
    ]);
    h.click_text("Point");
    assert!(h.app.face_selection.is_painting());
    assert_eq!(h.app.face_selection.brush_radius_pixels, 16);
    h.key(Key::Escape);
    assert_eq!(h.app.face_selection.current.flags, before);
    assert!(!h.app.face_selection.can_undo());
    h.click_text("Point");
    assert_eq!(h.app.face_selection.brush_radius_pixels, 0);
}

#[test]
fn empty_area_click_finishes_all_pending_disk_sites_without_creating_history() {
    let mut h = grid();
    h.click_text("Area");
    let blank = h.viewport().left_top() + eframe::egui::vec2(3., 3.);
    h.click(blank);
    h.finish_brush();
    assert_eq!(h.app.face_selection.current.count, 0);
    assert!(!h.app.face_selection.can_undo());
    assert!(h.app.error.is_none());
}
