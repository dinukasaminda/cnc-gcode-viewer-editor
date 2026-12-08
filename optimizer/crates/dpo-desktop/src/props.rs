//! Reference models: display-only context geometry, such as books on a shelf.
//!
//! Each file is imported into its own bounded mesh and placed in the displayed
//! model's millimetre frame. Reference models are drawn only in Inspection and
//! never join the source, project, optimization history, symmetry checks or exports.
use crate::pick_index::{triangle_distance, Ray};
use crate::prop_renderer::{PropDraw, PropVertex, TextureImage};
use crate::props_gltf::ImportedPart;
pub use crate::props_shapes::{ShapeKind, ShapeSpec};
use crate::scene::{self, Scene};
use crate::showroom;
use dpo_core::LengthUnit;
use dpo_io::ImportLimits;
use dpo_mesh::symmetry::Axis;
use dpo_mesh::Mesh;
use eframe::egui::{self, Color32};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

pub const MAX_PROPS: usize = 16;
/// Combined triangles drawn for all placed reference models.
pub const MAX_PROP_TRIANGLES: usize = 250_000;
pub const MAX_PROP_SCALE: f64 = 100.;
pub const MIN_PROP_SCALE: f64 = 0.01;
const DROP_SAMPLES: usize = 5;
const PALETTE: [Color32; 6] = [
    Color32::from_rgb(196, 72, 64),
    Color32::from_rgb(64, 110, 190),
    Color32::from_rgb(222, 170, 70),
    Color32::from_rgb(92, 156, 96),
    Color32::from_rgb(150, 92, 170),
    Color32::from_rgb(210, 205, 190),
];

/// One material: expanded local vertices, linear base colour and optional texture.
pub struct PropPart {
    pub vertices: Arc<Vec<PropVertex>>,
    pub base_color: [f32; 4],
    pub texture: Option<Arc<TextureImage>>,
}

pub struct PropGeometry {
    pub file_name: String,
    pub sha256: String,
    /// All parts in millimetres with the origin at the bottom centre of the bounds.
    pub mesh: Mesh,
    pub min_mm: [f64; 3],
    pub max_mm: [f64; 3],
    pub parts: Vec<PropPart>,
    /// The file carried its own materials (glTF); STL/OBJ/3MF use a flat colour.
    pub has_materials: bool,
    pub notes: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Bottom-centre anchor in the displayed model frame.
    pub position_mm: [f64; 3],
    /// Applied about X, then Y, then Z.
    pub rotation_deg: [f64; 3],
    pub scale: f64,
}

impl Placement {
    /// Rotation-and-scale part, row-major.
    pub fn linear(&self) -> [[f64; 3]; 3] {
        let [x, y, z] = self.rotation_deg.map(f64::to_radians);
        let r = multiply(
            &showroom::rotation(Axis::Z, z),
            &multiply(
                &showroom::rotation(Axis::Y, y),
                &showroom::rotation(Axis::X, x),
            ),
        );
        r.map(|row| row.map(|v| v * self.scale))
    }

    pub fn place(&self, local: [f64; 3]) -> [f64; 3] {
        let m = self.linear();
        std::array::from_fn(|i| scene::dot(m[i], local) + self.position_mm[i])
    }

    /// Inverse of the linear part applied to a direction.
    fn unplace_direction(&self, world: [f64; 3]) -> [f64; 3] {
        let m = self.linear();
        let s2 = self.scale * self.scale;
        std::array::from_fn(|j| (0..3).map(|k| m[k][j] * world[k]).sum::<f64>() / s2)
    }
}

