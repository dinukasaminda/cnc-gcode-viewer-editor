//! Writing a geometry-only 3MF package in a chosen model unit.
//!
//! Each mesh object becomes a 3MF object with its own vertex list and a build
//! item with no transform, so coordinates stay in the source frame. Millimetre
//! coordinates are divided by the unit's size and written as shortest
//! round-trip decimals; for millimetre files untouched values are unchanged.
use super::*;
use std::fmt::Write as _;
use std::io::Write as _;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>
"#;
const RELATIONSHIPS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>
"#;

fn unit_name(unit: LengthUnit) -> &'static str {
    match unit {
        LengthUnit::Microns => "micron",
        LengthUnit::Millimetres => "millimeter",
        LengthUnit::Centimetres => "centimeter",
        LengthUnit::Inches => "inch",
        LengthUnit::Feet => "foot",
        LengthUnit::Metres => "meter",
    }
}

fn escape(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '&' => "&amp;".to_owned(),
            '<' => "&lt;".to_owned(),
            '>' => "&gt;".to_owned(),
            '"' => "&quot;".to_owned(),
            '\'' => "&apos;".to_owned(),
            other => other.to_string(),
        })
        .collect()
}

/// The 3D model part for `mesh` in `unit`.
pub(crate) fn model_xml(mesh: &Mesh, unit: LengthUnit, title: &str) -> Result<String> {
    mesh.validate()?;
    let scale = unit.to_mm();
    let mut xml = String::with_capacity(64 * mesh.triangles.len() + 1024);
    let unit = unit_name(unit);
    let _ = write!(
        xml,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="{unit}" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <metadata name="Title">{}</metadata>
 <metadata name="Application">Dhorix Print Optimizer</metadata>
 <resources>
"#,
        escape(title)
    );
    let mut remap = vec![usize::MAX; mesh.vertices_mm.len()];
    for (index, object) in mesh.objects.iter().enumerate() {
        let triangles =
            &mesh.triangles[object.first_triangle..object.first_triangle + object.triangle_count];
        let mut used: Vec<usize> = triangles.iter().flatten().copied().collect();
        used.sort_unstable();
        used.dedup();
        for (local, global) in used.iter().enumerate() {
            remap[*global] = local;
        }
        let _ = write!(
            xml,
            "  <object id=\"{}\" type=\"model\" name=\"{}\">\n   <mesh>\n    <vertices>\n",
            index + 1,
            escape(&object.name)
        );
        for global in &used {
            let [x, y, z] = mesh.vertices_mm[*global].map(|v| v / scale);
            let _ = writeln!(xml, "     <vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>");
        }
        xml.push_str("    </vertices>\n    <triangles>\n");
        for t in triangles {
            let [a, b, c] = t.map(|v| remap[v]);
            let _ = writeln!(xml, "     <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>");
        }
        xml.push_str("    </triangles>\n   </mesh>\n  </object>\n");
    }
    xml.push_str(" </resources>\n <build>\n");
    for index in 0..mesh.objects.len() {
        let _ = writeln!(xml, "  <item objectid=\"{}\"/>", index + 1);
    }
    xml.push_str(" </build>\n</model>\n");
    Ok(xml)
}

/// Writes a new 3MF file (never replacing one) and returns its hash and size.
pub fn write_3mf_new(
    path: &Path,
    mesh: &Mesh,
    unit: LengthUnit,
    title: &str,
) -> Result<ExportedMesh> {
    let model = model_xml(mesh, unit, title)?;
    let zip_error = |e: zip::result::ZipError| Error::Io(std::io::Error::other(e.to_string()));
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, body) in [
        ("[Content_Types].xml", CONTENT_TYPES),
        ("_rels/.rels", RELATIONSHIPS),
        ("3D/3dmodel.model", model.as_str()),
    ] {
        zip.start_file(name, options).map_err(zip_error)?;
        zip.write_all(body.as_bytes())?;
    }
    let bytes = zip.finish().map_err(zip_error)?.into_inner();
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    Ok(ExportedMesh {
        sha256: sha256(&bytes),
        byte_length: bytes.len() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_objects() -> Mesh {
        let tetra = |dx: f64| {
            vec![
                [dx, 0., 0.],
                [dx + 25.4, 0., 0.],
                [dx, 25.4, 0.],
                [dx, 0., 12.7],
            ]
        };
        let mut vertices = tetra(0.);
        vertices.extend(tetra(50.8));
        let faces = |o: usize| {
            vec![
                [o, o + 2, o + 1],
                [o, o + 1, o + 3],
                [o + 1, o + 2, o + 3],
                [o, o + 3, o + 2],
            ]
        };
        let mut triangles = faces(0);
        triangles.extend(faces(4));
        Mesh {
            vertices_mm: vertices,
            triangles,
            objects: vec![
                ObjectGroup {
                    name: "Left & <one>".into(),
                    first_triangle: 0,
                    triangle_count: 4,
                },
                ObjectGroup {
                    name: "Right".into(),
                    first_triangle: 4,
                    triangle_count: 4,
                },
            ],
        }
    }

    #[test]
    fn packages_reimport_with_the_same_unit_objects_and_geometry() {
        let temp = tempfile::tempdir().expect("temp");
        for unit in [LengthUnit::Millimetres, LengthUnit::Inches] {
            let path = temp.path().join(format!("{unit:?}.3mf"));
            let mesh = two_objects();
            let written = write_3mf_new(&path, &mesh, unit, "Bracket \"v2\"").expect("write");
            let bytes = std::fs::read(&path).expect("read");
            assert_eq!(written.sha256, sha256(&bytes));
            let imported =
                import_file_with_units(&path, None, ImportLimits::default()).expect("reimport");
            assert_eq!(imported.source().input_units, unit, "unit preserved");
            assert_eq!(imported.mesh.objects.len(), 2);
            assert_eq!(imported.mesh.objects[0].name, "Left & <one>");
            for (a, b) in imported.mesh.vertices_mm.iter().zip(&mesh.vertices_mm) {
                for i in 0..3 {
                    assert!((a[i] - b[i]).abs() < 1e-9, "{a:?} vs {b:?}");
                }
            }
            assert_eq!(imported.mesh.triangles, mesh.triangles);
            assert!(
                write_3mf_new(&path, &mesh, unit, "again").is_err(),
                "never replaces"
            );
        }
        let xml = model_xml(&two_objects(), LengthUnit::Inches, "t").expect("xml");
        assert!(xml.contains(r#"unit="inch""#));
        assert!(
            xml.contains(r#"<vertex x="1" y="0" z="0"/>"#),
            "25.4 mm is 1 inch"
        );
    }
}
