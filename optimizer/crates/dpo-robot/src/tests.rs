//! Robot lab engine checks against hand calculations and the demo walker.
use crate::gait::{simulate, Constraints, GaitKind, GaitParams};
use crate::kinematics::{foot_point, forward, link_boxes};
use crate::model::{demo_walker, Joint, Link, RobotModel, Shape, FORMAT, VERSION};
use crate::statics::{analyze, convex_hull, margin, reactions, G};
use crate::{motor, optimize, pid, Error};

fn close(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() <= tolerance, "{a} vs {b}");
}

/// A body with one 150 g arm whose centre of mass is 70 mm from a pitch joint.
fn arm() -> RobotModel {
    RobotModel {
        format: FORMAT.into(),
        version: VERSION,
        name: "arm".into(),
        links: vec![
            Link {
                name: "base".into(),
                mass_kg: 1.,
                shape: Shape::Box { size_mm: [40.; 3] },
                offset_mm: [0.; 3],
                foot: false,
                color: None,
                mesh: None,
                sole_mm: Vec::new(),
            },
            Link {
                name: "arm".into(),
                mass_kg: 0.15,
                shape: Shape::Box {
                    size_mm: [140., 10., 10.],
                },
                offset_mm: [70., 0., 0.],
                foot: false,
                color: None,
                mesh: None,
                sole_mm: Vec::new(),
            },
        ],
        joints: vec![Joint {
            name: "shoulder".into(),
            parent: "base".into(),
            child: "arm".into(),
            origin_mm: [0.; 3],
            axis: [0., 1., 0.],
            limits_deg: [-90., 90.],
            max_torque_nm: 0.5,
            max_speed_dps: 300.,
        }],
    }
}

#[test]
fn demo_walker_is_valid_round_trips_and_has_expected_geometry() {
    let robot = demo_walker();
    robot.validate().expect("valid");
    assert_eq!((robot.links.len(), robot.joints.len()), (11, 10));
    close(robot.total_mass_kg(), 0.81, 1e-12);
    let back = RobotModel::from_json(robot.to_json().expect("json").as_bytes()).expect("parse");
    assert_eq!(back, robot);
    let posed = forward(&robot, [0.; 3], &[0.; 10]);
    let boxes = link_boxes(&robot, &posed);
    let foot = robot.link_index("front_left_lower").expect("foot");
    let p = foot_point(&boxes[foot]);
    for (a, b) in p.iter().zip([60., 50., -130.]) {
        close(*a, b, 1e-9);
    }
}

#[test]
fn invalid_robots_are_rejected() {
    let mut unknown = demo_walker();
    unknown.joints[0].parent = "nowhere".into();
    let mut duplicate = demo_walker();
    duplicate.links[1].name = "body".into();
    let mut format = demo_walker();
    format.version = 99;
    let mut twice = demo_walker();
    twice.joints[1].child = "head".into();
    for robot in [unknown, duplicate, format, twice] {
        assert!(robot.validate().is_err());
    }
    assert!(RobotModel::from_json(b"{\"format\":\"dhorix-robot\"}").is_err());
}

#[test]
fn static_torque_matches_m_g_r_and_falls_with_the_cosine() {
    let robot = arm();
    for (angle, factor) in [(0., 1.), (60., 0.5), (90., 0.)] {
        let posed = forward(&robot, [0.; 3], &[angle]);
        let torque = analyze(&robot, &posed, 1.).torques_nm[0];
        // The proposal's calculator: 150 g at 70 mm → 0.103 N·m when horizontal.
        close(torque, 0.15 * G * 0.070 * factor, 1e-9);
    }
}

#[test]
fn reactions_balance_weight_and_moments_and_margins_are_signed() {
    let points = [[0., 0.], [100., 0.], [0., 100.]];
    let com = [30., 30.];
    let forces = reactions(&points, com, 10.);
    close(forces.iter().sum(), 10., 1e-9);
    let moment_x: f64 = points
        .iter()
        .zip(&forces)
        .map(|(p, f)| (p[0] - com[0]) * f)
        .sum();
    let moment_y: f64 = points
        .iter()
        .zip(&forces)
        .map(|(p, f)| (p[1] - com[1]) * f)
        .sum();
    close(moment_x, 0., 1e-9);
    close(moment_y, 0., 1e-9);
    let square = convex_hull(&[[0., 0.], [100., 0.], [100., 100.], [0., 100.], [50., 50.]]);
    assert_eq!(square.len(), 4);
    close(margin(&square, [50., 50.]), 50., 1e-9);
    close(margin(&square, [150., 50.]), -50., 1e-9);
    close(margin(&[[0., 0.], [100., 0.]], [50., 20.]), -20., 1e-9);
}

