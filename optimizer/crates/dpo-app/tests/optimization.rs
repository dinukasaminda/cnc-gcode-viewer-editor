use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn ledge() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/synthetic/overhang_ledge.obj")
}

fn make_project(root: &Path) -> PathBuf {
    let project = root.join("ledge.dpo");
    let output = Command::new(env!("CARGO_BIN_EXE_dpo"))
        .arg("import")
        .arg(ledge())
        .args(["--units", "mm", "--project"])
        .arg(&project)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    project
}

fn optimize(project: &Path, out: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dpo"))
        .arg("optimize")
        .arg(project)
        .arg("--out")
        .arg(out)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn full_orientation_run_preserves_source_exports_valid_meshes_and_repeats() {
    let temp = tempfile::tempdir().unwrap();
    let project = make_project(temp.path());
    let source_before = fs::read(project.join("source.bin")).unwrap();
    let manifest_before = fs::read(project.join("project.json")).unwrap();
    let out = temp.path().join("run-1");
    let args = [
        "--bed",
        "180,180,180",
        "--allow-reorientation",
        "--seed",
        "42",
        "--json",
    ];
    let result = optimize(&project, &out, &args);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["search"]["outcome"], "proxy_tradeoffs_found");
    let candidates = report["search"]["candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 24);
    assert_eq!(
        candidates[0]["proxy_metrics"]["overhang_area_proxy_mm2"],
        200.
    );
    assert_eq!(candidates[0]["proxy_metrics"]["build_height_mm"], 40.);
    assert!(candidates
        .iter()
        .filter(|c| c["on_proxy_pareto_front"] == true)
        .all(|c| c["proxy_metrics"]["overhang_area_proxy_mm2"] == 0.
            && c["proxy_metrics"]["build_height_mm"] == 10.));
    assert!(candidates
        .iter()
        .all(|c| c["slicer_metrics"].is_null() && c["structural_results"].is_null()));
    for artifact in report["artifacts"].as_array().unwrap() {
        let path = out.join(artifact["path"].as_str().unwrap());
        let bytes = fs::read(&path).unwrap();
        assert_eq!(dpo_io::sha256(&bytes), artifact["sha256"]);
        let imported = dpo_io::import_file(
            &path,
            dpo_core::LengthUnit::Millimetres,
            dpo_io::ImportLimits::default(),
        )
        .unwrap();
        let inspection = dpo_mesh::inspect(&imported.mesh).unwrap();
        assert!((inspection.volume_mm3.unwrap() - 6000.).abs() < 1e-9);
        assert_eq!(inspection.surface_area_mm2, 2600.);
        assert_eq!(inspection.boundary_edges, 0);
        let candidate = candidates
            .iter()
            .find(|c| c["id"] == artifact["candidate_id"])
            .unwrap();
        assert_eq!(
            dpo_optimize::geometry_sha256(&imported.mesh),
            candidate["geometry_sha256"]
        );
    }
    assert_eq!(source_before, fs::read(project.join("source.bin")).unwrap());
    assert_eq!(
        manifest_before,
        fs::read(project.join("project.json")).unwrap()
    );
    assert_eq!(source_before, fs::read(ledge()).unwrap());
    let out2 = temp.path().join("run-2");
    assert!(optimize(&project, &out2, &args).status.success());
    assert_eq!(
        fs::read(out.join("report.json")).unwrap(),
        fs::read(out2.join("report.json")).unwrap()
    );
    assert_eq!(
        fs::read(out.join("comparison.md")).unwrap(),
        fs::read(out2.join("comparison.md")).unwrap()
    );
    assert!(!optimize(&project, &out, &args).status.success());
    assert!(!optimize(&project, &project, &args).status.success());
    assert!(!optimize(&project, &project.join("source.bin"), &args)
        .status
        .success());
    assert_eq!(source_before, fs::read(project.join("source.bin")).unwrap());
}

#[test]
fn optimization_requires_explicit_rotation_permission_and_enforces_budget() {
    let temp = tempfile::tempdir().unwrap();
    let project = make_project(temp.path());
    let out = temp.path().join("original-only");
    let result = optimize(&project, &out, &["--bed", "180,180,180", "--json"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["search"]["candidates"].as_array().unwrap().len(), 1);
    assert_eq!(report["search"]["outcome"], "no_proxy_improvement");
    let out = temp.path().join("budget-3");
    assert!(optimize(
        &project,
        &out,
        &[
            "--bed",
            "180,180,180",
            "--allow-reorientation",
            "--max-candidates",
            "3"
        ]
    )
    .status
    .success());
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("report.json")).unwrap()).unwrap();
    assert_eq!(report["search"]["candidates"].as_array().unwrap().len(), 3);
}

#[test]
fn no_fit_is_reported_with_nonzero_exit_and_no_geometry_exports() {
    let temp = tempfile::tempdir().unwrap();
    let project = make_project(temp.path());
    let out = temp.path().join("no-fit");
    let result = optimize(&project, &out, &["--bed", "1,1,1", "--allow-reorientation"]);
    assert!(!result.status.success());
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("report.json")).unwrap()).unwrap();
    assert_eq!(report["search"]["outcome"], "no_fitting_orientation");
    assert!(report["artifacts"].as_array().unwrap().is_empty());
    assert!(report["search"]["pareto_candidate_ids"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(report["search"]["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .all(|c| !c["rejection_reasons"].as_array().unwrap().is_empty()));
}

#[test]
fn invalid_requests_and_corrupt_sources_leave_no_run_directory() {
    let temp = tempfile::tempdir().unwrap();
    let project = make_project(temp.path());
    for (name, extra) in [
        ("bad-budget", vec!["--max-candidates", "25"]),
        ("bad-angle", vec!["--overhang-angle", "0"]),
    ] {
        let out = temp.path().join(name);
        let mut args = vec!["--bed", "180,180,180"];
        args.extend(extra);
        assert!(!optimize(&project, &out, &args).status.success());
        assert!(!out.exists());
    }
    fs::write(project.join("source.bin"), b"tampered").unwrap();
    let out = temp.path().join("corrupt-source");
    assert!(!optimize(&project, &out, &["--bed", "180,180,180"])
        .status
        .success());
    assert!(!out.exists());
}
