//! Actual egui controls for live sections and source/candidate comparison.
use super::{state, Harness};
use crate::loader::{self, Input};
use eframe::egui::Pos2;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(super) fn wait_section(h: &mut Harness) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        h.frame(vec![]);
        assert!(h.app.section.error.is_none(), "{:?}", h.app.section.error);
        if h.app.section.result.is_some() {
            break;
        }
        assert!(Instant::now() < deadline, "live section timed out");
        std::thread::sleep(Duration::from_millis(2));
    }
    h.frame(vec![]);
}

#[test]
fn live_section_controls_update_without_analyze_and_leave_source_unchanged() {
    let mut h = Harness::new();
    let model = h.app.model.as_ref().expect("source");
    let mesh = model.mesh.clone();
    let project = model.project.clone();
    let bounds = model.report.bounds_mm;
    h.click_text("Section analysis");
    wait_section(&mut h);
    assert!(h.app.pending.is_none(), "section must not lock the UI");
    let section = h.app.section.result.as_ref().expect("automatic section");
    assert_eq!(section.segments.len(), 8);
    assert_eq!(section.geometry, "Original model");
    let initial_cap = section.cap.vertices().expect("closed cube fill");
    let initial_measurements = *section.cap.measurements().expect("cube measurements");
    h.text("Area: 400.000 mm²");
    h.text("Boundary length: 80.000 mm");
    h.text("Centroid: X 10.000 · Y 10.000 mm");
    h.click_text("Fill cut surface");
    assert!(!h.app.section.fill_cut);
    h.text("Area: 400.000 mm²");
    assert_eq!(
        h.app
            .section
            .result
            .as_ref()
            .expect("hidden fill")
            .cap
            .measurements(),
        Some(&initial_measurements)
    );
    h.click_text("Fill cut surface");
    assert!(h.app.section.fill_cut);
    assert!(Arc::ptr_eq(
        &initial_cap,
        &h.app
            .section
            .result
            .as_ref()
            .expect("same section")
            .cap
            .vertices()
            .expect("cached fill"),
    ));
    assert!(h.try_text("Analyze section").is_none());
    h.text("Z section plane");
    h.click_text("X");
    wait_section(&mut h);
    assert_eq!(h.app.section.result.as_ref().expect("X section").axis, 0);
    h.text("Centroid: Y 10.000 · Z 10.000 mm");
    // Click the actual slider near its left end, then require the matching mm plane.
    let y = h.text("Position (0–1)").center().y;
    h.click(Pos2::new(h.text("Live 3D cutaway").left() + 20., y));
    assert!(h.app.section.fraction < 0.5);
    wait_section(&mut h);
    let expected = bounds.min[0] + bounds.size()[0] * h.app.section.fraction;
    assert_eq!(
        h.app
            .section
            .result
            .as_ref()
            .expect("moved section")
            .offset_mm,
        expected
    );
    h.click_text("Flip cut side");
    assert!(h.app.section.flipped);
    assert!(h
        .app
        .section
        .result
        .as_ref()
        .expect("flipped section")
        .cap
        .vertices()
        .is_some());
    h.click_text("Show section plane");
    h.frame(vec![]);
    assert!(!h.app.section.show_plane);
    assert!(h.try_text("X section plane").is_none());
    h.click_text("Center section");
    wait_section(&mut h);
    assert_eq!(h.app.section.fraction, 0.5);
    h.click_text("Live section");
    assert!(!h.app.section.enabled);
    assert!(h.app.section.result.is_none());
    h.click_text("Live section");
    wait_section(&mut h);
    h.click_text("4  Structural analysis");
    assert!(h.app.section_open);
    h.click_text("Close section panel");
    assert!(h.app.section.result.is_none());
    assert_eq!(h.app.model.as_ref().expect("source").project, project);
    assert!(Arc::ptr_eq(
        &mesh,
        &h.app.model.as_ref().expect("source").mesh
    ));
    assert!(!h.app.has_unsaved_project_changes());
}

