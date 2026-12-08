//! Running `.dhx` projects with the CadQuery runtime from
//! `scripts/setup_cadquery.py`: computed masses, OBJ parts and errors that name
//! the Python file and line. Opt-in: `cargo test -- --include-ignored`.
use dpo_io::dhx::load;
use std::path::{Path, PathBuf};

fn project(dir: &Path, code: &str) -> PathBuf {
    let root = dir.join("test.dhx");
    std::fs::create_dir_all(root.join("parts")).expect("dir");
    std::fs::write(root.join("project.py"), code).expect("project.py");
    root
}

const HEADER: &str = "import cadquery as cq\nimport dhorix as dx\n";

#[test]
#[ignore = "needs the CadQuery runtime (python3 scripts/setup_cadquery.py)"]
fn masses_come_from_materials_and_modules_are_listed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = project(
        dir.path(),
        &format!(
            "{HEADER}from parts.shapes import block\n\
             robot = dx.Robot('Test', root='body')\n\
             pla = robot.material('pla', color_rgb=(200, 10, 10), density_g_cm3=1.25, fill_fraction=0.5)\n\
             body = robot.component('body', foot=True)\n\
             body.part('block', pla, block(10, 20, 40))\n\
             arm = robot.component('arm', mass_kg=0.01)\n\
             arm.part('rod', pla, cq.Workplane().cylinder(30, 3), origin_mm=(0, 0, 15))\n\
             robot.joint('turn', body, arm, pivot_mm=(0, 0, 20), axis=(0, 0, 1), limits_deg=(-90, 90), motion='turn')\n\
             robot.motion('spin', [(0, {{'turn': 0}}), (1, {{'turn': 45}})])\n"
        ),
    );
    std::fs::write(
        root.join("parts/shapes.py"),
        "import cadquery as cq\n\ndef block(x, y, z):\n    return cq.Workplane().box(x, y, z)\n",
    )
    .expect("shapes");
    let project = load(&root).expect("load");
    assert!(project.rebuilt);
    assert_eq!(project.files, ["project.py", "parts/shapes.py"]);
    let body = &project.folder.model.links[0];
    // 10 × 20 × 40 mm = 8 cm³ × 1.25 g/cm³ × 0.5 fill = 5 g.
    assert!((body.mass_kg - 0.005).abs() < 1e-6, "{}", body.mass_kg);
    assert_eq!(body.color, Some([200, 10, 10]));
    assert_eq!(project.motions[0].name, "spin");
    assert!(!load(&root).expect("again").rebuilt, "the build is cached");
    assert!(root.join("cache/build.json").is_file());
}

#[test]
#[ignore = "needs the CadQuery runtime (python3 scripts/setup_cadquery.py)"]
fn errors_name_the_python_file_and_line() {
    let dir = tempfile::tempdir().expect("tempdir");
    let base = format!(
        "{HEADER}robot = dx.Robot('Test', root='body')\n\
         pla = robot.material('pla', color_rgb=(1, 2, 3))\n\
         body = robot.component('body', mass_kg=0.1)\n"
    );
    let cases = [
        (
            "body.part('a', 'steel', cq.Workplane().box(1, 1, 1))\n",
            "project.py:6",
            "no material",
        ),
        ("body.part('a', pla, 42)\n", "project.py:6", "not int"),
        (
            "body.part('a', pla, dx.mesh_file('../x.obj'))\n",
            "project.py:6",
            "inside the project",
        ),
        (
            "body.part('a', pla, cq.Workplane().box(1, 1, 1))\nrobot.material('m', (300, 0, 0))\n",
            "project.py:7",
            "0-255",
        ),
        (
            "body.part('a', pla, cq.Workplane().box(1, 1, 1))\nraise RuntimeError('stop')\n",
            "project.py:7",
            "stop",
        ),
        (
            "body.part('a', pla, cq.Workplane().box(1, 1, 1))\nrobot.pid('nope', 1, 0, 0)\n",
            "project.py:7",
            "no joint nope",
        ),
    ];
    for (i, (tail, line, text)) in cases.into_iter().enumerate() {
        let root = project(&dir.path().join(i.to_string()), &format!("{base}{tail}"));
        let error = load(&root).expect_err(tail).to_string();
        assert!(
            error.contains(line) && error.contains(text),
            "{tail}: {error}"
        );
    }
}

#[test]
#[ignore = "needs the CadQuery runtime (python3 scripts/setup_cadquery.py)"]
fn an_edited_default_skeleton_rebuilds_with_cadquery() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("skeleton.dhx");
    dpo_io::dhx::default_project::write_new(&out).expect("write");
    let path = out.join("project.py");
    let code = std::fs::read_to_string(&path).expect("read");
    std::fs::write(
        &path,
        code.replace("sensor_head(40, 52, 32)", "sensor_head(40, 60, 32)"),
    )
    .expect("edit");
    let project = load(&out).expect("rebuild");
    assert!(project.rebuilt);
    let head = &project.folder.model.links[2];
    let dpo_robot::model::Shape::Box { size_mm } = head.shape else {
        panic!("box");
    };
    assert!((size_mm[1] - 60.).abs() < 0.5, "{size_mm:?}");
}
