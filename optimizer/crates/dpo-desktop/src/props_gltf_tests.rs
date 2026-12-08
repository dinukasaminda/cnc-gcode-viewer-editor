//! glTF reader: GLB/sidecar/data-URI buffers, transforms, materials and limits.
use super::*;
use serde_json::json;

fn png_2x2() -> Vec<u8> {
    let image = image::RgbaImage::from_fn(2, 2, |x, y| {
        image::Rgba([x as u8 * 255, y as u8 * 255, 40, 255])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("encode png");
    bytes.into_inner()
}

/// A 0.1 m cube with UVs, translated 1 m along +X; optionally textured.
pub(crate) fn cube_binary(texture: bool) -> (serde_json::Value, Vec<u8>) {
    let mut bin = Vec::new();
    for bits in 0..8 {
        for axis in 0..3 {
            let v: f32 = if bits & (1 << axis) == 0 { 0. } else { 0.1 };
            bin.extend(v.to_le_bytes());
        }
    }
    for bits in 0..8_u32 {
        for v in [(bits & 1) as f32, ((bits >> 1) & 1) as f32] {
            bin.extend(v.to_le_bytes());
        }
    }
    let quads: [[u16; 4]; 6] = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    for [a, b, c, d] in quads {
        for i in [a, b, c, a, c, d] {
            bin.extend(i.to_le_bytes());
        }
    }
    let png = png_2x2();
    let image_offset = bin.len();
    bin.extend(&png);
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let mut material = json!({"pbrMetallicRoughness": {"baseColorFactor": [0.5, 0.25, 1.0, 1.0]}});
    if texture {
        material["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index": 0});
    }
    let document = json!({
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "translation": [1.0, 0.0, 0.0]}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "TEXCOORD_0": 1}, "indices": 2, "material": 0}]}],
        "materials": [material],
        "textures": [{"source": 0}],
        "images": [{"bufferView": 3, "mimeType": "image/png"}],
        "buffers": [{"byteLength": bin.len()}],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": 96},
            {"buffer": 0, "byteOffset": 96, "byteLength": 64},
            {"buffer": 0, "byteOffset": 160, "byteLength": 72},
            {"buffer": 0, "byteOffset": image_offset, "byteLength": png.len()}
        ],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 8, "type": "VEC3"},
            {"bufferView": 1, "componentType": 5126, "count": 8, "type": "VEC2"},
            {"bufferView": 2, "componentType": 5123, "count": 36, "type": "SCALAR"}
        ]
    });
    (document, bin)
}