fn multiply(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

#[derive(Clone)]
pub struct Prop {
    pub geometry: Arc<PropGeometry>,
    pub label: String,
    pub placement: Placement,
    pub color: Color32,
    /// Draw the file's own colours/textures instead of `color`.
    pub use_materials: bool,
    pub visible: bool,
    /// Included in still renders (Inspection → Render image).
    pub in_render: bool,
    /// Generated shapes keep their editable size; imported files have none.
    pub shape: Option<ShapeSpec>,
}

impl Prop {
    /// Rebuilds a generated shape at a new size, keeping its placement.
    pub fn resize(&mut self, spec: ShapeSpec) {
        let spec = spec.clamped();
        if self.shape.is_some_and(|old| old.name() == self.label) {
            self.label = spec.name();
        }
        self.geometry = Arc::new(shape_geometry(spec));
        self.shape = Some(spec);
    }
}

impl Prop {
    fn local_corners(&self) -> [[f64; 3]; 8] {
        let (lo, hi) = (self.geometry.min_mm, self.geometry.max_mm);
        std::array::from_fn(|bits| {
            std::array::from_fn(|i| if bits & (1 << i) == 0 { lo[i] } else { hi[i] })
        })
    }

    /// Axis-aligned bounds of the placed model in the displayed frame (mm).
    pub fn world_bounds(&self) -> ([f64; 3], [f64; 3]) {
        self.local_corners().iter().fold(
            ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
            |(lo, hi), corner| {
                let p = self.placement.place(*corner);
                (
                    std::array::from_fn(|i| lo[i].min(p[i])),
                    std::array::from_fn(|i| hi[i].max(p[i])),
                )
            },
        )
    }

    pub fn display_corners(&self, scene: &Scene) -> [[f64; 3]; 8] {
        self.local_corners()
            .map(|c| to_display(scene, self.placement.place(c)))
    }

    /// GPU draws: local-mm → normalized display rows, then linear colour and selection.
    pub fn draws(&self, scene: &Scene, selected: bool) -> Vec<PropDraw> {
        let m = self.placement.linear();
        let offset = to_display(scene, self.placement.position_mm);
        let row = |i: usize| {
            [
                (m[i][0] / scene.scale_mm) as f32,
                (m[i][1] / scene.scale_mm) as f32,
                (m[i][2] / scene.scale_mm) as f32,
                offset[i] as f32,
            ]
        };
        let [r, g, b, _] = self.color.to_normalized_gamma_f32();
        let flat = [r, g, b].map(showroom::srgb_to_linear);
        let flag = f32::from(u8::from(selected));
        self.geometry
            .parts
            .iter()
            .map(|part| {
                let (color, texture) = if self.use_materials {
                    (
                        [part.base_color[0], part.base_color[1], part.base_color[2]],
                        part.texture.clone(),
                    )
                } else {
                    (flat, None)
                };
                PropDraw {
                    vertices: part.vertices.clone(),
                    rows: [row(0), row(1), row(2), [color[0], color[1], color[2], flag]],
                    texture,
                }
            })
            .collect()
    }

    /// Ray parameter of the nearest hit for a ray in the unrotated display frame.
    pub fn cast(&self, scene: &Scene, ray: &Ray) -> Option<f64> {
        let origin_world: [f64; 3] =
            std::array::from_fn(|i| scene.center_mm[i] + ray.origin[i] * scene.scale_mm);
        let offset = scene::sub(origin_world, self.placement.position_mm);
        let local = Ray {
            origin: self.placement.unplace_direction(offset),
            direction: self
                .placement
                .unplace_direction(ray.direction.map(|v| v * scene.scale_mm)),
        };
        let mesh = &self.geometry.mesh;
        mesh.triangles
            .iter()
            .filter_map(|t| triangle_distance(t.map(|v| mesh.vertices_mm[v]), &local))
            .min_by(f64::total_cmp)
    }
}

pub fn to_display(scene: &Scene, world_mm: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| (world_mm[i] - scene.center_mm[i]) / scene.scale_mm)
}

fn is_gltf(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("glb") || e.eq_ignore_ascii_case("gltf"))
}

/// Whether the import needs a user-chosen length unit (STL/OBJ).
pub fn needs_units(path: &Path) -> bool {
    !is_gltf(path) && !crate::uses_embedded_units(path)
}

