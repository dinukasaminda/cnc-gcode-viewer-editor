use dpo_core::{LengthUnit, RegionMask, RegionMode};
use dpo_io::{create_project, import_file, load_project, sha256, ImportLimits};
use dpo_mesh::inspect;
use std::{fs, path::Path};

const CUBE: &[u8] = include_bytes!("../../../tests/fixtures/synthetic/cube_20mm.obj");

fn fixture(temp: &Path) -> dpo_io::ImportedModel {
    let path = temp.join("cube.obj");
    fs::write(&path, CUBE).unwrap();
    import_file(&path, LengthUnit::Millimetres, ImportLimits::default()).unwrap()
}

#[test]
fn st00_u02_u06_project_roundtrip_preserves_regions_source_and_refuses_overwrite() {
    let temp = tempfile::tempdir().unwrap();
    let imported = fixture(temp.path());
    let path = temp.path().join("cube.dpo");
    let region = RegionMask {
        id: "mount".into(),
        bounds_mm: inspect(&imported.mesh).unwrap().bounds_mm,
        mode: RegionMode::ExteriorFrozen,
        boundary_tolerance_mm: 0.05,
        protected_features: vec!["screw".into()],
    };
    let project = create_project(&path, "Cube", &imported, vec![region]).unwrap();
    let (loaded, mesh) = load_project(&path, ImportLimits::default()).unwrap();
    assert_eq!(project, loaded);
    assert_eq!(mesh.triangles, imported.mesh.triangles);
    assert_eq!(fs::read(path.join("source.bin")).unwrap(), CUBE);
    assert_eq!(
        sha256(&fs::read(temp.path().join("cube.obj")).unwrap()),
        project.source.sha256
    );
    assert!(create_project(&path, "Overwrite", &imported, vec![]).is_err());
    assert!(create_project(
        &temp.path().join("cube.obj"),
        "Overwrite source",
        &imported,
        vec![]
    )
    .is_err());
    assert_eq!(
        load_project(&path, ImportLimits::default()).unwrap().0,
        project
    );
    assert_eq!(fs::read(temp.path().join("cube.obj")).unwrap(), CUBE);
}

#[test]
fn st00_u01_tampering_and_future_schema_are_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let imported = fixture(temp.path());
    let path = temp.path().join("cube.dpo");
    create_project(&path, "Cube", &imported, vec![]).unwrap();
    let mut tampered = CUBE.to_vec();
    tampered[0] = b' ';
    fs::write(path.join("source.bin"), &tampered).unwrap();
    assert!(load_project(&path, ImportLimits::default())
        .unwrap_err()
        .to_string()
        .contains("integrity"));
    fs::write(path.join("source.bin"), CUBE).unwrap();
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(path.join("project.json")).unwrap()).unwrap();
    manifest["schema_version"] = 999.into();
    fs::write(
        path.join("project.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    assert!(load_project(&path, ImportLimits::default())
        .unwrap_err()
        .to_string()
        .contains("unsupported schema"));
}

#[test]
fn invalid_project_is_rejected_before_creating_output() {
    let temp = tempfile::tempdir().unwrap();
    let imported = fixture(temp.path());
    let path = temp.path().join("invalid.dpo");
    assert!(create_project(&path, " ", &imported, vec![]).is_err());
    assert!(!path.exists());
}

#[cfg(unix)]
#[test]
fn project_symlinks_are_rejected() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let imported = fixture(temp.path());
    let target = temp.path().join("target");
    fs::create_dir(&target).unwrap();
    let link = temp.path().join("link.dpo");
    symlink(&target, &link).unwrap();
    assert!(create_project(&link, "Cube", &imported, vec![]).is_err());
    assert!(fs::read_dir(&target).unwrap().next().is_none());
    let project = temp.path().join("cube.dpo");
    create_project(&project, "Cube", &imported, vec![]).unwrap();
    fs::remove_file(project.join("source.bin")).unwrap();
    symlink(temp.path().join("cube.obj"), project.join("source.bin")).unwrap();
    assert!(load_project(&project, ImportLimits::default())
        .unwrap_err()
        .to_string()
        .contains("symlink"));
}

