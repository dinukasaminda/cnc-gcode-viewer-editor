use dpo_core::{
    BodyFeature, BodyOperation, BodyShape, FaceSet, LengthUnit, Load, LoadCase, LoadKind,
    RegionMask, RegionMode,
};
use dpo_io::workspace::{self, State, Workspace};
use dpo_mesh::Mesh;
use std::fs;

const SOURCE: &[u8] = include_bytes!("../../../tests/fixtures/synthetic/cube_20mm.obj");

fn fixture(root: &std::path::Path) -> (dpo_core::Project, Mesh) {
    let input = root.join("input.obj");
    fs::write(&input, SOURCE).expect("source");
    let imported =
        dpo_io::import_file(&input, LengthUnit::Millimetres, Default::default()).expect("import");
    let region = RegionMask {
        id: "Editable".into(),
        bounds_mm: dpo_mesh::inspect(&imported.mesh).expect("bounds").bounds_mm,
        mode: RegionMode::FullyEditable,
        boundary_tolerance_mm: 0.05,
        protected_features: vec![],
    };
    let mut project =
        dpo_io::create_project(&root.join("original.dpo"), "Cube", &imported, vec![region])
            .expect("project");
    for (name, faces) in [("Fixed", vec![0, 1]), ("Load", vec![2, 3])] {
        project.face_sets.push(FaceSet {
            name: name.into(),
            geometry_sha256: dpo_mesh::geometry_sha256(&imported.mesh),
            triangle_count: 12,
            faces,
        });
    }
    (project, imported.mesh)
}

fn cut() -> BodyFeature {
    BodyFeature {
        name: "Hole".into(),
        shape: BodyShape::Box {
            size_mm: [4., 4., 30.],
        },
        operation: BodyOperation::Subtract,
        center_mm: [10.; 3],
        rotation_deg: [0.; 3],
    }
}
fn state() -> State {
    State {
        bodies: vec![cut()],
        load_cases: vec![LoadCase {
            fixed: vec!["Fixed".into()],
            loads: vec![Load {
                face_set: "Load".into(),
                applied: LoadKind::Mass { kilograms: 2. },
            }],
            ..LoadCase::new("Hanging")
        }],
        ..State::default()
    }
}
fn capture(project: &dpo_core::Project, mesh: &Mesh, state: State) -> Workspace {
    let (frame, _) = dpo_mesh::bodies::apply_bodies(mesh, &state.bodies, || false).expect("bodies");
    Workspace::capture(
        project,
        mesh,
        state,
        None,
        dpo_mesh::geometry_sha256(&frame),
        &|| false,
    )
    .expect("capture")
}

#[test]
fn bodies_loads_and_settings_roundtrip_and_never_overwrite_source_or_destination() {
    let temp = tempfile::tempdir().expect("temp");
    let (project, mesh) = fixture(temp.path());
    let mut state = state();
    state.topology.volume_fraction = 0.6;
    state.topology_margin_mm = 18.;
    state.three_variants = true;
    state.keep_regions.push(dpo_topology::Region {
        role: dpo_topology::RegionRole::KeepEmpty,
        body: cut(),
    });
    let saved = capture(&project, &mesh, state.clone());
    let path = temp.path().join("saved.dpo");
    workspace::save(
        &path,
        &project,
        SOURCE,
        Some([90., 0., 0.]),
        &saved,
        &|| false,
    )
    .expect("save");
    assert_eq!(fs::read(path.join("source.bin")).expect("source"), SOURCE);
    let (loaded, imported) = dpo_io::load_project(&path, Default::default()).expect("load source");
    assert_eq!(loaded, project);
    let restored = workspace::load(&path)
        .expect("load")
        .expect("sidecar")
        .restore(&loaded, &imported, &|| false)
        .expect("replay");
    assert_eq!(restored.state, state);
    assert_eq!(restored.reports.len(), 1);
    assert!((dpo_mesh::boolean::signed_volume(&restored.frame) - 7680.).abs() < 1e-6);
    assert!(workspace::save(&path, &project, SOURCE, None, &saved, &|| false).is_err());
    assert!(workspace::load(&temp.path().join("original.dpo"))
        .expect("legacy")
        .is_none());
}

#[test]
fn generated_geometry_roundtrips_exactly_and_respects_current_permissions() {
    let temp = tempfile::tempdir().expect("temp");
    let (mut project, mesh) = fixture(temp.path());
    let mut generated = mesh.clone();
    generated.vertices_mm.iter_mut().for_each(|p| p[2] *= 0.75);
    let saved = Workspace::capture(
        &project,
        &mesh,
        State::default(),
        Some(&generated),
        dpo_mesh::geometry_sha256(&generated),
        &|| false,
    )
    .expect("generated");
    let restored = saved.restore(&project, &mesh, &|| false).expect("restore");
    assert_eq!(
        restored.generated.expect("generated").vertices_mm,
        generated.vertices_mm
    );
    project.regions[0].mode = RegionMode::FullyLocked;
    assert!(saved.restore(&project, &mesh, &|| false).is_err());
    project.regions.clear();
    assert!(saved.restore(&project, &mesh, &|| false).is_err());
}

