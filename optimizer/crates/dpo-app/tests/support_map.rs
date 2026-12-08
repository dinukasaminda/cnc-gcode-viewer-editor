//! `dpo support-map` against the synthetic shelf and arch fixtures.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/synthetic")
        .join(name)
}

fn dpo(args: &[&str], input: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dpo"))
        .arg("support-map")
        .arg(input)
        .args(args)
        .output()
        .expect("run dpo")
}

fn report(args: &[&str], input: &Path) -> serde_json::Value {
    let output = dpo(&[args, &["--json"]].concat(), input);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("JSON report")
}

fn close(value: &serde_json::Value, expected: f64) {
    let actual = value.as_f64().expect("number");
    assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
}

#[test]
fn shelf_report_splits_support_between_bed_and_part() {
    let shelf = fixture("support_shelf.obj");
    let json = report(&["--units", "mm"], &shelf);
    assert_eq!(json["orientation_source"], "source");
    close(&json["overhang"]["overhang_area_mm2"], 250.);
    close(&json["support_landing"]["over_bed_area_mm2"], 100.);
    close(&json["support_landing"]["over_part_area_mm2"], 150.);
    close(&json["support_landing"]["tallest_column_mm"], 15.);
    assert_eq!(json["support_landing"]["landing_faces"], 2);
    assert_eq!(json["evidence"], "geometric_proxy");
    assert!(json["slicer_metrics"].is_null());

    let flipped = report(&["--units", "mm", "--rotation", "180,0,0"], &shelf);
    assert_eq!(flipped["orientation_source"], "command_line");
    close(&flipped["support_landing"]["over_bed_area_mm2"], 0.);
    close(&flipped["support_landing"]["over_part_area_mm2"], 150.);
    close(&flipped["support_landing"]["tallest_column_mm"], 10.);

    let text = dpo(&["--units", "mm"], &shelf);
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).expect("UTF-8");
    assert!(
        text.contains("Support columns: 100.000 mm² over the bed, 150.000 mm² resting on the part")
    );
    assert!(text.contains("Geometric proxy only"));
}

#[test]
fn bridge_limit_decides_whether_the_arch_needs_columns() {
    let arch = fixture("bridge_arch.obj");
    let bridged = report(&["--units", "mm", "--max-bridge", "25"], &arch);
    close(&bridged["bridges"]["bridge_area_mm2"], 200.);
    assert_eq!(bridged["support_landing"]["samples"], 0);
    let short = report(&["--units", "mm", "--max-bridge", "15"], &arch);
    close(&short["bridges"]["bridge_area_mm2"], 0.);
    close(&short["support_landing"]["over_bed_area_mm2"], 200.);
    close(&short["support_landing"]["tallest_column_mm"], 12.);
}

#[test]
fn projects_use_their_saved_orientation_unless_overridden() {
    let temp = tempfile::tempdir().expect("temp dir");
    let plain = temp.path().join("shelf.dpo");
    let import = Command::new(env!("CARGO_BIN_EXE_dpo"))
        .arg("import")
        .arg(fixture("support_shelf.obj"))
        .args(["--units", "mm", "--project"])
        .arg(&plain)
        .output()
        .expect("import");
    assert!(import.status.success());
    let (project, imported) =
        dpo_io::load_project_source(&plain, dpo_io::ImportLimits::default()).expect("open");
    let oriented = temp.path().join("flipped.dpo");
    dpo_io::save_project_oriented(
        &oriented,
        &project,
        imported.source_bytes(),
        Some([180., 0., 0.]),
    )
    .expect("save oriented copy");

    let saved = report(&[], &oriented);
    assert_eq!(saved["orientation_source"], "saved_project");
    assert_eq!(saved["orientation_deg"], serde_json::json!([180., 0., 0.]));
    close(&saved["support_landing"]["over_part_area_mm2"], 150.);
    close(&saved["support_landing"]["over_bed_area_mm2"], 0.);
    let overridden = report(&["--rotation", "0,0,0"], &oriented);
    assert_eq!(overridden["orientation_source"], "command_line");
    close(&overridden["support_landing"]["over_bed_area_mm2"], 100.);
    let unsaved = report(&[], &plain);
    assert_eq!(unsaved["orientation_source"], "source");
    assert!(
        !dpo(&["--units", "mm"], &plain).status.success(),
        "projects record units"
    );
}

#[test]
fn invalid_requests_fail_without_a_report() {
    let shelf = fixture("support_shelf.obj");
    for args in [
        vec![],
        vec!["--units", "mm", "--max-bridge", "0"],
        vec!["--units", "mm", "--max-bridge", "5000"],
        vec!["--units", "mm", "--overhang-angle", "90"],
        vec!["--units", "mm", "--rotation", "1,2"],
        vec!["--units", "mm", "--rotation", "NaN,0,0"],
    ] {
        let output = dpo(&args, &shelf);
        assert!(!output.status.success(), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
    }
}
