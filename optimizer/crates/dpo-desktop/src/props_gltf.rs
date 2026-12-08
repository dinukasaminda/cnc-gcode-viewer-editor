//! Bounded glTF 2.0 reader for decorative reference models (.glb / .gltf).
//!
//! Supports triangle primitives with float positions, optional normals and
//! TEXCOORD_0, u8/u16/u32 indices, node matrices/TRS, base-colour factors and
//! PNG/JPEG base-colour textures (embedded, data URI or beside the .gltf file).
//! Compressed or sparse geometry and other required extensions are rejected.
//! glTF metres with +Y up become millimetres with +Z up.
use crate::prop_renderer::TextureImage;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Component, Path};
use std::sync::Arc;

/// Main file plus external buffers and images.
pub const MAX_GLTF_BYTES: u64 = 128 * 1024 * 1024;
pub const MAX_PARTS: usize = 64;
const MAX_TEXTURES: usize = 16;
const MAX_NODES_VISITED: usize = 10_000;
const MAX_NODE_DEPTH: usize = 64;
const TEXTURE_EDGE: u32 = 1024;
const IMAGE_EDGE_LIMIT: u32 = 8192;

pub struct ImportedPart {
    pub positions_mm: Vec<[f64; 3]>,
    pub normals: Option<Vec<[f32; 3]>>,
    pub uvs: Option<Vec<[f32; 2]>>,
    pub triangles: Vec<[usize; 3]>,
    /// Linear RGBA multiplier.
    pub base_color: [f32; 4],
    pub texture: Option<Arc<TextureImage>>,
}

pub struct ImportedScene {
    pub parts: Vec<ImportedPart>,
    pub sha256: String,
    pub notes: Vec<String>,
}

type Matrix = [[f64; 4]; 4];
const IDENTITY: Matrix = [
    [1., 0., 0., 0.],
    [0., 1., 0., 0.],
    [0., 0., 1., 0.],
    [0., 0., 0., 1.],
];

struct Document<'a> {
    json: Value,
    buffers: Vec<Vec<u8>>,
    base: &'a Path,
    budget: u64,
    textures: BTreeMap<usize, Option<Arc<TextureImage>>>,
    notes: Vec<String>,
}

