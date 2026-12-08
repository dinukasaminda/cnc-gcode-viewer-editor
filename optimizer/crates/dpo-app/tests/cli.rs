use std::{path::PathBuf, process::Command};

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/synthetic/cube_20mm.obj")
}

#[test]
fn inspect_json_has_real_geometry_and_no_fabricated_metrics() {
    let output = Command::new(env!("CARGO_BIN_EXE_dpo"))
        .arg("inspect")
        .arg(fixture())
        .args(["--units", "mm", "--bed", "180,180,180", "--json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["geometry"]["triangle_count"], 12);
    assert_eq!(
        report["geometry"]["dimensions_mm"],
        serde_json::json!([20., 20., 20.])
    );
    assert_eq!(report["fits_after_translation_without_rotation"], true);
    assert!(report["slicer_metrics"].is_null());
    assert!(report["structural_results"].is_null());
}

#[test]
fn ambiguous_units_and_invalid_bed_fail() {
    for args in [
        vec![],
        vec!["--units", "mm", "--bed", "0,180,180"],
        vec!["--units", "mm", "--bed", "NaN,180,180"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_dpo"))
            .arg("inspect")
            .arg(fixture())
            .args(args)
            .output()
            .unwrap();
        assert!(!output.status.success());
    }
}

#[test]
fn import_open_and_tamper_detection_end_to_end() {
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("cube.dpo");
    let output = Command::new(env!("CARGO_BIN_EXE_dpo"))
        .arg("import")
        .arg(fixture())
        .args(["--units", "mm", "--project"])
        .arg(&project)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = Command::new(env!("CARGO_BIN_EXE_dpo"))
        .arg("open")
        .arg(&project)
        .arg("--json")
        .output()
        .unwrap();
    assert!(output.status.success());
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(project.join("project.json")).unwrap()).unwrap();
    assert_eq!(manifest["regions"][0]["mode"], "fully_locked");
    std::fs::write(project.join("source.bin"), b"corrupt").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_dpo"))
        .arg("open")
        .arg(&project)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("integrity"));
}

#[test]
fn three_mf_inspect_import_reopen_and_orientation_screening() {
    let input = fixture().with_extension("3mf");
    let run = |args: Vec<std::ffi::OsString>| {
        Command::new(env!("CARGO_BIN_EXE_dpo"))
            .args(args)
            .output()
            .unwrap()
    };
    let output = run(vec![
        "inspect".into(),
        input.clone().into(),
        "--json".into(),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["source"]["format"], "3mf");
    assert_eq!(report["source"]["input_units"], "millimetres");
    assert!((report["geometry"]["volume_mm3"].as_f64().unwrap() - 8000.).abs() < 1e-8);
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("cube.dpo");
    let output = run(vec![
        "import".into(),
        input.clone().into(),
        "--project".into(),
        project.clone().into(),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = run(vec!["open".into(), project.clone().into(), "--json".into()]);
    assert!(output.status.success());
    let reopened: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(reopened, report);
    let output = run(vec![
        "optimize".into(),
        project.into(),
        "--bed".into(),
        "180,180,180".into(),
        "--allow-reorientation".into(),
        "--out".into(),
        temp.path().join("run").into(),
        "--json".into(),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["search"]["outcome"], "no_proxy_improvement");
    let output = run(vec![
        "inspect".into(),
        input.into(),
        "--units".into(),
        "cm".into(),
    ]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("conflict"));
}
