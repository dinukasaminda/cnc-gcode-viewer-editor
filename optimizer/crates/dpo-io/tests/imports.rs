use dpo_core::{LengthUnit, MeshFormat};
use dpo_io::{import_bytes, ImportLimits};
use dpo_mesh::{inspect, Mesh};

const CUBE: &[u8] = include_bytes!("../../../tests/fixtures/synthetic/cube_20mm.obj");

#[test]
fn synthetic_fixture_matches_recorded_hash_and_invariants() {
    let manifest: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/synthetic/manifest.json"
    ))
    .unwrap();
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/synthetic");
    for fixture in manifest["fixtures"].as_array().unwrap() {
        let bytes = std::fs::read(root.join(fixture["path"].as_str().unwrap())).unwrap();
        assert_eq!(dpo_io::sha256(&bytes), fixture["sha256"]);
        let mesh = import_bytes(
            &bytes,
            if fixture["path"].as_str().unwrap().ends_with(".3mf") {
                MeshFormat::ThreeMf
            } else {
                MeshFormat::Obj
            },
            LengthUnit::Millimetres,
            ImportLimits::default(),
        )
        .unwrap();
        let report = inspect(&mesh).unwrap();
        let expected = &fixture["expected"];
        assert_eq!(
            report.vertex_count,
            expected["vertices"].as_u64().unwrap() as usize
        );
        assert_eq!(
            report.triangle_count,
            expected["triangles"].as_u64().unwrap() as usize
        );
        assert_eq!(
            report.components.len(),
            expected["components"].as_u64().unwrap() as usize
        );
        assert_eq!(
            serde_json::to_value(report.dimensions_mm).unwrap(),
            expected["dimensions_mm"]
        );
        assert_eq!(
            report.boundary_edges,
            expected["boundary_edges"].as_u64().unwrap() as usize
        );
        assert!(
            (report.volume_mm3.unwrap() - expected["volume_mm3"].as_f64().unwrap()).abs() < 1e-9
        );
        assert!(
            (report.surface_area_mm2 - expected["surface_area_mm2"].as_f64().unwrap()).abs() < 1e-9
        );
    }
}

fn cube() -> Mesh {
    import_bytes(
        CUBE,
        MeshFormat::Obj,
        LengthUnit::Millimetres,
        ImportLimits::default(),
    )
    .unwrap()
}

fn binary_stl(mesh: &Mesh) -> Vec<u8> {
    let mut bytes = vec![0; 80];
    // Regression: binary STL headers are allowed to start with "solid".
    bytes[..5].copy_from_slice(b"solid");
    bytes.extend_from_slice(&(mesh.triangles.len() as u32).to_le_bytes());
    for triangle in &mesh.triangles {
        bytes.extend_from_slice(&[0; 12]);
        for vertex in triangle.map(|i| mesh.vertices_mm[i]) {
            for coordinate in vertex {
                bytes.extend_from_slice(&(coordinate as f32).to_le_bytes());
            }
        }
        bytes.extend_from_slice(&[0; 2]);
    }
    bytes
}

fn ascii_stl(mesh: &Mesh) -> Vec<u8> {
    let mut text = String::from("solid cube\n");
    for triangle in &mesh.triangles {
        text.push_str("facet normal 0 0 0\nouter loop\n");
        for [x, y, z] in triangle.map(|i| mesh.vertices_mm[i]) {
            text.push_str(&format!("vertex {x} {y} {z}\n"));
        }
        text.push_str("endloop\nendfacet\n");
    }
    text.push_str("endsolid cube\n");
    text.into_bytes()
}

#[test]
fn st01_u01_cube_obj_ascii_and_binary_stl() {
    let mesh = cube();
    for (bytes, format) in [
        (CUBE.to_vec(), MeshFormat::Obj),
        (binary_stl(&mesh), MeshFormat::Stl),
        (ascii_stl(&mesh), MeshFormat::Stl),
    ] {
        let mesh = import_bytes(
            &bytes,
            format,
            LengthUnit::Millimetres,
            ImportLimits::default(),
        )
        .unwrap();
        let report = inspect(&mesh).unwrap();
        assert_eq!(report.vertex_count, 8);
        assert_eq!(report.triangle_count, 12);
        assert_eq!(report.dimensions_mm, [20.; 3]);
        assert_eq!(report.surface_area_mm2, 2400.);
        assert!((report.volume_mm3.unwrap() - 8000.).abs() < 1e-9);
        assert_eq!(report.components.len(), 1);
        assert_eq!(report.boundary_edges, 0);
        assert_eq!(report.inconsistent_winding_edges, 0);
    }
}