pub fn load(path: &Path, max_triangles: usize) -> Result<ImportedScene, String> {
    let length = std::fs::metadata(path)
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))?
        .len();
    if length > MAX_GLTF_BYTES {
        return Err(format!(
            "glTF files are limited to {} MiB",
            MAX_GLTF_BYTES >> 20
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let base = path.parent().unwrap_or(Path::new("."));
    parse(&bytes, base, max_triangles)
}

/// Parses GLB or glTF JSON bytes; external files resolve below `base` only.
pub fn parse(bytes: &[u8], base: &Path, max_triangles: usize) -> Result<ImportedScene, String> {
    let (json_bytes, bin) = if bytes.starts_with(b"glTF") {
        split_glb(bytes)?
    } else {
        (bytes, None)
    };
    let json: Value =
        serde_json::from_slice(json_bytes).map_err(|e| format!("Invalid glTF JSON: {e}"))?;
    if json["asset"]["version"]
        .as_str()
        .is_none_or(|v| !v.starts_with('2'))
    {
        return Err("Only glTF 2.0 assets are supported".into());
    }
    if let Some(required) = json["extensionsRequired"]
        .as_array()
        .filter(|r| !r.is_empty())
    {
        let names: Vec<_> = required.iter().filter_map(Value::as_str).collect();
        return Err(format!(
            "Asset requires unsupported extensions ({}); re-export as an uncompressed GLB",
            names.join(", ")
        ));
    }
    let mut doc = Document {
        json,
        buffers: Vec::new(),
        base,
        budget: MAX_GLTF_BYTES.saturating_sub(bytes.len() as u64),
        textures: BTreeMap::new(),
        notes: Vec::new(),
    };
    let buffer_count = doc.json["buffers"].as_array().map_or(0, Vec::len);
    for index in 0..buffer_count {
        let buffer = doc.json["buffers"][index].clone();
        let data = match buffer["uri"].as_str() {
            None if index == 0 => bin.ok_or("GLB binary chunk is missing")?.to_vec(),
            None => return Err("Only the first buffer may use the GLB binary chunk".into()),
            Some(uri) => doc.read_uri(uri)?,
        };
        let declared = buffer["byteLength"]
            .as_u64()
            .ok_or("Buffer byteLength missing")?;
        if (data.len() as u64) < declared {
            return Err(format!("Buffer {index} is shorter than its byteLength"));
        }
        doc.buffers.push(data);
    }
    let mut parts: BTreeMap<Option<usize>, ImportedPart> = BTreeMap::new();
    let mut triangles = 0usize;
    let roots: Vec<usize> = match doc.json["scenes"]
        [doc.json["scene"].as_u64().unwrap_or(0) as usize]["nodes"]
        .as_array()
    {
        Some(nodes) => nodes
            .iter()
            .filter_map(|n| n.as_u64().map(|n| n as usize))
            .collect(),
        None => (0..doc.json["nodes"].as_array().map_or(0, Vec::len)).collect(),
    };
    let mut stack: Vec<(usize, Matrix, usize)> =
        roots.into_iter().map(|n| (n, IDENTITY, 0)).collect();
    let mut visited = 0;
    while let Some((node_index, parent, depth)) = stack.pop() {
        visited += 1;
        if visited > MAX_NODES_VISITED || depth > MAX_NODE_DEPTH {
            return Err("glTF node hierarchy is too large or cyclic".into());
        }
        let node = doc.json["nodes"]
            .get(node_index)
            .ok_or("Invalid node reference")?
            .clone();
        let world = multiply(&parent, &local_matrix(&node)?);
        if let Some(mesh) = node["mesh"].as_u64() {
            let primitives = doc.json["meshes"][mesh as usize]["primitives"]
                .as_array()
                .ok_or("Mesh has no primitives")?
                .clone();
            for primitive in &primitives {
                doc.primitive(primitive, &world, &mut parts, &mut triangles, max_triangles)?;
            }
        }
        for child in node["children"].as_array().into_iter().flatten() {
            let child = child.as_u64().ok_or("Invalid child reference")? as usize;
            stack.push((child, world, depth + 1));
        }
    }
    if triangles == 0 {
        return Err("glTF asset contains no triangle geometry".into());
    }
    if parts.len() > MAX_PARTS {
        return Err(format!(
            "Reference models are limited to {MAX_PARTS} materials"
        ));
    }
    Ok(ImportedScene {
        parts: parts.into_values().collect(),
        sha256: dpo_io::sha256(bytes),
        notes: doc.notes,
    })
}

fn split_glb(bytes: &[u8]) -> Result<(&[u8], Option<&[u8]>), String> {
    let word = |at: usize| -> Result<u32, String> {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .ok_or_else(|| "Truncated GLB".to_string())
    };
    if word(4)? != 2 {
        return Err("Only GLB version 2 is supported".into());
    }
    let total = (word(8)? as usize).min(bytes.len());
    let (mut offset, mut json, mut bin) = (12, None, None);
    while offset + 8 <= total {
        let (length, kind) = (word(offset)? as usize, word(offset + 4)?);
        let chunk = bytes
            .get(offset + 8..offset + 8 + length)
            .ok_or("GLB chunk exceeds the file")?;
        match kind {
            0x4E4F_534A if json.is_none() => json = Some(chunk),
            0x004E_4942 if bin.is_none() => bin = Some(chunk),
            _ => {}
        }
        offset += 8 + length.next_multiple_of(4);
    }
    Ok((json.ok_or("GLB JSON chunk is missing")?, bin))
}

impl Document<'_> {
    fn charge(&mut self, bytes: u64) -> Result<(), String> {
        self.budget = self.budget.checked_sub(bytes).ok_or(format!(
            "glTF assets are limited to {} MiB in total",
            MAX_GLTF_BYTES >> 20
        ))?;
        Ok(())
    }

    fn read_uri(&mut self, uri: &str) -> Result<Vec<u8>, String> {
        if let Some(data) = uri.strip_prefix("data:") {
            let (_, payload) = data
                .split_once(";base64,")
                .ok_or("Only base64 data URIs are supported")?;
            self.charge(payload.len() as u64 * 3 / 4)?;
            return decode_base64(payload);
        }
        let relative = Path::new(uri);
        if relative.is_absolute()
            || uri.contains("://")
            || relative
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err(format!(
                "External glTF file must stay beside the asset: {uri}"
            ));
        }
        let path = self.base.join(relative);
        let length = std::fs::metadata(&path)
            .map_err(|e| format!("Missing glTF resource {uri}: {e}"))?
            .len();
        self.charge(length)?;
        std::fs::read(&path).map_err(|e| format!("Cannot read glTF resource {uri}: {e}"))
    }

    /// Validated element bytes of an accessor: (data, stride, count, element size).
    fn accessor(&self, index: usize, components: usize) -> Result<Accessor<'_>, String> {
        let accessor = self.json["accessors"]
            .get(index)
            .ok_or("Invalid accessor reference")?;
        if accessor.get("sparse").is_some() {
            return Err("Sparse glTF accessors are not supported".into());
        }
        let component = accessor["componentType"]
            .as_u64()
            .ok_or("Accessor componentType missing")?;
        let width = match component {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            _ => return Err("Unsupported accessor component type".into()),
        };
        let expected = match components {
            1 => "SCALAR",
            2 => "VEC2",
            _ => "VEC3",
        };
        if accessor["type"].as_str() != Some(expected) {
            return Err(format!("Expected {expected} accessor"));
        }
        let count = accessor["count"].as_u64().ok_or("Accessor count missing")? as usize;
        let view = &self.json["bufferViews"][accessor["bufferView"]
            .as_u64()
            .ok_or("Accessor without bufferView")?
            as usize];
        let buffer = self
            .buffers
            .get(view["buffer"].as_u64().ok_or("bufferView buffer missing")? as usize)
            .ok_or("Invalid buffer reference")?;
        let view_start = view["byteOffset"].as_u64().unwrap_or(0) as usize;
        let view_length = view["byteLength"]
            .as_u64()
            .ok_or("bufferView byteLength missing")? as usize;
        let view_bytes = buffer
            .get(
                view_start
                    ..view_start
                        .checked_add(view_length)
                        .ok_or("bufferView overflow")?,
            )
            .ok_or("bufferView exceeds its buffer")?;
        let element = width * components;
        let stride = view["byteStride"].as_u64().map_or(element, |s| s as usize);
        let start = accessor["byteOffset"].as_u64().unwrap_or(0) as usize;
        let needed = if count == 0 {
            0
        } else {
            start + stride * (count - 1) + element
        };
        if stride < element || needed > view_bytes.len() {
            return Err("Accessor exceeds its bufferView".into());
        }
        Ok(Accessor {
            bytes: &view_bytes[start.min(view_bytes.len())..],
            stride,
            count,
            component,
            normalized: accessor["normalized"].as_bool().unwrap_or(false),
        })
    }

    fn primitive(
        &mut self,
        primitive: &Value,
        world: &Matrix,
        parts: &mut BTreeMap<Option<usize>, ImportedPart>,
        triangles: &mut usize,
        max_triangles: usize,
    ) -> Result<(), String> {
        if primitive["mode"].as_u64().unwrap_or(4) != 4 {
            self.note("Skipped non-triangle primitives (points/lines/strips)");
            return Ok(());
        }
        let attributes = &primitive["attributes"];
        let position = attributes["POSITION"]
            .as_u64()
            .ok_or("Primitive has no POSITION")? as usize;
        let positions = self.accessor(position, 3)?.floats::<3>()?;
        let normals = match attributes["NORMAL"].as_u64() {
            Some(index) => Some(self.accessor(index as usize, 3)?.floats::<3>()?),
            None => None,
        };
        let uvs = match attributes["TEXCOORD_0"].as_u64() {
            Some(index) => Some(self.accessor(index as usize, 2)?.floats::<2>()?),
            None => None,
        };
        let indices: Vec<usize> = match primitive["indices"].as_u64() {
            Some(index) => self.accessor(index as usize, 1)?.indices()?,
            None => (0..positions.len()).collect(),
        };
        if !indices.len().is_multiple_of(3) || indices.iter().any(|i| *i >= positions.len()) {
            return Err("Primitive indices are invalid".into());
        }
        if normals.as_ref().is_some_and(|n| n.len() != positions.len())
            || uvs.as_ref().is_some_and(|u| u.len() != positions.len())
        {
            return Err("Primitive attribute counts differ".into());
        }
        *triangles += indices.len() / 3;
        if *triangles > max_triangles {
            return Err(format!(
                "Reference model exceeds the {max_triangles}-triangle budget"
            ));
        }
        let material = primitive["material"].as_u64().map(|m| m as usize);
        let BaseColor {
            factor: base_color,
            texture,
        } = self.material(material)?;
        let wants_uv = texture.is_some();
        let part = parts.entry(material).or_insert_with(|| ImportedPart {
            positions_mm: Vec::new(),
            normals: Some(Vec::new()),
            uvs: Some(Vec::new()),
            triangles: Vec::new(),
            base_color,
            texture,
        });
        let offset = part.positions_mm.len();
        part.positions_mm.extend(
            positions
                .iter()
                .map(|p| to_z_up_mm(transform_point(world, p.map(f64::from)))),
        );
        match &normals {
            Some(normals) => {
                let normal_matrix = cofactor(world);
                if let Some(list) = &mut part.normals {
                    list.extend(normals.iter().map(|n| {
                        let [x, y, z] = to_z_up(transform_vector(&normal_matrix, n.map(f64::from)));
                        let length = (x * x + y * y + z * z).sqrt().max(1e-12);
                        [x, y, z].map(|c| (c / length) as f32)
                    }));
                }
            }
            None => part.normals = None,
        }
        match (&uvs, wants_uv) {
            (Some(uvs), _) => {
                if let Some(list) = &mut part.uvs {
                    list.extend(uvs);
                }
            }
            (None, false) => {
                if let Some(list) = &mut part.uvs {
                    list.extend(std::iter::repeat_n([0.; 2], positions.len()));
                }
            }
            (None, true) => part.uvs = None,
        }
        let flip = determinant(world) < 0.;
        for t in indices.chunks_exact(3) {
            let [a, b, c] = [t[0] + offset, t[1] + offset, t[2] + offset];
            part.triangles
                .push(if flip { [a, c, b] } else { [a, b, c] });
        }
        Ok(())
    }

    fn material(&mut self, material: Option<usize>) -> Result<BaseColor, String> {
        let Some(index) = material else {
            return Ok(BaseColor {
                factor: [1.; 4],
                texture: None,
            });
        };
        let pbr = self.json["materials"][index]["pbrMetallicRoughness"].clone();
        let mut color = [1_f32; 4];
        if let Some(factor) = pbr["baseColorFactor"].as_array() {
            for (c, v) in color.iter_mut().zip(factor) {
                *c = v.as_f64().unwrap_or(1.).clamp(0., 1.) as f32;
            }
        }
        let Some(texture) = pbr["baseColorTexture"]["index"].as_u64() else {
            return Ok(BaseColor {
                factor: color,
                texture: None,
            });
        };
        if pbr["baseColorTexture"]["texCoord"].as_u64().unwrap_or(0) != 0 {
            self.note("Ignored textures that use a second UV set");
            return Ok(BaseColor {
                factor: color,
                texture: None,
            });
        }
        let image = self.json["textures"][texture as usize]["source"].as_u64();
        let Some(image) = image.map(|i| i as usize) else {
            self.note("Ignored textures without a PNG/JPEG source");
            return Ok(BaseColor {
                factor: color,
                texture: None,
            });
        };
        if !self.textures.contains_key(&image) {
            if self.textures.len() >= MAX_TEXTURES {
                return Err(format!(
                    "Reference models are limited to {MAX_TEXTURES} textures"
                ));
            }
            let decoded = match self.image(image) {
                Ok(decoded) => Some(Arc::new(decoded)),
                Err(error) => {
                    self.note(&format!("Texture skipped: {error}"));
                    None
                }
            };
            self.textures.insert(image, decoded);
        }
        Ok(BaseColor {
            factor: color,
            texture: self.textures[&image].clone(),
        })
    }

    fn image(&mut self, index: usize) -> Result<TextureImage, String> {
        let image = self.json["images"]
            .get(index)
            .ok_or("Invalid image reference")?
            .clone();
        let bytes = if let Some(uri) = image["uri"].as_str() {
            self.read_uri(uri)?
        } else {
            let view = &self.json["bufferViews"]
                [image["bufferView"].as_u64().ok_or("Image without data")? as usize];
            let buffer = self
                .buffers
                .get(view["buffer"].as_u64().unwrap_or(u64::MAX) as usize)
                .ok_or("Invalid image buffer")?;
            let start = view["byteOffset"].as_u64().unwrap_or(0) as usize;
            let length = view["byteLength"]
                .as_u64()
                .ok_or("Image bufferView length missing")? as usize;
            buffer
                .get(start..start.saturating_add(length))
                .ok_or("Image exceeds its buffer")?
                .to_vec()
        };
        let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| e.to_string())?;
        if !matches!(
            reader.format(),
            Some(image::ImageFormat::Png | image::ImageFormat::Jpeg)
        ) {
            return Err("only PNG and JPEG textures are supported".into());
        }
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(IMAGE_EDGE_LIMIT);
        limits.max_image_height = Some(IMAGE_EDGE_LIMIT);
        limits.max_alloc = Some(512 * 1024 * 1024);
        reader.limits(limits);
        let decoded = reader.decode().map_err(|e| e.to_string())?;
        let decoded = if decoded.width().max(decoded.height()) > TEXTURE_EDGE {
            decoded.thumbnail(TEXTURE_EDGE, TEXTURE_EDGE)
        } else {
            decoded
        };
        let rgba = decoded.to_rgba8();
        Ok(TextureImage {
            size: [rgba.width(), rgba.height()],
            rgba: rgba.into_raw(),
        })
    }

    fn note(&mut self, note: &str) {
        if !self.notes.iter().any(|n| n == note) {
            self.notes.push(note.into());
        }
    }
}

