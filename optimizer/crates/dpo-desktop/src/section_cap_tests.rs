use super::*;
use crate::section;
use dpo_mesh::Mesh;

fn outline(points: &[[f64; 2]]) -> Vec<[[f64; 2]; 2]> {
    (0..points.len())
        .map(|i| [points[i], points[(i + 1) % points.len()]])
        .collect()
}

fn rectangle(min: f64, max: f64) -> Vec<[[f64; 2]; 2]> {
    outline(&[[min, min], [max, min], [max, max], [min, max]])
}

fn fill(edges: &[[[f64; 2]; 2]]) -> Result<Vec<Triangle>, &'static str> {
    tessellate(
        edges,
        &mut Budget {
            remaining: MAX_WORK,
            cancelled: &mut || false,
        },
    )
    .map(|profile| profile.triangles)
}

fn area(triangles: &[Triangle]) -> f64 {
    triangles
        .iter()
        .map(|[a, b, c]| ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.)
        .sum()
}

fn covers(triangles: &[Triangle], point: [f64; 2]) -> bool {
    triangles.iter().any(|triangle| {
        let signs: [f64; 3] = std::array::from_fn(|i| {
            let a = triangle[i];
            let b = triangle[(i + 1) % 3];
            (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0])
        });
        signs.iter().all(|s| *s > 1e-9) || signs.iter().all(|s| *s < -1e-9)
    })
}

#[test]
fn fills_concavity_without_filling_the_notch() {
    let edges = outline(&[[0., 0.], [4., 0.], [4., 1.], [1., 1.], [1., 4.], [0., 4.]]);
    let triangles = fill(&edges).expect("simple concave outline");
    assert!((area(&triangles) - 7.).abs() < 1e-9);
    assert!(!covers(&triangles, [2.2, 2.3]));
    assert!(covers(&triangles, [0.2, 2.3]));
    let reversed: Vec<_> = edges.iter().rev().map(|[a, b]| [*b, *a]).collect();
    assert!((area(&fill(&reversed).expect("winding independent")) - 7.).abs() < 1e-9);
}

#[test]
fn nested_holes_islands_and_disconnected_regions_keep_even_odd_interiors() {
    let mut edges = rectangle(0., 10.);
    edges.extend(rectangle(2., 8.));
    edges.extend(rectangle(4., 6.));
    edges.extend(rectangle(12., 14.));
    let triangles = fill(&edges).expect("nested and disjoint profiles");
    assert!((area(&triangles) - 72.).abs() < 1e-9);
    assert!(!covers(&triangles, [3.1, 3.3]));
    assert!(covers(&triangles, [4.2, 5.3]));
    assert!(covers(&triangles, [12.2, 13.3]));
    assert!(!covers(&triangles, [11., 11.3]));
}

#[test]
fn open_crossing_touching_duplicate_and_collapsed_profiles_are_not_filled() {
    let mut open = rectangle(0., 10.);
    open.pop();
    let crossing = outline(&[[0., 0.], [4., 4.], [0., 4.], [4., 0.]]);
    let mut touching = rectangle(0., 4.);
    touching.extend(rectangle(4., 8.));
    let mut duplicate = rectangle(0., 10.);
    duplicate.push(duplicate[0]);
    let collapsed = rectangle(0., GRID_MM / 10.);
    let mut overlap = rectangle(0., 4.);
    overlap.extend(outline(&[[1., 0.], [3., 0.], [3., -2.], [1., -2.]]));
    for edges in [open, crossing, touching, duplicate, collapsed, overlap] {
        assert!(fill(&edges).is_err());
    }
    assert!(fill(&[[[f64::NAN, 0.], [1., 1.]]]).is_err());
}

#[test]
fn limits_and_cancellation_abort_without_partial_fill() {
    assert!(fill(&vec![[[0., 0.], [1., 1.]]; MAX_SEGMENTS + 1]).is_err());
    let mut budget = Budget {
        remaining: 1,
        cancelled: &mut || false,
    };
    assert_eq!(
        tessellate(&rectangle(0., 10.), &mut budget).err(),
        Some("Profile exceeds the fill work limit")
    );
    let points: Vec<_> = (0..256)
        .map(|i| {
            let angle = i as f64 * std::f64::consts::TAU / 256.;
            [angle.cos() * 10., angle.sin() * 10.]
        })
        .collect();
    let mut checks = 0;
    let mut cancelled = || {
        checks += 1;
        checks == 3
    };
    let mut budget = Budget {
        remaining: MAX_WORK,
        cancelled: &mut cancelled,
    };
    assert_eq!(
        tessellate(&outline(&points), &mut budget).err(),
        Some("Section cancelled")
    );
    assert_eq!(checks, 3);
}

fn cube() -> Mesh {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/synthetic/cube_20mm.obj");
    dpo_io::import_file(
        &path,
        dpo_core::LengthUnit::Millimetres,
        dpo_io::ImportLimits::default(),
    )
    .expect("cube fixture")
    .mesh
}