#[test]
fn explicit_units_scale_geometry() {
    let mesh = import_bytes(
        CUBE,
        MeshFormat::Obj,
        LengthUnit::Inches,
        ImportLimits::default(),
    )
    .unwrap();
    let report = inspect(&mesh).unwrap();
    assert_eq!(report.dimensions_mm, [508.; 3]);
    assert!((report.volume_mm3.unwrap() / (8000. * 25.4_f64.powi(3)) - 1.).abs() < 1e-12);
}

#[test]
fn obj_names_negative_indices_and_exact_duplicate_vertices() {
    let bytes = b"v 0 0 0\nv 1 0 0\nv 0 1 0\no first\nf -3 -2 -1\nv -0 0 0\no second\nf 4/1/1 2/2/1 3/3/1\n";
    let mesh = import_bytes(
        bytes,
        MeshFormat::Obj,
        LengthUnit::Millimetres,
        ImportLimits::default(),
    )
    .unwrap();
    assert_eq!(mesh.vertices_mm.len(), 3);
    assert_eq!(
        mesh.objects
            .iter()
            .map(|o| o.name.as_str())
            .collect::<Vec<_>>(),
        ["first", "second"]
    );
    assert_eq!(inspect(&mesh).unwrap().duplicate_triangles, 1);
}

#[test]
fn obj_rejects_bad_indices_non_finite_and_unsupported_polygons() {
    for suffix in [
        "f 0 2 3",
        "f 1 2 4",
        "f -4 -2 -1",
        "f 1 2",
        "f 1 2 3 1",
        "v NaN 0 0",
        "v inf 0 0",
        "v 0 0 0 2",
        "curv 1 2",
    ] {
        let input = format!("v 0 0 0\nv 1 0 0\nv 0 1 0\n{suffix}\n");
        assert!(
            import_bytes(
                input.as_bytes(),
                MeshFormat::Obj,
                LengthUnit::Millimetres,
                ImportLimits::default()
            )
            .is_err(),
            "{suffix}"
        );
    }
}

#[test]
fn st01_u08_truncated_binary_and_ascii_fail_safely() {
    for bytes in [binary_stl(&cube()), ascii_stl(&cube())] {
        for end in 0..bytes.len() {
            // Trailing whitespace and the optional ASCII solid name can be shortened legally.
            if bytes.starts_with(b"solid cube\n") && end >= bytes.len() - 6 {
                continue;
            }
            assert!(
                import_bytes(
                    &bytes[..end],
                    MeshFormat::Stl,
                    LengthUnit::Millimetres,
                    ImportLimits::default()
                )
                .is_err(),
                "unexpected accepted prefix {end}"
            );
        }
    }
}

#[test]
fn st01_u08_limits_apply_before_excessive_allocations() {
    for limits in [
        ImportLimits {
            max_bytes: 1,
            ..ImportLimits::default()
        },
        ImportLimits {
            max_vertices: 7,
            ..ImportLimits::default()
        },
        ImportLimits {
            max_triangles: 11,
            ..ImportLimits::default()
        },
        ImportLimits {
            max_objects: 0,
            ..ImportLimits::default()
        },
    ] {
        for (bytes, format) in [
            (CUBE.to_vec(), MeshFormat::Obj),
            (binary_stl(&cube()), MeshFormat::Stl),
        ] {
            assert!(import_bytes(&bytes, format, LengthUnit::Millimetres, limits).is_err());
        }
    }
    let mut huge_count = vec![0; 84];
    huge_count[80..84].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(import_bytes(
        &huge_count,
        MeshFormat::Stl,
        LengthUnit::Millimetres,
        ImportLimits::default()
    )
    .is_err());
}

#[test]
fn deterministic_malformed_corpus_never_panics() {
    let mut seed = 42u64;
    for len in 0..512 {
        let bytes = (0..len)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                seed as u8
            })
            .collect::<Vec<_>>();
        for format in [MeshFormat::Stl, MeshFormat::Obj] {
            assert!(import_bytes(
                &bytes,
                format,
                LengthUnit::Millimetres,
                ImportLimits::default()
            )
            .is_err());
        }
    }
}
