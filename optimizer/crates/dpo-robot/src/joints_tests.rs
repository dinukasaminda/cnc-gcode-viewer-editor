//! Attachment rings, joint seating checks and pivot moves that keep parts.
use crate::collision::{Collider, LinkGeometry};
use crate::edit::{apply_edits_moving, RobotEdits};
use crate::joints::{attachment, check_joints};
use crate::kinematics::{forward, link_boxes, V3};
use crate::model::{Joint, Link, RobotModel, Shape, FORMAT, VERSION};

/// A 20 mm cube body with a round peg (radius 4, 20 long) on its +X face.
fn peg_robot(origin: V3, axis: V3) -> (RobotModel, Collider) {
    let link = |name: &str, size_mm: [f64; 3], offset_mm: V3| Link {
        name: name.into(),
        mass_kg: 0.05,
        shape: Shape::Box { size_mm },
        offset_mm,
        foot: false,
        color: None,
        mesh: None,
        sole_mm: Vec::new(),
    };
    let model = RobotModel {
        format: FORMAT.into(),
        version: VERSION,
        name: "peg".into(),
        links: vec![
            link("body", [20.; 3], [0.; 3]),
            link(
                "peg",
                [20., 8., 8.],
                [20. - origin[0], -origin[1], -origin[2]],
            ),
        ],
        joints: vec![Joint {
            name: "twist".into(),
            parent: "body".into(),
            child: "peg".into(),
            origin_mm: origin,
            axis,
            limits_deg: [-90., 90.],
            max_torque_nm: 1.,
            max_speed_dps: 300.,
        }],
    };
    let cube: Vec<V3> = (0..8)
        .map(|k| [k & 1, (k >> 1) & 1, (k >> 2) & 1].map(|b| if b == 1 { 10. } else { -10. }))
        .collect();
    let faces = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let cube_t: Vec<[usize; 3]> = faces
        .iter()
        .flat_map(|f| [[f[0], f[1], f[2]], [f[0], f[2], f[3]]])
        .collect();
    // Peg in its link frame: the world peg spans x 10..30 around the X axis.
    let n = 16;
    let mut peg: Vec<V3> = Vec::new();
    for x in [10., 30.] {
        for k in 0..n {
            let a = 2. * std::f64::consts::PI * k as f64 / n as f64;
            peg.push([x, 4. * a.cos(), 4. * a.sin()]);
        }
    }
    peg.push([10., 0., 0.]);
    peg.push([30., 0., 0.]);
    let peg: Vec<V3> = peg
        .into_iter()
        .map(|p| [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]])
        .collect();
    let mut peg_t = Vec::new();
    for k in 0..n {
        let j = (k + 1) % n;
        peg_t.push([k, n + k, n + j]);
        peg_t.push([k, n + j, j]);
        peg_t.push([2 * n, j, k]);
        peg_t.push([2 * n + 1, n + k, n + j]);
    }
    let collider = Collider::new(vec![
        Some(LinkGeometry::new(&cube, &cube_t)),
        Some(LinkGeometry::new(&peg, &peg_t)),
    ]);
    (model, collider)
}

#[test]
fn the_contact_ring_gives_pivot_and_axis_and_only_it_keeps_the_part_seated() {
    let (model, collider) = peg_robot([10., 0., 0.], [1., 0., 0.]);
    let ring = attachment(&model, &collider, 0).expect("ring");
    for (got, want) in ring.centre_mm.iter().zip([10., 0., 0.]) {
        assert!((got - want).abs() < 1e-6, "{:?}", ring.centre_mm);
    }
    assert!((ring.normal[0] - 1.).abs() < 1e-9, "{:?}", ring.normal);
    let seated = check_joints(&model, Some(&collider), 19);
    assert!(seated[0].attached, "{:?}", seated[0]);
    assert!(seated[0].drift_mm.expect("drift") < 1e-6);
    // Turning about an axis off the ring's centre lifts one side of the peg
    // and sinks the other.
    let (model_off, collider_off) = peg_robot([10., 3., 0.], [1., 0., 0.]);
    let off = &check_joints(&model_off, Some(&collider_off), 19)[0];
    assert!(
        !off.attached && off.drift_mm.expect("drift") > 3.,
        "{off:?}"
    );
    // Bending across the ring is a hinge: held on its pin when the pivot is on
    // the ring (the edge opens, as reported), broken when it is not.
    let (hinge, hinge_collider) = peg_robot([10., 0., 0.], [0., 0., 1.]);
    let bend = &check_joints(&hinge, Some(&hinge_collider), 19)[0];
    assert_eq!(bend.kind, Some(crate::joints::JointKind::Hinge));
    assert!(
        bend.attached && bend.drift_mm.expect("drift") > 3.,
        "{bend:?}"
    );
    let (loose, loose_collider) = peg_robot([10., 0., 8.], [0., 0., 1.]);
    let loose = &check_joints(&loose, Some(&loose_collider), 19)[0];
    assert!(!loose.attached, "{loose:?}");
    assert!(crate::joints::snap_target(&hinge, &hinge_collider, 0)
        .is_some_and(|(pivot, axis)| axis == [0., 0., 1.] && (pivot[0] - 10.).abs() < 1e-6));
    let unmeshed = check_joints(&model, None, 5);
    assert_eq!(unmeshed[0].note, "needs link meshes");
}

#[test]
fn moving_a_pivot_keeps_the_part_where_it_is() {
    let (model, _) = peg_robot([10., 3., 0.], [1., 0., 0.]);
    let before = link_boxes(&model, &forward(&model, [0.; 3], &[0.]))[1].center;
    let mut edits = RobotEdits::default();
    edits.joint_origins_mm.insert("twist".into(), [10., 0., 0.]);
    edits.joint_axes.insert("twist".into(), [2., 0., 0.]);
    let edited = apply_edits_moving(&model, &edits).expect("edit");
    assert_eq!(edited.moved, vec![(1, [0., -3., 0.])]);
    assert_eq!(edited.model.joints[0].origin_mm, [10., 0., 0.]);
    let after = link_boxes(&edited.model, &forward(&edited.model, [0.; 3], &[0.]))[1].center;
    for (a, b) in before.iter().zip(after) {
        assert!((a - b).abs() < 1e-12, "{before:?} vs {after:?}");
    }
}
