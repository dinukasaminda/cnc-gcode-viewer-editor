//! Booleans against analytic volumes, including flush and diagonal contacts.
use super::*;
use crate::primitives::shape_mesh;
use dpo_core::BodyShape;
use std::f64::consts::PI;

fn moved(mut mesh: Mesh, by: P3) -> Mesh {
    for p in &mut mesh.vertices_mm {
        *p = std::array::from_fn(|i| p[i] + by[i]);
    }
    mesh
}

/// Axis-aligned box from `lo` to `hi`.
fn cuboid(lo: P3, hi: P3) -> Mesh {
    let size = std::array::from_fn(|i| hi[i] - lo[i]);
    let centre = std::array::from_fn(|i| (hi[i] + lo[i]) / 2.);
    moved(
        shape_mesh(&BodyShape::Box { size_mm: size }).expect("box"),
        centre,
    )
}

fn cube() -> Mesh {
    cuboid([0.; 3], [20.; 3])
}

fn solid(mesh: &Mesh) -> (f64, usize) {
    let report = crate::inspect(mesh).expect("report");
    assert_eq!(report.boundary_edges, 0, "open edges");
    assert_eq!(report.non_manifold_edges, 0, "non-manifold edges");
    assert_eq!(report.inconsistent_winding_edges, 0, "winding");
    assert_eq!(report.degenerate_triangles, 0, "degenerate faces");
    (signed_volume(mesh), report.components.len())
}

fn run(a: &Mesh, b: &Mesh, op: Operation) -> Mesh {
    let outcome = boolean(a, b, op, || false).expect("boolean");
    assert_eq!(outcome.nudge_mm, 0., "exact placements need no nudge");
    outcome.mesh
}

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-6 * expected.abs().max(1.),
        "{actual} != {expected}"
    );
}

fn polygon_area(radius: f64, n: usize) -> f64 {
    0.5 * n as f64 * radius * radius * (2. * PI / n as f64).sin()
}

#[test]
fn drilling_a_through_hole_removes_the_prism() {
    let drill = moved(
        shape_mesh(&BodyShape::Cylinder {
            diameter_mm: 8.,
            height_mm: 30.,
        })
        .expect("drill"),
        [10., 10., 10.],
    );
    let (volume, parts) = solid(&run(&cube(), &drill, Operation::Difference));
    close(
        volume,
        8000. - polygon_area(4., crate::primitives::circle_segments(8.)) * 20.,
    );
    assert_eq!(parts, 1);
}

#[test]
fn flush_and_diagonal_contacts_stay_watertight() {
    // Pocket flush with the top; its corners sit on the cap fan's diagonals.
    let pocket = cuboid([5., 5., 10.], [15., 15., 20.]);
    close(
        solid(&run(&cube(), &pocket, Operation::Difference)).0,
        7000.,
    );
    // A square through cut along the same diagonals.
    let slot = cuboid([5., 5., -5.], [15., 15., 25.]);
    close(solid(&run(&cube(), &slot, Operation::Difference)).0, 6000.);
    // An overlapping box sharing four faces' planes.
    let wing = cuboid([10., 0., 0.], [30., 20., 20.]);
    let (volume, parts) = solid(&run(&cube(), &wing, Operation::Union));
    close(volume, 12000.);
    assert_eq!(parts, 1);
    // A boss resting exactly on the top face merges into one part.
    let boss = cuboid([5., 5., 20.], [15., 15., 25.]);
    let (volume, parts) = solid(&run(&cube(), &boss, Operation::Union));
    close(volume, 8500.);
    assert_eq!(parts, 1);
    // A cutter touching from outside removes nothing.
    let beside = cuboid([20., 0., 0.], [30., 20., 20.]);
    close(
        solid(&run(&cube(), &beside, Operation::Difference)).0,
        8000.,
    );
}

#[test]
fn rotated_round_and_hollow_bodies_match_analytic_volumes() {
    let mut turned = shape_mesh(&BodyShape::Box {
        size_mm: [6., 6., 30.],
    })
    .expect("box");
    let r = crate::primitives::rotation_matrix([0., 0., 30.]);
    for p in &mut turned.vertices_mm {
        let q = *p;
        *p = std::array::from_fn(|i| {
            (0..3).map(|k| r[i][k] * q[k]).sum::<f64>() + [10., 10., 10.][i]
        });
    }
    close(
        solid(&run(&cube(), &turned, Operation::Difference)).0,
        8000. - 36. * 20.,
    );

    let ball = shape_mesh(&BodyShape::Sphere { diameter_mm: 10. }).expect("sphere");
    let ball_volume = solid(&ball).0;
    let corner = moved(ball, [20., 20., 20.]);
    close(
        solid(&run(&cube(), &corner, Operation::Difference)).0,
        8000. - ball_volume / 8.,
    );

    let pipe = moved(
        shape_mesh(&BodyShape::HollowCylinder {
            outer_diameter_mm: 10.,
            inner_diameter_mm: 6.,
            height_mm: 20.,
        })
        .expect("tube"),
        [10., 10., 25.],
    );
    let ring = polygon_area(5., 32) - polygon_area(3., 32);
    let (volume, parts) = solid(&run(&cube(), &pipe, Operation::Union));
    close(volume, 8000. + 15. * ring);
    assert_eq!(parts, 1);

    let frame = moved(
        shape_mesh(&BodyShape::HollowBox {
            size_mm: [12., 12., 30.],
            wall_mm: 2.,
        })
        .expect("hollow box"),
        [10., 10., 10.],
    );
    close(
        solid(&run(&cube(), &frame, Operation::Difference)).0,
        8000. - 20. * (144. - 64.),
    );
}

