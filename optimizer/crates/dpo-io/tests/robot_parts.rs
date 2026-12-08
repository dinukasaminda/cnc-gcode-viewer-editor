//! Robot part folders: export, unchanged and edited imports, integrity checks.
use dpo_io::robot_blender::{EXPORT_SCRIPT, IMPORT_SCRIPT};
use dpo_io::robot_parts::{
    export_parts_new, import_parts_new, link_meshes, load_robot, mesh_mass_properties,
    primitive_mesh, MassMode, RobotFolder, MANIFEST_FILE, ROBOT_FILE,
};
use dpo_io::write_obj_new;
use dpo_robot::gait::{legs, simulate, Constraints, GaitParams};
use dpo_robot::model::{demo_walker, Shape};

fn demo_folder(root: &std::path::Path) -> std::path::PathBuf {
    let model = demo_walker();
    let parts = vec![None; model.links.len()];
    let folder = root.join("walker");
    export_parts_new(&RobotFolder { model, parts }, &folder).expect("export");
    folder
}

#[test]
fn export_writes_parts_scripts_and_never_overwrites() {
    let dir = tempfile::tempdir().expect("tempdir");
    let folder = demo_folder(dir.path());
    for file in [ROBOT_FILE, MANIFEST_FILE, IMPORT_SCRIPT, EXPORT_SCRIPT] {
        assert!(folder.join(file).is_file(), "{file}");
    }
    assert_eq!(
        std::fs::read_dir(folder.join("parts"))
            .expect("parts")
            .count(),
        11
    );
    let script = std::fs::read_to_string(folder.join(IMPORT_SCRIPT)).expect("script");
    assert!(script.contains("\"front_left_lower\": (((1, 0, 0, 60)"));
    assert!(script.contains("parts/front_left_lower.obj"));
    let robot = load_robot(&folder).expect("load");
    assert_eq!(robot.model, demo_walker());
    assert_eq!(link_meshes(&robot).expect("meshes").len(), 11);
    // Primitive part volumes match the shapes.
    let body = primitive_mesh(&demo_walker().links[0]).expect("body");
    let props = mesh_mass_properties(&body).expect("props");
    assert!((props.volume_mm3 - 160. * 90. * 50.).abs() < 1e-6);
    assert!(props.centroid_mm.iter().all(|c| c.abs() < 1e-9));
    let again = export_parts_new(&robot, &folder);
    assert!(again.is_err(), "existing folders are never overwritten");
}

#[test]
fn unchanged_import_keeps_the_robot_and_an_edited_part_updates_its_link() {
    let dir = tempfile::tempdir().expect("tempdir");
    let folder = demo_folder(dir.path());
    let same = import_parts_new(&folder, &dir.path().join("same"), MassMode::Keep).expect("same");
    assert!(same.changed.is_empty() && same.missing.is_empty());
    assert_eq!(
        load_robot(&dir.path().join("same")).expect("load").model,
        demo_walker()
    );

    // A modeller lengthens the front-left shin to 70 mm.
    let mut shin = demo_walker().links[4].clone();
    assert_eq!(shin.name, "front_left_lower");
    shin.shape = Shape::Box {
        size_mm: [14., 14., 70.],
    };
    shin.offset_mm = [0., 0., -35.];
    let part = folder.join("parts/front_left_lower.obj");
    std::fs::remove_file(&part).expect("remove");
    write_obj_new(&part, &primitive_mesh(&shin).expect("mesh")).expect("write");
    let out = dir.path().join("edited");
    let edited =
        import_parts_new(&folder, &out, MassMode::Density { g_per_cm3: 1.24 }).expect("import");
    assert_eq!(edited.changed.len(), 1);
    let change = &edited.changed[0];
    assert_eq!(change.size_after_mm, [14., 14., 70.]);
    assert!((change.mass_after_kg - 14. * 14. * 70. / 1e6 * 1.24).abs() < 1e-9);
    let robot = load_robot(&out).expect("reload");
    let link = &robot.model.links[4];
    let mesh = link.mesh.as_ref().expect("mesh link");
    assert!((mesh.centroid_mm[2] + 35.).abs() < 1e-9);
    assert_eq!(link.mass_center_mm(), mesh.centroid_mm);
    assert!(robot.parts[4].is_some() && robot.parts[0].is_none());
    // The gait engine sees the longer shin.
    let legs = legs(&robot.model).expect("legs");
    let front_left = legs.iter().find(|l| l.foot == 4).expect("leg");
    assert!((front_left.lower_mm - 70.).abs() < 1e-9);
    simulate(
        &robot.model,
        &GaitParams::default(),
        &Constraints::default(),
        32,
    )
    .expect("simulates");
    // Re-export keeps the mesh bytes exactly.
    let copy = dir.path().join("copy");
    export_parts_new(&robot, &copy).expect("re-export");
    assert_eq!(
        std::fs::read(copy.join("parts/front_left_lower.obj")).expect("copy"),
        std::fs::read(out.join("parts/front_left_lower.obj")).expect("out")
    );
    // A later change to a saved mesh is detected.
    std::fs::write(out.join("parts/front_left_lower.obj"), b"v 0 0 0\n").expect("tamper");
    assert!(load_robot(&out).is_err());
}