pub(crate) fn glb(document: &serde_json::Value, bin: &[u8]) -> Vec<u8> {
    let mut json = serde_json::to_vec(document).expect("serialize glTF");
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend(b"glTF");
    out.extend(2_u32.to_le_bytes());
    out.extend((total as u32).to_le_bytes());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(0x4E4F_534A_u32.to_le_bytes());
    out.extend(&json);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(0x004E_4942_u32.to_le_bytes());
    out.extend(bin);
    out
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let word = chunk
            .iter()
            .enumerate()
            .fold(0u32, |w, (i, b)| w | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(TABLE[((word >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[test]
fn glb_converts_units_axes_transforms_and_keeps_texture() {
    let (document, bin) = cube_binary(true);
    let scene = parse(&glb(&document, &bin), Path::new("."), 1000).expect("valid GLB");
    assert_eq!(scene.parts.len(), 1);
    let part = &scene.parts[0];
    assert_eq!(part.triangles.len(), 12);
    let range = |axis: usize| {
        part.positions_mm
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p[axis]), hi.max(p[axis]))
            })
    };
    let (x, y, z) = (range(0), range(1), range(2));
    assert!(
        (x.0 - 1000.).abs() < 1e-3 && (x.1 - 1100.).abs() < 1e-3,
        "{x:?}"
    );
    assert!(
        (y.0 + 100.).abs() < 1e-3 && y.1.abs() < 1e-3,
        "glTF +Z becomes -Y: {y:?}"
    );
    assert!(
        z.0.abs() < 1e-3 && (z.1 - 100.).abs() < 1e-3,
        "glTF +Y becomes +Z: {z:?}"
    );
    assert_eq!(part.base_color, [0.5, 0.25, 1.0, 1.0]);
    let texture = part.texture.as_ref().expect("embedded texture");
    assert_eq!(texture.size, [2, 2]);
    assert_eq!(texture.rgba.len(), 16);
    assert_eq!(part.uvs.as_ref().map(Vec::len), Some(8));
    assert_eq!(scene.sha256.len(), 64);
}

#[test]
fn gltf_sidecar_and_data_uri_buffers_resolve_only_beside_the_asset() {
    let (mut document, bin) = cube_binary(false);
    let dir = tempfile::tempdir().expect("temporary directory");
    std::fs::write(dir.path().join("scene.bin"), &bin).expect("write buffer");
    document["buffers"][0]["uri"] = json!("scene.bin");
    let json = serde_json::to_vec(&document).expect("serialize");
    let path = dir.path().join("scene.gltf");
    std::fs::write(&path, &json).expect("write gltf");
    let scene = load(&path, 1000).expect("sidecar buffer");
    assert_eq!(scene.parts[0].triangles.len(), 12);
    assert!(scene.parts[0].texture.is_none());

    for uri in ["../scene.bin", "/etc/passwd", "https://example.com/a.bin"] {
        document["buffers"][0]["uri"] = json!(uri);
        let bytes = serde_json::to_vec(&document).expect("serialize");
        assert!(
            parse(&bytes, dir.path(), 1000).is_err(),
            "{uri} must be refused"
        );
    }
    document["buffers"][0]["uri"] = json!(format!(
        "data:application/octet-stream;base64,{}",
        encode_base64(&bin)
    ));
    let bytes = serde_json::to_vec(&document).expect("serialize");
    assert_eq!(
        parse(&bytes, dir.path(), 1000).expect("data URI").parts[0]
            .triangles
            .len(),
        12
    );
}

#[test]
fn unsupported_or_malformed_assets_fail_with_clear_errors() {
    let (document, bin) = cube_binary(true);
    let mut draco = document.clone();
    draco["extensionsRequired"] = json!(["KHR_draco_mesh_compression"]);
    let error = parse(&glb(&draco, &bin), Path::new("."), 1000)
        .err()
        .expect("draco refused");
    assert!(error.contains("KHR_draco_mesh_compression"), "{error}");

    let mut overflow = document.clone();
    overflow["accessors"][0]["count"] = json!(9);
    assert!(parse(&glb(&overflow, &bin), Path::new("."), 1000).is_err());

    let mut bad_index = bin.clone();
    bad_index[160..162].copy_from_slice(&50_u16.to_le_bytes());
    assert!(parse(&glb(&document, &bad_index), Path::new("."), 1000).is_err());

    assert!(parse(&glb(&document, &bin), Path::new("."), 11)
        .err()
        .expect("budget")
        .contains("budget"));
    let mut version = document.clone();
    version["asset"]["version"] = json!("1.0");
    assert!(parse(&glb(&version, &bin), Path::new("."), 1000).is_err());
    assert!(parse(b"glTF\x02\0\0\0", Path::new("."), 1000).is_err());
    assert!(parse(b"{not json", Path::new("."), 1000).is_err());
}

#[test]
fn mirrored_nodes_keep_outward_winding_and_matrices_are_column_major() {
    let (mut document, bin) = cube_binary(false);
    document["nodes"][0] = json!({"mesh": 0, "matrix": [-1,0,0,0, 0,1,0,0, 0,0,1,0, 2,0,0,1]});
    let scene = parse(&glb(&document, &bin), Path::new("."), 1000).expect("mirrored");
    let part = &scene.parts[0];
    let xs: Vec<f64> = part.positions_mm.iter().map(|p| p[0]).collect();
    assert!(xs.iter().all(|x| (1900. - 1e-3..=2000. + 1e-3).contains(x)));
    // Signed volume stays positive after the mirror flips winding back.
    let volume: f64 = part
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| part.positions_mm[i]);
            crate::scene::dot(a, crate::scene::cross(b, c)) / 6.
        })
        .sum();
    let unmirrored = parse(&glb(&cube_binary(false).0, &bin), Path::new("."), 1000).expect("plain");
    let reference: f64 = unmirrored.parts[0]
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| unmirrored.parts[0].positions_mm[i]);
            crate::scene::dot(a, crate::scene::cross(b, c)) / 6.
        })
        .sum();
    assert!(
        (volume - reference).abs() < 1e-3 * reference.abs(),
        "{volume} vs {reference}"
    );
}

#[test]
fn base64_decoder_round_trips_and_rejects_invalid_text() {
    for data in [&b""[..], b"a", b"ab", b"abc", b"glTF binary \x00\xff"] {
        assert_eq!(decode_base64(&encode_base64(data)).expect("valid"), data);
    }
    assert!(decode_base64("ab$d").is_err());
    assert!(decode_base64("a").is_err());
}
