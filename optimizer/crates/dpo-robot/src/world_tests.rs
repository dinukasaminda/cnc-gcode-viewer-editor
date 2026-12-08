//! World heights, inside tests and placing a robot on them.
use crate::kinematics::V3;
use crate::model::demo_walker;
use crate::world::{Item, World};

/// A closed axis-aligned box from `lo` to `hi`, outward-facing triangles.
fn cuboid(name: &str, lo: V3, hi: V3) -> Item {
    let v = |i: usize| -> V3 {
        [
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        ]
    };
    let quads = [
        [0, 2, 3, 1], // bottom (-Z)
        [4, 5, 7, 6], // top (+Z)
        [0, 1, 5, 4], // -Y
        [2, 6, 7, 3], // +Y
        [0, 4, 6, 2], // -X
        [1, 3, 7, 5], // +X
    ];
    Item {
        name: name.into(),
        color_rgb: [128; 3],
        vertices_mm: (0..8).map(v).collect(),
        triangles: quads
            .iter()
            .flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
            .collect(),
    }
}

#[test]
fn heights_follow_the_highest_surface_and_pits_have_none() {
    let world = World::new(
        "test".into(),
        [0.; 2],
        0.,
        vec![
            cuboid("floor_a", [-500., -500., -10.], [-50., 500., 0.]),
            cuboid("floor_b", [50., -500., -10.], [500., 500., 0.]),
            cuboid("step", [200., -100., 0.], [300., 100., 15.]),
        ],
    )
    .expect("world");
    assert_eq!(world.height_at(-100., 0.), Some(0.));
    assert!(world
        .height_at(250., 0.)
        .is_some_and(|h| (h - 15.).abs() < 1e-9));
    assert_eq!(
        world.ground_at(250., 0., 10.),
        Some(0.),
        "the step is out of reach"
    );
    assert_eq!(world.height_at(0., 0.), None, "the gap is a pit");
    assert_eq!(world.height_at(900., 0.), None, "off the world");
    assert_eq!(world.inside([250., 0., 5.]), Some(2));
    assert_eq!(world.inside([250., 0., 20.]), None);
    assert_eq!(world.inside([-100., 0., -5.]), Some(0));
}

#[test]
fn a_robot_stands_on_the_ground_under_its_feet_and_reports_hits() {
    let model = demo_walker();
    let angles = vec![0.; model.joints.len()];
    let rest = crate::settle::settle(&model, &angles, 1.);
    let points: Vec<Vec<V3>> = Vec::new();
    let place = |items: Vec<Item>, spawn: [f64; 2], points: &[Vec<V3>]| {
        World::new("t".into(), spawn, 0., items)
            .expect("world")
            .place(&model, rest.base, &angles, 0., 1., points)
    };
    // On a raised platform the robot stands 20 mm up.
    let up = place(
        vec![cuboid("deck", [-400., -400., 0.], [400., 400., 20.])],
        [0.; 2],
        &points,
    );
    assert!(
        (up.ground_mm - 20.).abs() < 1e-9 && !up.uneven && !up.unsupported,
        "{up:?}"
    );
    assert!((up.base.origin[2] - rest.base.origin[2] - 20.).abs() < 1e-6);
    // Straddling a step edge: shown on the higher side, flagged uneven.
    let edge = place(
        vec![
            cuboid("low", [-400., -400., -10.], [400., 400., 0.]),
            cuboid("high", [0., -400., 0.], [400., 400., 12.]),
        ],
        [0.; 2],
        &points,
    );
    assert!(
        edge.uneven && (edge.ground_mm - 12.).abs() < 1e-6,
        "{edge:?}"
    );
    // Nothing under the feet: unsupported, left at z = 0.
    let void = place(
        vec![cuboid("far", [900., 900., 0.], [950., 950., 5.])],
        [0.; 2],
        &points,
    );
    assert!(void.unsupported && void.ground_mm == 0., "{void:?}");
    // A wall through the body is reported by name.
    let body: Vec<Vec<V3>> = model.links.iter().map(|_| vec![[0., 0., 0.]]).collect();
    let wall = place(
        vec![
            cuboid("floor", [-400., -400., -10.], [400., 400., 0.]),
            cuboid("wall", [-400., -400., 0.], [400., 400., 400.]),
        ],
        [0.; 2],
        &body,
    );
    assert_eq!(wall.hits, vec!["wall".to_string()], "{wall:?}");
    let clear = place(
        vec![cuboid("floor", [-400., -400., -10.], [400., 400., 0.])],
        [0.; 2],
        &body,
    );
    assert!(clear.hits.is_empty(), "{clear:?}");
}

#[test]
fn spawn_turns_and_moves_the_robot() {
    let world = World::new(
        "t".into(),
        [100., -50.],
        90.,
        vec![cuboid("floor", [-400., -400., -10.], [400., 400., 0.])],
    )
    .expect("world");
    let s = world.spawn();
    let forward = s.direction([1., 0., 0.]);
    assert!(forward[1] > 0.999 && s.origin == [100., -50., 0.]);
    let too_big = World::new("t".into(), [f64::NAN, 0.], 0., Vec::new());
    assert!(too_big.is_err());
}
