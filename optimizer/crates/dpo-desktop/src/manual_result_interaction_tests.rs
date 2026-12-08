use super::{generate, Harness};
use crate::app::manual_results::Draft;
use crate::app::LeaveRequest;
use dpo_core::RegionMode;
use dpo_optimize::manual_results::{self, Comparison};

fn prepared() -> Harness {
    let mut h = Harness::new();
    let model = h.app.model.as_mut().expect("model");
    model.project.regions[0].mode = RegionMode::SlicerOnly;
    h.app.regions = crate::regions::Editor::new(&model.project);
    h.click_text("5  Printer parameters");
    generate(&mut h);
    h.scroll_to("Reported slicer results", -1.);
    h.click_text("Reported slicer results");
    for _ in 0..20 {
        h.frame(vec![]);
    }
    h
}

fn record(h: &mut Harness, index: usize, total: f64, minutes: u32) {
    h.app.manual.chosen = index;
    h.app.manual.results.drafts[index] = Draft {
        version: "test-1".into(),
        setup: "flat, same preset".into(),
        reference: format!("screenshot-{index}"),
        total,
        hours: 1,
        minutes,
        ..Draft::default()
    };
    h.frame(vec![]);
    h.scroll_to("Record slicer result", -1.);
    h.click_text("Record slicer result");
    assert!(h.app.error.is_some(), "confirmation required");
    assert!(h.app.manual.results.records[index].is_none());
    h.scroll_to("I used this model, trial and comparison setup", 1.);
    h.click_text("I used this model, trial and comparison setup");
    h.scroll_to("Record slicer result", -1.);
    h.click_text("Record slicer result");
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert!(h.app.manual.results.records[index].is_some());
}

#[test]
fn record_compare_export_and_protect_unsaved_slicer_results() {
    let mut h = prepared();
    record(&mut h, 0, 100., 30);
    record(&mut h, 1, 80., 0);
    assert!(h.app.has_unsaved_project_changes());
    let report = manual_results::report(
        h.app.manual.plan.as_ref().expect("plan"),
        &h.app.manual.results.records,
    )
    .expect("report");
    assert!(
        matches!(&report.comparisons[0], Comparison::Compared(d) if d.total_filament_g == -20. && d.time_seconds == -1800)
    );
    h.app.leave_request = Some(LeaveRequest::Close);
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(h.try_text("Unsaved project changes").is_some());
    h.click_text("Keep working");
    assert!(h.app.manual.results.has_records());
    h.click_text("6  Export");
    let temp = tempfile::tempdir().expect("temp");
    h.app.manual.out = temp.path().join("report").display().to_string();
    h.tool("Lists");
    h.scroll_to("Export parameter list", -1.);
    h.tool("Lists");
    h.click_text("Export parameter list");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert!(!h.app.has_unsaved_project_changes());
    let json: serde_json::Value = serde_json::from_slice(
        &std::fs::read(temp.path().join("report/parameters.json")).expect("file"),
    )
    .expect("json");
    assert_eq!(
        json["reported_slicer_results"]["verified_by_application"],
        false
    );
    assert_eq!(
        json["reported_slicer_results"]["observations"][1]["source_reference"],
        "screenshot-1"
    );
    assert_eq!(
        json["reported_slicer_results"]["comparisons"][0]["details"]["total_filament_g"],
        -20.
    );
    assert!(json["plan"]["slicer_metrics"].is_null());
    let text = std::fs::read_to_string(temp.path().join("report/parameters.txt")).expect("text");
    assert!(text.contains("NOT VERIFIED BY DHORIX"));
    assert!(text.contains("-20.000 g total"));
}

#[test]
fn changed_plan_cannot_rebind_results_and_identical_regeneration_preserves_them() {
    let mut h = prepared();
    record(&mut h, 0, 100., 0);
    h.scroll_to("Generate parameter list", 1.);
    h.click_text("Generate parameter list");
    h.wait_job();
    assert_eq!(
        h.app.manual.results.records[0]
            .as_ref()
            .expect("preserved")
            .total_filament_g,
        100.
    );
    h.app.manual.request.material = "Other material".into();
    h.frame(vec![]);
    assert!(!h.app.manual_plan_current());
    h.scroll_to("Generate parameter list", 1.);
    h.click_text("Generate parameter list");
    assert!(h.app.pending.is_none());
    assert!(h.app.manual.results.has_records());
    h.click_text("6  Export");
    assert!(h.try_text("Copy parameter list").is_none());
    h.click_text("5  Printer parameters");
    h.scroll_to("Clear recorded slicer results", 1.);
    h.click_text("Clear recorded slicer results");
    assert!(!h.app.manual.results.has_records());
    generate(&mut h);
    assert!(h.app.manual_plan_current());
    assert!(!h.app.manual.results.has_records());
}

#[test]
fn result_removal_and_mismatched_setup_work_alongside_section_panel() {
    let mut h = prepared();
    h.click_text("Section analysis");
    h.screen = eframe::egui::Vec2::new(850., 600.);
    for _ in 0..20 {
        h.frame(vec![]);
    }
    record(&mut h, 0, 100., 0);
    h.app.manual.chosen = 1;
    h.app.manual.results.drafts[1] = Draft {
        version: "different-version".into(),
        setup: "flat, same preset".into(),
        reference: "other screenshot".into(),
        total: 80.,
        hours: 1,
        confirmed: true,
        ..Draft::default()
    };
    h.frame(vec![]);
    h.scroll_to("Record slicer result", -1.);
    h.click_text("Record slicer result");
    assert!(h.app.error.is_none());
    let report = manual_results::report(
        h.app.manual.plan.as_ref().expect("plan"),
        &h.app.manual.results.records,
    )
    .expect("report");
    assert!(matches!(report.comparisons[0], Comparison::DifferentSetup));
    h.scroll_to("Remove recorded result", -1.);
    h.click_text("Remove recorded result");
    assert!(h.app.manual.results.records[1].is_none());
    assert!(h.app.manual.results.records[0].is_some());
    assert!(h.app.section_open);
    assert!(h.viewport().width() > 100.);
    // Saving geometry/annotations must not pretend these session results were saved.
    let project = h.app.model.as_ref().expect("model").project.clone();
    h.app.regions.mark_saved(&project);
    h.app.face_sets.mark_saved(&project);
    assert!(h.app.has_unsaved_project_changes());
}
