//! Keyframe motions, rocking to rest and the Axoten Wave V1 model.
use crate::gait::Constraints;
use crate::model::{Joint, Link, RobotModel, Shape, FORMAT, VERSION};
use crate::motion::{presets, simulate_motion, Keyframe, Motion};
use crate::settle::settle;
use crate::wave::axoten_wave_v1;
use crate::{motor, Error};

fn preset(robot: &RobotModel, name: &str) -> Motion {
    presets(robot)
        .into_iter()
        .find(|m| m.name == name)
        .expect("preset exists")
}

#[test]
fn wave_robot_is_valid_and_sits_stably() {
    let robot = axoten_wave_v1();
    robot.validate().expect("valid");
    assert_eq!((robot.links.len(), robot.joints.len()), (9, 8));
    assert!((robot.total_mass_kg() - 0.49).abs() < 1e-12);
    let back = RobotModel::from_json(robot.to_json().expect("json").as_bytes()).expect("parse");
    assert_eq!(back, robot);
    let rest = settle(&robot, &[0.; 8], 1.);
    assert!(!rest.fell && rest.tilt_deg < 1e-9);
    let names: Vec<String> = presets(&robot).into_iter().map(|m| m.name).collect();
    assert_eq!(
        names,
        [
            "look_around",
            "tail_wag",
            "wave_hello",
            "arms_turn",
            "hands_up",
            "kick"
        ]
    );
}

#[test]
fn eased_keyframes_set_peak_speed_and_stay_stable() {
    let robot = axoten_wave_v1();
    let report = simulate_motion(
        &robot,
        &preset(&robot, "look_around"),
        &Constraints::default(),
        241,
    )
    .expect("look");
    assert!(report.feasible(), "{:?}", report.violations);
    // 110° in 0.8 s with smoothstep easing peaks at 1.5× the mean speed.
    let head = report.peak_speed_dps[0];
    assert!((head - 1.5 * 110. / 0.8).abs() < 2., "{head}");
    assert!(report.max_tilt_deg < 1e-9 && report.min_margin_mm > 30.);
    let sizing = motor::size_from_peaks(
        &robot,
        &report.peak_torque_nm,
        &report.peak_speed_dps,
        2.,
        &motor::default_catalog(),
    );
    assert_eq!(sizing[0].choice.as_deref(), Some("SG90 micro servo"));
}

#[test]
fn kicking_a_foot_rocks_the_robot_back_onto_its_tail() {
    let robot = axoten_wave_v1();
    let report = simulate_motion(
        &robot,
        &preset(&robot, "kick"),
        &Constraints::default(),
        121,
    )
    .expect("kick");
    assert!(!report.fell);
    assert!(report.max_tilt_deg > 1., "{}", report.max_tilt_deg);
    let tail = robot.link_index("tail").expect("tail");
    let kicked = report
        .samples
        .iter()
        .max_by(|a, b| a.tilt_deg.total_cmp(&b.tilt_deg))
        .expect("samples");
    assert!(kicked.contacts.iter().any(|c| c.link == tail));
    assert!(kicked.margin_mm >= 0., "rests stably: {}", kicked.margin_mm);
}

#[test]
fn an_overhanging_mass_falls_over() {
    let pad = |name: &str, mass_kg: f64, offset_mm: [f64; 3], foot: bool| Link {
        name: name.into(),
        mass_kg,
        shape: Shape::Box { size_mm: [10.; 3] },
        offset_mm,
        foot,
        color: None,
        mesh: None,
        sole_mm: Vec::new(),
    };
    let robot = RobotModel {
        format: FORMAT.into(),
        version: VERSION,
        name: "overhang".into(),
        links: vec![
            pad("base", 0.1, [0.; 3], true),
            pad("weight", 1., [100., 0., 0.], false),
        ],
        joints: vec![Joint {
            name: "mount".into(),
            parent: "base".into(),
            child: "weight".into(),
            origin_mm: [0.; 3],
            axis: [0., 0., 1.],
            limits_deg: [0., 0.],
            max_torque_nm: 1.,
            max_speed_dps: 1.,
        }],
    };
    let rest = settle(&robot, &[0.], 1.);
    assert!(rest.fell);
    let still = Motion {
        name: "still".into(),
        keyframes: vec![Keyframe {
            time_s: 0.,
            angles_deg: Default::default(),
        }],
    };
    let report = simulate_motion(&robot, &still, &Constraints::default(), 4).expect("runs");
    assert!(report.fell && !report.feasible());
}

