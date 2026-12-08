use super::Harness;
use crate::app::{JobResult, Panel, Pending};
use crate::loader::{self, Input};
use dpo_core::LengthUnit;
use eframe::egui::{Pos2, Vec2};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

#[test]
fn workspace_toolbar_opens_switches_and_closes_panels() {
    let mut h = Harness::new();
    let initial = h.viewport().width();
    h.click_text(crate::app::panels::HIDE_STAGE);
    assert!(h.app.panel.is_none());
    assert!(h.viewport().width() > initial);
    h.click_text("1  Model");
    assert!(h.app.panel == Some(Panel::Model));
    h.click_text("4  Structural analysis");
    assert!(h.app.panel == Some(Panel::Structure));
    h.text("Mesh and objects");
    h.click_text("Synthetic cube · 12 faces");
    assert_eq!(h.app.selected, Some(0));
    h.click_text("2  Optimization");
    assert!(h.app.panel == Some(Panel::Optimize));
    h.text("Orientation screening");
    h.click_text("1  Model");
    h.text("Open a model");
}

#[test]
fn optimization_ui_runs_previews_exports_and_returns_to_original() {
    let mut h = Harness::new();
    h.app.model = Some(loader::load(Input::Demo, &AtomicBool::new(false)).unwrap());
    h.app.regions = crate::regions::Editor::new(&h.app.model.as_ref().unwrap().project);
    h.app.fit_requested = true;
    let original = h.app.model.as_ref().unwrap().mesh.clone();
    let source_hash = h.app.model.as_ref().unwrap().source.sha256.clone();
    h.frame(vec![]);
    h.click_text("2  Optimization");
    h.click_text("Allow whole-part rotation");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    let report = h.app.optimizer.result.clone().unwrap();
    assert_eq!(report.candidates.len(), 24);
    assert_eq!(report.outcome, dpo_optimize::Outcome::ProxyTradeoffsFound);
    let index = report
        .candidates
        .iter()
        .position(|c| c.on_proxy_pareto_front && !c.baseline)
        .unwrap();
    let label = format!("Candidate {:02} · Pareto", index + 1);
    h.scroll_to(&label, -1.);
    h.click_text(&label);
    h.wait_job();
    assert_eq!(h.app.optimizer.chosen, Some(index));
    let preview = &h.app.preview.as_ref().unwrap().mesh;
    assert_eq!(
        dpo_optimize::geometry_sha256(preview),
        report.candidates[index].geometry_sha256.clone().unwrap()
    );
    assert!(Arc::ptr_eq(&original, &h.app.model.as_ref().unwrap().mesh));
    let temp = tempfile::tempdir().unwrap();
    let out = temp.path().join("selected");
    h.app.optimizer.out = out.display().to_string();
    h.frame(vec![]);
    h.click_text("6  Export");
    h.click_text("Export candidate + report");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    let exported = dpo_io::import_file(
        &out.join("candidate.obj"),
        LengthUnit::Millimetres,
        dpo_io::ImportLimits::default(),
    )
    .unwrap();
    assert_eq!(
        dpo_optimize::geometry_sha256(&exported.mesh),
        report.candidates[index].geometry_sha256.clone().unwrap()
    );
    let bundle: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("report.json")).unwrap()).unwrap();
    assert_eq!(
        bundle["artifacts"][0]["candidate_id"],
        report.candidates[index].id
    );
    assert_eq!(
        bundle["search"]["input_project"]["source"]["sha256"],
        source_hash
    );
    let before = std::fs::read(out.join("candidate.obj")).unwrap();
    h.click_text("Export candidate + report");
    h.wait_job();
    assert!(h.app.error.is_some());
    assert_eq!(std::fs::read(out.join("candidate.obj")).unwrap(), before);
    h.click_text("Show original");
    assert!(h.app.preview.is_none());
    assert_eq!(h.app.optimizer.chosen, Some(index));
    let cached_mesh = h
        .app
        .cached_preview
        .as_ref()
        .expect("retained candidate")
        .mesh
        .clone();
    let camera = super::state(&h.app);
    h.click_text("Show optimized");
    assert!(Arc::ptr_eq(
        &cached_mesh,
        &h.app.preview.as_ref().expect("restored candidate").mesh
    ));
    assert_eq!(super::state(&h.app), camera);
    assert!(h.app.pending.is_none(), "comparison needs no worker");
    assert!(Arc::ptr_eq(&original, &h.app.model.as_ref().unwrap().mesh));
}

#[test]
fn screening_without_permission_and_new_load_invalidate_results_correctly() {
    let mut h = Harness::new();
    h.click_text("2  Optimization");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    assert_eq!(h.app.optimizer.result.as_ref().unwrap().candidates.len(), 1);
    assert_eq!(
        h.app.optimizer.result.as_ref().unwrap().outcome,
        dpo_optimize::Outcome::NoProxyImprovement
    );
    h.click_text("1  Model");
    h.click_text("Try sample");
    h.wait_job();
    assert!(h.app.optimizer.result.is_none());
    assert!(h.app.preview.is_none());
}

