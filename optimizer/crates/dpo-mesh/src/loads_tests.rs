//! Analytic cantilever statics: a 100 × 10 × 10 mm bar fixed at x = 0.
use super::*;
use dpo_core::Load;

fn bar() -> Mesh {
    let (x, y, z) = (100., 10., 10.);
    let vertices = vec![
        [0., 0., 0.],
        [x, 0., 0.],
        [x, y, 0.],
        [0., y, 0.],
        [0., 0., z],
        [x, 0., z],
        [x, y, z],
        [0., y, z],
    ];
    let triangles = vec![
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    Mesh::single_object(vertices, triangles)
}

/// Faces whose unit normal matches `normal`.
fn set(mesh: &Mesh, name: &str, normal: [f64; 3]) -> FaceSet {
    let faces: Vec<u32> = (0..mesh.triangles.len() as u32)
        .filter(|f| {
            let n = face(mesh, *f).unit_normal;
            (0..3).all(|i| (n[i] - normal[i]).abs() < 1e-12)
        })
        .collect();
    assert_eq!(faces.len(), 2, "{name}");
    FaceSet {
        name: name.into(),
        geometry_sha256: crate::geometry_sha256(mesh),
        triangle_count: mesh.triangles.len() as u32,
        faces,
    }
}

fn sets(mesh: &Mesh) -> Vec<FaceSet> {
    vec![
        set(mesh, "Wall", [-1., 0., 0.]),
        set(mesh, "Tip", [1., 0., 0.]),
        set(mesh, "Top", [0., 0., 1.]),
    ]
}

fn case(loads: Vec<Load>) -> LoadCase {
    LoadCase {
        fixed: vec!["Wall".into()],
        loads,
        ..LoadCase::new("Case")
    }
}

fn close(a: [f64; 3], b: [f64; 3]) {
    assert!((0..3).all(|i| (a[i] - b[i]).abs() < 1e-9), "{a:?} != {b:?}");
}

#[test]
fn tip_mass_on_a_cantilever_gives_weight_and_m_g_l_moment() {
    let mesh = bar();
    let result = resultants(
        &mesh,
        &sets(&mesh),
        &case(vec![Load {
            face_set: "Tip".into(),
            applied: LoadKind::Mass { kilograms: 2. },
        }]),
    )
    .expect("resultants");
    let weight = 2. * STANDARD_GRAVITY;
    assert!((result.support_area_mm2 - 100.).abs() < 1e-12);
    close(result.support_centroid_mm, [0., 5., 5.]);
    close(result.applied[0].centroid_mm, [100., 5., 5.]);
    close(result.total_force_n, [0., 0., -weight]);
    close(result.reaction_force_n, [0., 0., weight]);
    // The wall resists the tip weight's moment m·g·L about +Y: −(r × F).
    close(result.reaction_moment_n_m, [0., -weight * 0.1, 0.]);
}

#[test]
fn pressure_and_axial_force_follow_normals_and_lines_of_action() {
    let mesh = bar();
    let result = resultants(
        &mesh,
        &sets(&mesh),
        &case(vec![
            Load {
                face_set: "Top".into(),
                applied: LoadKind::Pressure { kilopascals: 10. },
            },
            Load {
                face_set: "Tip".into(),
                applied: LoadKind::Force {
                    newtons: [5., 0., 0.],
                },
            },
        ]),
    )
    .expect("resultants");
    // 10 kPa over 1000 mm² pushes down 10 N at x = 50 mm, z = 10 mm.
    close(result.applied[0].force_n, [0., 0., -10.]);
    close(result.applied[1].force_n, [5., 0., 0.]);
    close(result.reaction_force_n, [-5., 0., 10.]);
    // Pressure arm (50, 0, 5) × (0, 0, −10) = (0, 500, 0) N·mm; the axial tip
    // force passes through the support centroid.
    close(result.reaction_moment_n_m, [0., -0.5, 0.]);
    let sideways = LoadCase {
        gravity: [0., -3., 0.],
        ..case(vec![Load {
            face_set: "Tip".into(),
            applied: LoadKind::Mass { kilograms: 1. },
        }])
    };
    let turned = resultants(&mesh, &sets(&mesh), &sideways).expect("sideways");
    close(turned.reaction_force_n, [0., STANDARD_GRAVITY, 0.]);
}

#[test]
fn stale_sets_and_invalid_cases_are_rejected() {
    let mesh = bar();
    let mut stale = sets(&mesh);
    stale[0].geometry_sha256 = "0".repeat(64);
    let good = case(vec![Load {
        face_set: "Tip".into(),
        applied: LoadKind::Mass { kilograms: 1. },
    }]);
    assert!(resultants(&mesh, &stale, &good).is_err());
    let missing = case(vec![Load {
        face_set: "Handle".into(),
        applied: LoadKind::Mass { kilograms: 1. },
    }]);
    assert!(resultants(&mesh, &sets(&mesh), &missing).is_err());
    assert!(resultants(&mesh, &sets(&mesh), &case(vec![])).is_err());
}
