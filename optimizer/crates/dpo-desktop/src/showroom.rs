//! Turntable showroom: display-only pose, table, spotlight and backdrop settings.
//!
//! Everything here changes only what the viewport draws. Source geometry,
//! candidates, projects and exports never see the turntable rotation.
use crate::scene::Scene;
use dpo_mesh::symmetry::Axis;
use eframe::egui::{self, Color32, ColorImage};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

/// Custom backdrop files are read only up to this size.
pub const MAX_BACKDROP_BYTES: u64 = 32 * 1024 * 1024;
const MAX_BACKDROP_PIXELS: u32 = 8192;
const BACKDROP_TEXTURE_EDGE: u32 = 2048;
const TABLE_GAP: f32 = 0.12;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TableFinish {
    Black,
    White,
    Custom,
}

impl TableFinish {
    pub const ALL: [Self; 3] = [Self::Black, Self::White, Self::Custom];

    pub fn label(self) -> &'static str {
        match self {
            Self::Black => "Gloss black",
            Self::White => "Matte white",
            Self::Custom => "Custom colour",
        }
    }
}

/// How the showroom lights the model, table and preset backdrops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lighting {
    /// Overhead cone with a visible beam and floor pool.
    Spotlight,
    /// Broad key, fill and sky light; no cone, beam or pool.
    Soft,
    /// Plain camera-facing shading only.
    Off,
}

impl Lighting {
    pub const ALL: [Self; 3] = [Self::Spotlight, Self::Soft, Self::Off];

    pub fn label(self) -> &'static str {
        match self {
            Self::Spotlight => "Spotlight",
            Self::Soft => "Soft spread light",
            Self::Off => "No extra light",
        }
    }

    fn code(self) -> f32 {
        match self {
            Self::Spotlight => 0.,
            Self::Soft => 1.,
            Self::Off => 2.,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Backdrop {
    Charcoal,
    Studio,
    Midnight,
    Sunset,
    Custom,
}

impl Backdrop {
    pub const ALL: [Self; 5] = [
        Self::Charcoal,
        Self::Studio,
        Self::Midnight,
        Self::Sunset,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Charcoal => "Charcoal studio",
            Self::Studio => "White studio",
            Self::Midnight => "Midnight blue",
            Self::Sunset => "Warm sunset",
            Self::Custom => "Custom image…",
        }
    }
}

pub struct Showroom {
    pub enabled: bool,
    pub axis: Axis,
    pub speed_deg_per_s: f64,
    pub reverse: bool,
    pub playing: bool,
    pub angle_rad: f64,
    pub table: TableFinish,
    pub custom_table: Color32,
    pub backdrop: Backdrop,
    /// Light intensity for the spotlight and soft modes.
    pub spotlight: f32,
    pub lighting: Lighting,
    /// Inspection-only model colour override to make the part stand out.
    pub highlight: bool,
    pub model_color: Color32,
    pub image_path: String,
    pub image_error: Option<String>,
    preset_texture: Option<(Backdrop, bool, egui::TextureHandle)>,
    custom_texture: Option<(PathBuf, egui::TextureHandle)>,
    /// Decoded custom backdrop kept for full-resolution still renders.
    custom_image: Option<Arc<ColorImage>>,
    loading: Option<(PathBuf, Receiver<Result<ColorImage, String>>)>,
}

impl Default for Showroom {
    fn default() -> Self {
        Self {
            enabled: true,
            axis: Axis::Z,
            speed_deg_per_s: 36.,
            reverse: false,
            playing: false,
            angle_rad: 0.,
            table: TableFinish::Black,
            custom_table: Color32::from_rgb(120, 86, 60),
            backdrop: Backdrop::Charcoal,
            spotlight: 1.,
            lighting: Lighting::Spotlight,
            highlight: false,
            model_color: Color32::from_rgb(242, 140, 40),
            image_path: String::new(),
            image_error: None,
            preset_texture: None,
            custom_texture: None,
            custom_image: None,
            loading: None,
        }
    }
}

/// Table placement in normalized display space; the model stays centred at the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub table_top: f32,
    pub table_radius: f32,
    pub shadow_radius: f32,
    pub floating: bool,
    /// Largest distance from the origin of anything placed on the table.
    pub radius: f32,
}