#[test]
fn open_parts_and_bad_densities_are_rejected() {
    let dir = tempfile::tempdir().expect("tempdir");
    let folder = demo_folder(dir.path());
    let bad = MassMode::Density { g_per_cm3: 0. };
    assert!(import_parts_new(&folder, &dir.path().join("a"), bad).is_err());
    std::fs::write(
        folder.join("parts/head.obj"),
        b"v 0 0 0\nv 10 0 0\nv 0 10 0\nf 1 2 3\n",
    )
    .expect("open part");
    let error = import_parts_new(&folder, &dir.path().join("b"), MassMode::Keep)
        .expect_err("open mesh rejected");
    assert!(error.to_string().contains("parts/head.obj"), "{error}");
    assert!(!dir.path().join("b").exists(), "nothing written on failure");
}

#[cfg(unix)]
#[test]
fn symlinked_parts_are_rejected() {
    let dir = tempfile::tempdir().expect("tempdir");
    let folder = demo_folder(dir.path());
    let outside = dir.path().join("outside.obj");
    std::fs::copy(folder.join("parts/tail.obj"), &outside).expect("copy");
    std::fs::remove_file(folder.join("parts/tail.obj")).expect("remove");
    std::os::unix::fs::symlink(&outside, folder.join("parts/tail.obj")).expect("link");
    assert!(import_parts_new(&folder, &dir.path().join("c"), MassMode::Keep).is_err());
}

#[test]
fn parts_folders_carry_a_urdf_in_metres_and_radians() {
    let dir = tempfile::tempdir().expect("tempdir");
    let folder = demo_folder(dir.path());
    let text = std::fs::read_to_string(folder.join("robot.urdf")).expect("urdf");
    let doc = roxmltree::Document::parse(&text).expect("well-formed XML");
    let robot = doc.root_element();
    assert_eq!(robot.tag_name().name(), "robot");
    let links: Vec<_> = robot
        .children()
        .filter(|n| n.has_tag_name("link"))
        .collect();
    let joints: Vec<_> = robot
        .children()
        .filter(|n| n.has_tag_name("joint"))
        .collect();
    assert_eq!((links.len(), joints.len()), (11, 10));
    let knee = joints
        .iter()
        .find(|j| j.attribute("name") == Some("front_left_knee"))
        .expect("knee");
    let child = |tag: &str| knee.children().find(|n| n.has_tag_name(tag)).expect(tag);
    assert_eq!(child("origin").attribute("xyz"), Some("0 0 -0.055"));
    let limit = child("limit");
    let upper: f64 = limit
        .attribute("upper")
        .expect("upper")
        .parse()
        .expect("number");
    assert!((upper - 100f64.to_radians()).abs() < 1e-12);
    assert_eq!(limit.attribute("effort"), Some("0.22"));
    let mesh = links[0]
        .descendants()
        .find(|n| n.has_tag_name("mesh"))
        .expect("mesh");
    assert_eq!(mesh.attribute("filename"), Some("parts/body.obj"));
    assert_eq!(mesh.attribute("scale"), Some("0.001 0.001 0.001"));
}
