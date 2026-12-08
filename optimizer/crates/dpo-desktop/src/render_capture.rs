//! High-quality still renders of the current view.
//!
//! The scene is drawn offscreen at a supersampled size with the same pipelines as
//! the viewport, read back, then (on a worker) averaged in linear light,
//! composited over the chosen background and written to a new PNG.
use crate::renderer::MeshCallback;
use eframe::egui::{self, Color32, ColorImage};
use egui_wgpu::{wgpu, CallbackTrait, ScreenDescriptor};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Largest output edge; supersampling is reduced to stay within GPU limits.
pub const MAX_OUTPUT_EDGE: u32 = 8192;
/// Largest offscreen render (pixels) before supersampling is reduced.
const MAX_RENDER_PIXELS: u64 = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputSize {
    Viewport,
    FullHd,
    Qhd,
    Uhd,
    Square,
    Custom,
}

impl OutputSize {
    pub const ALL: [Self; 6] = [
        Self::Viewport,
        Self::FullHd,
        Self::Qhd,
        Self::Uhd,
        Self::Square,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Viewport => "Viewport size",
            Self::FullHd => "1920 × 1080 (Full HD)",
            Self::Qhd => "2560 × 1440 (QHD)",
            Self::Uhd => "3840 × 2160 (4K)",
            Self::Square => "2048 × 2048 (square)",
            Self::Custom => "Custom size…",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Standard,
    High,
    Ultra,
}

impl Quality {
    pub const ALL: [Self; 3] = [Self::Standard, Self::High, Self::Ultra];

    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard (1× samples)",
            Self::High => "High (2×2 supersampling)",
            Self::Ultra => "Ultra (3×3 supersampling)",
        }
    }

    pub fn factor(self) -> u32 {
        match self {
            Self::Standard => 1,
            Self::High => 2,
            Self::Ultra => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackgroundChoice {
    Backdrop,
    Transparent,
    Solid,
}

impl BackgroundChoice {
    pub const ALL: [Self; 3] = [Self::Backdrop, Self::Transparent, Self::Solid];

    pub fn label(self) -> &'static str {
        match self {
            Self::Backdrop => "Showroom backdrop",
            Self::Transparent => "Transparent (PNG alpha)",
            Self::Solid => "Solid colour",
        }
    }
}

pub struct RenderSettings {
    pub size: OutputSize,
    pub custom_size: [u32; 2],
    pub quality: Quality,
    pub background: BackgroundChoice,
    pub solid: Color32,
    pub include_model: bool,
    pub include_table: bool,
    pub include_overlays: bool,
    pub include_edges: bool,
    /// Chosen in the file browser; the panel only edits `name`.
    pub path: String,
    /// Image file name without extension, proposed when choosing where to save.
    pub name: String,
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            size: OutputSize::FullHd,
            custom_size: [3000, 2000],
            quality: Quality::High,
            background: BackgroundChoice::Backdrop,
            solid: Color32::WHITE,
            include_model: true,
            include_table: true,
            include_overlays: false,
            include_edges: false,
            path: String::new(),
            name: "render".into(),
        }
    }
}

/// Final pixel size and the supersampling factor that fits the GPU budget.
pub fn resolve_size(
    settings: &RenderSettings,
    viewport_px: [u32; 2],
    max_texture_edge: u32,
) -> Result<([u32; 2], u32), String> {
    let size = match settings.size {
        OutputSize::Viewport => viewport_px,
        OutputSize::FullHd => [1920, 1080],
        OutputSize::Qhd => [2560, 1440],
        OutputSize::Uhd => [3840, 2160],
        OutputSize::Square => [2048, 2048],
        OutputSize::Custom => settings.custom_size,
    };
    let limit = MAX_OUTPUT_EDGE.min(max_texture_edge);
    if size.iter().any(|v| *v < 16 || *v > limit) {
        return Err(format!("Image size must be 16–{limit} pixels per side"));
    }
    let edge = size[0].max(size[1]);
    let pixels = u64::from(size[0]) * u64::from(size[1]);
    let factor = (1..=settings.quality.factor())
        .rev()
        .find(|f| edge * f <= max_texture_edge && pixels * u64::from(f * f) <= MAX_RENDER_PIXELS)
        .unwrap_or(1);
    Ok((size, factor))
}