impl Layout {
    /// A vertical turntable carries the model and any reference models (`extra`,
    /// in normalized display space); horizontal axes tumble them above the table.
    pub fn new(scene: &Scene, axis: Axis, extra: &[[f64; 3]]) -> Self {
        let (footprint, radius, bottom) = extra.iter().fold(
            (
                scene.footprint_radius,
                scene.bounding_radius,
                -scene.half_extent[2],
            ),
            |(xy, all, low), p| {
                let horizontal = (p[0] * p[0] + p[1] * p[1]) as f32;
                (
                    xy.max(horizontal.sqrt()),
                    all.max((horizontal + (p[2] * p[2]) as f32).sqrt()),
                    low.min(p[2] as f32),
                )
            },
        );
        if axis == Axis::Z {
            Self {
                table_top: bottom - 0.002,
                table_radius: footprint * 1.3 + TABLE_GAP,
                shadow_radius: scene.footprint_radius,
                floating: false,
                radius,
            }
        } else {
            Self {
                table_top: -radius - TABLE_GAP,
                table_radius: radius * 1.3 + TABLE_GAP,
                shadow_radius: scene.bounding_radius * 0.8,
                floating: true,
                radius,
            }
        }
    }

    /// Points that stay visible for every turntable angle.
    pub fn fit_points(&self) -> Vec<[f64; 3]> {
        let r = self.radius as f64;
        let mut points: Vec<[f64; 3]> = (0..6)
            .map(|i| {
                let mut p = [0.; 3];
                p[i / 2] = if i % 2 == 0 { r } else { -r };
                p
            })
            .collect();
        let rim = self.table_radius as f64;
        let thickness = self.thickness() as f64;
        for step in 0..16 {
            let a = step as f64 * std::f64::consts::TAU / 16.;
            for z in [self.table_top as f64, self.table_top as f64 - thickness] {
                points.push([rim * a.cos(), rim * a.sin(), z]);
            }
        }
        points
    }

    pub fn thickness(&self) -> f32 {
        self.table_radius * 0.06
    }
}

/// Row-major right-handed rotation by `angle` radians about a coordinate axis.
pub fn rotation(axis: Axis, angle: f64) -> [[f64; 3]; 3] {
    let (s, c) = angle.sin_cos();
    match axis {
        Axis::X => [[1., 0., 0.], [0., c, -s], [0., s, c]],
        Axis::Y => [[c, 0., s], [0., 1., 0.], [-s, 0., c]],
        Axis::Z => [[c, -s, 0.], [s, c, 0.], [0., 0., 1.]],
    }
}

pub const IDENTITY: [[f64; 3]; 3] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];

/// Folds a model rotation into camera rows for CPU overlays: `row · (R p) = (Rᵀ row) · p`.
pub fn compose(mut uniform: [[f32; 4]; 5], rotation: &[[f64; 3]; 3]) -> [[f32; 4]; 5] {
    for row in &mut uniform[..3] {
        let original = *row;
        for (j, value) in row.iter_mut().take(3).enumerate() {
            *value = (0..3)
                .map(|k| original[k] as f64 * rotation[k][j])
                .sum::<f64>() as f32;
        }
    }
    uniform
}

impl Showroom {
    pub fn rotation(&self) -> [[f64; 3]; 3] {
        rotation(self.axis, self.angle_rad)
    }

    pub fn table_color(&self) -> Color32 {
        match self.table {
            TableFinish::Black => Color32::from_rgb(12, 12, 14),
            TableFinish::White => Color32::from_rgb(232, 232, 228),
            TableFinish::Custom => self.custom_table,
        }
    }

    /// Advances the turntable by elapsed seconds; returns whether it is animating.
    pub fn advance(&mut self, seconds: f64) -> bool {
        if !self.playing {
            return false;
        }
        let direction = if self.reverse { -1. } else { 1. };
        let seconds = if seconds.is_finite() {
            seconds.clamp(0., 0.1)
        } else {
            0.
        };
        let step = direction * self.speed_deg_per_s.to_radians() * seconds;
        self.angle_rad = (self.angle_rad + step).rem_euclid(std::f64::consts::TAU);
        true
    }

    pub fn step(&mut self, degrees: f64) {
        self.angle_rad = (self.angle_rad + degrees.to_radians()).rem_euclid(std::f64::consts::TAU);
    }