#[test]
fn crawl_walks_forward_with_three_feet_down_and_trot_needs_dynamics() {
    let robot = demo_walker();
    let crawl =
        simulate(&robot, &GaitParams::default(), &Constraints::default(), 96).expect("crawl");
    assert!(
        crawl.speed_mm_s > 0. && crawl.stride_mm > 0.,
        "{}",
        crawl.speed_mm_s
    );
    assert!(
        crawl.samples.iter().all(|s| s.contacts.len() >= 3),
        "crawl keeps three feet down"
    );
    assert!(
        crawl.slip_mm < 1e-6,
        "stance feet move together: {}",
        crawl.slip_mm
    );
    assert!(crawl.feasible(), "{:?}", crawl.violations);
    assert!(crawl.min_margin_mm >= 5.);
    let again =
        simulate(&robot, &GaitParams::default(), &Constraints::default(), 96).expect("again");
    assert_eq!(crawl.speed_mm_s, again.speed_mm_s, "deterministic");
    let trot = GaitParams {
        kind: GaitKind::Trot,
        duty: 0.6,
        ..GaitParams::default()
    };
    let trot = simulate(&robot, &trot, &Constraints::default(), 96).expect("trot");
    assert!(trot.samples.iter().any(|s| s.contacts.len() == 2));
    assert!(trot.min_margin_mm <= 0., "two feet give no static margin");
    assert!(!trot.feasible());
    assert!(simulate(
        &robot,
        &GaitParams {
            period_s: 0.,
            ..GaitParams::default()
        },
        &Constraints::default(),
        96
    )
    .is_err());
}

#[test]
fn optimizer_finds_a_feasible_faster_gait_and_stops_when_asked() {
    let robot = demo_walker();
    let start = GaitParams {
        period_s: 2.8,
        step_length_mm: 10.,
        ..GaitParams::default()
    };
    let bounds = optimize::Bounds::for_kind(GaitKind::Crawl);
    let result = optimize::optimize(
        &robot,
        &start,
        &bounds,
        &Constraints::default(),
        120,
        7,
        |_, _| true,
    )
    .expect("optimize");
    assert!(result.best.feasible(), "{:?}", result.best.violations);
    assert!(
        result.best.speed_mm_s > result.baseline.speed_mm_s,
        "{} vs {}",
        result.best.speed_mm_s,
        result.baseline.speed_mm_s
    );
    assert!(result.history.windows(2).all(|w| w[1] >= w[0]));
    let repeat = optimize::optimize(
        &robot,
        &start,
        &bounds,
        &Constraints::default(),
        120,
        7,
        |_, _| true,
    )
    .expect("repeat");
    assert_eq!(repeat.best.params, result.best.params);
    let stopped = optimize::optimize(
        &robot,
        &start,
        &bounds,
        &Constraints::default(),
        120,
        7,
        |done, _| done < 5,
    );
    assert_eq!(stopped.err(), Some(Error::Cancelled));
}

#[test]
fn motor_sizing_picks_the_lightest_servo_that_meets_torque_and_speed() {
    let robot = demo_walker();
    let slow = GaitParams {
        period_s: 3.,
        ..GaitParams::default()
    };
    let report = simulate(&robot, &slow, &Constraints::default(), 96).expect("crawl");
    let catalog = motor::default_catalog();
    let sizing = motor::size_motors(&robot, &report, 1.5, &catalog);
    assert_eq!(sizing.len(), robot.joints.len());
    for s in &sizing {
        close(s.required_torque_nm, s.peak_torque_nm * 1.5, 1e-12);
        if let Some(name) = &s.choice {
            let chosen = catalog.iter().find(|m| &m.name == name).expect("listed");
            assert!(chosen.torque_nm >= s.required_torque_nm);
            assert!(chosen.speed_dps >= s.required_speed_dps);
            // Nothing lighter would do.
            assert!(catalog.iter().all(|m| m.mass_g >= chosen.mass_g
                || m.torque_nm < s.required_torque_nm
                || m.speed_dps < s.required_speed_dps));
        }
    }
    let knee = sizing
        .iter()
        .find(|s| s.joint == "front_left_knee")
        .expect("knee");
    assert!(knee.choice.is_some(), "{knee:?}");
    let tiny = vec![motor::Motor {
        name: "tiny".into(),
        torque_nm: 1e-6,
        speed_dps: 1e6,
        mass_g: 1.,
    }];
    assert!(motor::size_motors(&robot, &report, 1.5, &tiny)
        .iter()
        .any(|s| s.choice.is_none()));
}

#[test]
fn pid_reaches_the_target_and_auto_tune_improves_itae() {
    let robot = arm();
    let plant = pid::plant(&robot, 0, &[0.], 0.001).expect("plant");
    // Rod of 150 g, 140 mm long about its end: m·L²/3 ≈ 9.8e-4 kg·m².
    close(
        plant.inertia_kg_m2,
        0.15 * 0.14 * 0.14 / 3. + 0.15 * 0.01 * 0.01 / 12.,
        1e-6,
    );
    let manual = pid::Gains {
        kp: 2.,
        ki: 4.,
        kd: 0.08,
    };
    let response = pid::step(&plant, &manual, 0., 30., 2.).expect("step");
    assert!(
        response.steady_error_deg.abs() < 1.,
        "{}",
        response.steady_error_deg
    );
    assert!(response.peak_torque_nm <= plant.max_torque_nm + 1e-12);
    let (tuned, best) = pid::autotune(&plant, &manual, 0., 30., 2., 5., 60).expect("tune");
    let (before, after) = (pid::tuning_cost(&response, 5.), pid::tuning_cost(&best, 5.));
    assert!(after <= before, "{after} vs {before}");
    assert!(tuned.kp > 0.);
    assert!(pid::step(
        &plant,
        &pid::Gains {
            kp: -1.,
            ki: 0.,
            kd: 0.
        },
        0.,
        30.,
        1.
    )
    .is_err());
}
