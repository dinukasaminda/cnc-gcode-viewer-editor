use std::{path::PathBuf, process::Command};

#[test]
fn cli_printer_profile_reports_provenance_without_claiming_slicer_results() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/examples/printer-constraints.json");
    let source = std::fs::read(&path).expect("example");
    let output = Command::new(env!("CARGO_BIN_EXE_dpo"))
        .arg("inspect-printer-profile")
        .arg(&path)
        .arg("--json")
        .output()
        .expect("run CLI");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("report");
    assert_eq!(report["source_sha256"], dpo_io::sha256(&source));
    assert_eq!(report["source_byte_length"], source.len());
    assert_eq!(
        report["profile"]["build_envelope_mm"],
        serde_json::json!([160., 170., 180.])
    );
    assert_eq!(report["manufacturer_verified"], false);
    assert!(report["slicer_metrics"].is_null());
    assert_eq!(std::fs::read(path).expect("preserved profile"), source);
    let temp = tempfile::tempdir().expect("directory");
    let invalid = temp.path().join("invalid.json");
    std::fs::write(&invalid, b"{\"schema_version\":999}").expect("invalid");
    let output = Command::new(env!("CARGO_BIN_EXE_dpo"))
        .arg("inspect-printer-profile")
        .arg(invalid)
        .output()
        .expect("CLI");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("printer profile"));
}
