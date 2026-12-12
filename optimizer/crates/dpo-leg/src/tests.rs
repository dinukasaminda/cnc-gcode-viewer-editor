//! Behaviour checks: the default Q1 leg (from `DEFAULT_LEG` / `DEFAULT_REQUIREMENTS`
//! in the TS model) simulates sensibly and every algorithm lowers the cost.
use crate::gait::{trajectory, GaitSpec, Mode};
use crate::model::{Design, KneeDrive};
use crate::objective::{assess, Case, Objectives};
use crate::opt::{evaluate, Algorithm, Request, Run, Variable};
use crate::sim::{simulate, Limits, ServoSpec};
use crate::stability::Environment;

fn design() -> Design {
    Design {
        knee_drive: KneeDrive::Linkage,
        thigh_mm: 110.0,
        shin_mm: 120.0,
        crank_mm: 25.0,
        lever_mm: 25.0,
        coupler_mm: 110.0,
        crank_index_deg: 45.0,
        knee_servo_x_mm: 0.0,
        knee_servo_z_mm: 0.0,
        parallelogram: true,
        belt_cable: false,
        belt_pitch_mm: 2.0,
        servo_pulley_teeth: 20.0,
        knee_pulley_teeth: 20.0,
        servo_drum_radius_mm: 8.0,
        knee_drum_radius_mm: 12.0,
        link_section_w_mm: 8.0,
        link_section_h_mm: 14.0,
        pin_diameter_mm: 3.0,
        pin_contact_mm: 6.0,
        thigh_mass_g: 30.0,
        shin_mass_g: 25.0,
        foot_mass_g: 8.0,
        drive_mass_g: 10.0,
        eta_knee: 1.0,
        bell: Default::default(),
    }
}

fn gait() -> GaitSpec {
    GaitSpec {
        mass_kg: 2.2,
        tall_height_mm: 219.6,
        walk_height_mm: 206.8,
        crouch_height_mm: 131.2,
        crouch_x_mm: -49.7,
        stride_mm: 100.0,
        stride_center_mm: -20.0,
        step_height_mm: 30.0,
        swing_time_s: 0.4,
        load_scale: 1.0,
    }
}

fn limits() -> Limits {
    Limits {
        safety_factor: 2.5,
        struct_safety_factor: 3.0,
        allowable_stress_mpa: 20.0,
        allowable_bearing_mpa: 10.0,
        hip_min_deg: -60.0,
        hip_max_deg: 60.0,
        bend_min_deg: 15.0,
        bend_max_deg: 105.0,
        mu_min_deg: 30.0,
        mu_max_deg: 150.0,
        reach_margin_mm: 5.0,
        hip_travel_limit_deg: 120.0,
        knee_travel_limit_deg: 120.0,
    }
}

fn servo() -> ServoSpec {
    ServoSpec {
        stall_kg_cm: 25.0,
        speed_sec_per60: 0.13,
        voltage_v: 6.0,
        stall_current_a: 0.0,
    }
}

fn request(mode: Mode, algorithm: Algorithm, stall: f64) -> Request {
    let var = |id: &str, min: f64, max: f64| Variable {
        id: id.into(),
        min,
        max,
        integer: false,
    };
    Request {
        design: design(),
        gait: gait(),
        limits: limits(),
        servo: ServoSpec {
            stall_kg_cm: stall,
            ..servo()
        },
        mode,
        algorithm,
        variables: vec![
            var("thighMm", 80.0, 140.0),
            var("shinMm", 80.0, 150.0),
            var("crankMm", 15.0, 40.0),
            var("walkHeightMm", 150.0, 220.0),
            var("linkSectionHMm", 8.0, 20.0),
        ],
        budget: 600,
        seed: 7,
        samples: 64,
        objectives: Objectives::default(),
        environment: Environment::default(),
    }
}

#[test]
fn walk_cycle_is_periodic_and_loaded_only_in_stance() {
    let (traj, dt) = trajectory(Mode::Walk, &gait(), 96);
    assert_eq!(traj.len(), 96);
    let cycle = dt * 96.0;
    assert!(
        (cycle - 0.4 / 0.25).abs() < 1e-9,
        "walk cycle = swing / (1 − duty)"
    );
    let stance = traj.iter().filter(|s| s.stance).count();
    assert_eq!(stance, 72, "duty 0.75");
    assert!(traj.iter().all(|s| s.stance || s.load_kgf == 0.0));
    // Mean foot force over the cycle carries a quarter of the robot.
    let mean: f64 = traj.iter().map(|s| s.load_kgf).sum::<f64>() / 96.0;
    assert!((mean - 2.2 / 4.0).abs() < 0.02, "mean load {mean}");
}

