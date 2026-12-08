//! Robot lab: opening beside the workflow, gaits, motions, sizing, PID and parts.
use super::Harness;
use eframe::egui::{Event, Pos2, Vec2};
use std::time::{Duration, Instant};

/// Visible text starting with `prefix`.
fn text_starting(h: &Harness, prefix: &str) -> Option<String> {
    h.output.shapes.iter().find_map(|s| match &s.shape {
        eframe::egui::Shape::Text(t) if t.galley.text().starts_with(prefix) => {
            Some(t.galley.text().to_string())
        }
        _ => None,
    })
}

/// Scrolls the Robot lab panel until `label` is visible.
fn panel_scroll_to(h: &mut Harness, label: &str) {
    for _ in 0..40 {
        if h.try_text(label).is_some() {
            return;
        }
        h.frame(vec![
            Event::PointerMoved(Pos2::new(150., 700.)),
            Event::MouseWheel {
                unit: eframe::egui::MouseWheelUnit::Point,
                delta: Vec2::new(0., -120.),
                modifiers: eframe::egui::Modifiers::NONE,
            },
        ]);
        for _ in 0..5 {
            h.frame(vec![]);
        }
    }
    panic!("could not scroll the panel to {label}");
}

fn wait_robot_job(h: &mut Harness) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while h.app.robot_lab.busy() {
        assert!(Instant::now() < deadline, "robot lab job timed out");
        std::thread::sleep(Duration::from_millis(5));
        h.frame(vec![]);
    }
    h.frame(vec![]);
}

/// Opens the lab on the default project, created in a temporary folder.
fn open_lab(h: &mut Harness) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    h.app.robot_lab.default_project = dir.path().join("default.dhx");
    h.click_text("Robot lab");
    h.frame(vec![]);
    assert!(h.app.robot_lab.open);
    h.text("Robot lab");
    dir
}

/// Writes `model` as a `.dhx` project in `dir` and opens it.
fn open_model(h: &mut Harness, dir: &std::path::Path, model: dpo_robot::model::RobotModel) {
    let path = dir.join(format!("{}.dhx", model.name.replace(' ', "_")));
    let folder = dpo_io::robot_parts::RobotFolder {
        parts: vec![None; model.links.len()],
        model,
    };
    dpo_io::dhx::export_new(&folder, &path, "test").expect("export");
    h.app.robot_lab.open_project(&path).expect("open");
    h.frame(vec![]);
}

#[test]
fn robot_lab_opens_beside_the_workflow_and_walks_the_demo() {
    let mut h = Harness::new();
    h.tool("Bodies");
    let stage = h.app.panel;
    let dir = open_lab(&mut h);
    // The default project opens first.
    assert_eq!(
        h.app
            .robot_lab
            .robot
            .as_ref()
            .map(|r| r.folder.model.name.clone()),
        Some("Dhorix Skeleton".into())
    );
    assert!(dir.path().join("default.dhx/project.py").is_file());
    // Its playground is drawn and the robot stands in it at the spawn point.
    h.frame(vec![]);
    let status = text_starting(&h, "Playground · ground 0 mm").expect("world status");
    assert!(!status.contains("passes into"), "{status}");
    h.click_text("World");
    h.frame(vec![]);
    assert!(text_starting(&h, "Playground · ").is_none(), "world hidden");
    h.click_text("World");
    h.frame(vec![]);
    assert!(text_starting(&h, "Playground · ").is_some());
    // Lifted 30 mm and dropped, it lands in free-fall time and stands.
    h.app.robot_lab.world.lift_mm = 30.;
    h.click_text("Drop");
    wait_robot_job(&mut h);
    let status = text_starting(&h, "Gravity · landed at 0.08 s").expect("gravity status");
    assert!(status.contains("came to rest upright"), "{status}");
    assert!(
        status.contains("simplified rigid-body simulation"),
        "{status}"
    );
    h.app.robot_lab.world.lift_mm = 0.;
    open_model(&mut h, dir.path(), dpo_robot::model::demo_walker());
    assert!(
        h.app.panel == stage,
        "opening the lab keeps the workflow stage"
    );
    assert!(
        h.try_text("Bodies (+ add / − cut)").is_none(),
        "print tools give way to the lab"
    );
    let before = h.app.robot_lab.camera;
    let centre = Pos2::new(900., 450.);
    h.frame(vec![Event::PointerMoved(centre)]);
    h.frame(vec![super::button(
        centre,
        eframe::egui::PointerButton::Primary,
        true,
    )]);
    h.frame(vec![Event::PointerMoved(centre + Vec2::new(60., 20.))]);
    h.frame(vec![super::button(
        centre + Vec2::new(60., 20.),
        eframe::egui::PointerButton::Primary,
        false,
    )]);
    assert_ne!(
        h.app.robot_lab.camera, before,
        "dragging orbits the robot view"
    );
    // Blender-style: a right drag pans without orbiting.
    let orbited = h.app.robot_lab.camera;
    for (pos, pressed) in [(centre, true), (centre + Vec2::new(-30., 15.), false)] {
        h.frame(vec![Event::PointerMoved(pos)]);
        h.frame(vec![super::button(
            pos,
            eframe::egui::PointerButton::Secondary,
            pressed,
        )]);
    }
    let panned = h.app.robot_lab.camera;
    assert_ne!(panned.pan_mm, orbited.pan_mm, "a right drag pans");
    assert_eq!(panned.yaw_deg, orbited.yaw_deg);
    h.click_text("Gait");
    h.click_text("Simulate gait");
    h.text("Feasible (quasi-static)");
    assert!(text_starting(&h, "Speed ").is_some());
    assert!(h.app.robot_lab.playing);
    h.click_text("Motors");
    h.click_text("Size servos for gait");
    h.text("SG90 micro servo");
    h.click_text("Pause");
    assert!(!h.app.robot_lab.playing);
    // Close from the panel; the print tools come back on the same stage.
    h.click_text("×");
    assert!(!h.app.robot_lab.open);
    assert!(h.app.panel == stage);
    h.text("Bodies (+ add / − cut)");
}