#[test]
fn no_fit_is_reported_and_rejected_candidates_cannot_be_selected() {
    let mut h = Harness::new();
    h.app.optimizer.options.build_envelope_mm = [1.; 3];
    h.app.optimizer.options.allow_reorientation = true;
    h.click_text("2  Optimization");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    assert!(h.app.error.is_none());
    h.text("No orientation fits this envelope");
    let report = h.app.optimizer.result.as_ref().unwrap();
    assert!(report
        .candidates
        .iter()
        .all(|c| c.status == dpo_optimize::ScreeningStatus::Rejected));
    h.click_text("Candidate 01 · Baseline");
    assert!(h.app.pending.is_none());
    assert!(h.app.optimizer.chosen.is_none());
}

#[test]
fn cancel_optimization_keeps_previous_results_and_preview() {
    let mut h = Harness::new();
    h.click_text("2  Optimization");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    let result = h.app.optimizer.result.clone().unwrap();
    let preview =
        crate::optimization::preview(&result, &h.app.model.as_ref().unwrap().mesh, 0).unwrap();
    h.app.preview = Some(preview);
    h.app.optimizer.chosen = Some(0);
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    h.app.pending = Some(Pending {
        receiver: rx,
        cancel: Some(cancel.clone()),
        label: "optimization",
    });
    h.frame(vec![]);
    h.click_text("Cancel optimization");
    assert!(cancel.load(Ordering::Relaxed));
    tx.send(Ok(JobResult::Optimized(result.clone()))).unwrap();
    h.wait_job();
    assert!(Arc::ptr_eq(
        &result,
        h.app.optimizer.result.as_ref().unwrap()
    ));
    assert!(h.app.preview.is_some());
    assert_eq!(h.app.optimizer.chosen, Some(0));
}

#[test]
fn failed_search_keeps_previous_report_and_source() {
    let mut h = Harness::new();
    h.click_text("2  Optimization");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    let report = h.app.optimizer.result.clone().unwrap();
    let source = h.app.model.as_ref().unwrap().mesh.clone();
    h.app.optimizer.options.max_candidates = 0;
    // Invalid API/settings state must fail through the worker without erasing results.
    h.app.start_optimization(&h.ctx);
    h.wait_job();
    assert!(h.app.error.is_some());
    assert!(Arc::ptr_eq(
        &report,
        h.app.optimizer.result.as_ref().unwrap()
    ));
    assert!(Arc::ptr_eq(&source, &h.app.model.as_ref().unwrap().mesh));
}

#[test]
fn workflow_order_navigation_and_export_are_usable_at_minimum_window_size() {
    let mut h = Harness::new();
    h.screen = Vec2::new(850., 600.);
    h.frame(vec![]);
    h.frame(vec![]);
    let source = h.app.model.as_ref().unwrap().mesh.clone();
    // The ribbon's stage dropdown lists the stages top to bottom in order.
    h.click(h.text(Panel::Model.label()).center());
    let mut previous = Pos2::ZERO;
    for panel in Panel::ORDER {
        let rect = h.last_text(panel.label());
        assert!(rect.center().y > previous.y, "{}", panel.label());
        previous = rect.center();
    }
    h.key(eframe::egui::Key::Escape);
    for panel in Panel::ORDER {
        assert!(h.app.panel == Some(panel));
        assert!(h.viewport().width() > 200.);
        if panel != Panel::Export {
            h.click_text("▶");
        }
    }
    h.click_text("▶");
    assert!(h.app.panel == Some(Panel::Export));
    h.text("Export OBJ in mm");
    for panel in Panel::ORDER.into_iter().rev().skip(1) {
        h.click_text("◀");
        assert!(h.app.panel == Some(panel));
    }
    h.click_text("◀");
    assert!(h.app.panel == Some(Panel::Model));
    assert!(Arc::ptr_eq(&source, &h.app.model.as_ref().unwrap().mesh));
    assert!(h.try_text("Export OBJ in mm").is_none());
}

#[test]
fn changed_printer_constraints_block_stale_candidate_export_until_rescreening() {
    let mut h = Harness::new();
    h.click_text("2  Optimization");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    h.click_text("Candidate 01 · Baseline · Pareto");
    h.wait_job();
    h.click_text("5  Printer parameters");
    h.text("Slicer parameter list");
    h.scroll_to("Generate parameter list", -1.);
    h.click_text("Generate parameter list");
    assert!(h.app.pending.is_none());
    h.app.optimizer.options.build_envelope_mm = [10.; 3];
    h.frame(vec![]);
    let temp = tempfile::tempdir().unwrap();
    let out = temp.path().join("must-not-export");
    h.app.optimizer.out = out.display().to_string();
    h.click_text("6  Export");
    h.click_text("Export candidate + report");
    assert!(h.app.pending.is_none());
    assert!(!out.exists());
    h.click_text("2  Optimization");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    assert!(h.app.optimizer.chosen.is_none());
    assert_eq!(
        h.app.optimizer.result.as_ref().unwrap().outcome,
        dpo_optimize::Outcome::NoFittingOrientation
    );
}