#[test]
fn default_walk_reaches_every_foot_target() {
    let r = simulate(&design(), &gait(), &limits(), &servo(), Mode::Walk, 96);
    assert_eq!(r.samples.len(), 96);
    assert!(r.violations.total() < 1e-6, "{:?}", r.violations);
    for s in &r.samples {
        assert!(s.hip_kg_cm.is_finite() && s.knee_kg_cm.is_finite());
    }
    // Hip torque ≈ F·|x| at the stance peak: 1.36 kgf × ~7 cm.
    assert!(
        r.peak_hip_kg_cm > 3.0 && r.peak_hip_kg_cm < 20.0,
        "hip {}",
        r.peak_hip_kg_cm
    );
    assert!(r.peak_knee_kg_cm > 1.0, "knee {}", r.peak_knee_kg_cm);
    assert!(r.peak_hip_deg_s > 100.0, "swing speed {}", r.peak_hip_deg_s);
}

#[test]
fn run_loads_more_than_walk_and_down_moves_the_knee() {
    let w = simulate(&design(), &gait(), &limits(), &servo(), Mode::Walk, 96);
    let r = simulate(&design(), &gait(), &limits(), &servo(), Mode::Run, 96);
    assert!(r.peak_hip_kg_cm > w.peak_hip_kg_cm);
    assert!(r.peak_hip_deg_s > w.peak_hip_deg_s);
    let s = simulate(&design(), &gait(), &limits(), &servo(), Mode::Stand, 96);
    let d = simulate(&design(), &gait(), &limits(), &servo(), Mode::Down, 96);
    assert!(
        d.knee_travel_deg > s.knee_travel_deg + 30.0,
        "down {} stand {}",
        d.knee_travel_deg,
        s.knee_travel_deg
    );
}

#[test]
fn weak_servo_fails_and_strong_servo_passes() {
    let weak = simulate(
        &design(),
        &gait(),
        &limits(),
        &ServoSpec {
            stall_kg_cm: 3.0,
            ..servo()
        },
        Mode::Walk,
        96,
    );
    assert!(!weak.passed && weak.min_hip_margin < 1.0);
    let strong = simulate(
        &design(),
        &gait(),
        &limits(),
        &ServoSpec {
            stall_kg_cm: 60.0,
            speed_sec_per60: 0.08,
            ..servo()
        },
        Mode::Walk,
        96,
    );
    assert!(strong.min_hip_margin > weak.min_hip_margin);
}

#[test]
fn out_of_reach_targets_are_violations() {
    let mut g = gait();
    g.walk_height_mm = 300.0;
    let r = simulate(&design(), &g, &limits(), &servo(), Mode::Walk, 48);
    assert!(r.violations.reach_mm > 0.0 && !r.passed);
}

#[test]
fn every_algorithm_improves_a_failing_design() {
    for alg in [Algorithm::De, Algorithm::Pso, Algorithm::Sa, Algorithm::Nm] {
        let mut run = Run::new(request(Mode::Walk, alg, 12.0)).expect("valid request");
        while !run.step() {}
        let res = run.result(false);
        let p = &res.progress;
        assert!(p.evaluations >= 600, "{alg:?} used the budget");
        assert!(
            p.best_cost < p.initial_cost,
            "{alg:?}: {} !< {}",
            p.best_cost,
            p.initial_cost
        );
        let worst = |a: &crate::objective::Assessment| {
            let r = &a.report;
            r.min_hip_margin
                .min(r.min_knee_margin)
                .min(r.min_link_margin)
                .min(r.min_pin_margin)
        };
        assert!(
            worst(&res.optimized) >= worst(&res.initial),
            "{alg:?} lowered the weakest margin"
        );
        for (id, v) in &p.best {
            let var = request(Mode::Walk, alg, 12.0)
                .variables
                .into_iter()
                .find(|x| &x.id == id)
                .expect("known id");
            assert!(
                *v >= var.min - 1e-9 && *v <= var.max + 1e-9,
                "{id} = {v} outside bounds"
            );
        }
    }
}

#[test]
fn every_mode_optimizes() {
    for mode in [Mode::Walk, Mode::Run, Mode::Stand, Mode::Down] {
        let mut req = request(mode, Algorithm::De, 20.0);
        req.budget = 200;
        let mut run = Run::new(req).expect("valid request");
        while !run.step() {}
        let res = run.result(false);
        assert!(res.progress.best_cost <= res.progress.initial_cost);
        assert_eq!(res.optimized.report.mode, mode);
    }
}

