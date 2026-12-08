use dpo_core::{FaceSet, LengthUnit, Project, RegionMask, RegionMode, SCHEMA_VERSION};
use dpo_io::ImportLimits;
use std::fs;
use std::path::Path;

const SOURCE: &[u8] = include_bytes!("../../../tests/fixtures/synthetic/cube_20mm.obj");

fn project(root: &Path) -> Project {
    let source = root.join("input.obj");
    fs::write(&source, SOURCE).expect("fixture source");
    let imported = dpo_io::import_file(&source, LengthUnit::Millimetres, ImportLimits::default())
        .expect("cube import");
    let regions = vec![RegionMask {
        id: "Original lock".into(),
        bounds_mm: dpo_mesh::inspect(&imported.mesh)
            .expect("cube report")
            .bounds_mm,
        mode: RegionMode::FullyLocked,
        boundary_tolerance_mm: 0.05,
        protected_features: vec!["Mounting hole".into()],
    }];
    let mut project = dpo_io::create_project(&root.join("base.dpo"), "Cube", &imported, regions)
        .expect("base project");
    project.face_sets.push(FaceSet {
        name: "Selected surface".into(),
        geometry_sha256: dpo_mesh::geometry_sha256(&imported.mesh),
        triangle_count: imported.mesh.triangles.len() as u32,
        faces: vec![0, 3, 7],
    });
    project
}

#[test]
fn face_sets_roundtrip_without_original_path_and_save_never_overwrites() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let project = project(directory.path());
    let out = directory.path().join("saved.dpo");
    dpo_io::save_project(&out, &project, SOURCE).expect("save sets");
    fs::remove_file(directory.path().join("input.obj")).expect("remove original fixture");
    let (loaded, mesh) =
        dpo_io::load_project(&out, ImportLimits::default()).expect("reopen preserved source");
    assert_eq!(loaded, project);
    assert_eq!(loaded.schema_version, SCHEMA_VERSION);
    assert_eq!(
        dpo_mesh::geometry_sha256(&mesh),
        project.face_sets[0].geometry_sha256
    );
    assert_eq!(
        fs::read(out.join("source.bin")).expect("saved bytes"),
        SOURCE
    );
    assert!(dpo_io::save_project(&out, &project, SOURCE).is_err());
    assert_eq!(
        dpo_io::load_project(&out, ImportLimits::default())
            .expect("retained project")
            .0,
        project
    );
}

#[test]
fn invalid_or_stale_face_references_are_rejected_before_output_and_on_load() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let original = project(directory.path());
    for case in 0..5 {
        let mut project = original.clone();
        match case {
            0 => project.face_sets[0].geometry_sha256 = "0".repeat(64),
            1 => project.face_sets[0].triangle_count += 1,
            2 => project.face_sets[0].faces.push(12),
            3 => project.face_sets[0].faces = vec![3, 3],
            _ => project.face_sets.push(project.face_sets[0].clone()),
        }
        let out = directory.path().join(format!("invalid-{case}.dpo"));
        assert!(dpo_io::save_project(&out, &project, SOURCE).is_err());
        assert!(!out.exists(), "invalid project must not reserve output");
        fs::create_dir(&out).expect("tampered fixture directory");
        fs::write(out.join("source.bin"), SOURCE).expect("source bytes");
        fs::write(
            out.join("project.json"),
            serde_json::to_vec(&project).expect("manifest"),
        )
        .expect("tampered manifest");
        assert!(dpo_io::load_project(&out, ImportLimits::default()).is_err());
    }
}

#[test]
fn schema_one_migration_is_explicit_read_only_and_preserves_source_and_policies() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let current = project(directory.path());
    let legacy_path = directory.path().join("legacy.dpo");
    fs::create_dir(&legacy_path).expect("legacy directory");
    let mut legacy = serde_json::to_value(&current).expect("json");
    legacy.as_object_mut().expect("object").remove("face_sets");
    legacy["schema_version"] = 1.into();
    let bytes = serde_json::to_vec(&legacy).expect("legacy bytes");
    fs::write(legacy_path.join("project.json"), &bytes).expect("manifest");
    fs::write(legacy_path.join("source.bin"), SOURCE).expect("source");
    let (loaded, _) =
        dpo_io::load_project(&legacy_path, ImportLimits::default()).expect("upgrade in memory");
    assert_eq!(loaded.schema_version, SCHEMA_VERSION);
    assert!(loaded.face_sets.is_empty());
    assert_eq!(loaded.regions, current.regions);
    assert_eq!(loaded.source, current.source);
    assert_eq!(
        fs::read(legacy_path.join("project.json")).expect("unchanged legacy"),
        bytes
    );
    let migrated = directory.path().join("migrated.dpo");
    dpo_io::save_project(&migrated, &loaded, SOURCE).expect("save upgraded copy");
    assert_eq!(
        dpo_io::load_project(&migrated, ImportLimits::default())
            .expect("new project")
            .0,
        loaded
    );
    legacy["face_sets"] = serde_json::json!([]);
    fs::write(
        legacy_path.join("project.json"),
        serde_json::to_vec(&legacy).expect("hybrid json"),
    )
    .expect("hybrid manifest");
    assert!(
        dpo_io::load_project(&legacy_path, ImportLimits::default()).is_err(),
        "v1 must not accept v2 extension fields"
    );
}

#[test]
fn reordering_source_faces_with_updated_source_hash_does_not_retarget_saved_sets() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let mut project = project(directory.path());
    let mut lines: Vec<_> = std::str::from_utf8(SOURCE)
        .expect("OBJ text")
        .lines()
        .collect();
    let face_lines: Vec<_> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, line)| line.starts_with("f ").then_some(i))
        .collect();
    lines.swap(face_lines[0], face_lines[1]);
    let changed = lines.join("\n").into_bytes();
    project.source.sha256 = dpo_io::sha256(&changed);
    project.source.byte_length = changed.len() as u64;
    assert!(dpo_io::save_project(
        &directory.path().join("wrong-order.dpo"),
        &project,
        &changed
    )
    .expect_err("stale set must fail")
    .to_string()
    .contains("indexed source geometry"));
}