    /// Model rotation rows, stage, table colour, a heat row (filled by the caller) and lighting.
    pub fn uniform_rows(&self, layout: &Layout) -> [[f32; 4]; 7] {
        let r = self.rotation();
        let row = |i: usize| [r[i][0] as f32, r[i][1] as f32, r[i][2] as f32, 0.];
        let spin = if self.axis == Axis::Z {
            self.angle_rad as f32
        } else {
            0.
        };
        let [red, green, blue, _] = self.table_color().to_normalized_gamma_f32();
        [
            row(0),
            row(1),
            row(2),
            [1., layout.table_top, layout.table_radius, spin],
            [
                srgb_to_linear(red),
                srgb_to_linear(green),
                srgb_to_linear(blue),
                self.spotlight,
            ],
            [
                0.,
                0.,
                layout.shadow_radius,
                if layout.floating { 1. } else { 0. },
            ],
            [self.lighting.code(), 0., 0., 0.],
        ]
    }

    /// Starts a bounded background decode; an earlier pending load is abandoned.
    pub fn load_custom_image(&mut self, ctx: &egui::Context) {
        let path = PathBuf::from(self.image_path.trim());
        if path.as_os_str().is_empty() {
            self.image_error = Some("Enter a PNG or JPEG image path".into());
            return;
        }
        self.image_error = None;
        let (tx, rx) = mpsc::channel();
        let task = path.clone();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(decode_backdrop(&task));
            repaint.request_repaint();
        });
        self.loading = Some((path, rx));
    }

    pub fn loading_image(&self) -> bool {
        self.loading.is_some()
    }

    pub fn custom_image_name(&self) -> Option<String> {
        self.custom_texture.as_ref().map(|(path, _)| {
            path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            )
        })
    }

    /// Texture for the active backdrop; custom falls back to charcoal until an image loads.
    pub fn backdrop_texture(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        if let Some((path, receiver)) = &self.loading {
            let received = match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Image loader ended unexpectedly".into()))
                }
            };
            if let Some(result) = received {
                match result {
                    Ok(image) => {
                        let image = Arc::new(image);
                        let texture = ctx.load_texture(
                            "showroom-custom-backdrop",
                            (*image).clone(),
                            egui::TextureOptions::LINEAR,
                        );
                        self.custom_image = Some(image);
                        self.custom_texture = Some((path.clone(), texture));
                        self.backdrop = Backdrop::Custom;
                    }
                    Err(error) => self.image_error = Some(error),
                }
                self.loading = None;
            }
        }
        if self.backdrop == Backdrop::Custom {
            if let Some((_, texture)) = &self.custom_texture {
                return texture.clone();
            }
        }
        let preset = if self.backdrop == Backdrop::Custom {
            Backdrop::Charcoal
        } else {
            self.backdrop
        };
        let spot = self.lighting == Lighting::Spotlight;
        match &self.preset_texture {
            Some((kind, lit, texture)) if *kind == preset && *lit == spot => texture.clone(),
            _ => {
                let texture = ctx.load_texture(
                    "showroom-backdrop",
                    backdrop_image(preset, spot),
                    egui::TextureOptions::LINEAR,
                );
                self.preset_texture = Some((preset, spot, texture.clone()));
                texture
            }
        }
    }
}

/// UV rectangle that covers `target` with a texture of `size` without stretching.
pub fn cover_uv(size: [usize; 2], target: egui::Rect) -> egui::Rect {
    let texture = size[0].max(1) as f32 / size[1].max(1) as f32;
    let view = target.width().max(1.) / target.height().max(1.);
    let (w, h) = if view > texture {
        (1., texture / view)
    } else {
        (view / texture, 1.)
    };
    egui::Rect::from_center_size(egui::pos2(0.5, 0.5), egui::vec2(w, h))
}

pub(crate) fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Decodes a PNG/JPEG within file, dimension and allocation limits.
pub fn decode_backdrop(path: &Path) -> Result<ColorImage, String> {
    let length = std::fs::metadata(path)
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))?
        .len();
    if length > MAX_BACKDROP_BYTES {
        return Err(format!(
            "Backdrop images are limited to {} MiB",
            MAX_BACKDROP_BYTES / 1024 / 1024
        ));
    }
    let mut reader = image::ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    if !matches!(
        reader.format(),
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg)
    ) {
        return Err("Backdrop must be a PNG or JPEG image".into());
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_BACKDROP_PIXELS);
    limits.max_image_height = Some(MAX_BACKDROP_PIXELS);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    let image = reader
        .decode()
        .map_err(|e| format!("Cannot decode backdrop: {e}"))?;
    let image = if image.width().max(image.height()) > BACKDROP_TEXTURE_EDGE {
        image.thumbnail(BACKDROP_TEXTURE_EDGE, BACKDROP_TEXTURE_EDGE)
    } else {
        image
    };
    let rgba = image.to_rgba8();
    Ok(ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}

struct Palette {
    wall: [[f32; 3]; 2],
    floor: [[f32; 3]; 2],
    glow: [f32; 3],
    glow_strength: f32,
    vignette: f32,
}