#[test]
fn bad_requests_are_rejected() {
    let mut req = request(Mode::Walk, Algorithm::Nm, 20.0);
    req.variables.clear();
    assert!(Run::new(req).is_err());
    let mut req = request(Mode::Walk, Algorithm::Nm, 20.0);
    req.variables[0].max = req.variables[0].min;
    assert!(Run::new(req).is_err());
    let mut req = request(Mode::Walk, Algorithm::Nm, 20.0);
    req.variables[0].id = "noSuchInput".into();
    assert!(Run::new(req).is_err());
}

#[test]
fn request_round_trips_from_camel_case_json() {
    let req = request(Mode::Down, Algorithm::Pso, 20.0);
    let json = serde_json::to_string(&serde_json::json!({
        "design": serde_json::to_value(&req.design).expect("design"),
        "gait": serde_json::to_value(&req.gait).expect("gait"),
        "limits": serde_json::to_value(&req.limits).expect("limits"),
        "servo": serde_json::to_value(&req.servo).expect("servo"),
        "mode": "down",
        "algorithm": "pso",
        "variables": [{ "id": "thighMm", "min": 90, "max": 130 }],
        "budget": 50,
        "seed": 1
    }))
    .expect("json");
    assert!(json.contains("\"walkHeightMm\"") && json.contains("\"kneeDrive\":\"linkage\""));
    let back: Request = serde_json::from_str(&json).expect("parse");
    assert_eq!(back.mode, Mode::Down);
    assert_eq!(back.samples, 96);
}

fn case<'a>(l: &'a Limits, s: &'a ServoSpec, e: &'a Environment, mode: Mode) -> Case<'a> {
    Case {
        limits: l,
        servo: s,
        env: e,
        mode,
        samples: 96,
    }
}

#[test]
fn crawl_keeps_three_feet_down_and_trot_balances_on_diagonals() {
    let (l, s, e) = (limits(), servo(), Environment::default());
    let walk = assess(&case(&l, &s, &e, Mode::Walk), &design(), &gait(), false);
    assert_eq!(walk.stability.min_feet, 3, "crawl lifts one foot at a time");
    assert!(walk.stability.static_margin_mm.is_some());
    assert!(walk.stability.diagonal_offset_mm.is_none());
    let stand = assess(&case(&l, &s, &e, Mode::Stand), &design(), &gait(), false);
    let m = stand.stability.static_margin_mm.expect("four feet down");
    // Four feet under the hips: the nearest edge is the side, ≈ half the body width.
    assert!(m > 40.0 && m <= 60.0 + 1e-9, "stand margin {m}");
    assert!(walk.stability.static_margin_mm.expect("three feet") < m);
    let run = assess(&case(&l, &s, &e, Mode::Run), &design(), &gait(), false);
    assert!(
        run.stability.static_margin_mm.is_none(),
        "trot never has three feet down"
    );
    assert!(
        run.stability.flight_fraction > 0.0,
        "duty 0.4 has flight phases"
    );
    // A centre of mass far ahead of the body tips the crawl.
    let ahead = Environment {
        com_offset_x_mm: 150.0,
        ..Environment::default()
    };
    let tipped = assess(&case(&l, &s, &ahead, Mode::Walk), &design(), &gait(), false);
    assert!(!tipped.stability.passed());
}

#[test]
fn power_speed_and_rough_terrain_are_reported() {
    let (l, s, e) = (limits(), servo(), Environment::default());
    let walk = assess(&case(&l, &s, &e, Mode::Walk), &design(), &gait(), true);
    assert!(walk.report.avg_power_w > 0.1 && walk.report.avg_power_w < 50.0);
    // Walk: stride 100 mm over a stance of 3 × 0.4 s.
    assert!((walk.report.speed_mm_s - 100.0 / 1.2).abs() < 1e-6);
    let rough = walk.rough.expect("asked for");
    assert_eq!(rough.step_clearance_mm, Some(15.0));
    let mut low = gait();
    low.step_height_mm = 12.0;
    let scuff = assess(&case(&l, &s, &e, Mode::Walk), &design(), &low, true);
    assert!(
        !scuff.rough.expect("asked for").passed,
        "12 mm step over a 15 mm stone"
    );
    let stand = assess(&case(&l, &s, &e, Mode::Stand), &design(), &gait(), false);
    assert_eq!(stand.report.speed_mm_s, 0.0);
    assert!(stand.report.avg_power_w < walk.report.avg_power_w);
    let mut heavy = s.clone();
    heavy.voltage_v = 8.4;
    let hot = assess(&case(&l, &heavy, &e, Mode::Walk), &design(), &gait(), false);
    assert!(hot.report.avg_power_w > walk.report.avg_power_w);
}

