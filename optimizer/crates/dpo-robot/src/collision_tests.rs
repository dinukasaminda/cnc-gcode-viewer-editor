//! Triangle and mesh intersection checks.
use crate::collision::{triangles_intersect, Collider, LinkGeometry};
use crate::kinematics::{axis_angle, Frame, IDENTITY, V3};

fn cube(half: f64) -> (Vec<V3>, Vec<[usize; 3]>) {
    let v: Vec<V3> = (0..8)
        .map(|k| [k & 1, (k >> 1) & 1, (k >> 2) & 1].map(|b| if b == 1 { half } else { -half }))
        .collect();
    let faces = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let t = faces
        .iter()
        .flat_map(|f| [[f[0], f[1], f[2]], [f[0], f[2], f[3]]])
        .collect();
    (v, t)
}

fn at(origin: V3) -> Frame {
    Frame {
        rotation: IDENTITY,
        origin,
    }
}

#[test]
fn triangle_pairs_cross_separate_touch_and_overlap_in_plane() {
    let a = [[0., 0., 0.], [10., 0., 0.], [0., 10., 0.]];
    let crossing = [[2., 2., -5.], [2., 2., 5.], [8., 1., 0.]];
    let above = [[2., 2., 1.], [8., 2., 1.], [2., 8., 1.]];
    let coplanar = [[1., 1., 0.], [6., 1., 0.], [1., 6., 0.]];
    let coplanar_apart = [[20., 20., 0.], [30., 20., 0.], [20., 30., 0.]];
    let touching_edge = [[10., 0., 0.], [0., 10., 0.], [10., 10., 0.]];
    assert!(triangles_intersect(&a, &crossing));
    assert!(!triangles_intersect(&a, &above));
    assert!(triangles_intersect(&a, &coplanar));
    assert!(!triangles_intersect(&a, &coplanar_apart));
    assert!(triangles_intersect(&a, &touching_edge));
}

#[test]
fn posed_meshes_intersect_only_when_their_surfaces_meet() {
    let (v, t) = cube(10.);
    let geometry = LinkGeometry::new(&v, &t);
    assert_eq!(geometry.triangle_count(), 12);
    let collider = Collider::new(vec![Some(geometry.clone()), Some(geometry), None]);
    assert!(collider.covers(2) && !collider.covers(3));
    let origin = at([0.; 3]);
    assert_eq!(
        collider.intersect(0, &origin, 1, &at([15., 0., 0.])),
        Some(true)
    );
    assert_eq!(
        collider.intersect(0, &origin, 1, &at([25., 0., 0.])),
        Some(false)
    );
    // A cube turned 45° about Z reaches 14.1 mm from its centre.
    let turned = Frame {
        rotation: axis_angle([0., 0., 1.], 45.),
        origin: [23., 0., 0.],
    };
    assert_eq!(collider.intersect(0, &origin, 1, &turned), Some(true));
    let turned_apart = Frame {
        origin: [25., 0., 0.],
        ..turned
    };
    assert_eq!(
        collider.intersect(0, &origin, 1, &turned_apart),
        Some(false)
    );
    assert_eq!(collider.intersect(0, &origin, 2, &origin), None);
}