fn palette(kind: Backdrop) -> Palette {
    let c = |r: u8, g: u8, b: u8| [r as f32, g as f32, b as f32];
    match kind {
        Backdrop::Studio => Palette {
            wall: [c(238, 240, 244), c(208, 212, 218)],
            floor: [c(216, 218, 222), c(172, 176, 182)],
            glow: c(255, 255, 255),
            glow_strength: 0.25,
            vignette: 0.25,
        },
        Backdrop::Midnight => Palette {
            wall: [c(22, 38, 70), c(8, 14, 30)],
            floor: [c(12, 20, 40), c(3, 6, 14)],
            glow: c(150, 210, 255),
            glow_strength: 0.45,
            vignette: 0.5,
        },
        Backdrop::Sunset => Palette {
            wall: [c(255, 188, 122), c(168, 92, 112)],
            floor: [c(92, 52, 82), c(30, 18, 40)],
            glow: c(255, 232, 192),
            glow_strength: 0.4,
            vignette: 0.45,
        },
        Backdrop::Charcoal | Backdrop::Custom => Palette {
            wall: [c(40, 44, 54), c(16, 18, 23)],
            floor: [c(24, 26, 31), c(8, 9, 11)],
            glow: c(255, 240, 222),
            glow_strength: 0.5,
            vignette: 0.5,
        },
    }
}

/// Procedural studio wall/floor with an overhead spotlight beam and floor pool.
pub fn backdrop_image(kind: Backdrop, spot: bool) -> ColorImage {
    backdrop_image_sized(kind, [640, 400], spot)
}

/// The active backdrop for still renders: a decoded custom image or a preset.
pub enum BackdropSource {
    Image(Arc<ColorImage>),
    /// A preset and whether it shows the spotlight beam and pool.
    Preset(Backdrop, bool),
}

impl Showroom {
    pub fn backdrop_source(&self) -> BackdropSource {
        let spot = self.lighting == Lighting::Spotlight;
        match (&self.custom_image, self.backdrop) {
            (Some(image), Backdrop::Custom) => BackdropSource::Image(image.clone()),
            (None, Backdrop::Custom) => BackdropSource::Preset(Backdrop::Charcoal, spot),
            (_, preset) => BackdropSource::Preset(preset, spot),
        }
    }
}

/// Procedural backdrop at `size` pixels (callers bound the size). Without `spot`
/// the wall gets a broad, even wash instead of a beam and floor pool.
pub fn backdrop_image_sized(kind: Backdrop, size: [usize; 2], spot: bool) -> ColorImage {
    let [width, height] = size.map(|v| v.max(1));
    let p = palette(kind);
    let horizon = 0.64;
    let mut pixels = Vec::with_capacity(width * height);
    for y in 0..height {
        let v = (y as f32 + 0.5) / height as f32;
        for x in 0..width {
            let u = (x as f32 + 0.5) / width as f32;
            let base = if v < horizon {
                lerp3(p.wall[0], p.wall[1], v / horizon)
            } else {
                lerp3(p.floor[0], p.floor[1], (v - horizon) / (1. - horizon))
            };
            let dx = u - 0.5;
            let glow = (-(dx / 0.32).powi(2) - (v / 0.7).powi(2)).exp();
            let beam_width = 0.05 + 0.22 * v;
            let beam = smoothstep(beam_width, beam_width * 0.4, dx.abs()) * (1. - v).max(0.) * 0.35;
            let pool = (-(dx / 0.3).powi(2) - ((v - 0.8) / 0.09).powi(2)).exp() * 0.6;
            let light = if spot {
                (glow + beam + pool) * p.glow_strength
            } else {
                let wash = (-(dx / 0.75).powi(2) - ((v - 0.35) / 0.9).powi(2)).exp();
                wash * p.glow_strength * 0.35
            };
            let vignette =
                1. - p.vignette * ((dx * 1.6).powi(2) + ((v - 0.45) * 1.4).powi(2)).min(1.);
            // Hash dither avoids visible banding in the smooth gradients.
            let noise =
                ((x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) % 7) as f32 / 7. - 0.5;
            let rgb = std::array::from_fn::<u8, 3, _>(|i| {
                let value = base[i] * vignette + p.glow[i] * light + noise;
                value.clamp(0., 255.) as u8
            });
            pixels.push(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
        }
    }
    ColorImage::new([width, height], pixels)
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[cfg(test)]
#[path = "showroom_tests.rs"]
mod tests;