#[test]
fn objectives_steer_the_result() {
    let tuned = |objectives: Objectives| {
        let mut req = request(Mode::Walk, Algorithm::De, 25.0);
        req.variables = vec![
            Variable {
                id: "strideMm".into(),
                min: 60.0,
                max: 140.0,
                integer: false,
            },
            Variable {
                id: "linkSectionHMm".into(),
                min: 8.0,
                max: 20.0,
                integer: false,
            },
        ];
        req.objectives = objectives;
        req.budget = 500;
        let mut run = Run::new(req).expect("valid request");
        while !run.step() {}
        run.result(false)
    };
    let off = Objectives {
        avoid_falling: 0.0,
        servo_torque: 0.0,
        structure: 0.0,
        rough_terrain: 0.0,
        power: 0.0,
        speed: 0.0,
        weight: 0.0,
    };
    let fast = tuned(Objectives {
        speed: 10.0,
        ..off.clone()
    });
    let light = tuned(Objectives {
        weight: 10.0,
        ..off.clone()
    });
    let v0 = fast.initial.report.speed_mm_s;
    assert!(
        fast.optimized.report.speed_mm_s > v0 * 1.2,
        "speed objective lengthens the stride"
    );
    assert!(light.optimized.report.link_mass_g < light.initial.report.link_mass_g * 0.8);
    // The robot gets lighter with its legs.
    let req = request(Mode::Walk, Algorithm::De, 25.0);
    assert!(evaluate(&req).report.link_mass_g > 0.0);
}

#[test]
fn bell_crank_round_trips_and_default_is_one_to_one() {
    use crate::model::{pose_from_angles, theta3_from_servos, transmission};
    let mut d = design();
    d.knee_drive = KneeDrive::Bellcrank;
    d.parallelogram = false;
    for (t2, t3) in [(-30.0, 0.0), (0.0, 45.0), (10.0, 60.0), (25.0, 120.0)] {
        let p = pose_from_angles(&d, t2, t3);
        let alpha = p.alpha.expect("default bell crank assembles");
        let back = theta3_from_servos(&d, t2, alpha, t3 - 2.0).unwrap();
        assert!((back - t3).abs() < 1e-6, "{t2} {t3}: {back}");
        // Two parallelograms: knee follows the servo 1:1 relative to the body.
        let (ka, kh) = transmission(&d, &p).unwrap();
        assert!(
            (ka - 1.0).abs() < 1e-6 && (kh + 1.0).abs() < 1e-6,
            "{ka} {kh}"
        );
        let mu = p.mu.unwrap();
        assert!(mu > 20.0 && mu < 160.0, "{mu}");
    }
    // Longer output arm → more knee per servo degree.
    d.bell.out_mm = 35.0;
    d.bell.rod2_mm = 55.0;
    let p = pose_from_angles(&d, 0.0, 45.0);
    let (ka, _) = transmission(&d, &p).unwrap();
    assert!(ka > 1.1, "{ka}");
    // Out-of-reach rods do not assemble.
    d.bell.rod1_mm = 5.0;
    assert!(pose_from_angles(&d, 0.0, 45.0).alpha.is_none());
}

#[test]
fn hip_and_knee_servo_limits_are_checked_separately() {
    let ok = simulate(&design(), &gait(), &limits(), &servo(), Mode::Walk, 96);
    assert_eq!(ok.violations.travel_deg, 0.0);
    let hip_travel = ok.hip_travel_deg;
    let knee_travel = ok.knee_travel_deg;
    let mut hip = limits();
    hip.hip_travel_limit_deg = hip_travel - 5.0;
    let h = simulate(&design(), &gait(), &hip, &servo(), Mode::Walk, 96);
    assert!((h.violations.travel_deg - 5.0).abs() < 1e-6);
    let mut knee = limits();
    knee.knee_travel_limit_deg = knee_travel - 3.0;
    let k = simulate(&design(), &gait(), &knee, &servo(), Mode::Walk, 96);
    assert!((k.violations.travel_deg - 3.0).abs() < 1e-6);
}