#[test]
fn hollow_model_intersection_preserves_the_bore_in_the_rendered_cap() {
    let ring = [
        [0., 0.],
        [20., 0.],
        [20., 20.],
        [0., 20.],
        [6., 6.],
        [14., 6.],
        [14., 14.],
        [6., 14.],
    ];
    let vertices: Vec<_> = [0., 20.]
        .into_iter()
        .flat_map(|z| ring.map(|[x, y]| [x, y, z]))
        .collect();
    let mut faces = Vec::new();
    for i in 0..4 {
        let j = (i + 1) % 4;
        faces.extend([
            [i, j, j + 8],
            [i, j + 8, i + 8],
            [i + 4, i + 12, j + 12],
            [i + 4, j + 12, j + 4],
            [i + 8, j + 8, j + 12],
            [i + 8, j + 12, i + 12],
            [i, j + 4, j],
            [i, i + 4, j + 4],
        ]);
    }
    let mesh = Mesh::single_object(vertices, faces);
    let section = section::intersect(&mesh, 2, 0.5, "hollow tube".into()).expect("tube section");
    let Cap::Filled {
        vertices,
        measurements,
    } = section.cap
    else {
        panic!("closed ring needs a fill");
    };
    assert!((measurements.area_mm2 - 336.).abs() < 1e-7);
    assert!((measurements.boundary_length_mm - 112.).abs() < 1e-7);
    assert!(measurements
        .centroid_mm
        .iter()
        .all(|c| (c - 10.).abs() < 1e-9));
    let triangles: Vec<Triangle> = vertices
        .chunks_exact(3)
        .map(|chunk| std::array::from_fn(|i| [chunk[i][0] as f64, chunk[i][1] as f64]))
        .collect();
    assert!((area(&triangles) - 3.36).abs() < 1e-6);
    assert!(!covers(&triangles, [0.1, 0.2]), "bore remains empty");
    assert!(covers(&triangles, [0.72, 0.23]), "wall is filled");
}

#[test]
fn cube_caps_match_normalized_section_planes_and_never_change_source_geometry() {
    let mesh = cube();
    let before = dpo_mesh::geometry_sha256(&mesh);
    for axis in 0..3 {
        for fraction in [0.25, 0.5, 0.75] {
            let section =
                section::intersect(&mesh, axis, fraction, "cube".into()).expect("cube section");
            let Cap::Filled {
                vertices,
                measurements,
            } = section.cap
            else {
                panic!("closed cube needs a fill");
            };
            assert!((measurements.area_mm2 - 400.).abs() < 1e-7);
            assert!((measurements.boundary_length_mm - 80.).abs() < 1e-7);
            assert!(measurements
                .centroid_mm
                .iter()
                .all(|c| (c - 10.).abs() < 1e-9));
            assert!(!vertices.is_empty());
            for vertex in vertices.iter() {
                assert!((vertex[axis] as f64 - (fraction * 2. - 1.)).abs() < 1e-6);
                assert!(vertex[..3].iter().all(|c| c.abs() <= 1.));
            }
            let axes = section::plane_axes(axis);
            let triangles: Vec<_> = vertices
                .chunks_exact(3)
                .map(|chunk| {
                    std::array::from_fn(|i| [chunk[i][axes[0]] as f64, chunk[i][axes[1]] as f64])
                })
                .collect();
            assert!((area(&triangles) - 4.).abs() < 1e-6);
        }
        for fraction in [0., 1.] {
            let section =
                section::intersect(&mesh, axis, fraction, "boundary".into()).expect("boundary");
            assert!(
                matches!(section.cap, Cap::Unavailable(_)),
                "coplanar faces must not receive guessed fills"
            );
        }
    }
    assert_eq!(dpo_mesh::geometry_sha256(&mesh), before);
}

#[test]
fn profile_measurements_account_for_concavity_offset_holes_and_disconnected_islands() {
    let concave = outline(&[[0., 0.], [4., 0.], [4., 1.], [1., 1.], [1., 4.], [0., 4.]]);
    let mut offset_hole = rectangle(0., 10.);
    offset_hole.extend(rectangle(2., 4.));
    let mut islands = rectangle(0., 2.);
    islands.extend(rectangle(4., 8.));
    for (edges, area, perimeter, centroid) in [
        (concave, 7., 16., 19. / 14.),
        (offset_hole, 96., 48., 61. / 12.),
        (islands, 20., 24., 5.),
    ] {
        let profile = tessellate(
            &edges,
            &mut Budget {
                remaining: MAX_WORK,
                cancelled: &mut || false,
            },
        )
        .expect("valid closed profile");
        let measurements =
            section_metrics::measure(&profile.triangles, profile.boundary_length_mm, &mut || {
                false
            })
            .expect("measurements");
        assert!((measurements.area_mm2 - area).abs() < 1e-9);
        assert!((measurements.boundary_length_mm - perimeter).abs() < 1e-9);
        assert!(measurements
            .centroid_mm
            .iter()
            .all(|c| (c - centroid).abs() < 1e-9));
    }
}