/// Imports and recentres one reference model off the UI thread.
pub fn load_geometry(
    path: &Path,
    units: Option<LengthUnit>,
    max_triangles: usize,
) -> Result<PropGeometry, String> {
    let (parts, sha256, notes, has_materials) = if is_gltf(path) {
        let scene = crate::props_gltf::load(path, max_triangles)?;
        (scene.parts, scene.sha256, scene.notes, true)
    } else {
        let limits = ImportLimits {
            max_triangles,
            ..Default::default()
        };
        let imported =
            dpo_io::import_file_with_units(path, units, limits).map_err(|e| e.to_string())?;
        imported.mesh.validate().map_err(|e| e.to_string())?;
        let sha256 = imported.source().sha256.clone();
        let part = ImportedPart {
            positions_mm: imported.mesh.vertices_mm,
            normals: None,
            uvs: None,
            triangles: imported.mesh.triangles,
            base_color: [1.; 4],
            texture: None,
        };
        (vec![part], sha256, Vec::new(), false)
    };
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    build_geometry(name, parts, sha256, notes, has_materials)
}

/// A generated box or cylinder; geometry is rebuilt whenever its size changes.
pub fn shape_geometry(spec: ShapeSpec) -> PropGeometry {
    let spec = spec.clamped();
    build_geometry(
        spec.name(),
        vec![spec.part()],
        String::new(),
        Vec::new(),
        false,
    )
    .expect("generated shapes have finite geometry")
}

fn build_geometry(
    file_name: String,
    parts: Vec<ImportedPart>,
    sha256: String,
    notes: Vec<String>,
    has_materials: bool,
) -> Result<PropGeometry, String> {
    let (lo, hi) = parts
        .iter()
        .flat_map(|p| p.triangles.iter().flatten().map(|v| p.positions_mm[*v]))
        .fold(
            ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
            |(lo, hi), p| {
                (
                    std::array::from_fn(|i| lo[i].min(p[i])),
                    std::array::from_fn(|i| hi[i].max(p[i])),
                )
            },
        );
    if lo.iter().chain(&hi).any(|v| !v.is_finite()) {
        return Err("Reference model has no finite geometry".into());
    }
    let anchor = [(lo[0] + hi[0]) / 2., (lo[1] + hi[1]) / 2., lo[2]];
    let mut mesh = Mesh::single_object(Vec::new(), Vec::new());
    let mut gpu_parts = Vec::with_capacity(parts.len());
    for part in parts {
        let offset = mesh.vertices_mm.len();
        mesh.vertices_mm
            .extend(part.positions_mm.iter().map(|p| scene::sub(*p, anchor)));
        let mut vertices = Vec::with_capacity(part.triangles.len() * 3);
        for triangle in &part.triangles {
            let [a, b, c] = triangle.map(|v| part.positions_mm[v]);
            let face = scene::cross(scene::sub(b, a), scene::sub(c, a));
            let length = scene::dot(face, face).sqrt();
            let face = if length > 0. {
                face.map(|v| (v / length) as f32)
            } else {
                [0.; 3]
            };
            for (corner, index) in triangle.iter().enumerate() {
                let p = scene::sub(part.positions_mm[*index], anchor);
                let n = part.normals.as_ref().map_or(face, |n| n[*index]);
                let uv = part.uvs.as_ref().map_or([0.; 2], |uv| uv[*index]);
                let mut v = [
                    p[0] as f32,
                    p[1] as f32,
                    p[2] as f32,
                    n[0],
                    n[1],
                    n[2],
                    0.,
                    0.,
                    0.,
                    uv[0],
                    uv[1],
                    0.,
                ];
                v[6 + corner] = 1.;
                vertices.push(v);
            }
            mesh.triangles.push(triangle.map(|v| v + offset));
        }
        gpu_parts.push(PropPart {
            vertices: Arc::new(vertices),
            base_color: part.base_color,
            texture: part.texture.filter(|_| part.uvs.is_some()),
        });
    }
    mesh.objects[0].triangle_count = mesh.triangles.len();
    Ok(PropGeometry {
        file_name,
        sha256,
        mesh,
        min_mm: scene::sub(lo, anchor),
        max_mm: scene::sub(hi, anchor),
        parts: gpu_parts,
        has_materials,
        notes,
    })
}