#[test]
fn seated_robot_motions_pid_and_parts_export() {
    let mut h = Harness::new();
    let dir = open_lab(&mut h);
    open_model(&mut h, dir.path(), dpo_robot::wave::axoten_wave_v1());
    h.frame(vec![]);
    assert_eq!(
        h.app
            .robot_lab
            .robot
            .as_ref()
            .map(|r| r.folder.model.name.clone()),
        Some("Axoten Wave V1".into())
    );
    h.click_text("Gait");
    assert!(text_starting(&h, "Gaits need four two-joint legs").is_some());
    h.click_text("Motion");
    h.click_text("Simulate motion");
    h.text("Feasible (quasi-static)");
    h.click_text("PID");
    h.click_text("Tune PID");
    assert!(text_starting(&h, "Tuned kp").is_some());
    h.click_text("Parts");
    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("wave_parts");
    h.click_text("new parts folder");
    h.frame(vec![Event::Text(out.display().to_string())]);
    h.click_text("Export parts");
    wait_robot_job(&mut h);
    assert!(out.join("robot.json").is_file() && out.join("blender_import.py").is_file());
    assert!(text_starting(&h, "Exported 9 parts").is_some());
}

#[test]
fn keyframes_fitting_and_edits_in_the_lab() {
    let mut h = Harness::new();
    let dir = open_lab(&mut h);
    open_model(&mut h, dir.path(), dpo_robot::wave::axoten_wave_v1());
    h.click_text("Motion");
    h.click_text("look_around");
    h.click_text("kick");
    h.click_text("Fit motion");
    let fitted = text_starting(&h, "Kept ").expect("fit message");
    assert!(fitted.contains("limit: stability"), "{fitted}");
    h.text("Feasible (quasi-static)");
    assert_eq!(h.app.robot_lab.draft.custom.name, "kick (fitted)");
    // Build a two-keyframe motion from poses.
    h.app.robot_lab.draft = super::super::robot_lab::sim::Draft::default();
    h.frame(vec![]);
    // The fitted motion selected the custom entry, now emptied.
    h.text("custom (0 keyframes)");
    h.click_text("Add pose as keyframe");
    h.click_text("Add pose as keyframe");
    assert_eq!(h.app.robot_lab.draft.custom.keyframes.len(), 2);
    h.text("0.50 s · 8 joints");
    h.click_text("Simulate motion");
    h.text("Feasible (quasi-static)");
    // Edit tab: save the (unchanged) robot with its URDF.
    h.click_text("Edit");
    h.text("Mass g");
    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("wave_edit");
    panel_scroll_to(&mut h, "new robot folder");
    h.click_text("new robot folder");
    h.frame(vec![Event::Text(out.display().to_string())]);
    panel_scroll_to(&mut h, "Save robot as new folder");
    h.click_text("Save robot as new folder");
    wait_robot_job(&mut h);
    assert!(out.join("robot.urdf").is_file());
    assert!(text_starting(&h, "Saved ").is_some());
}

