//! Gravity: drops land when free fall says, settle upright on their feet, tip
//! over when started tilted, and fall through pits.
use crate::gravity::{simulate, Params, Report, Schedule, G_MM_S2};
use crate::kinematics::{axis_angle, foot_contacts, forward_from, link_boxes, Frame};
use crate::model::{demo_walker, RobotModel};
use crate::world::{Item, World};
use std::sync::atomic::AtomicBool;

fn run(model: &RobotModel, world: Option<&World>, start: Frame, seconds: f64) -> Report {
    let angles = vec![0.; model.joints.len()];
    let params = Params {
        duration_s: seconds,
        ..Params::default()
    };
    simulate(
        model,
        world,
        start,
        &Schedule::hold(angles),
        &[],
        &params,
        &AtomicBool::new(false),
    )
    .expect("simulate")
}

/// The resting frame on level ground, lifted by `lift_mm`.
fn lifted(model: &RobotModel, lift_mm: f64) -> Frame {
    let angles = vec![0.; model.joints.len()];
    let mut base = crate::settle::settle(model, &angles, 1.).base;
    base.origin[2] += lift_mm;
    base
}

/// Lowest foot point of the robot at the last sample.
fn lowest_foot(model: &RobotModel, report: &Report) -> f64 {
    let last = report.samples.last().expect("samples");
    let posed = forward_from(model, last.base, &last.angles_deg);
    link_boxes(model, &posed)
        .iter()
        .zip(&model.links)
        .zip(&posed.links)
        .filter(|((_, l), _)| l.foot)
        .flat_map(|((b, l), f)| foot_contacts(l, f, b))
        .map(|p| p[2])
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn a_drop_lands_in_free_fall_time_and_comes_to_rest_upright() {
    let model = demo_walker();
    let report = run(&model, None, lifted(&model, 50.), 2.5);
    let fall = (2. * 50. / G_MM_S2).sqrt();
    let landed = report.landed_s.expect("landed");
    assert!((landed - fall).abs() < 0.01, "{landed} vs {fall}");
    let speed = (2. * G_MM_S2 * 50.).sqrt();
    assert!(
        (report.impact_speed_mm_s - speed).abs() < 0.03 * speed,
        "{report:?}"
    );
    assert!(
        report.peak_load_x_weight > 2.,
        "an impact loads more than standing"
    );
    assert!(
        report.at_rest && !report.fell && report.final_tilt_deg < 3.,
        "{report:?}"
    );
    let foot = lowest_foot(&model, &report);
    assert!(foot.abs() < 1., "resting on the ground: {foot}");
}

#[test]
fn standing_still_stays_put_and_a_tilted_start_tips_over() {
    let model = demo_walker();
    let start = lifted(&model, 0.);
    let report = run(&model, None, start, 2.);
    let end = report.samples.last().expect("samples").base.origin;
    let drift = (end[0] - start.origin[0]).hypot(end[1] - start.origin[1]);
    assert!(drift < 1. && !report.fell, "{drift} {report:?}");
    // Started leaning 60° forward, it falls over.
    let mut leaning = lifted(&model, 80.);
    leaning.rotation = axis_angle([0., 1., 0.], 60.);
    let report = run(&model, None, leaning, 3.);
    assert!(report.fell && report.final_tilt_deg > 45., "{report:?}");
}

#[test]
fn with_nothing_underneath_it_falls_off_the_world() {
    let model = demo_walker();
    let far = Item {
        name: "far".into(),
        color_rgb: [0; 3],
        vertices_mm: vec![[900., 900., 0.], [950., 900., 0.], [900., 950., 0.]],
        triangles: vec![[0, 1, 2]],
    };
    let world = World::new("pit".into(), [0.; 2], 0., vec![far]).expect("world");
    let report = run(&model, Some(&world), lifted(&model, 10.), 1.);
    assert!(
        report.lost && report.fell && report.landed_s.is_none(),
        "{report:?}"
    );
}
