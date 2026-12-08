//! Axoten Wave V1: a seated companion robot with a turning head, two arms with
//! bending hands, two feet and a tail (the six joints proposed for V1 plus two
//! wrists).
//!
//! Link boxes follow the part bounds of the team's concept model (about 180 mm
//! tall, sitting on its feet and tail). Each joint is placed on the ring where
//! its part was cut from the body in that model, turning about the ring's axis:
//! the head yaws on the neck ring, each arm and foot turns about its socket
//! ring's (outward, tilted) axis and the tail about its root ring; each hand
//! bends at its wrist ring. Masses are entered
//! estimates including servos and electronics, not weighed parts; replace them
//! with measured values. Frame: X forward, Y to the robot's left, Z up, mm.
use crate::model::{Joint, Link, RobotModel, Shape, FORMAT, VERSION};

fn link(name: &str, mass_kg: f64, size_mm: [f64; 3], offset_mm: [f64; 3], foot: bool) -> Link {
    let color = if matches!(name, "tail" | "head") {
        [240, 130, 40]
    } else {
        [236, 232, 226]
    };
    Link {
        name: name.into(),
        mass_kg,
        shape: Shape::Box { size_mm },
        offset_mm,
        foot,
        color: Some(color),
        mesh: None,
        sole_mm: Vec::new(),
    }
}

/// Micro servo rating (MG90S class: about 2.2 kgf·cm, 0.1 s/60°).
fn joint(name: &str, parent: &str, child: &str, at: ([f64; 3], [f64; 3]), limit: f64) -> Joint {
    Joint {
        name: name.into(),
        parent: parent.into(),
        child: child.into(),
        origin_mm: at.0,
        axis: at.1,
        limits_deg: [-limit, limit],
        max_torque_nm: 0.21,
        max_speed_dps: 600.,
    }
}

pub fn axoten_wave_v1() -> RobotModel {
    RobotModel {
        format: FORMAT.into(),
        version: VERSION,
        name: "Axoten Wave V1".into(),
        links: vec![
            // Torso with neck ring; carries the controller, battery and servos.
            link("body", 0.22, [60.7, 70.3, 67.2], [7.55, 0.35, 41.6], false),
            // Head with flame hair and ear pods; holds the face display.
            link(
                "head",
                0.11,
                [94.1, 103.2, 105.7],
                [-8.05, 0.4, 52.15],
                false,
            ),
            link("left_arm", 0.02, [21.8, 28.8, 24.], [1.6, 11.5, 3.5], false),
            link(
                "left_hand",
                0.01,
                [17.6, 24.9, 23.5],
                [1.5, 9.75, 5.15],
                false,
            ),
            link(
                "right_arm",
                0.02,
                [20.23, 28.87, 23.89],
                [1., -11.93, 3.34],
                false,
            ),
            link(
                "right_hand",
                0.01,
                [17.89, 26.17, 25.72],
                [-0.16, -10.09, 3.79],
                false,
            ),
            link(
                "left_foot",
                0.035,
                [34.9, 32.4, 31.5],
                [9.75, 5.9, -4.75],
                true,
            ),
            link(
                "right_foot",
                0.035,
                [35.5, 32.4, 31.7],
                [7.65, -7.4, -5.95],
                true,
            ),
            // The tail curls toward the robot's left and rests on the ground.
            link("tail", 0.03, [44.3, 86.8, 50.3], [-11.95, 21., 3.75], true),
        ],
        // Turning joints sit on the ring where their part meets the body in the
        // concept model and turn about the ring's axis, so the part stays
        // seated. Wrists sit on the arm–hand ring and bend the hand about a
        // forward axis across the arm (positive lifts the hand).
        joints: vec![
            joint(
                "head_yaw",
                "body",
                "head",
                ([6.7, -0.2, 75.], [0.01, 0., 1.]),
                60.,
            ),
            joint(
                "left_shoulder",
                "body",
                "left_arm",
                ([15.3, 24.2, 58.], [0., 0.96, 0.29]),
                90.,
            ),
            joint(
                "left_wrist",
                "left_arm",
                "left_hand",
                ([3.4, 23.1, 6.2], [1., 0., 0.]),
                60.,
            ),
            joint(
                "right_shoulder",
                "body",
                "right_arm",
                ([9.9, -23., 58.2], [0.06, -0.95, 0.32]),
                90.,
            ),
            joint(
                "right_wrist",
                "right_arm",
                "right_hand",
                ([2., -23.31, 6.38], [-1., -0.06, 0.]),
                60.,
            ),
            joint(
                "left_hip",
                "body",
                "left_foot",
                ([23.8, 22.9, 20.9], [0.58, 0.62, -0.52]),
                45.,
            ),
            joint(
                "right_hip",
                "body",
                "right_foot",
                ([26.1, -20.8, 21.8], [0.58, -0.61, -0.53]),
                45.,
            ),
            joint(
                "tail_yaw",
                "body",
                "tail",
                ([-17.4, 3.6, 22.4], [-0.94, 0.06, -0.33]),
                30.,
            ),
        ],
    }
}
