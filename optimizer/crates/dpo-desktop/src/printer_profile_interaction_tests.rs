use super::Harness;
use crate::app::{JobResult, Panel, Pending};
use eframe::egui::Vec2;
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};

fn open_profile(h: &mut Harness) {
    h.tool("Setup");
    for _ in 0..20 {
        h.frame(vec![]);
    }
}

const EXAMPLE: &[u8] = include_bytes!("../../../docs/examples/printer-constraints.json");

#[test]
fn printer_profile_load_apply_and_unload_preserve_model_and_block_stale_export() {
    let mut h = Harness::new();
    let model = h.app.model.as_ref().expect("model");
    let project = model.project.clone();
    let source = model.mesh.clone();
    let bytes = model.source_bytes.clone();
    h.click_text("2  Optimization");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    h.click_text("Candidate 01 · Baseline · Pareto");
    h.wait_job();
    let old_options = h.app.optimizer.options.clone();
    let temp = tempfile::tempdir().expect("directory");
    let path = temp.path().join("printer.json");
    std::fs::write(&path, EXAMPLE).expect("profile");
    h.click_text("5  Printer parameters");
    open_profile(&mut h);
    h.app.printer.path = path.display().to_string();
    h.frame(vec![]);
    h.scroll_to("Load printer profile", -1.);
    h.click_text("Load printer profile");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert_eq!(
        h.app.optimizer.options, old_options,
        "loading never applies settings"
    );
    assert!(!h.app.search_settings_changed());
    assert_eq!(
        h.app
            .printer
            .loaded
            .as_ref()
            .expect("profile")
            .source_bytes(),
        EXAMPLE
    );
    h.tool("Setup");
    h.scroll_to("Use profile envelope", -1.);
    h.tool("Setup");
    h.click_text("Use profile envelope");
    assert_eq!(
        h.app.optimizer.options.build_envelope_mm,
        [160., 170., 180.]
    );
    assert!(h.app.search_settings_changed());
    h.app.optimizer.out = temp.path().join("stale-export").display().to_string();
    h.click_text("6  Export");
    h.click_text("Export candidate + report");
    assert!(h.app.pending.is_none());
    assert!(!temp.path().join("stale-export").exists());
    h.click_text("5  Printer parameters");
    h.scroll_to("Unload printer profile", 1.);
    h.click_text("Unload printer profile");
    assert!(h.app.printer.loaded.is_none());
    assert_eq!(
        h.app.optimizer.options.build_envelope_mm,
        [160., 170., 180.]
    );
    let model = h.app.model.as_ref().expect("model");
    assert_eq!(model.project, project);
    assert!(Arc::ptr_eq(&model.mesh, &source));
    assert_eq!(model.source_bytes, bytes);
    assert!(!h.app.has_unsaved_project_changes());
}

#[test]
fn failed_and_cancelled_profile_load_keep_the_previous_snapshot_and_settings() {
    let mut h = Harness::new();
    h.app.printer.loaded = Some(dpo_io::parse_printer_profile(EXAMPLE).expect("profile"));
    let options = h.app.optimizer.options.clone();
    h.click_text("5  Printer parameters");
    let temp = tempfile::tempdir().expect("directory");
    open_profile(&mut h);
    h.app.printer.path = temp.path().join("missing.json").display().to_string();
    h.frame(vec![]);
    h.scroll_to("Load printer profile", -1.);
    h.click_text("Load printer profile");
    h.wait_job();
    assert!(h.app.error.is_some());
    assert_eq!(
        h.app
            .printer
            .loaded
            .as_ref()
            .expect("retained")
            .source_bytes(),
        EXAMPLE
    );
    let mut next: serde_json::Value = serde_json::from_slice(EXAMPLE).expect("example");
    next["name"] = "Cancelled replacement".into();
    let replacement = dpo_io::parse_printer_profile(&serde_json::to_vec(&next).expect("json"))
        .expect("new profile");
    let (tx, rx) = mpsc::channel();
    tx.send(Ok(JobResult::PrinterProfile(replacement)))
        .expect("completed result");
    h.app.pending = Some(Pending {
        receiver: rx,
        cancel: Some(Arc::new(AtomicBool::new(true))),
        label: "printer profile load",
    });
    h.frame(vec![]);
    assert!(h.app.pending.is_none());
    assert_eq!(
        h.app
            .printer
            .loaded
            .as_ref()
            .expect("retained")
            .source_bytes(),
        EXAMPLE
    );
    assert_eq!(h.app.optimizer.options, options);
}

#[test]
fn printer_profile_controls_work_without_a_model_alongside_section_at_minimum_size() {
    let mut h = Harness::new();
    let model = h.app.model.take();
    h.app.printer.loaded = Some(dpo_io::parse_printer_profile(EXAMPLE).expect("profile"));
    h.click_text("5  Printer parameters");
    h.click_text("Section analysis");
    h.screen = Vec2::new(850., 600.);
    for _ in 0..20 {
        h.frame(vec![]);
    }
    open_profile(&mut h);
    h.tool("Setup");
    h.scroll_to("Use profile envelope", -1.);
    h.tool("Setup");
    h.click_text("Use profile envelope");
    assert_eq!(
        h.app.optimizer.options.build_envelope_mm,
        [160., 170., 180.]
    );
    assert!(h.app.section_open);
    assert!(h.app.panel == Some(Panel::Printer));
    h.text("Load a model in stage 1 first.");
    h.app.model = model;
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(h.viewport().width() > 100.);
}