#[test]
fn snapshot_save_reuses_verified_bytes_and_rejects_mismatch_before_output() {
    let temp = tempfile::tempdir().unwrap();
    let imported = fixture(temp.path());
    let original = temp.path().join("original.dpo");
    create_project(&original, "Original", &imported, vec![]).unwrap();
    let (mut project, reopened) =
        dpo_io::load_project_source(&original, ImportLimits::default()).unwrap();
    assert_eq!(reopened.source_bytes(), CUBE);
    project.regions.push(RegionMask {
        id: "slicer-settings".into(),
        bounds_mm: inspect(&reopened.mesh).unwrap().bounds_mm,
        mode: RegionMode::SlicerOnly,
        boundary_tolerance_mm: 0.02,
        protected_features: vec!["mount".into()],
    });
    let out = temp.path().join("copy.dpo");
    let mut changed = CUBE.to_vec();
    changed[0] ^= 1;
    assert!(dpo_io::save_project(&out, &project, &changed).is_err());
    assert!(!out.exists());
    dpo_io::save_project(&out, &project, reopened.source_bytes()).unwrap();
    let (loaded, mesh) = load_project(&out, ImportLimits::default()).unwrap();
    assert_eq!(loaded, project);
    assert_eq!(mesh.vertices_mm, reopened.mesh.vertices_mm);
    assert_eq!(fs::read(out.join("source.bin")).unwrap(), CUBE);
    assert!(dpo_io::save_project(&out, &project, reopened.source_bytes()).is_err());
    assert_eq!(
        load_project(&out, ImportLimits::default()).unwrap().0,
        project
    );
}

#[test]
fn saved_orientation_round_trips_beside_an_unchanged_manifest() {
    let temp = tempfile::tempdir().unwrap();
    let imported = fixture(temp.path());
    let plain = temp.path().join("plain.dpo");
    let project = create_project(&plain, "Cube", &imported, vec![]).unwrap();
    assert_eq!(
        dpo_io::load_project_orientation(&plain, &project).unwrap(),
        None
    );
    assert!(
        !plain.join("orientation.json").exists(),
        "only written when oriented"
    );

    let oriented = temp.path().join("oriented.dpo");
    dpo_io::save_project_oriented(&oriented, &project, CUBE, Some([90., 0., 30.])).unwrap();
    assert_eq!(
        fs::read(oriented.join("project.json")).unwrap(),
        fs::read(plain.join("project.json")).unwrap(),
        "the manifest and its hash are unchanged by orientation"
    );
    let (reopened, _) = load_project(&oriented, ImportLimits::default())
        .expect("readers that ignore the file still open it");
    assert_eq!(reopened, project);
    assert_eq!(
        dpo_io::load_project_orientation(&oriented, &project).unwrap(),
        Some([90., 0., 30.])
    );

    let bad = temp.path().join("bad.dpo");
    assert!(dpo_io::save_project_oriented(&bad, &project, CUBE, Some([f64::NAN, 0., 0.])).is_err());
    assert!(
        !bad.exists(),
        "invalid angles are refused before any output"
    );
}

#[test]
fn tampered_or_unknown_orientation_files_are_rejected_not_ignored() {
    let temp = tempfile::tempdir().unwrap();
    let imported = fixture(temp.path());
    let path = temp.path().join("cube.dpo");
    let project = create_project(&path, "Cube", &imported, vec![]).unwrap();
    let file = path.join("orientation.json");
    let write = |json: String| {
        let _ = fs::remove_file(&file);
        fs::write(&file, json).unwrap();
    };
    let body = |sha: &str, extra: &str, version: u32, angle: &str| {
        format!(
            r#"{{"format":"dhorix-orientation","version":{version},"source_sha256":"{sha}","rotation_deg":[{angle},0,0]{extra}}}"#
        )
    };
    let sha = project.source.sha256.clone();
    write(body(&sha, "", 1, "45"));
    assert_eq!(
        dpo_io::load_project_orientation(&path, &project).unwrap(),
        Some([45., 0., 0.])
    );
    for (json, reason) in [
        (body(&"0".repeat(64), "", 1, "45"), "other source bytes"),
        (body(&sha, r#","scale":2"#, 1, "45"), "unknown field"),
        (body(&sha, "", 2, "45"), "future version"),
        (body(&sha, "", 1, "1e9"), "out-of-range angle"),
        ("not json".into(), "malformed"),
    ] {
        write(json);
        assert!(
            dpo_io::load_project_orientation(&path, &project).is_err(),
            "{reason}"
        );
    }
    fs::remove_file(&file).unwrap();
    #[cfg(unix)]
    {
        let target = temp.path().join("elsewhere.json");
        fs::write(&target, body(&sha, "", 1, "45")).unwrap();
        std::os::unix::fs::symlink(&target, &file).unwrap();
        assert!(
            dpo_io::load_project_orientation(&path, &project).is_err(),
            "symlink"
        );
    }
}
