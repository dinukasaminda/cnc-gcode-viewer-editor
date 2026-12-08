//! Real-world 3MF layouts: ZIP64 packages (Fusion 360), Production-extension
//! multi-part models and vendor annotations (Bambu Studio / Orca), with the
//! constructs that must still fail.
use dpo_core::{LengthUnit, MeshFormat};
use dpo_io::{import_bytes, ImportLimits};
use dpo_mesh::Mesh;

const CORE: &str = "http://schemas.microsoft.com/3dmanufacturing/core/2015/02";
const PRODUCTION: &str = "http://schemas.microsoft.com/3dmanufacturing/production/2015/06";
const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
 <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
 <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
 <Default Extension="png" ContentType="image/png"/>
</Types>"#;

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// Stored entries written the way Fusion 360 does: ZIP64 extra fields on every
/// entry, all-ones sizes/offsets, a ZIP64 end record and locator.
fn zip64(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, data) in entries {
        let offset = out.len() as u64;
        let crc = crc32(data);
        let mut extra = vec![1, 0, 16, 0];
        extra.extend((data.len() as u64).to_le_bytes());
        extra.extend((data.len() as u64).to_le_bytes());
        out.extend(b"PK\x03\x04");
        out.extend([45, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        out.extend(crc.to_le_bytes());
        out.extend(u32::MAX.to_le_bytes());
        out.extend(u32::MAX.to_le_bytes());
        out.extend((name.len() as u16).to_le_bytes());
        out.extend((extra.len() as u16).to_le_bytes());
        out.extend(name.as_bytes());
        out.extend(&extra);
        out.extend(data);
        let mut wide = vec![1, 0, 24, 0];
        wide.extend((data.len() as u64).to_le_bytes());
        wide.extend((data.len() as u64).to_le_bytes());
        wide.extend(offset.to_le_bytes());
        central.extend(b"PK\x01\x02");
        central.extend([45, 0, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        central.extend(crc.to_le_bytes());
        central.extend(u32::MAX.to_le_bytes());
        central.extend(u32::MAX.to_le_bytes());
        central.extend((name.len() as u16).to_le_bytes());
        central.extend((wide.len() as u16).to_le_bytes());
        // Comment length, disk start, internal and external attributes.
        central.extend([0; 10]);
        central.extend(u32::MAX.to_le_bytes());
        central.extend(name.as_bytes());
        central.extend(&wide);
    }
    let (cd_offset, cd_size, count) =
        (out.len() as u64, central.len() as u64, entries.len() as u64);
    out.extend(&central);
    let record = out.len() as u64;
    out.extend(b"PK\x06\x06");
    out.extend(44_u64.to_le_bytes());
    out.extend([45, 0, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(cd_size.to_le_bytes());
    out.extend(cd_offset.to_le_bytes());
    out.extend(b"PK\x06\x07");
    out.extend(0_u32.to_le_bytes());
    out.extend(record.to_le_bytes());
    out.extend(1_u32.to_le_bytes());
    out.extend(b"PK\x05\x06");
    out.extend([0, 0, 0, 0]);
    out.extend((count as u16).to_le_bytes());
    out.extend((count as u16).to_le_bytes());
    out.extend((cd_size as u32).to_le_bytes());
    out.extend(u32::MAX.to_le_bytes());
    out.extend([0, 0]);
    out
}

fn cube_mesh(size: f64, extra: &str) -> String {
    let mut vertices = String::new();
    for bits in 0..8 {
        let c = |i: u32| if bits & (1 << i) == 0 { 0. } else { size };
        vertices += &format!("<vertex x=\"{}\" y=\"{}\" z=\"{}\"/>", c(0), c(1), c(2));
    }
    let quads = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let mut triangles = String::new();
    for [a, b, c, d] in quads {
        for [x, y, z] in [[a, b, c], [a, c, d]] {
            triangles += &format!("<triangle v1=\"{x}\" v2=\"{y}\" v3=\"{z}\"{extra}/>");
        }
    }
    format!("<mesh><vertices>{vertices}</vertices><triangles>{triangles}</triangles></mesh>")
}

fn root_rels(extra: &str) -> Vec<u8> {
    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
 <Relationship Target="/Metadata/plate_1.png" Id="rel-2" Type="http://schemas.bambulab.com/package/2021/cover-thumbnail-middle"/>{extra}
</Relationships>"#).into_bytes()
}

/// Fusion 360 style single-part model with colour groups and vendor annotations.
fn fusion_model() -> Vec<u8> {
    format!(
        r##"<?xml version="1.0" encoding="utf-8"?>
<model xmlns="{CORE}" unit="millimeter" xml:lang="en-US" xmlns:m="http://schemas.microsoft.com/3dmanufacturing/material/2015/02" xmlns:p="{PRODUCTION}">
 <metadata name="Title" type="QName" preserve="1">remote-shelf</metadata>
 <resources>
  <m:colorgroup id="2"><m:color color="#A0A0A0FF"/></m:colorgroup>
  <object id="1" name="Body1" type="model" p:UUID="d76ac732-ab83-4d16-b3c8-11ec15d13bbf" pid="2" pindex="0">{}</object>
 </resources>
 <build p:UUID="2a9a7a4e-0000-0000-0000-000000000000"><item objectid="1" p:UUID="11111111-0000-0000-0000-000000000000"/></build>
</model>"##,
        cube_mesh(20., " paint_color=\"4\"")
    )
    .into_bytes()
}

fn import(bytes: &[u8]) -> Result<Mesh, String> {
    import_bytes(
        bytes,
        MeshFormat::ThreeMf,
        LengthUnit::Millimetres,
        ImportLimits::default(),
    )
    .map_err(|e| e.to_string())
}

fn fusion_package() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("3D/3dmodel.model", fusion_model()),
        ("Metadata/thumbnail.png", vec![0; 64]),
        ("[Content_Types].xml", CONTENT_TYPES.as_bytes().to_vec()),
        ("_rels/.rels", root_rels("")),
    ]
}

#[test]
fn zip64_packages_with_colour_groups_and_vendor_annotations_import() {
    let mesh = import(&zip64(&fusion_package())).expect("Fusion-style ZIP64 package");
    assert_eq!(mesh.triangles.len(), 12);
    assert_eq!(mesh.objects[0].name, "Body1");
    let max = mesh
        .vertices_mm
        .iter()
        .map(|v| v[0])
        .fold(f64::MIN, f64::max);
    assert_eq!(max, 20.);
}

#[test]
fn inconsistent_zip64_records_are_rejected() {
    let good = zip64(&fusion_package());
    let locator = good.len() - 22 - 20;
    let eocd = good.len() - 22;
    // ZIP64 end record says a different entry count than the classic record.
    let mut bytes = good.clone();
    let record = u64::from_le_bytes(bytes[locator + 8..locator + 16].try_into().unwrap()) as usize;
    bytes[record + 24..record + 32].copy_from_slice(&3_u64.to_le_bytes());
    assert!(import(&bytes).is_err());
    // Locator pointing past the record.
    let mut bytes = good.clone();
    bytes[locator + 8..locator + 16].copy_from_slice(&((record + 4) as u64).to_le_bytes());
    assert!(import(&bytes).is_err());
    // Multi-disk locator.
    let mut bytes = good.clone();
    bytes[locator + 16..locator + 20].copy_from_slice(&2_u32.to_le_bytes());
    assert!(import(&bytes).is_err());
    // Classic count disagreeing with ZIP64 (not a sentinel).
    let mut bytes = good;
    bytes[eocd + 10..eocd + 12].copy_from_slice(&9_u16.to_le_bytes());
    assert!(import(&bytes).is_err());
}

/// Bambu Studio / Orca style: the root model references object parts via p:path.
fn production_package(root_extra: &str, object_part: String) -> Vec<(&'static str, Vec<u8>)> {
    let root = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="{CORE}" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021" xmlns:p="{PRODUCTION}" requiredextensions="p">
 <metadata name="Application">BambuStudio-02.08.02.61</metadata>
 <metadata name="BambuStudio:3mfVersion">1</metadata>
 <resources>
  <object id="2" p:UUID="00000001-61cb-4c03-9d28-80fed5dfa1dc" type="model">
   <components>
    <component p:path="/3D/Objects/object_1.model" objectid="1" transform="1 0 0 0 1 0 0 0 1 100 0 0"/>
    <component p:path="/3D/Objects/object_1.model" objectid="1" transform="1 0 0 0 1 0 0 0 1 0 50 0"/>
   </components>
  </object>{root_extra}
 </resources>
 <build p:UUID="2c7c17d8-22b5-4d84-8835-1976022ea369">
  <item objectid="2" p:UUID="00000002-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 0 0 0" printable="1"/>
 </build>
</model>"#
    );
    vec![
        ("[Content_Types].xml", CONTENT_TYPES.as_bytes().to_vec()),
        ("Metadata/plate_1.png", vec![0; 64]),
        ("3D/3dmodel.model", root.into_bytes()),
        (
            "3D/_rels/3dmodel.model.rels",
            br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/Objects/object_1.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#.to_vec(),
        ),
        ("3D/Objects/object_1.model", object_part.into_bytes()),
        ("Auxiliaries/Model Pictures/photo 1.webp", vec![1; 32]),
        ("_rels/.rels", root_rels("")),
    ]
}

fn object_part(unit: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="{unit}" xml:lang="en-US" xmlns="{CORE}" xmlns:p="{PRODUCTION}" requiredextensions="p">
 <metadata name="BambuStudio:3mfVersion">1</metadata>
 <resources>{body}</resources>
 <build/>
</model>"#
    )
}

fn cube_object() -> String {
    format!(
        r#"<object id="1" p:UUID="00010000-81cb-4c03-9d28-80fed5dfa1dc" type="model">{}</object>"#,
        cube_mesh(10., "")
    )
}

#[test]
fn production_extension_components_resolve_across_model_parts() {
    let package = production_package("", object_part("millimeter", &cube_object()));
    let mesh = import(&zip64(&package)).expect("Bambu-style multi-part package");
    assert_eq!(mesh.triangles.len(), 24, "two placed instances");
    assert_eq!(mesh.objects.len(), 2);
    let xs: Vec<f64> = mesh.vertices_mm.iter().map(|v| v[0]).collect();
    assert!(xs.contains(&110.) && xs.contains(&0.));
    let ys: Vec<f64> = mesh.vertices_mm.iter().map(|v| v[1]).collect();
    assert!(ys.contains(&60.));
}

#[test]
fn unsafe_or_ambiguous_production_structures_fail() {
    let nested = format!(
        r#"{}<object id="5" type="model"><components><component xmlns:p="{PRODUCTION}" p:path="/3D/Objects/other.model" objectid="1"/></components></object>"#,
        cube_object()
    );
    for (root_extra, part) in [
        ("", object_part("inch", &cube_object())),
        ("", object_part("millimeter", "")),
        ("", object_part("millimeter", &nested)),
        (
            "",
            object_part("millimeter", &cube_object())
                .replace("<build/>", "<build><item objectid=\"1\"/></build>"),
        ),
        (
            r#"<object id="3" type="model"><components><component p:path="/3D/Objects/missing.model" objectid="1"/></components></object>"#,
            object_part("millimeter", &cube_object()),
        ),
        (
            r#"<object id="3" type="model"><components><component p:path="/3D/Objects/../object_1.model" objectid="1"/></components></object>"#,
            object_part("millimeter", &cube_object()),
        ),
        (
            r#"<b:beamlattice xmlns:b="http://schemas.microsoft.com/3dmanufacturing/beamlattice/2017/02"/>"#,
            object_part("millimeter", &cube_object()),
        ),
    ] {
        let package = production_package(root_extra, part.clone());
        assert!(
            import(&zip64(&package)).is_err(),
            "accepted {root_extra} / {part}"
        );
    }
    let unknown = production_package("", object_part("millimeter", &cube_object()))
        .into_iter()
        .map(|(name, bytes)| {
            if name == "3D/3dmodel.model" {
                let text = String::from_utf8(bytes).unwrap().replace(
                    "requiredextensions=\"p\"",
                    "requiredextensions=\"p s\" xmlns:s=\"http://schemas.microsoft.com/3dmanufacturing/slice/2015/07\"",
                );
                (name, text.into_bytes())
            } else {
                (name, bytes)
            }
        })
        .collect::<Vec<_>>();
    let error = import(&zip64(&unknown)).expect_err("slice extension is required");
    assert!(error.contains("not supported"), "{error}");
}
