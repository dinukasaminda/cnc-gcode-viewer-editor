//! Primitive bodies are closed, outward-wound and match analytic volumes.
use super::*;
use dpo_core::BodyOperation;

fn closed_volume(mesh: &Mesh) -> f64 {
    let report = crate::inspect(mesh).expect("report");
    assert_eq!(report.boundary_edges, 0);
    assert_eq!(report.non_manifold_edges, 0);
    assert_eq!(report.inconsistent_winding_edges, 0);
    assert_eq!(report.degenerate_triangles, 0);
    report.volume_mm3.expect("closed, outward volume")
}

/// Area of a regular n-gon inscribed in a circle of `radius`.
fn polygon_area(radius: f64, n: usize) -> f64 {
    0.5 * n as f64 * radius * radius * (2. * PI / n as f64).sin()
}

#[test]
fn every_shape_is_a_closed_outward_solid_with_its_analytic_volume() {
    let cases = [
        (
            BodyShape::Box {
                size_mm: [10., 20., 30.],
            },
            6000.,
        ),
        (
            BodyShape::HollowBox {
                size_mm: [10., 20., 30.],
                wall_mm: 2.,
            },
            (200. - 6. * 16.) * 30.,
        ),
        (
            BodyShape::Cylinder {
                diameter_mm: 10.,
                height_mm: 4.,
            },
            polygon_area(5., circle_segments(10.)) * 4.,
        ),
        (
            BodyShape::HollowCylinder {
                outer_diameter_mm: 10.,
                inner_diameter_mm: 6.,
                height_mm: 4.,
            },
            (polygon_area(5., 32) - polygon_area(3., 32)) * 4.,
        ),
    ];
    for (shape, volume) in cases {
        let mesh = shape_mesh(&shape).expect("shape");
        let measured = closed_volume(&mesh);
        assert!(
            (measured - volume).abs() < 1e-9 * volume,
            "{shape:?}: {measured} vs {volume}"
        );
    }
    let ball = shape_mesh(&BodyShape::Sphere { diameter_mm: 20. }).expect("sphere");
    let volume = closed_volume(&ball);
    let exact = 4. / 3. * PI * 1000.;
    assert!(volume < exact && volume > 0.97 * exact, "{volume}");
    assert_eq!(circle_segments(10.), 32);
    assert_eq!(circle_segments(1.), 24);
    assert_eq!(circle_segments(1000.), 96);
}

#[test]
fn placement_rotates_about_the_centre_then_moves_it() {
    let feature = BodyFeature {
        name: "Peg".into(),
        shape: BodyShape::Box {
            size_mm: [2., 4., 10.],
        },
        operation: BodyOperation::Add,
        center_mm: [5., 6., 7.],
        rotation_deg: [90., 0., 0.],
    };
    let mesh = body_mesh(&feature).expect("body");
    let report = crate::inspect(&mesh).expect("report");
    // Turning 90° about X lays the 10 mm height along Y.
    assert_eq!(report.bounds_mm.min, [4., 1., 5.]);
    assert_eq!(report.bounds_mm.max, [6., 11., 9.]);
    assert_eq!(mesh.objects[0].name, "Peg");
    assert!((closed_volume(&mesh) - 80.).abs() < 1e-9);
    let mut bad = feature;
    bad.shape = BodyShape::Sphere { diameter_mm: 0. };
    assert!(body_mesh(&bad).is_err());
}