#[test]
fn disjoint_contained_and_total_cuts() {
    let far = cuboid([40., 0., 0.], [50., 10., 10.]);
    let (volume, parts) = solid(&run(&cube(), &far, Operation::Union));
    close(volume, 9000.);
    assert_eq!(parts, 2);
    let unchanged = run(&cube(), &far, Operation::Difference);
    assert_eq!(unchanged.triangles, cube().triangles);
    assert_eq!(unchanged.vertices_mm, cube().vertices_mm);

    let void = cuboid([5., 5., 5.], [15., 15., 15.]);
    let (volume, parts) = solid(&run(&cube(), &void, Operation::Difference));
    close(volume, 7000.);
    assert_eq!(parts, 2, "outer skin and inner cavity");
    let (volume, _) = solid(&run(&cube(), &void, Operation::Union));
    close(volume, 8000.);

    let everything = cuboid([-1.; 3], [21.; 3]);
    assert!(boolean(&cube(), &everything, Operation::Difference, || false).is_err());
    let mut open = cube();
    open.triangles.pop();
    open.objects[0].triangle_count -= 1;
    assert!(boolean(&open, &void, Operation::Union, || false).is_err());
    assert_eq!(
        boolean(&cube(), &void, Operation::Union, || true).err(),
        Some(BooleanError::Cancelled)
    );
}

/// Deterministic xorshift generator for placement fuzzing.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    /// A value in [lo, hi) snapped to `step` to provoke exact contacts.
    fn snapped(&mut self, lo: f64, hi: f64, step: f64) -> f64 {
        ((lo + (hi - lo) * self.next()) / step).round() * step
    }
}

fn random_body(rng: &mut Rng) -> Mesh {
    let shape = match (rng.next() * 5.) as usize {
        0 => BodyShape::Box {
            size_mm: [
                rng.snapped(2., 14., 1.),
                rng.snapped(2., 14., 1.),
                rng.snapped(2., 30., 1.),
            ],
        },
        1 => BodyShape::Cylinder {
            diameter_mm: rng.snapped(2., 14., 1.),
            height_mm: rng.snapped(2., 30., 1.),
        },
        2 => BodyShape::Sphere {
            diameter_mm: rng.snapped(2., 14., 1.),
        },
        3 => BodyShape::HollowBox {
            size_mm: [
                rng.snapped(6., 14., 1.),
                rng.snapped(6., 14., 1.),
                rng.snapped(2., 30., 1.),
            ],
            wall_mm: 1.,
        },
        _ => BodyShape::HollowCylinder {
            outer_diameter_mm: rng.snapped(6., 14., 1.),
            inner_diameter_mm: 3.,
            height_mm: rng.snapped(2., 30., 1.),
        },
    };
    let mut mesh = shape_mesh(&shape).expect("shape");
    let rotation = if rng.next() < 0.5 {
        [0.; 3]
    } else {
        [
            rng.snapped(0., 360., 15.),
            rng.snapped(0., 360., 15.),
            rng.snapped(0., 360., 15.),
        ]
    };
    let r = crate::primitives::rotation_matrix(rotation);
    let centre = [
        rng.snapped(-2., 22., 0.5),
        rng.snapped(-2., 22., 0.5),
        rng.snapped(-2., 22., 0.5),
    ];
    for p in &mut mesh.vertices_mm {
        let q = *p;
        *p = std::array::from_fn(|i| (0..3).map(|k| r[i][k] * q[k]).sum::<f64>() + centre[i]);
    }
    mesh
}

/// The base solid: the cube, a sphere or a tube, all within 0–20 mm.
fn random_model(rng: &mut Rng) -> Mesh {
    match (rng.next() * 3.) as usize {
        0 => cube(),
        1 => moved(
            shape_mesh(&BodyShape::Sphere { diameter_mm: 20. }).expect("sphere"),
            [10.; 3],
        ),
        _ => moved(
            shape_mesh(&BodyShape::HollowCylinder {
                outer_diameter_mm: 20.,
                inner_diameter_mm: 10.,
                height_mm: 20.,
            })
            .expect("tube"),
            [10.; 3],
        ),
    }
}

/// Set DPO_BOOLEAN_FUZZ=<cases> for a longer local run.
#[test]
fn random_snapped_placements_conserve_volume_or_refuse() {
    let cases = std::env::var("DPO_BOOLEAN_FUZZ")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60);
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let (mut solved, mut refused, mut nudges) = (0, 0, 0);
    for case in 0..cases {
        let model = random_model(&mut rng);
        let body = random_body(&mut rng);
        let union = boolean(&model, &body, Operation::Union, || false);
        let difference = boolean(&model, &body, Operation::Difference, || false);
        match (union, difference) {
            (Ok(union), Ok(difference)) => {
                let nudged = union.nudge_mm > 0. || difference.nudge_mm > 0.;
                nudges += usize::from(nudged);
                let (u, _) = solid(&union.mesh);
                let (d, _) = solid(&difference.mesh);
                let b = signed_volume(&body);
                // A nudge of at most 1e-5 of the size moves the body slightly.
                let tolerance = if nudged { 1e-3 } else { 1e-6 };
                assert!(
                    (u - (b + d)).abs() < tolerance * u.max(1.),
                    "case {case}: union {u} != body {b} + difference {d}"
                );
                solved += 1;
            }
            (union, difference) => {
                eprintln!("case {case}: {:?} / {:?}", union.err(), difference.err());
                refused += 1;
            }
        }
    }
    eprintln!("solved {solved}, refused {refused}, nudged {nudges}");
    assert_eq!(refused, 0, "every snapped placement is solved");
}
