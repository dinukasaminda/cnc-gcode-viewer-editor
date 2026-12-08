use super::Harness;
use crate::app::{JobResult, Panel, Pending};
use dpo_core::RegionMode;
use dpo_optimize::manual;
use eframe::egui::{OutputCommand, Vec2};
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};

pub(super) fn generate(h: &mut Harness) {
    h.frame(vec![]);
    h.frame(vec![]);
    h.scroll_to("I entered my current slicer settings", -1.);
    if !h.app.manual.confirmed {
        h.click_text("I entered my current slicer settings");
    }
    h.scroll_to("Generate parameter list", -1.);
    h.click_text("Generate parameter list");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
}

#[test]
fn manual_baseline_copy_export_and_nonoverwriting_preserve_source() {
    let mut h = Harness::new();
    let source = h.app.model.as_ref().expect("model").mesh.clone();
    let project = h.app.model.as_ref().expect("model").project.clone();
    h.click_text("5  Printer parameters");
    h.scroll_to("Generate parameter list", -1.);
    h.click_text("Generate parameter list");
    assert!(h.app.pending.is_none(), "baseline must first be confirmed");
    generate(&mut h);
    assert_eq!(h.app.manual.plan.as_ref().expect("plan").trials.len(), 1);
    assert!(h.app.manual_plan_current());
    h.click_text("6  Export");
    h.tool("Lists");
    h.scroll_to("Copy parameter list", -1.);
    // Inspect the release frame: clipboard output is intentionally frame-local.
    h.tool("Lists");
    let pos = h.text("Copy parameter list").center();
    h.frame(vec![eframe::egui::Event::PointerMoved(pos)]);
    h.frame(vec![super::button(
        pos,
        eframe::egui::PointerButton::Primary,
        true,
    )]);
    h.frame(vec![super::button(
        pos,
        eframe::egui::PointerButton::Primary,
        false,
    )]);
    assert!(h.output.platform_output.commands.iter().any(|cmd| matches!(cmd, OutputCommand::CopyText(text) if text.contains("Baseline") && text.contains("Bambu Studio"))));
    let temp = tempfile::tempdir().expect("export directory");
    let out = temp.path().join("parameters");
    h.app.manual.out = out.display().to_string();
    h.frame(vec![]);
    h.tool("Lists");
    h.scroll_to("Export parameter list", -1.);
    h.tool("Lists");
    h.click_text("Export parameter list");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    let text = std::fs::read(out.join("parameters.txt")).expect("text");
    let report: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("parameters.json")).expect("report"))
            .expect("json");
    assert_eq!(
        report["plan"]["trials"].as_array().expect("trials").len(),
        1
    );
    assert!(report["plan"]["slicer_metrics"].is_null());
    h.tool("Lists");
    h.click_text("Export parameter list");
    h.wait_job();
    assert!(h.app.error.is_some());
    assert_eq!(
        std::fs::read(out.join("parameters.txt")).expect("preserved"),
        text
    );
    assert_eq!(h.app.model.as_ref().expect("model").project, project);
    assert!(Arc::ptr_eq(
        &source,
        &h.app.model.as_ref().expect("model").mesh
    ));
    assert!(!h.app.has_unsaved_project_changes());
}

#[test]
fn manual_creality_custom_material_trials_invalidate_on_request_or_policy_changes() {
    let mut h = Harness::new();
    let model = h.app.model.as_mut().expect("model");
    model.project.regions[0].mode = RegionMode::SlicerOnly;
    h.app.regions = crate::regions::Editor::new(&model.project);
    h.click_text("5  Printer parameters");
    h.click_text("Bambu A1 mini");
    h.click_text("Creality Ender-3 V3 Plus");
    assert_eq!(
        h.app.optimizer.options.build_envelope_mm,
        [300., 300., 330.]
    );
    h.click_text("PLA");
    h.click_text("PETG");
    assert_eq!(h.app.manual.request.material, "PETG");
    h.app.manual.request.material = "Custom filament profile".into();
    generate(&mut h);
    assert_eq!(h.app.manual.plan.as_ref().expect("plan").trials.len(), 4);
    h.scroll_to("Baseline — user-entered settings", -1.);
    h.click_text("Baseline — user-entered settings");
    h.click_text("Combined trial");
    assert_eq!(h.app.manual.chosen, 3);
    h.click_text("6  Export");
    h.tool("Lists");
    h.scroll_to("Copy parameter list", -1.);
    h.app.manual.request.material = "Different filament".into();
    h.frame(vec![]);
    assert!(!h.app.manual_plan_current());
    assert!(h.try_text("Copy parameter list").is_none());
    h.app.manual.request.material = "Custom filament profile".into();
    assert!(h.app.manual_plan_current());
    h.app.regions.draft.as_mut().expect("draft").mode = RegionMode::FullyLocked;
    assert!(!h.app.manual_plan_current());
    h.app
        .regions
        .apply(&mut h.app.model.as_mut().expect("model").project)
        .expect("apply");
    assert!(!h.app.manual_plan_current());
}