#[test]
fn moving_a_pivot_keeps_the_part_and_joints_are_checked() {
    use dpo_robot::kinematics::{forward, link_boxes};
    let mut h = Harness::new();
    let dir = open_lab(&mut h);
    open_model(&mut h, dir.path(), dpo_robot::wave::axoten_wave_v1());
    h.click_text("Edit");
    h.text("Joint pivots");
    h.click_text("Check joints");
    // Projects carry meshes, so every joint gets a result row.
    let row = h.output.shapes.iter().any(|s| match &s.shape {
        eframe::egui::Shape::Text(t) => t.galley.text().contains("head_yaw: "),
        _ => false,
    });
    assert!(row, "joint check rows");
    let head_centre = |h: &Harness| {
        let model = &h.app.robot_lab.robot.as_ref().expect("robot").folder.model;
        link_boxes(
            model,
            &forward(model, [0.; 3], &vec![0.; model.joints.len()]),
        )[1]
        .center
    };
    let before = head_centre(&h);
    h.app.robot_lab.edit.pivot = [10., 0., 70.];
    h.frame(vec![]);
    h.click_text("Apply pivot and axis");
    assert_eq!(h.app.robot_lab.message, "Moved the head_yaw pivot");
    let model = &h.app.robot_lab.robot.as_ref().expect("robot").folder.model;
    assert_eq!(model.joints[0].origin_mm, [10., 0., 70.]);
    let after = head_centre(&h);
    for (a, b) in before.iter().zip(after) {
        assert!((a - b).abs() < 1e-9, "{before:?} vs {after:?}");
    }
    // Project parts are meshes, so snapping is available.
    h.text("Snap pivots to contact rings");
    assert!(h
        .app
        .robot_lab
        .robot
        .as_ref()
        .is_some_and(|r| r.collider.is_some()));
}

#[test]
#[ignore = "needs the CadQuery runtime (python3 scripts/setup_cadquery.py)"]
fn edited_project_files_reload_live_and_bad_edits_keep_the_robot() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("walker.dhx");
    let model = dpo_robot::model::demo_walker();
    let folder = dpo_io::robot_parts::RobotFolder {
        parts: vec![None; model.links.len()],
        model,
    };
    dpo_io::dhx::export_new(&folder, &project, "walker").expect("export");
    let mut h = Harness::new();
    h.app
        .open_robot_lab_with(project.to_str().expect("utf-8"), None);
    h.frame(vec![]);
    h.text("Reload");
    let code = project.join("project.py");
    let wait_for = |h: &mut Harness, prefix: &str| {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !h.app.robot_lab.message.starts_with(prefix) {
            assert!(
                Instant::now() < deadline,
                "no '{prefix}': {}",
                h.app.robot_lab.message
            );
            std::thread::sleep(Duration::from_millis(50));
            h.frame(vec![]);
        }
    };
    let text = std::fs::read_to_string(&code).expect("project.py");
    assert!(text.contains("\"head\", mass_kg=0.08,"));
    // Different length, so the change is seen even within one timestamp tick.
    std::fs::write(
        &code,
        text.replace("\"head\", mass_kg=0.08,", "\"head\", mass_kg=0.125,"),
    )
    .expect("edit");
    wait_for(&mut h, "Reloaded");
    let mass = |h: &Harness| {
        h.app
            .robot_lab
            .robot
            .as_ref()
            .expect("robot")
            .folder
            .model
            .links[1]
            .mass_kg
    };
    assert_eq!(mass(&h), 0.125);
    let lines = text.lines().count();
    std::fs::write(
        &code,
        format!("{text}raise RuntimeError('broken on purpose')\n"),
    )
    .expect("break");
    wait_for(&mut h, "Reload failed");
    let message = &h.app.robot_lab.message;
    assert!(
        message.contains(&format!("project.py:{}", lines + 1)) && message.contains("broken"),
        "{message}"
    );
    assert_eq!(mass(&h), 0.125, "the last good robot stays");
}

#[test]
fn files_tab_lists_python_files_and_where_parts_are_defined() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("skeleton.dhx");
    dpo_io::dhx::default_project::write_new(&project).expect("write");
    let mut h = Harness::new();
    h.app
        .open_robot_lab_with(project.to_str().expect("utf-8"), None);
    h.frame(vec![]);
    h.click_text("Files");
    // Rows read "<mark> <order> <path>"; just-written files are marked.
    let files: Vec<String> = h
        .output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            eframe::egui::Shape::Text(t) if t.galley.text().starts_with("● ") => {
                Some(t.galley.text().to_string())
            }
            _ => None,
        })
        .collect();
    assert_eq!(files.len(), 4, "{files:?}");
    assert!(files[0].ends_with(" 1 project.py"), "{files:?}");
    assert!(files.iter().any(|f| f.ends_with("parts/frame.py")));
    h.text("Components and parts");
    let part = text_starting(&h, "    part head · aluminium · project.py:");
    assert!(part.is_some(), "the head part and its line");
    assert!(
        h.app
            .robot_lab
            .robot
            .as_ref()
            .and_then(|r| r.project.as_ref())
            .is_some_and(|p| !p.rebuilt),
        "the shipped build was current"
    );
}