/// File stem from a typed image name: trimmed, without `.png`, no path separators.
pub fn image_stem(name: &str) -> String {
    let name = name.trim();
    let stem = name
        .strip_suffix(".png")
        .or_else(|| name.strip_suffix(".PNG"))
        .unwrap_or(name);
    let cleaned: String = stem
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':') || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    if cleaned.trim().is_empty() {
        "render".into()
    } else {
        cleaned.trim().to_owned()
    }
}

/// Axis-aligned product views: file suffix and the direction the camera looks from.
pub const VIEWS: [(&str, [f64; 3]); 6] = [
    ("front", [0., -1., 0.]),
    ("back", [0., 1., 0.]),
    ("left", [-1., 0., 0.]),
    ("right", [1., 0., 0.]),
    ("top", [0., 0., 1.]),
    ("bottom", [0., 0., -1.]),
];

/// `<folder>/<prefix>_<view>.png` for every view, in `VIEWS` order.
pub fn view_paths(prefix: &Path) -> Vec<PathBuf> {
    let folder = prefix.parent().unwrap_or(Path::new(""));
    let stem = image_stem(
        &prefix
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
    );
    VIEWS
        .iter()
        .map(|(name, _)| folder.join(format!("{stem}_{name}.png")))
        .collect()
}

/// Writes every view or none: all destinations are checked before the first write.
pub fn save_views_new(prefix: &Path, images: &[image::RgbaImage]) -> Result<Vec<PathBuf>, String> {
    let paths = view_paths(prefix);
    if images.len() != paths.len() {
        return Err("All six views are needed before saving".into());
    }
    if let Some(taken) = paths.iter().find(|p| std::fs::symlink_metadata(p).is_ok()) {
        return Err(format!(
            "{} already exists; choose another name prefix",
            taken.display()
        ));
    }
    for (path, image) in paths.iter().zip(images) {
        save_png_new(path, image)?;
    }
    Ok(paths)
}

/// A new `.png` destination; existing files are never replaced.
pub fn validate_path(text: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(text.trim());
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        return Err("Choose a new image path ending in .png".into());
    }
    if std::fs::symlink_metadata(&path).is_ok() {
        return Err("That image already exists; choose a new file name".into());
    }
    Ok(path)
}

#[derive(Clone)]
pub enum Background {
    Transparent,
    Solid([u8; 3]),
    Image(Arc<ColorImage>),
}

/// Renders `callback` offscreen at `size` and returns tightly packed sRGB RGBA rows.
pub fn render_offscreen(
    state: &egui_wgpu::RenderState,
    callback: &MeshCallback,
    size: [u32; 2],
) -> Result<Vec<u8>, String> {
    let device = &state.device;
    let queue = &state.queue;
    let format = state.target_format;
    let swap = match format {
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => true,
        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => false,
        other => return Err(format!("Unsupported render target format {other:?}")),
    };
    let extent = wgpu::Extent3d {
        width: size[0],
        height: size[1],
        depth_or_array_layers: 1,
    };
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("DPO still render"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("DPO still render depth"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let (view, depth_view) = (
        target.create_view(&Default::default()),
        depth.create_view(&Default::default()),
    );
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut renderer = state.renderer.write();
    let screen = ScreenDescriptor {
        size_in_pixels: size,
        pixels_per_point: 1.,
    };
    let extra = callback.prepare(
        device,
        queue,
        &screen,
        &mut encoder,
        &mut renderer.callback_resources,
    );
    {
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("DPO still render pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let mut pass = pass.forget_lifetime();
        let rect =
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size[0] as f32, size[1] as f32));
        let info = egui::PaintCallbackInfo {
            viewport: rect,
            clip_rect: rect,
            pixels_per_point: 1.,
            screen_size_px: size,
        };
        callback.paint(info, &mut pass, &renderer.callback_resources);
    }
    drop(renderer);
    let row = size[0] * 4;
    let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("DPO still render readback"),
        size: u64::from(padded) * u64::from(size[1]),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &target,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(size[1]),
            },
        },
        extent,
    );
    queue.submit(extra.into_iter().chain([encoder.finish()]));
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| format!("GPU render did not finish: {e}"))?;
    rx.recv()
        .map_err(|_| "GPU readback was dropped".to_string())?
        .map_err(|e| format!("GPU readback failed: {e}"))?;
    let mapped = slice.get_mapped_range();
    let mut pixels = Vec::with_capacity((row * size[1]) as usize);
    for line in mapped.chunks_exact(padded as usize) {
        pixels.extend_from_slice(&line[..row as usize]);
    }
    drop(mapped);
    buffer.unmap();
    if swap {
        for px in pixels.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
    }
    Ok(pixels)
}

