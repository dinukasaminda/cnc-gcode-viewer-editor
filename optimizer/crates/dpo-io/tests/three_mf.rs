use dpo_core::{LengthUnit, MeshFormat};
use dpo_io::{
    create_project, import_bytes, import_file_with_units, load_project, sha256, ImportLimits,
};
use dpo_mesh::{inspect, Mesh};
use std::io::{Cursor, Read, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

const FIXTURE: &[u8] = include_bytes!("../../../tests/fixtures/synthetic/cube_20mm.3mf");
const MODEL: &str = "3D/3dmodel.model";
fn parts() -> Vec<(String, Vec<u8>)> {
    let mut zip = ZipArchive::new(Cursor::new(FIXTURE)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut f = zip.by_index(i).unwrap();
            let name = f.name().unwrap().into_owned();
            let mut bytes = Vec::new();
            f.read_to_end(&mut bytes).unwrap();
            (name, bytes)
        })
        .collect()
}
fn pack(parts: Vec<(String, Vec<u8>)>, method: CompressionMethod) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in parts {
        zip.start_file(
            name,
            SimpleFileOptions::default().compression_method(method),
        )
        .unwrap();
        zip.write_all(&bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
fn changed(part: &str, edit: impl FnOnce(String) -> String) -> Vec<u8> {
    let mut parts = parts();
    let (_, bytes) = parts.iter_mut().find(|(name, _)| name == part).unwrap();
    *bytes = edit(String::from_utf8(bytes.clone()).unwrap()).into_bytes();
    pack(parts, CompressionMethod::Deflated)
}
fn parse(bytes: &[u8]) -> Mesh {
    import_bytes(
        bytes,
        MeshFormat::ThreeMf,
        LengthUnit::Millimetres,
        ImportLimits::default(),
    )
    .unwrap()
}
#[track_caller]
fn rejects(bytes: &[u8]) {
    assert!(import_bytes(
        bytes,
        MeshFormat::ThreeMf,
        LengthUnit::Millimetres,
        ImportLimits::default()
    )
    .is_err());
}

#[test]
fn stored_and_deflated_packages_have_analytic_geometry() {
    for bytes in [FIXTURE.to_vec(), pack(parts(), CompressionMethod::Deflated)] {
        let mesh = parse(&bytes);
        let report = inspect(&mesh).unwrap();
        assert_eq!(report.dimensions_mm, [20.; 3]);
        assert!((report.volume_mm3.unwrap() - 8000.).abs() < 1e-8);
        assert_eq!(report.surface_area_mm2, 2400.);
        assert_eq!(report.triangle_count, 12);
        assert_eq!(mesh.objects[0].name, "Synthetic cube");
    }
    let default_unit = changed(MODEL, |s| s.replace(" unit=\"millimeter\"", ""));
    assert!((inspect(&parse(&default_unit)).unwrap().volume_mm3.unwrap() - 8000.).abs() < 1e-8);
    let alternate_path = parts()
        .into_iter()
        .map(|(name, bytes)| {
            (
                if name == MODEL {
                    "Geometry/cube.model".into()
                } else {
                    name
                },
                String::from_utf8(bytes)
                    .unwrap()
                    .replace(MODEL, "Geometry/cube.model")
                    .into_bytes(),
            )
        })
        .collect();
    assert!(
        (inspect(&parse(&pack(alternate_path, CompressionMethod::Stored)))
            .unwrap()
            .volume_mm3
            .unwrap()
            - 8000.)
            .abs()
            < 1e-8
    );
}

#[test]
fn all_embedded_units_and_source_project_roundtrip() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("cube.3MF");
    for (name, unit) in [
        ("micron", LengthUnit::Microns),
        ("millimeter", LengthUnit::Millimetres),
        ("centimeter", LengthUnit::Centimetres),
        ("inch", LengthUnit::Inches),
        ("foot", LengthUnit::Feet),
        ("meter", LengthUnit::Metres),
    ] {
        let bytes = changed(MODEL, |s| s.replace("millimeter", name));
        std::fs::write(&path, &bytes).unwrap();
        let imported = import_file_with_units(&path, None, ImportLimits::default()).unwrap();
        assert_eq!(imported.source().input_units, unit);
        assert_eq!(imported.source().sha256, sha256(&bytes));
        let report = inspect(&imported.mesh).unwrap();
        for d in report.dimensions_mm {
            assert!((d - 20. * unit.to_mm()).abs() < 1e-9);
        }
        let project_path = temp.path().join(format!("{name}.dpo"));
        create_project(&project_path, name, &imported, vec![]).unwrap();
        let (project, mesh) = load_project(&project_path, ImportLimits::default()).unwrap();
        assert_eq!(project.source.input_units, unit);
        assert_eq!(mesh.vertices_mm, imported.mesh.vertices_mm);
        assert_eq!(mesh.triangles, imported.mesh.triangles);
        assert_eq!(
            std::fs::read(project_path.join("source.bin")).unwrap(),
            bytes
        );
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        if unit != LengthUnit::Millimetres {
            assert!(import_file_with_units(
                &path,
                Some(LengthUnit::Millimetres),
                ImportLimits::default()
            )
            .is_err());
        }
    }
    let obj = temp.path().join("cube.obj");
    std::fs::write(
        &obj,
        include_bytes!("../../../tests/fixtures/synthetic/cube_20mm.obj"),
    )
    .unwrap();
    assert!(import_file_with_units(&obj, None, ImportLimits::default()).is_err());
}

#[test]
fn nested_components_apply_row_vector_transforms_and_reflections() {
    let bytes = changed(MODEL, |s| {
        s.replace("</resources>", "<object id=\"2\"><components><component objectid=\"1\" transform=\"1 0 0 0 1 0 0 0 1 30 0 0\"/></components></object><object id=\"3\"><components><component objectid=\"2\" transform=\"0 1 0 -1 0 0 0 0 1 0 0 0\"/></components></object></resources>").replace("<item objectid=\"1\"/>", "<item objectid=\"3\" transform=\"-2 0 0 0 2 0 0 0 2 100 0 0\"/>")
    });
    let report = inspect(&parse(&bytes)).unwrap();
    assert_eq!(report.bounds_mm.min, [100., 60., 0.]);
    assert_eq!(report.bounds_mm.max, [140., 100., 40.]);
    assert!((report.volume_mm3.unwrap() - 64000.).abs() < 1e-8);
    assert_eq!(report.inconsistent_winding_edges, 0);
}

#[test]
fn build_instances_remain_separate_and_non_printable_items_are_excluded() {
    let bytes = changed(MODEL, |s| {
        s.replace("<item objectid=\"1\"/>", "<item objectid=\"1\"/><item objectid=\"1\" transform=\"1 0 0 0 1 0 0 0 1 30 0 0\"/><item objectid=\"1\" printable=\"false\" transform=\"1 0 0 0 1 0 0 0 1 500 0 0\"/>")
    });
    let mesh = parse(&bytes);
    let report = inspect(&mesh).unwrap();
    assert_eq!(mesh.objects.len(), 2);
    assert_eq!(report.components.len(), 2);
    assert_eq!(report.dimensions_mm, [50., 20., 20.]);
    assert!((report.volume_mm3.unwrap() - 16000.).abs() < 1e-8);
    let overlapping = changed(MODEL, |s| {
        s.replace(
            "<item objectid=\"1\"/>",
            "<item objectid=\"1\"/><item objectid=\"1\"/>",
        )
    });
    assert_eq!(parse(&overlapping).vertices_mm.len(), 16);
}

#[test]
fn unsupported_extensions_properties_and_malformed_geometry_fail_closed() {
    for (from, to) in [
        ("unit=\"millimeter\"", "unit=\"yard\""),
        ("unit=\"millimeter\"", "requiredextensions=\"p\" xmlns:p=\"urn:production\""),
        ("unit=\"millimeter\"", "recommendedextensions=\"p\" xmlns:p=\"urn:production\""),
        ("<mesh>", "<mesh xmlns:p=\"urn:test\" p:mode=\"edit\">"),
        ("<mesh>", "<mesh><p:mesh xmlns:p=\"urn:test\"/>"),
        ("name=\"Synthetic cube\"", "type=\"support\""),
        ("v1=\"0\"", "v1=\"900\""),
        ("x=\"0\"", "x=\"NaN\""),
        ("x=\"0\"", "x=\"1000000001\""),
        ("v1=\"0\"", "v1=\"-1\""),
        ("<item objectid=\"1\"/>", "<item objectid=\"2\"/>"),
        ("<item objectid=\"1\"/>", "<item objectid=\"1\" printable=\"maybe\"/>"),
        ("<item objectid=\"1\"/>", "<item objectid=\"1\" printable=\"false\"/>"),
        ("<item objectid=\"1\"/>", "<item objectid=\"1\" transform=\"0 0 0 0 0 0 0 0 0 0 0 0\"/>"),
        ("<item objectid=\"1\"/>", "<item objectid=\"1\" transform=\"1 0 0 0 1 0 0 0 1 1e309 0 0\"/>"),
        ("<item objectid=\"1\"/>", "<item objectid=\"1\" transform=\"1 0 0\"/>"),
        ("<resources>", "<resources><object id=\"2\"><components><component objectid=\"1\"/></components></object>"),
        ("</resources>", "<object id=\"2\"><components><component objectid=\"2\"/></components></object></resources>"),
        ("</resources>", "<object id=\"1\"><components><component objectid=\"1\"/></components></object></resources>"),
        ("</model>", "<build/></model>"),
        ("<vertices>", "<vertices>unexpected text"),
        ("http://schemas.microsoft.com/3dmanufacturing/core/2015/02", "urn:wrong"),
    ] {
        let bytes = changed(MODEL, |s| { assert!(s.contains(from), "{from}"); s.replace(from, to) });
        assert!(import_bytes(&bytes, MeshFormat::ThreeMf, LengthUnit::Millimetres, ImportLimits::default()).is_err(), "accepted {to}");
    }
}

#[test]
fn archive_paths_relationships_and_content_types_are_checked() {
    for name in [
        "../evil",
        "/evil",
        "C:/evil",
        "3D/../evil",
        "3D\\evil",
        "3D/%2e%2e/evil",
        "3D//evil",
        "3d/3dmodel.model",
        "3D/ leading-space.model",
    ] {
        let mut entries = parts();
        entries.push((name.into(), b"ignored".to_vec()));
        rejects(&pack(entries, CompressionMethod::Stored));
    }
    // Unreferenced parts are indexed but never read, including slicer pictures with spaces.
    for name in [
        "3D/other.model",
        "3D/_rels/3dmodel.model.rels",
        "Auxiliaries/Model Pictures/photo 1.webp",
        "Metadata/プレート.png",
    ] {
        let mut entries = parts();
        entries.push((name.into(), b"ignored".to_vec()));
        assert_eq!(
            parse(&pack(entries, CompressionMethod::Stored))
                .triangles
                .len(),
            12,
            "{name}"
        );
    }
    for (from, to) in [
        (
            "Target=\"/3D/3dmodel.model\"",
            "Target=\"https://example.com/model\" TargetMode=\"External\"",
        ),
        ("/3D/3dmodel.model", "/../model"),
        ("/3D/3dmodel.model", "/missing.model"),
        ("/3D/3dmodel.model", "/3D/%33dmodel.model"),
    ] {
        rejects(&changed("_rels/.rels", |s| s.replace(from, to)));
    }
    rejects(&changed("[Content_Types].xml", |s| {
        s.replace(
            "application/vnd.ms-package.3dmanufacturing-3dmodel+xml",
            "text/plain",
        )
    }));
    rejects(&changed("_rels/.rels", |s| {
        s.replace("</Relationships>", "<Relationship Id=\"another\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\" Target=\"/3D/3dmodel.model\"/></Relationships>")
    }));
}

#[test]
fn dtd_entities_xml_depth_and_corrupt_zip_fail() {
    for prefix in [
        "<!DOCTYPE model>",
        "<!DOCTYPE model SYSTEM 'file:///etc/passwd'>",
        "<!DOCTYPE model [<!ENTITY x SYSTEM 'https://example.com'>]>",
    ] {
        rejects(&changed(MODEL, |s| format!("{prefix}{s}")));
    }
    rejects(&changed(MODEL, |s| {
        s.replace(
            "<resources>",
            &format!(
                "<resources>{}{}",
                "<nest>".repeat(100),
                "</nest>".repeat(100)
            ),
        )
    }));
    rejects(&changed(MODEL, |s| {
        s.replace("Synthetic cube", "&unknown;")
    }));
    for end in 0..FIXTURE.len() {
        rejects(&FIXTURE[..end]);
    }
    let mut corrupt = FIXTURE.to_vec();
    let position = corrupt.windows(5).position(|w| w == b"Types").unwrap();
    corrupt[position] ^= 1;
    rejects(&corrupt);
    let mut bad_count = FIXTURE.to_vec();
    let len = bad_count.len();
    bad_count[len - 12..len - 10].copy_from_slice(&1025u16.to_le_bytes());
    rejects(&bad_count);
    let mut bad_count = FIXTURE.to_vec();
    let len = bad_count.len();
    bad_count[len - 14..len - 10].copy_from_slice(&[1, 0, 1, 0]);
    rejects(&bad_count);
}

#[test]
fn limits_apply_to_expanded_bytes_resources_and_instance_geometry() {
    let mut entries = parts();
    entries.push(("Metadata/padding.txt".into(), vec![b'a'; 100_000]));
    let compressed = pack(entries, CompressionMethod::Deflated);
    assert!(compressed.len() < 4096);
    let limit = ImportLimits {
        max_bytes: 4096,
        ..Default::default()
    };
    // Unused parts are never expanded, so their size cannot exhaust the budget...
    let small = ImportLimits {
        max_bytes: 4096,
        ..Default::default()
    };
    import_bytes(
        &compressed,
        MeshFormat::ThreeMf,
        LengthUnit::Millimetres,
        small,
    )
    .expect("padding part is not decompressed");
    // ...but parts that are read still are bounded, so a compressed model bomb fails.
    let bomb = changed(MODEL, |s| {
        s.replace(
            "<resources>",
            &format!("<!--{}--><resources>", "a".repeat(100_000)),
        )
    });
    assert!(bomb.len() < 4096);
    assert!(import_bytes(&bomb, MeshFormat::ThreeMf, LengthUnit::Millimetres, limit).is_err());
    for limits in [
        ImportLimits {
            max_vertices: 7,
            ..Default::default()
        },
        ImportLimits {
            max_triangles: 11,
            ..Default::default()
        },
        ImportLimits {
            max_objects: 0,
            ..Default::default()
        },
    ] {
        assert!(import_bytes(
            FIXTURE,
            MeshFormat::ThreeMf,
            LengthUnit::Millimetres,
            limits
        )
        .is_err());
    }
    let expanded = changed(MODEL, |s| {
        s.replace(
            "<item objectid=\"1\"/>",
            "<item objectid=\"1\"/><item objectid=\"1\"/>",
        )
    });
    for limits in [
        ImportLimits {
            max_vertices: 8,
            ..Default::default()
        },
        ImportLimits {
            max_triangles: 12,
            ..Default::default()
        },
        ImportLimits {
            max_objects: 1,
            ..Default::default()
        },
    ] {
        assert!(import_bytes(
            &expanded,
            MeshFormat::ThreeMf,
            LengthUnit::Millimetres,
            limits
        )
        .is_err());
    }
    // Compact acyclic resources can expand exponentially; visits are independently bounded.
    let expanded = changed(MODEL, |s| {
        let mut objects = String::new();
        for id in 2..20 {
            objects.push_str(&format!("<object id=\"{id}\"><components><component objectid=\"{}\"/><component objectid=\"{}\"/></components></object>", id-1, id-1));
        }
        s.replace("</resources>", &(objects + "</resources>"))
            .replace("<item objectid=\"1\"/>", "<item objectid=\"19\"/>")
    });
    let limits = ImportLimits {
        max_objects: 40,
        ..Default::default()
    };
    let err = import_bytes(
        &expanded,
        MeshFormat::ThreeMf,
        LengthUnit::Millimetres,
        limits,
    )
    .unwrap_err()
    .to_string();
    assert!(err.contains("expanded instances"), "{err}");
}

#[test]
fn crc_encryption_symlinks_duplicate_names_and_entry_count_are_rejected() {
    let mut bytes = FIXTURE.to_vec();
    let pos = bytes
        .windows(14)
        .position(|w| w == b"Synthetic cube")
        .unwrap();
    bytes[pos] ^= 1; // Content remains valid XML but CRC no longer matches.
    rejects(&bytes);
    let central = FIXTURE.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    let mut bytes = FIXTURE.to_vec();
    bytes[6] |= 1;
    bytes[central + 8] |= 1;
    rejects(&bytes);
    let mut bytes = FIXTURE.to_vec();
    bytes[central + 38..central + 42].copy_from_slice(&(0o120777u32 << 16).to_le_bytes());
    rejects(&bytes);
    let mut bytes = FIXTURE.to_vec();
    bytes[central + 20..central + 24].copy_from_slice(&u32::MAX.to_le_bytes());
    rejects(&bytes);
    let mut entries = parts();
    // Equal-length name replacement produces an actual duplicate (writers reject duplicate names).
    entries.push(("3D/otherxx.model".into(), b"duplicate".to_vec()));
    let mut bytes = pack(entries, CompressionMethod::Stored);
    let positions: Vec<_> = bytes
        .windows(16)
        .enumerate()
        .filter_map(|(i, w)| (w == b"3D/otherxx.model").then_some(i))
        .collect();
    assert_eq!(positions.len(), 2);
    for p in positions {
        bytes[p..p + 16].copy_from_slice(MODEL.as_bytes());
    }
    rejects(&bytes);
    let mut entries = parts();
    for i in 0..1022 {
        entries.push((format!("Metadata/{i}.txt"), vec![]));
    }
    rejects(&pack(entries, CompressionMethod::Stored));
}