#[test]
fn malformed_motions_are_rejected() {
    let robot = axoten_wave_v1();
    let frame = |time_s: f64, joint: &str| Keyframe {
        time_s,
        angles_deg: [(joint.to_string(), 10.)].into_iter().collect(),
    };
    let bad = [
        vec![],
        vec![frame(0., "no_such_joint")],
        vec![frame(1., "head_yaw"), frame(0.5, "head_yaw")],
    ];
    for keyframes in bad {
        let motion = Motion {
            name: "bad".into(),
            keyframes,
        };
        assert!(matches!(
            simulate_motion(&robot, &motion, &Constraints::default(), 10),
            Err(Error::Invalid(_))
        ));
    }
}

#[test]
fn fitting_limits_the_kick_and_slows_a_too_fast_turn() {
    use crate::motion_fit::fit_motion;
    let robot = axoten_wave_v1();
    let c = Constraints::default();
    let kick = fit_motion(&robot, &preset(&robot, "kick"), &c, 121, None, 1., 1.).expect("fit");
    // Feet stand on the ground: turning them about their tilted socket axes
    // soon pushes an edge into the floor and rocks the robot.
    assert!(
        kick.amplitude > 0. && kick.amplitude < 1.,
        "{}",
        kick.amplitude
    );
    assert!(kick
        .amplitude_limit
        .as_deref()
        .is_some_and(|l| l.starts_with("stability")));
    assert!(
        kick.report.min_margin_mm >= c.min_margin_mm,
        "{}",
        kick.report.min_margin_mm
    );
    assert!(kick.report.feasible(), "{:?}", kick.report.violations);
    let wave =
        fit_motion(&robot, &preset(&robot, "wave_hello"), &c, 121, None, 1., 1.).expect("fit");
    // Box proxies of the hands graze the body; the meshes decide (see the Wave
    // workspace robot). Timing stays within the servos' speed.
    assert!(wave.amplitude > 0.5 && wave.time_scale == 1., "{wave:?}");
    assert!(wave.report.feasible() && wave.timing_limit.is_none());
    let snap = Motion {
        name: "snap".into(),
        keyframes: vec![
            Keyframe {
                time_s: 0.,
                angles_deg: Default::default(),
            },
            Keyframe {
                time_s: 0.1,
                angles_deg: [("head_yaw".to_string(), 50.)].into_iter().collect(),
            },
        ],
    };
    let slowed = fit_motion(&robot, &snap, &c, 121, None, 1.2, 1.).expect("fit");
    assert!(slowed.time_scale > 1., "{}", slowed.time_scale);
    assert_eq!(slowed.timing_limit.as_deref(), Some("head_yaw speed"));
    let rating = robot.joints[0].max_speed_dps;
    assert!(slowed.report.peak_speed_dps[0] * 1.2 <= rating * 1.001);
    assert!(fit_motion(&robot, &snap, &c, 121, None, 0.5, 1.).is_err());
}

#[test]
fn edits_set_weighed_masses_and_ratings_by_name() {
    use crate::edit::{apply_edits, Rating, RobotEdits};
    let robot = axoten_wave_v1();
    let mut edits = RobotEdits::default();
    assert!(edits.is_empty());
    edits.link_masses_kg.insert("head".into(), 0.142);
    edits.feet.insert("tail".into(), false);
    edits
        .joint_limits_deg
        .insert("left_shoulder".into(), [-30., 60.]);
    edits.joint_ratings.insert(
        "head_yaw".into(),
        Rating {
            torque_nm: 0.18,
            speed_dps: 500.,
        },
    );
    let edited = apply_edits(&robot, &edits).expect("edits");
    assert_eq!(edited.links[1].mass_kg, 0.142);
    let tail = edited.link_index("tail").expect("tail");
    assert!(!edited.links[tail].foot);
    assert_eq!(edited.joints[1].limits_deg, [-30., 60.]);
    assert_eq!(edited.joints[0].max_speed_dps, 500.);
    let mut unknown = RobotEdits::default();
    unknown.link_masses_kg.insert("wing".into(), 0.1);
    assert!(apply_edits(&robot, &unknown).is_err());
    let mut negative = RobotEdits::default();
    negative.link_masses_kg.insert("head".into(), -1.);
    assert!(apply_edits(&robot, &negative).is_err());
}
