//! Independent section panel, six-stage navigation and editing/export coexistence.
use super::brush_interaction_tests::{grid, point};
use super::section_interaction_tests::wait_section;
use super::{button, Harness};
use crate::app::Panel;
use dpo_core::LengthUnit;
use eframe::egui::{Event, PointerButton, Vec2};

#[test]
fn section_panel_persists_alongside_all_six_stages_and_reopens_with_its_settings() {
    let mut h = Harness::new();
    assert_eq!(Panel::ORDER.len(), 6);
    for (index, panel) in Panel::ORDER.into_iter().enumerate() {
        assert!(h.app.panel == Some(panel));
        h.click_text("Section analysis");
        assert!(
            h.app.panel == Some(panel),
            "opening a tool cannot change the stage"
        );
        h.app.section.fraction = 0.35;
        h.app.section.axis = 1;
        wait_section(&mut h);
        h.text(panel.label());
        assert!(h.app.active_tool().is_some_and(|t| t.stage() == panel));
        assert!(h.app.section_active());
        if index + 1 < Panel::ORDER.len() {
            h.click_text("▶");
            assert!(h.app.panel == Some(Panel::ORDER[index + 1]));
            assert!(
                h.app.section_open,
                "navigation must keep independent tools open"
            );
            wait_section(&mut h);
        }
        h.click_text("Close section panel");
        h.frame(vec![]);
        assert!(!h.app.section_open);
        assert!(!h.app.section_active());
        assert!(h.app.section.result.is_none());
        assert_eq!(h.app.section.fraction, 0.35);
        assert_eq!(h.app.section.axis, 1);
    }
    h.click_text("Section analysis");
    wait_section(&mut h);
    h.click_text(crate::app::panels::HIDE_STAGE);
    assert!(
        h.app.panel.is_none(),
        "workflow panel can close independently"
    );
    assert!(h.app.section_open);
    h.text("Live 3D cutaway");
    h.click_text("Section analysis");
    assert!(!h.app.section_open, "toolbar also closes the tool");
    assert!(!h.app.has_unsaved_project_changes());
}

#[test]
fn section_panel_is_usable_with_each_stage_at_minimum_size_and_without_a_model() {
    let mut h = Harness::new();
    h.screen = Vec2::new(850., 600.);
    h.frame(vec![]);
    h.click_text("Section analysis");
    for panel in Panel::ORDER {
        h.app.set_panel(panel);
        h.frame(vec![]);
        h.frame(vec![]);
        h.text("Close section panel");
        h.text("Live section");
        assert!(
            h.viewport().width() > 100.,
            "two panels must leave a usable viewport"
        );
        assert!(h.viewport().height() > 100.);
        assert!(h.app.panel == Some(panel));
    }
    h.app.model = None;
    h.frame(vec![]);
    h.text("Load a model in stage 1 first.");
    assert!(h.app.section.result.is_none());
    h.click_text("Close section panel");
    assert!(!h.app.section_open);
    assert!(h.app.panel == Some(Panel::Export));
}

#[test]
fn exporting_with_section_preview_open_still_writes_the_whole_source_model() {
    let mut h = Harness::new();
    let original = h.app.model.as_ref().expect("source").mesh.clone();
    h.click_text("Section analysis");
    wait_section(&mut h);
    h.click_text("6  Export");
    let temp = tempfile::tempdir().expect("export directory");
    let path = temp.path().join("whole-source.obj");
    h.app.export_path = path.display().to_string();
    h.frame(vec![]);
    h.click_text("Export OBJ in mm");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    let exported = dpo_io::import_file(
        &path,
        LengthUnit::Millimetres,
        dpo_io::ImportLimits::default(),
    )
    .expect("whole geometry export");
    assert_eq!(
        dpo_mesh::geometry_sha256(&exported.mesh),
        dpo_mesh::geometry_sha256(&original)
    );
    assert!(h.app.section_open);
    assert!(h.app.panel == Some(Panel::Export));
}

#[test]
fn opening_live_sections_cancels_a_brush_and_picking_resumes_when_clipping_is_off() {
    let mut h = grid();
    let before = h.app.face_selection.current.flags.clone();
    let p = point(&h, 10., 10.);
    h.frame(vec![
        Event::PointerMoved(p),
        button(p, PointerButton::Primary, true),
    ]);
    assert!(h.app.face_selection.is_painting());
    // Exercise the same setter used by the toolbar while a pointer stroke is live.
    h.app.set_section_open(true);
    h.frame(vec![button(p, PointerButton::Primary, false)]);
    assert!(!h.app.face_selection.is_painting());
    assert_eq!(h.app.face_selection.current.flags, before);
    assert!(h.app.brush_path.is_none());
    assert!(h.app.panel == Some(Panel::Structure));
    h.frame(vec![]);
    let p = point(&h, 10., 10.);
    h.click(p);
    assert_eq!(
        h.app.face_selection.current.flags, before,
        "clipped faces cannot be painted through"
    );
    h.click_text("Live section");
    assert!(!h.app.section_active());
    h.click(point(&h, 10., 10.));
    h.finish_brush();
    assert!(
        h.app.face_selection.current.count > 0,
        "turning off clipping restores face painting"
    );
    assert!(
        h.app.section_open,
        "controls can stay open without clipping"
    );
}