/// Linear base-colour factor and optional decoded base-colour texture.
struct BaseColor {
    factor: [f32; 4],
    texture: Option<Arc<TextureImage>>,
}

struct Accessor<'a> {
    bytes: &'a [u8],
    stride: usize,
    count: usize,
    component: u64,
    normalized: bool,
}

impl Accessor<'_> {
    fn scalar(&self, element: usize, component: usize) -> f32 {
        let at = element * self.stride;
        let b = self.bytes;
        match self.component {
            5126 => {
                let i = at + component * 4;
                f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
            }
            5121 => {
                let v = f32::from(b[at + component]);
                if self.normalized {
                    v / 255.
                } else {
                    v
                }
            }
            5123 => {
                let i = at + component * 2;
                let v = f32::from(u16::from_le_bytes([b[i], b[i + 1]]));
                if self.normalized {
                    v / 65535.
                } else {
                    v
                }
            }
            5120 => (f32::from(b[at + component] as i8) / 127.).max(-1.),
            5122 => {
                let i = at + component * 2;
                (f32::from(i16::from_le_bytes([b[i], b[i + 1]])) / 32767.).max(-1.)
            }
            _ => f32::from_bits(u32::from_le_bytes({
                let i = at + component * 4;
                [b[i], b[i + 1], b[i + 2], b[i + 3]]
            })),
        }
    }

    fn floats<const N: usize>(&self) -> Result<Vec<[f32; N]>, String> {
        if self.component == 5125 {
            return Err("Vertex attributes cannot use unsigned int components".into());
        }
        let values: Vec<[f32; N]> = (0..self.count)
            .map(|e| std::array::from_fn(|c| self.scalar(e, c)))
            .collect();
        if values.iter().flatten().any(|v| !v.is_finite()) {
            return Err("glTF attribute contains non-finite values".into());
        }
        Ok(values)
    }

    fn indices(&self) -> Result<Vec<usize>, String> {
        let b = self.bytes;
        (0..self.count)
            .map(|e| {
                let at = e * self.stride;
                match self.component {
                    5121 => Ok(b[at] as usize),
                    5123 => Ok(u16::from_le_bytes([b[at], b[at + 1]]) as usize),
                    5125 => {
                        Ok(u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as usize)
                    }
                    _ => Err("Indices must be unsigned byte, short or int".to_string()),
                }
            })
            .collect()
    }
}