/// sRGB byte → linear value, precomputed once per composite.
fn linear_table() -> [f32; 256] {
    std::array::from_fn(|v| crate::showroom::srgb_to_linear(v as f32 / 255.))
}

fn to_srgb(v: f32) -> u8 {
    let v = v.clamp(0., 1.);
    let encoded = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    };
    (encoded * 255. + 0.5) as u8
}

/// Bilinear sample of `image` at output pixel (x, y) through the cover crop `uv`.
fn sample_cover(
    image: &ColorImage,
    uv: egui::Rect,
    size: [u32; 2],
    (x, y): (u32, u32),
    lut: &[f32; 256],
) -> [f32; 3] {
    let u = uv.left() + uv.width() * (x as f32 + 0.5) / size[0] as f32;
    let v = uv.top() + uv.height() * (y as f32 + 0.5) / size[1] as f32;
    let [w, h] = image.size;
    let fx = (u * w as f32 - 0.5).clamp(0., (w - 1) as f32);
    let fy = (v * h as f32 - 0.5).clamp(0., (h - 1) as f32);
    let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let texel = |x: usize, y: usize| {
        let c = image.pixels[y * w + x];
        [
            lut[c.r() as usize],
            lut[c.g() as usize],
            lut[c.b() as usize],
        ]
    };
    let (a, b, c, d) = (texel(x0, y0), texel(x1, y0), texel(x0, y1), texel(x1, y1));
    std::array::from_fn(|i| {
        let top = a[i] + (b[i] - a[i]) * tx;
        let bottom = c[i] + (d[i] - c[i]) * tx;
        top + (bottom - top) * ty
    })
}

/// Averages `factor`² samples per pixel in linear light (premultiplied by coverage)
/// and composites over `background`.
pub fn compose(
    raw: &[u8],
    render_size: [u32; 2],
    factor: u32,
    background: &Background,
) -> Result<image::RgbaImage, String> {
    let f = factor.max(1);
    if !render_size[0].is_multiple_of(f)
        || !render_size[1].is_multiple_of(f)
        || raw.len() != (render_size[0] * render_size[1] * 4) as usize
    {
        return Err("Render buffer does not match its size".into());
    }
    let out = [render_size[0] / f, render_size[1] / f];
    let samples = (f * f) as f32;
    let lut = linear_table();
    let cover = match background {
        Background::Image(backdrop) => crate::showroom::cover_uv(
            backdrop.size,
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(out[0] as f32, out[1] as f32)),
        ),
        _ => egui::Rect::NOTHING,
    };
    let mut image = image::RgbaImage::new(out[0], out[1]);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let mut sum = [0_f32; 4];
        for sy in 0..f {
            for sx in 0..f {
                let i = (((y * f + sy) * render_size[0] + x * f + sx) * 4) as usize;
                let alpha = f32::from(raw[i + 3]) / 255.;
                for c in 0..3 {
                    sum[c] += lut[raw[i + c] as usize] * alpha;
                }
                sum[3] += alpha;
            }
        }
        let alpha = sum[3] / samples;
        let premultiplied = [sum[0], sum[1], sum[2]].map(|v| v / samples);
        *pixel = match background {
            Background::Transparent => {
                if alpha <= 0. {
                    image::Rgba([0, 0, 0, 0])
                } else {
                    let [r, g, b] = premultiplied.map(|v| to_srgb(v / alpha));
                    image::Rgba([r, g, b, (alpha * 255. + 0.5) as u8])
                }
            }
            Background::Solid(rgb) => {
                let back = rgb.map(|v| lut[v as usize]);
                let [r, g, b] =
                    std::array::from_fn(|c| to_srgb(premultiplied[c] + back[c] * (1. - alpha)));
                image::Rgba([r, g, b, 255])
            }
            Background::Image(backdrop) => {
                let back = sample_cover(backdrop, cover, out, (x, y), &lut);
                let [r, g, b] =
                    std::array::from_fn(|c| to_srgb(premultiplied[c] + back[c] * (1. - alpha)));
                image::Rgba([r, g, b, 255])
            }
        };
    }
    Ok(image)
}

/// Encodes and writes a PNG to a path that must not exist yet.
pub fn save_png_new(path: &Path, image: &image::RgbaImage) -> Result<(), String> {
    use std::io::Write;
    let mut encoded = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut encoded, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("Cannot create {}: {e}", path.display()))?;
    file.write_all(encoded.get_ref())
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "render_capture_tests.rs"]
mod tests;