#[test]
fn section_comparison_keeps_camera_controls_and_candidate_for_export() {
    let mut h = Harness::new();
    let model = loader::load(Input::Demo, &AtomicBool::new(false)).expect("asymmetric model");
    h.app.regions = crate::regions::Editor::new(&model.project);
    h.app.model = Some(model);
    h.click_text("2  Optimization");
    h.click_text("Allow whole-part rotation");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    let report = h.app.optimizer.result.clone().expect("screening");
    let index = report
        .candidates
        .iter()
        .position(|c| c.on_proxy_pareto_front && !c.baseline)
        .expect("rotated candidate");
    let label = format!("Candidate {:02} · Pareto", index + 1);
    h.scroll_to(&label, -1.);
    h.click_text(&label);
    h.wait_job();
    let candidate = h.app.preview.as_ref().expect("candidate").mesh.clone();
    h.click_text("Section analysis");
    h.app.section.fraction = 0.3;
    wait_section(&mut h);
    let candidate_segments = h
        .app
        .section
        .result
        .as_ref()
        .expect("candidate section")
        .segments
        .clone();
    assert!(h
        .app
        .section
        .result
        .as_ref()
        .expect("candidate section")
        .cap
        .vertices()
        .is_some());
    let candidate_measurements = *h
        .app
        .section
        .result
        .as_ref()
        .expect("candidate section")
        .cap
        .measurements()
        .expect("measurements");
    let camera = state(&h.app);
    h.click_text("Show original");
    wait_section(&mut h);
    assert_eq!(
        h.app
            .section
            .result
            .as_ref()
            .expect("source section")
            .geometry,
        "Original model"
    );
    assert_eq!(h.app.section.fraction, 0.3);
    assert_eq!(state(&h.app), camera);
    assert_eq!(h.app.optimizer.chosen, Some(index));
    assert!(h.app.preview.is_none());
    h.click_text("Show optimized");
    wait_section(&mut h);
    assert!(h
        .app
        .section
        .result
        .as_ref()
        .expect("restored section")
        .cap
        .vertices()
        .is_some());
    assert_eq!(
        h.app
            .section
            .result
            .as_ref()
            .expect("restored candidate")
            .cap
            .measurements(),
        Some(&candidate_measurements)
    );
    assert_eq!(state(&h.app), camera);
    assert!(Arc::ptr_eq(
        &candidate,
        &h.app.preview.as_ref().expect("cached preview").mesh
    ));
    assert_eq!(
        h.app
            .section
            .result
            .as_ref()
            .expect("candidate section")
            .segments,
        candidate_segments
    );
    assert_eq!(
        h.app
            .section
            .result
            .as_ref()
            .expect("candidate section")
            .geometry,
        format!("Candidate {:02}", index + 1)
    );
    h.click_text("Show original");
    h.click_text("1  Model");
    h.click_text("Try sample");
    h.wait_job();
    assert!(h.app.cached_preview.is_none());
    h.click_text("Show optimized");
    assert!(
        h.app.preview.is_none(),
        "replacement must not restore an old candidate"
    );
}

#[test]
fn changed_settings_block_cached_candidate_and_section_does_not_select_hidden_faces() {
    let mut h = Harness::new();
    h.click_text("2  Optimization");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    h.click_text("Candidate 01 · Baseline · Pareto");
    h.wait_job();
    h.click_text("Show original");
    h.app.optimizer.options.build_envelope_mm = [1.; 3];
    h.frame(vec![]);
    h.click_text("Show optimized");
    assert!(h.app.preview.is_none());
    h.click_text("Section analysis");
    wait_section(&mut h);
    h.click(h.viewport().center());
    assert!(
        h.app.selected.is_none(),
        "unclipped picker must not inspect removed surfaces"
    );
    assert_eq!(h.app.face_selection.current.count, 0);
}

#[test]
fn invalid_section_does_not_keep_previous_measurements_or_claim_zero_area() {
    let mut h = Harness::new();
    h.click_text("Section analysis");
    wait_section(&mut h);
    h.text("Area: 400.000 mm²");
    h.app.section.fraction = 0.;
    wait_section(&mut h);
    assert!(h
        .app
        .section
        .result
        .as_ref()
        .expect("boundary section")
        .cap
        .measurements()
        .is_none());
    h.text("Profile measurements unavailable");
    assert!(h.try_text("Area: 400.000 mm²").is_none());
    assert!(h.try_text("Area: 0.000 mm²").is_none());
    h.click_text("Fill cut surface");
    h.text("Profile measurements unavailable");
    h.click_text("Center section");
    wait_section(&mut h);
    h.text("Area: 400.000 mm²");
    h.click_text("2D intersection plot");
    h.frame(vec![]);
    h.scroll_to(
        "White cross: area-weighted centroid (may lie outside filled material).",
        -1.,
    );
    h.text("White cross: area-weighted centroid (may lie outside filled material).");
}