fn local_matrix(node: &Value) -> Result<Matrix, String> {
    if let Some(m) = node["matrix"].as_array() {
        let values: Vec<f64> = m.iter().filter_map(Value::as_f64).collect();
        if values.len() != 16 || values.iter().any(|v| !v.is_finite()) {
            return Err("Invalid node matrix".into());
        }
        // glTF stores column-major matrices.
        return Ok(std::array::from_fn(|r| {
            std::array::from_fn(|c| values[c * 4 + r])
        }));
    }
    let vector = |key: &str, default: &[f64]| -> Vec<f64> {
        node[key].as_array().map_or(default.to_vec(), |a| {
            a.iter().map(|v| v.as_f64().unwrap_or(0.)).collect()
        })
    };
    let t = vector("translation", &[0., 0., 0.]);
    let q = vector("rotation", &[0., 0., 0., 1.]);
    let s = vector("scale", &[1., 1., 1.]);
    if t.len() != 3
        || q.len() != 4
        || s.len() != 3
        || t.iter().chain(&q).chain(&s).any(|v| !v.is_finite())
    {
        return Err("Invalid node transform".into());
    }
    let length = q.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
    let [x, y, z, w] = [q[0], q[1], q[2], q[3]].map(|v| v / length);
    let r = [
        [
            1. - 2. * (y * y + z * z),
            2. * (x * y - z * w),
            2. * (x * z + y * w),
        ],
        [
            2. * (x * y + z * w),
            1. - 2. * (x * x + z * z),
            2. * (y * z - x * w),
        ],
        [
            2. * (x * z - y * w),
            2. * (y * z + x * w),
            1. - 2. * (x * x + y * y),
        ],
    ];
    let mut m = IDENTITY;
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] = r[i][j] * s[j];
        }
        m[i][3] = t[i];
    }
    Ok(m)
}

fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..4).map(|k| a[i][k] * b[k][j]).sum()))
}

fn transform_point(m: &Matrix, p: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3])
}

fn transform_vector(m: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2])
}

fn determinant(m: &Matrix) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

/// Cofactor of the linear part: transforms normals like the inverse transpose.
fn cofactor(m: &Matrix) -> [[f64; 3]; 3] {
    let c =
        |r0: usize, r1: usize, c0: usize, c1: usize| m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0];
    let sign = if determinant(m) < 0. { -1. } else { 1. };
    [
        [c(1, 2, 1, 2), -c(1, 2, 0, 2), c(1, 2, 0, 1)],
        [-c(0, 2, 1, 2), c(0, 2, 0, 2), -c(0, 2, 0, 1)],
        [c(0, 1, 1, 2), -c(0, 1, 0, 2), c(0, 1, 0, 1)],
    ]
    .map(|row| row.map(|v| v * sign))
}

fn to_z_up(v: [f64; 3]) -> [f64; 3] {
    [v[0], -v[2], v[1]]
}

fn to_z_up_mm(v: [f64; 3]) -> [f64; 3] {
    to_z_up(v).map(|c| c * 1000.)
}

fn decode_base64(text: &str) -> Result<Vec<u8>, String> {
    let value = |c: u8| -> Result<u32, String> {
        Ok(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return Err("Invalid base64 data URI".into()),
        } as u32)
    };
    let digits: Vec<u8> = text
        .bytes()
        .filter(|c| !c.is_ascii_whitespace() && *c != b'=')
        .collect();
    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
    for chunk in digits.chunks(4) {
        if chunk.len() == 1 {
            return Err("Invalid base64 data URI".into());
        }
        let mut word = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            word |= value(*c)? << (18 - 6 * i);
        }
        out.extend(&word.to_be_bytes()[1..chunk.len()]);
    }
    Ok(out)
}

#[cfg(test)]
#[path = "props_gltf_tests.rs"]
pub(crate) mod tests;