pub struct PropSet {
    pub props: Vec<Prop>,
    pub selected: Option<usize>,
    pub import_path: String,
    pub import_units: Option<LengthUnit>,
    pub error: Option<String>,
    pub drag_to_move: bool,
    pub nudge_mm: f64,
    /// Settings for the next generated shape.
    pub new_shape: ShapeSpec,
    /// Model being dragged in the viewport.
    pub dragging: Option<usize>,
    loading: Option<Receiver<Result<PropGeometry, String>>>,
}

impl Default for PropSet {
    fn default() -> Self {
        Self {
            props: Vec::new(),
            selected: None,
            import_path: String::new(),
            import_units: Some(LengthUnit::Millimetres),
            error: None,
            drag_to_move: true,
            nudge_mm: 5.,
            new_shape: ShapeSpec {
                kind: ShapeKind::Box,
                size_mm: [50.; 3],
            },
            dragging: None,
            loading: None,
        }
    }
}

impl PropSet {
    pub fn total_triangles(&self) -> usize {
        self.props
            .iter()
            .map(|p| p.geometry.mesh.triangles.len())
            .sum()
    }

    pub fn loading(&self) -> bool {
        self.loading.is_some()
    }

    pub fn start_import(&mut self, ctx: &egui::Context) {
        let path = PathBuf::from(self.import_path.trim());
        let budget = MAX_PROP_TRIANGLES.saturating_sub(self.total_triangles());
        self.error = if path.as_os_str().is_empty() {
            Some("Enter an STL, OBJ or 3MF path".into())
        } else if self.props.len() >= MAX_PROPS {
            Some(format!("Up to {MAX_PROPS} reference models can be placed"))
        } else if budget == 0 {
            Some(format!(
                "Reference models are limited to {MAX_PROP_TRIANGLES} triangles in total"
            ))
        } else {
            None
        };
        if self.error.is_some() {
            return;
        }
        let units = if needs_units(&path) {
            self.import_units
        } else {
            None
        };
        let (tx, rx) = mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(load_geometry(&path, units, budget));
            repaint.request_repaint();
        });
        self.loading = Some(rx);
    }

    /// Accepts a finished import, placing it beside the displayed model on its base.
    pub fn poll(&mut self, scene: Option<&Scene>) -> Option<String> {
        let receiver = self.loading.as_ref()?;
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("Reference import ended unexpectedly".into()),
        };
        self.loading = None;
        let geometry = match result {
            Ok(geometry) => Arc::new(geometry),
            Err(error) => {
                self.error = Some(error);
                return None;
            }
        };
        let label = self.place_new(geometry, scene, None);
        self.error = None;
        Some(format!(
            "Placed reference model {label} · display only, not exported"
        ))
    }

    /// Adds a generated box or cylinder beside the model on its base.
    pub fn add_shape(&mut self, spec: ShapeSpec, scene: Option<&Scene>) -> Result<String, String> {
        if self.props.len() >= MAX_PROPS {
            return Err(format!("Up to {MAX_PROPS} reference models can be placed"));
        }
        let geometry = Arc::new(shape_geometry(spec));
        if self.total_triangles() + geometry.mesh.triangles.len() > MAX_PROP_TRIANGLES {
            return Err(format!(
                "Reference models are limited to {MAX_PROP_TRIANGLES} triangles in total"
            ));
        }
        Ok(self.place_new(geometry, scene, Some(spec.clamped())))
    }

    /// Places new geometry beside the displayed model, resting on its base, and selects it.
    fn place_new(
        &mut self,
        geometry: Arc<PropGeometry>,
        scene: Option<&Scene>,
        shape: Option<ShapeSpec>,
    ) -> String {
        let position_mm = scene.map_or([0.; 3], |scene| {
            let half = scene.half_extent.map(|h| h as f64 * scene.scale_mm);
            let gap = (half[0] * 0.2).max(5.);
            [
                scene.center_mm[0] + half[0] + gap + geometry.max_mm[0],
                scene.center_mm[1],
                scene.center_mm[2] - half[2],
            ]
        });
        let label = geometry.file_name.clone();
        self.props.push(Prop {
            color: PALETTE[self.props.len() % PALETTE.len()],
            use_materials: geometry.has_materials,
            in_render: true,
            shape,
            geometry,
            label: label.clone(),
            placement: Placement {
                position_mm,
                rotation_deg: [0.; 3],
                scale: 1.,
            },
            visible: true,
        });
        self.selected = Some(self.props.len() - 1);
        label
    }

    /// Copies the selected model beside the original along +X.
    pub fn duplicate_selected(&mut self) -> Result<(), String> {
        let index = self.selected.ok_or("Select a reference model first")?;
        if self.props.len() >= MAX_PROPS {
            return Err(format!("Up to {MAX_PROPS} reference models can be placed"));
        }
        let mut copy = self.props[index].clone();
        if self.total_triangles() + copy.geometry.mesh.triangles.len() > MAX_PROP_TRIANGLES {
            return Err(format!(
                "Reference models are limited to {MAX_PROP_TRIANGLES} triangles in total"
            ));
        }
        let (lo, hi) = copy.world_bounds();
        copy.placement.position_mm[0] += hi[0] - lo[0];
        copy.label = format!("{} copy", copy.label);
        copy.color = PALETTE[self.props.len() % PALETTE.len()];
        self.props.push(copy);
        self.selected = Some(self.props.len() - 1);
        Ok(())
    }

    pub fn remove_selected(&mut self) {
        self.dragging = None;
        if let Some(index) = self.selected.take() {
            if index < self.props.len() {
                self.props.remove(index);
            }
        }
    }

    /// Nearest visible reference model hit by a ray in the unrotated display frame.
    pub fn pick(&self, scene: &Scene, ray: &Ray) -> Option<(usize, f64)> {
        self.props
            .iter()
            .enumerate()
            .filter(|(_, p)| p.visible)
            .filter_map(|(i, p)| p.cast(scene, ray).map(|t| (i, t)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Lowers (or raises) a model so its bounds rest on the first model surface
    /// below its current bottom, sampled on a grid; the model base is the fallback.
    pub fn drop_onto(&mut self, index: usize, scene: &Scene) -> Option<f64> {
        let prop = self.props.get_mut(index)?;
        let (lo, hi) = prop.world_bounds();
        let base = scene.center_mm[2] - scene.half_extent[2] as f64 * scene.scale_mm;
        let mut support: Option<f64> = None;
        for i in 0..DROP_SAMPLES {
            for j in 0..DROP_SAMPLES {
                let f = |k: usize| 0.05 + 0.9 * k as f64 / (DROP_SAMPLES - 1) as f64;
                let start = [
                    lo[0] + (hi[0] - lo[0]) * f(i),
                    lo[1] + (hi[1] - lo[1]) * f(j),
                    lo[2] + 1e-6,
                ];
                let ray = Ray {
                    origin: to_display(scene, start),
                    direction: [0., 0., -1.],
                };
                if let Some((_, t)) = scene.cast(&ray) {
                    let z = start[2] - t * scene.scale_mm;
                    support = Some(support.map_or(z, |s: f64| s.max(z)));
                }
            }
        }
        let target = support.unwrap_or(base);
        prop.placement.position_mm[2] += target - lo[2];
        Some(target)
    }
}

#[cfg(test)]
#[path = "props_tests.rs"]
mod tests;