#[test]
fn manual_controls_coexist_with_sections_at_minimum_size_and_never_accept_cancelled_plan() {
    let mut h = Harness::new();
    h.click_text("5  Printer parameters");
    h.click_text("Section analysis");
    h.screen = Vec2::new(850., 600.);
    for _ in 0..20 {
        h.frame(vec![]);
    }
    generate(&mut h);
    assert!(h.app.section_open);
    assert!(h.app.panel == Some(Panel::Printer));
    assert!(h.viewport().width() > 100.);
    let original = h.app.manual.plan.as_ref().expect("plan").clone();
    let model = h.app.model.as_ref().expect("model");
    let mut request = h.app.manual.request.clone();
    request.material = "Cancelled".into();
    let plan = manual::generate(&model.project, &model.mesh, request).expect("plan");
    let (tx, rx) = mpsc::channel();
    tx.send(Ok(JobResult::ManualPlan(Arc::new(plan))))
        .expect("send");
    h.app.pending = Some(Pending {
        receiver: rx,
        cancel: Some(Arc::new(AtomicBool::new(true))),
        label: "manual list",
    });
    h.frame(vec![]);
    assert!(Arc::ptr_eq(
        &original,
        h.app.manual.plan.as_ref().expect("retained")
    ));
}

#[path = "manual_result_interaction_tests.rs"]
mod manual_result_interaction_tests;

#[test]
fn material_dropdown_remembers_custom_name_and_invalidates_confirmed_plan() {
    let mut h = Harness::new();
    h.click_text("5  Printer parameters");
    assert!(h.try_text("Custom material / filament preset").is_none());
    h.click_text("PLA");
    h.click_text("Custom material");
    for _ in 0..20 {
        h.frame(vec![]);
    }
    assert!(h.app.manual.request.material.is_empty());
    h.click_text("e.g. TPU 95A — your filament preset");
    h.frame(vec![eframe::egui::Event::Text("PLA blend — custom".into())]);
    assert_eq!(h.app.manual.request.material, "PLA blend — custom");
    generate(&mut h);
    assert!(h.app.manual_plan_current());
    h.scroll_to("Custom material", 1.);
    h.click_text("Custom material");
    h.click_text("PETG");
    assert_eq!(h.app.manual.request.material, "PETG");
    assert!(!h.app.manual.confirmed);
    assert!(!h.app.manual_plan_current());
    assert!(h.try_text("Custom material / filament preset").is_none());
    h.click_text("PETG");
    h.click_text("Custom material");
    assert_eq!(h.app.manual.request.material, "PLA blend — custom");
    assert!(!h.app.manual.confirmed);
    generate(&mut h);
    assert!(h.app.manual_plan_current());
}

#[test]
fn dropdowns_fit_with_section_tool_and_dismissing_menu_preserves_settings() {
    let mut h = Harness::new();
    h.click_text("5  Printer parameters");
    h.click_text("Section analysis");
    h.screen = Vec2::new(850., 600.);
    for _ in 0..20 {
        h.frame(vec![]);
    }
    h.app.manual.request.printer.nozzle_diameter_mm = 0.6;
    h.app.manual.confirmed = true;
    let request = h.app.manual.request.clone();
    h.scroll_to("Bambu A1 mini", 1.);
    h.click_text("Bambu A1 mini");
    h.key(eframe::egui::Key::Escape);
    assert_eq!(h.app.manual.request, request);
    assert!(h.app.manual.confirmed);
    h.scroll_to("Baseline settings", -1.);
    h.click_text("Baseline settings");
    for _ in 0..20 {
        h.frame(vec![]);
    }
    h.scroll_to("Grid", -1.);
    h.click_text("Grid");
    h.click_text("Gyroid");
    assert_eq!(
        h.app.manual.request.baseline.infill_pattern,
        manual::InfillPattern::Gyroid
    );
    assert!(!h.app.manual.confirmed);
    assert!(h.app.section_open);
    assert!(h.viewport().width() > 100.);
    h.scroll_to("Bambu A1 mini", 1.);
    h.click_text("Bambu A1 mini");
    h.click_text("Creality Ender-3 V3 Plus");
    assert_eq!(h.app.manual.request.slicer, manual::Slicer::CrealityPrint);
    assert_eq!(
        h.app.optimizer.options.build_envelope_mm,
        [300., 300., 330.]
    );
}
