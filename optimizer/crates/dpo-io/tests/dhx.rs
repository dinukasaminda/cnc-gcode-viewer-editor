//! `.dhx` Python projects: exported robots reopen from their build cache, the
//! default skeleton loads and stands, and the cache follows the sources.
use dpo_io::dhx::{export_new, load, python};
use dpo_io::robot_parts::RobotFolder;
use dpo_robot::model::{demo_walker, Shape};
use dpo_robot::wave::axoten_wave_v1;
use std::path::Path;

fn export(model: dpo_robot::model::RobotModel, dir: &Path) -> std::path::PathBuf {
    let out = dir.join("robot.dhx");
    let folder = RobotFolder {
        parts: vec![None; model.links.len()],
        model,
    };
    export_new(&folder, &out, "test").expect("export");
    out
}

#[test]
fn robots_round_trip_through_python_projects() {
    let dir = tempfile::tempdir().expect("tempdir");
    for model in [demo_walker(), axoten_wave_v1()] {
        let sub = dir.path().join(model.name.replace(' ', "_"));
        std::fs::create_dir(&sub).expect("dir");
        let out = export(model.clone(), &sub);
        assert!(out.join("docs/index.html").is_file());
        let code = std::fs::read_to_string(out.join("project.py")).expect("project.py");
        assert!(code.starts_with("\"\"\"test: exported from Dhorix."));
        assert!(code.contains("import dhorix as dx") && code.contains("robot.joint("));
        // No JSON besides the generated build cache.
        let json: Vec<_> = walk(&out)
            .into_iter()
            .filter(|p| p.ends_with(".json"))
            .collect();
        assert_eq!(json, ["cache/build.json"]);
        let project = load(&out).expect("load");
        assert!(!project.rebuilt, "the export's build is current");
        let loaded = &project.folder.model;
        assert_eq!(
            loaded.joints, model.joints,
            "joints, pivots, axes and ratings"
        );
        for (a, b) in loaded.links.iter().zip(&model.links) {
            assert_eq!((&a.name, a.mass_kg, a.foot), (&b.name, b.mass_kg, b.foot));
            let (Shape::Box { size_mm: s }, Shape::Box { size_mm: t }) = (a.shape, b.shape) else {
                panic!("boxes");
            };
            for k in 0..3 {
                assert!(
                    (s[k] - t[k]).abs() < 1e-6 && (a.offset_mm[k] - b.offset_mm[k]).abs() < 1e-6
                );
            }
        }
        assert!(project.unrated_joints.is_empty());
        assert_eq!(project.pid.len(), model.joints.len());
        assert!(project.pid[0].r#where.starts_with("project.py:"));
    }
}

fn walk(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(dir).expect("dir").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let rel = path.strip_prefix(root).expect("inside");
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn the_build_cache_follows_every_source_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("skeleton.dhx");
    dpo_io::dhx::default_project::write_new(&out).expect("write");
    let key = python::key(&out).expect("key");
    assert!(
        python::cached(&out, &key).is_some(),
        "shipped build is current"
    );
    for rel in ["project.py", "parts/frame.py"] {
        let path = out.join(rel);
        let text = std::fs::read_to_string(&path).expect("read");
        std::fs::write(&path, format!("{text}# edited\n")).expect("edit");
        let edited = python::key(&out).expect("key");
        assert_ne!(edited, key, "{rel}");
        assert!(python::cached(&out, &edited).is_none());
        std::fs::write(&path, text).expect("restore");
        assert_eq!(python::key(&out).expect("key"), key);
    }
    // Generated and documentation folders do not count.
    std::fs::write(out.join("docs/notes.py"), "x = 1\n").expect("docs");
    std::fs::create_dir_all(out.join("parts/__pycache__")).expect("pycache");
    std::fs::write(out.join("parts/__pycache__/frame.py"), "x = 1\n").expect("pycache");
    assert_eq!(python::key(&out).expect("key"), key);
    let missing = dir.path().join("empty.dhx");
    std::fs::create_dir(&missing).expect("dir");
    let error = load(&missing).expect_err("no project.py").to_string();
    assert!(error.contains("project.py"), "{error}");
}

#[test]
fn the_default_skeleton_project_loads_and_every_joint_stays_attached() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("skeleton.dhx");
    dpo_io::dhx::default_project::write_new(&out).expect("write");
    let project = load(&out).expect("load");
    let model = &project.folder.model;
    assert_eq!(model.name, dpo_io::dhx::default_project::NAME);
    assert_eq!((model.links.len(), model.joints.len()), (13, 12));
    assert!(project.unrated_joints.is_empty());
    assert_eq!(project.motions.len(), 5);
    let collider = dpo_io::robot_parts::collider(&project.folder)
        .expect("meshes")
        .expect("collider");
    for check in dpo_robot::joints::check_joints(model, Some(&collider), 13) {
        assert!(check.attached && check.collisions.is_empty(), "{check:?}");
    }
    // A sensor head on the chest frame, two feet on the ground.
    let size = |name: &str| match model.links[model.link_index(name).expect(name)].shape {
        Shape::Box { size_mm } => size_mm,
        _ => panic!("box"),
    };
    assert!(size("skull")[1] > 50. && size("spine")[1] > size("pelvis")[1]);
    assert_eq!(model.links.iter().filter(|l| l.foot).count(), 2);
    // Each foot-shaped sole is its contact outline, so the standing support
    // polygon is wider than one foot and not a rectangle.
    for foot in model.links.iter().filter(|l| l.foot) {
        assert!(foot.sole_mm.len() >= 6, "{} {:?}", foot.name, foot.sole_mm);
    }
    let zero = vec![0.; model.joints.len()];
    let rest = dpo_robot::settle::settle(model, &zero, 1.);
    assert!(!rest.fell && rest.tilt_deg < 0.5, "{rest:?}");
    let posed = dpo_robot::kinematics::forward_from(model, rest.base, &zero);
    let statics = dpo_robot::statics::analyze(model, &posed, 1.);
    assert!(statics.margin_mm > 5., "{}", statics.margin_mm);
    assert!(statics.support.len() > 4, "{:?}", statics.support);
    // Every project motion still fits at full amplitude on the soles.
    let constraints = dpo_robot::gait::Constraints::default();
    for motion in &project.motions {
        let fit = dpo_robot::motion_fit::fit_motion(
            model,
            motion,
            &constraints,
            60,
            Some(&collider),
            1.2,
            1.,
        )
        .expect("fit");
        assert_eq!(
            fit.amplitude, 1.,
            "{} {:?}",
            motion.name, fit.amplitude_limit
        );
    }
    // The playground: it stands at the spawn point on the floor, clear of
    // every item; the landing is 36 mm up and the round pit 40 mm deep.
    let world = project.world.as_ref().expect("world");
    assert_eq!(world.name, "Playground");
    assert!(world.items.iter().any(|i| i.name == "stairs"));
    let points: Vec<Vec<[f64; 3]>> = project
        .folder
        .parts
        .iter()
        .map(|p| {
            p.as_ref()
                .map_or(Vec::new(), |p| p.mesh.vertices_mm.clone())
        })
        .collect();
    let placed = world.place(model, rest.base, &zero, 0., 1., &points);
    assert!(placed.ground_mm.abs() < 1e-6, "{placed:?}");
    assert!(
        !placed.uneven && !placed.unsupported && placed.hits.is_empty(),
        "{placed:?}"
    );
    let near = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 0.5);
    assert!(near(world.ground_at(450., 0., 100.), 36.));
    assert!(near(world.ground_at(900., 300., 30.), -40.));
    // Spawned inside the hall wall, the robot is reported passing into it.
    let mut walled = world.clone();
    walled.spawn_mm = [300., -280.];
    let inside = walled.place(model, rest.base, &zero, 0., 1., &points);
    assert!(
        inside.hits.iter().any(|h| h == "hall_north_wall"),
        "{inside:?}"
    );
    // Dropped from 30 mm it lands and stands (its heel margin is 23 mm, so
    // from 100 mm it rocks back over the heel); over the round pit it ends
    // up down in it.
    let drop = |world: &dpo_robot::world::World, lift: f64| {
        let mut start = world.place(model, rest.base, &zero, 0., 1., &[]).base;
        start.origin[2] += lift;
        let params = dpo_robot::gravity::Params::default();
        let schedule = dpo_robot::gravity::Schedule::hold(zero.clone());
        let cancel = std::sync::atomic::AtomicBool::new(false);
        dpo_robot::gravity::simulate(
            model,
            Some(world),
            start,
            &schedule,
            &points,
            &params,
            &cancel,
        )
        .expect("gravity")
    };
    let report = drop(world, 30.);
    let end = report.samples.last().expect("samples").base;
    assert!(
        report.at_rest && !report.fell,
        "{:?}",
        (report.final_tilt_deg, report.at_rest)
    );
    assert!(
        (end.origin[2] - placed.base.origin[2]).abs() < 1.5,
        "{end:?}"
    );
    let mut over_pit = world.clone();
    over_pit.spawn_mm = [900., 300.];
    let report = drop(&over_pit, 20.);
    let end = report.samples.last().expect("samples").base;
    assert!(end.origin[2] < placed.base.origin[2] - 30., "{end:?}");
    assert!(write_twice_is_refused(&out));
}

fn write_twice_is_refused(out: &Path) -> bool {
    dpo_io::dhx::default_project::write_new(out).is_err()
}