#[test]
fn tampered_versions_references_geometry_and_replay_hashes_fail_before_output() {
    let temp = tempfile::tempdir().expect("temp");
    let (project, mesh) = fixture(temp.path());
    let saved = capture(&project, &mesh, state());
    for (field, value) in [
        ("version", serde_json::json!(2)),
        ("source_sha256", serde_json::json!("0")),
        ("source_geometry_sha256", serde_json::json!("0")),
        ("face_sets_sha256", serde_json::json!("0")),
        ("frame_sha256", serde_json::json!("0")),
    ] {
        let mut json = serde_json::to_value(&saved).expect("json");
        json[field] = value;
        let bad: Workspace = serde_json::from_value(json).expect("decode");
        let out = temp.path().join(format!("bad-{field}.dpo"));
        assert!(workspace::save(&out, &project, SOURCE, None, &bad, &|| false).is_err());
        assert!(!out.exists());
    }
    let mut changed = project.clone();
    changed.face_sets[0].faces = vec![4, 5];
    assert!(saved.restore(&changed, &mesh, &|| false).is_err());
    changed = project.clone();
    changed.regions[0].mode = RegionMode::FullyLocked;
    assert!(saved.restore(&changed, &mesh, &|| false).is_err());
    let mut invalid = state();
    invalid.load_cases[0].loads[0].face_set = "Missing".into();
    assert!(Workspace::capture(
        &project,
        &mesh,
        invalid,
        None,
        dpo_mesh::geometry_sha256(&mesh),
        &|| false
    )
    .is_err());
    let mut json = serde_json::to_value(saved).expect("json");
    json["unknown"] = serde_json::json!(true);
    assert!(serde_json::from_value::<Workspace>(json).is_err());
}

#[test]
fn cancellation_and_bounded_sidecar_reads_do_not_publish_partial_projects() {
    let temp = tempfile::tempdir().expect("temp");
    let (project, mesh) = fixture(temp.path());
    let saved = capture(&project, &mesh, state());
    let out = temp.path().join("cancelled.dpo");
    assert!(workspace::save(&out, &project, SOURCE, None, &saved, &|| true).is_err());
    assert!(!out.exists());
    let file = temp.path().join(workspace::FILE_NAME);
    fs::File::create(&file)
        .expect("file")
        .set_len(workspace::MAX_WORKSPACE_BYTES as u64 + 1)
        .expect("length");
    assert!(workspace::load(temp.path()).is_err());
    fs::write(&file, b"{bad json").expect("malformed");
    assert!(workspace::load(temp.path()).is_err());
}

#[cfg(unix)]
#[test]
fn sidecar_symlinks_are_rejected() {
    let temp = tempfile::tempdir().expect("temp");
    let target = temp.path().join("target.json");
    fs::write(&target, b"{}").expect("target");
    std::os::unix::fs::symlink(&target, temp.path().join(workspace::FILE_NAME)).expect("link");
    assert!(workspace::load(temp.path()).is_err());
}

#[test]
fn malformed_generated_meshes_and_unbounded_settings_are_rejected() {
    let temp = tempfile::tempdir().expect("temp");
    let (project, mesh) = fixture(temp.path());
    let saved = Workspace::capture(
        &project,
        &mesh,
        State::default(),
        Some(&mesh),
        dpo_mesh::geometry_sha256(&mesh),
        &|| false,
    )
    .expect("capture");
    let original = serde_json::to_value(saved).expect("json");
    for variant in 0..6 {
        let mut json = original.clone();
        match variant {
            0 => json["generated"]["triangles"][0][0] = serde_json::json!(999999),
            1 => json["generated"]["vertices_mm"][0][0] = serde_json::json!(1e12),
            2 => json["generated"]["geometry_sha256"] = serde_json::json!("bad"),
            3 => json["state"]["topology"]["voxel_mm"] = serde_json::json!(0),
            4 => json["state"]["selected_load"] = serde_json::json!(9),
            _ => json["state"]["topology_margin_mm"] = serde_json::json!(1001),
        }
        let saved: Workspace = serde_json::from_value(json).expect("decode malformed data");
        assert!(
            saved.restore(&project, &mesh, &|| false).is_err(),
            "case {variant}"
        );
    }
    // A corrupt mesh with a matching hash still must satisfy the manifold contract.
    let mut open = mesh.clone();
    open.triangles.pop();
    assert!(Workspace::capture(
        &project,
        &mesh,
        State::default(),
        Some(&open),
        dpo_mesh::geometry_sha256(&open),
        &|| false
    )
    .is_err());
    // Cancellation is polled beyond the entry checkpoint during replay.
    let saved = capture(&project, &mesh, state());
    let polls = std::sync::atomic::AtomicUsize::new(0);
    assert!(saved
        .restore(&project, &mesh, &|| polls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            > 2)
        .is_err());
}

#[test]
fn incomplete_load_cases_can_be_saved_but_remain_ineligible_for_solving() {
    let temp = tempfile::tempdir().expect("temp");
    let (project, mesh) = fixture(temp.path());
    let state = State {
        load_cases: vec![LoadCase::new("Work in progress")],
        ..State::default()
    };
    let saved = capture(&project, &mesh, state.clone());
    let restored = saved
        .restore(&project, &mesh, &|| false)
        .expect("editable cases");
    assert_eq!(restored.state.load_cases, state.load_cases);
    assert!(restored.state.load_cases[0]
        .validate(&["Fixed", "Load"])
        .is_err());
}
