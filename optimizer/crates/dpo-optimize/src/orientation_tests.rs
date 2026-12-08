//! Manual orientation maths, bed placement and face-set rebinding.
use super::*;

fn ledge() -> Mesh {
    dpo_io::import_bytes(
        include_bytes!("../../../tests/fixtures/synthetic/overhang_ledge.obj"),
        dpo_core::MeshFormat::Obj,
        dpo_core::LengthUnit::Millimetres,
        dpo_io::ImportLimits::default(),
    )
    .expect("ledge fixture")
}

fn apply(r: &[[f64; 3]; 3], p: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| (0..3).map(|k| r[i][k] * p[k]).sum())
}

#[test]
fn quarter_turns_are_exact_and_compose_back_to_identity() {
    let identity = ManualOrientation::default();
    assert!(identity.is_identity());
    let turned = identity.turned(0, 90.);
    assert_eq!(turned.rotation_deg, [90., 0., 0.]);
    assert_eq!(
        apply(&turned.matrix(), [0., 1., 0.]),
        [0., 0., 1.],
        "exact, no rounding noise"
    );
    let back = turned.turned(0, -90.);
    assert!(back.is_identity(), "{back:?}");
    let full = ManualOrientation {
        rotation_deg: [360., -720., 0.],
    };
    assert!(full.is_identity());
    assert_eq!(
        ManualOrientation {
            rotation_deg: [190., -180., 540.]
        }
        .normalized()
        .rotation_deg,
        [-170., 180., 180.]
    );
    for bad in [f64::NAN, f64::INFINITY, 1e6] {
        assert!(ManualOrientation {
            rotation_deg: [bad, 0., 0.]
        }
        .validate()
        .is_err());
    }
}

#[test]
fn world_axis_turns_accumulate_like_the_viewport_buttons() {
    // Turning about Z after X must rotate about the world Z axis, not the turned one.
    let o = ManualOrientation::default().turned(0, 90.).turned(2, 90.);
    let expected = apply(
        &ManualOrientation {
            rotation_deg: [0., 0., 90.],
        }
        .matrix(),
        apply(
            &ManualOrientation {
                rotation_deg: [90., 0., 0.],
            }
            .matrix(),
            [0., 1., 0.],
        ),
    );
    let actual = apply(&o.matrix(), [0., 1., 0.]);
    for i in 0..3 {
        assert!((actual[i] - expected[i]).abs() < 1e-9);
    }
    let odd = ManualOrientation::default().turned(1, 30.).turned(0, 45.);
    let again = ManualOrientation {
        rotation_deg: odd.rotation_deg,
    };
    for p in [[1., 0., 0.], [0., 2., 3.]] {
        let (a, b) = (apply(&odd.matrix(), p), apply(&again.matrix(), p));
        assert!(
            (0..3).all(|i| (a[i] - b[i]).abs() < 1e-8),
            "Euler round trip"
        );
    }
}

#[test]
fn lay_flat_sends_any_face_normal_straight_down() {
    for normal in [
        [0., 0., -1.],
        [0., 0., 1.],
        [1., 0., 0.],
        [0., -1., 0.],
        [0.3, -0.4, 0.866],
        [-0.2, 0.9, -0.1],
    ] {
        let o = ManualOrientation::lay_flat(normal).expect("valid normal");
        let length = normal.iter().map(|v| v * v).sum::<f64>().sqrt();
        let down = apply(&o.matrix(), normal.map(|v| v / length));
        assert!(
            (down[2] + 1.).abs() < 1e-8 && down[0].abs() < 1e-8 && down[1].abs() < 1e-8,
            "{normal:?} -> {down:?}"
        );
    }
    assert!(ManualOrientation::lay_flat([0.; 3]).is_err());
}

#[test]
fn oriented_copies_rest_on_the_bed_keep_shape_and_leave_the_source_alone() {
    let source = ledge();
    let before = source.vertices_mm.clone();
    let orientation = ManualOrientation {
        rotation_deg: [90., 0., 30.],
    };
    let oriented = orient(&source, orientation).expect("rigid orientation");
    assert_eq!(source.vertices_mm, before);
    assert_eq!(oriented.mesh.triangles, source.triangles);
    let minimum = oriented
        .mesh
        .vertices_mm
        .iter()
        .fold([f64::INFINITY; 3], |m, p| {
            std::array::from_fn(|i| m[i].min(p[i]))
        });
    assert!(minimum.iter().all(|v| v.abs() < 1e-9), "{minimum:?}");
    let report = dpo_mesh::inspect(&oriented.mesh).expect("valid oriented mesh");
    assert!((report.surface_area_mm2 - 2600.).abs() < 1e-6);
    assert!((report.volume_mm3.expect("closed") - 6000.).abs() < 1e-6);
    for (s, o) in source.vertices_mm.iter().zip(&oriented.mesh.vertices_mm) {
        let mapped = oriented.point(*s);
        assert!((0..3).all(|i| (mapped[i] - o[i]).abs() < 1e-12));
    }
    let flat = orient(&source, ManualOrientation::default().turned(1, 90.)).expect("quarter turn");
    assert!(
        flat.mesh
            .vertices_mm
            .iter()
            .flatten()
            .all(|v| v.fract() == 0.),
        "integer fixture stays exact"
    );
}

#[test]
fn face_sets_rebind_for_validation_and_recorded_projects_still_match() {
    let source = ledge();
    let project = Project {
        schema_version: dpo_core::SCHEMA_VERSION,
        name: "ledge".into(),
        source: dpo_core::SourceAsset {
            original_name: "ledge.obj".into(),
            sha256: "a".repeat(64),
            byte_length: 1,
            format: dpo_core::MeshFormat::Obj,
            input_units: dpo_core::LengthUnit::Millimetres,
        },
        regions: vec![],
        face_sets: vec![dpo_core::FaceSet {
            name: "Mount".into(),
            geometry_sha256: crate::geometry_sha256(&source),
            triangle_count: source.triangles.len() as u32,
            faces: vec![0, 3],
        }],
    };
    let oriented = orient(
        &source,
        ManualOrientation {
            rotation_deg: [0., 90., 0.],
        },
    )
    .expect("orient");
    let frame = frame_project(&project, &source, &oriented.mesh).expect("rebound");
    let hash = crate::geometry_sha256(&oriented.mesh);
    dpo_mesh::validate_face_sets(&oriented.mesh, &frame.face_sets)
        .expect("validates on oriented copy");
    assert!(dpo_mesh::validate_face_sets(&oriented.mesh, &project.face_sets).is_err());
    assert!(matches_frame(&frame, &project, &hash));
    let mut edited = project.clone();
    edited.face_sets[0].faces = vec![1];
    assert!(
        !matches_frame(&frame, &edited, &hash),
        "annotation edits are noticed"
    );
    assert!(
        !matches_frame(&project, &project, &hash),
        "unrebound copies are not engine projects"
    );
    let mut stale = project;
    stale.face_sets[0].geometry_sha256 = "0".repeat(64);
    assert!(frame_project(&stale, &source, &oriented.mesh).is_err());
}
