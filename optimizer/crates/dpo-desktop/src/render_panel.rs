//! Inspection: high-quality still renders of the current view with chosen content.
use super::{Panel, Viewer};
use crate::render_capture::{
    self, Background, BackgroundChoice, OutputSize, Quality, RenderSettings,
};
use crate::renderer::MeshCallback;
use crate::showroom::{self, BackdropSource};
use eframe::egui::{self, Color32};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

/// Preset backdrops are generated at most this wide and resampled to the output.
const PRESET_BACKDROP_EDGE: usize = 1920;

pub(super) struct Request {
    pub callback: MeshCallback,
    output: [u32; 2],
    quality: Quality,
    background: BackgroundSpec,
    path: PathBuf,
}

#[derive(Clone)]
pub(super) enum BackgroundSpec {
    Ready(Background),
    Preset(showroom::Backdrop, bool),
}

#[derive(Default)]
pub(super) struct StillRender {
    pub settings: RenderSettings,
    pub request: Option<Request>,
    pub job: Option<Receiver<Result<String, String>>>,
    pub error: Option<String>,
    pub viewport_px: [u32; 2],
    /// `--render-image`: render once after loading, then close.
    pub automatic: Option<PathBuf>,
    pub close_when_done: bool,
    /// The Render tool shows the work view (edges, overlays) instead of the rendered preview.
    pub work_view: bool,
    settle_frames: usize,
}

impl Viewer {
    /// `--render-image`: render once the model and references have loaded, then exit.
    pub fn render_on_load(&mut self, path: PathBuf) {
        self.still.automatic = Some(path);
    }

    /// Inspection → Render with the preview toggle on: the viewport shows the image as it will render.
    pub(super) fn render_preview_active(&self) -> bool {
        self.panel == Some(Panel::Inspect)
            && self.inspect_tool == super::inspection_panel::InspectTool::Render
            && !self.still.work_view
            && self.model.is_some()
    }

    /// Applies the include checkboxes to a view draw; shared by the preview and the saved image.
    pub(super) fn apply_render_content(
        &self,
        callback: &mut MeshCallback,
        scene: &Arc<crate::scene::Scene>,
    ) {
        let settings = &self.still.settings;
        callback.show_model = settings.include_model;
        callback.show_table = settings.include_table;
        callback.props = self
            .props
            .props
            .iter()
            .enumerate()
            .filter(|(_, p)| p.visible && p.in_render && self.panel == Some(Panel::Inspect))
            .flat_map(|(i, p)| {
                let highlighted = settings.include_overlays && self.props.selected == Some(i);
                p.draws(scene, highlighted)
            })
            .collect();
        if !settings.include_overlays {
            callback.face_overlay = None;
            callback.show_bounds = false;
            callback.show_selection = false;
            callback.uniform[3][1] = -1.;
        }
        callback.uniform[3][0] = if settings.include_edges { 1. } else { 0. };
    }

    /// Viewport background: the render's chosen background while previewing, else the showroom backdrop.
    pub(super) fn paint_view_background(&mut self, ui: &egui::Ui, rect: egui::Rect) {
        if !self.render_preview_active() {
            self.paint_backdrop(ui, rect);
            return;
        }
        let painter = ui.painter_at(rect);
        match self.still.settings.background {
            BackgroundChoice::Backdrop if self.showroom_active() => self.paint_backdrop(ui, rect),
            BackgroundChoice::Backdrop => {
                painter.rect_filled(rect, 0., Color32::from_rgb(13, 19, 28));
            }
            BackgroundChoice::Solid => {
                painter.rect_filled(rect, 0., self.still.settings.solid);
            }
            BackgroundChoice::Transparent => {
                // Checkerboard marks transparent pixels, as image editors do.
                let size = 12.;
                let (columns, rows) = (
                    (rect.width() / size).ceil() as i32,
                    (rect.height() / size).ceil() as i32,
                );
                for row in 0..rows {
                    for column in 0..columns {
                        let shade = if (row + column) % 2 == 0 { 70 } else { 95 };
                        let min = rect.min + egui::vec2(column as f32 * size, row as f32 * size);
                        let cell =
                            egui::Rect::from_min_size(min, egui::vec2(size, size)).intersect(rect);
                        painter.rect_filled(cell, 0., Color32::from_gray(shade));
                    }
                }
            }
        }
    }

    pub(super) fn render_busy(&self) -> bool {
        self.still.request.is_some() || self.still.job.is_some()
    }

    /// Builds the draw for the chosen content from the current camera and stage.
    pub(super) fn queue_still_render(&mut self) -> Result<(), String> {
        let path = render_capture::validate_path(&self.still.settings.path)?;
        let (output, _) = render_capture::resolve_size(
            &self.still.settings,
            self.still.viewport_px,
            render_capture::MAX_OUTPUT_EDGE,
        )?;
        let scene = self
            .model
            .as_ref()
            .map(|m| {
                self.preview
                    .as_ref()
                    .map_or(m.base.scene.clone(), |p| p.scene.clone())
            })
            .ok_or("Load a model first")?;
        let settings = &self.still.settings;
        let mut callback = self.mesh_callback(&scene, output[0] as f64 / output[1] as f64);
        self.apply_render_content(&mut callback, &scene);
        if !callback.show_model && callback.props.is_empty() && !callback.show_table {
            return Err("Choose at least one thing to include".into());
        }
        let background = self.render_background();
        self.still.request = Some(Request {
            callback,
            output,
            quality: settings.quality,
            background,
            path,
        });
        self.still.error = None;
        self.status = "Rendering still image…".into();
        Ok(())
    }

    /// The chosen render background, resolved against the current showroom.
    pub(super) fn render_background(&self) -> BackgroundSpec {
        match self.still.settings.background {
            BackgroundChoice::Transparent => BackgroundSpec::Ready(Background::Transparent),
            BackgroundChoice::Solid => {
                let [r, g, b, _] = self.still.settings.solid.to_array();
                BackgroundSpec::Ready(Background::Solid([r, g, b]))
            }
            BackgroundChoice::Backdrop if self.showroom_active() => {
                match self.showroom.backdrop_source() {
                    BackdropSource::Image(image) => BackgroundSpec::Ready(Background::Image(image)),
                    BackdropSource::Preset(kind, spot) => BackgroundSpec::Preset(kind, spot),
                }
            }
            BackgroundChoice::Backdrop => BackgroundSpec::Ready(Background::Solid([13, 19, 28])),
        }
    }

    /// Runs a queued render on the GPU (native frames only), then composes on a worker.
    pub(super) fn run_still_render(&mut self, state: &egui_wgpu::RenderState, ctx: &egui::Context) {
        let Some(Request {
            callback,
            output,
            quality,
            background,
            path,
        }) = self.still.request.take()
        else {
            return;
        };
        let (raw, size, factor) = match render_raw(state, &callback, output, quality) {
            Ok(rendered) => rendered,
            Err(error) => {
                self.still.error = Some(error);
                self.status = "Still render failed; nothing was written".into();
                return;
            }
        };
        let (tx, rx) = mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let output = [size[0] / factor, size[1] / factor];
            let result = compose_output(&raw, size, factor, background)
                .and_then(|image| render_capture::save_png_new(&path, &image))
                .map(|()| {
                    format!(
                        "Rendered {} × {} image ({factor}×{factor} samples) to {}",
                        output[0],
                        output[1],
                        path.display()
                    )
                });
            let _ = tx.send(result);
            repaint.request_repaint();
        });
        self.still.job = Some(rx);
    }

    pub(super) fn still_render_tick(&mut self, ctx: &egui::Context) {
        if let Some(job) = &self.still.job {
            match job.try_recv() {
                Ok(result) => {
                    self.still.job = None;
                    match result {
                        Ok(message) => self.status = message,
                        Err(error) => {
                            self.status = "Still render failed".into();
                            self.still.error = Some(error);
                        }
                    }
                    if self.still.close_when_done {
                        if let Some(error) = &self.still.error {
                            *self.failure.lock().unwrap() = Some(error.clone());
                        }
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(50))
                }
                Err(TryRecvError::Disconnected) => {
                    self.still.job = None;
                    self.still.error = Some("Render worker ended unexpectedly".into());
                }
            }
        }
        let ready = self.model.is_some() && !self.props.loading() && self.pending.is_none();
        if self.still.automatic.is_some() && ready {
            self.still.settle_frames += 1;
            ctx.request_repaint();
            if self.still.settle_frames >= 3 {
                let path = self.still.automatic.take().expect("checked above");
                self.still.settings.path = path.display().to_string();
                self.still.close_when_done = true;
                if let Err(error) = self.queue_still_render() {
                    *self.failure.lock().unwrap() = Some(error);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    pub(super) fn render_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.still.work_view, false, "Rendered preview")
                .on_hover_text("Show the viewport exactly as the image will render");
            ui.selectable_value(&mut self.still.work_view, true, "Work view")
                .on_hover_text("Edges, outlines and analysis overlays as usual");
        });
        ui.small("Saves the current view as a high-quality PNG. Choose what to include.");
        let settings = &mut self.still.settings;
        ui.checkbox(&mut settings.include_model, "Optimized model");
        if !self.props.props.is_empty() {
            ui.label("Reference models");
            for prop in &mut self.props.props {
                ui.add_enabled(
                    prop.visible,
                    egui::Checkbox::new(&mut prop.in_render, prop.label.as_str()),
                );
            }
        }
        ui.add_enabled(
            self.showroom.enabled,
            egui::Checkbox::new(&mut settings.include_table, "Showroom table"),
        );
        ui.checkbox(&mut settings.include_edges, "Mesh edges");
        ui.checkbox(
            &mut settings.include_overlays,
            "Analysis colours, bounds and selection",
        );
        if self.showroom.enabled {
            self.lighting_controls(ui);
        } else {
            ui.small("Turn on the showroom in the Showroom tool to choose render lighting.");
        }
        let settings = &mut self.still.settings;
        ui.label("Background");
        egui::ComboBox::from_id_salt("render-background")
            .width(ui.available_width())
            .selected_text(settings.background.label())
            .show_ui(ui, |ui| {
                for choice in BackgroundChoice::ALL {
                    ui.selectable_value(&mut settings.background, choice, choice.label());
                }
            });
        if settings.background == BackgroundChoice::Solid {
            ui.horizontal(|ui| {
                ui.label("Background colour");
                egui::color_picker::color_edit_button_srgba(
                    ui,
                    &mut settings.solid,
                    egui::color_picker::Alpha::Opaque,
                );
            });
        }
        ui.label("Image size");
        egui::ComboBox::from_id_salt("render-size")
            .width(ui.available_width())
            .selected_text(settings.size.label())
            .show_ui(ui, |ui| {
                for size in OutputSize::ALL {
                    ui.selectable_value(&mut settings.size, size, size.label());
                }
            });
        if settings.size == OutputSize::Custom {
            ui.horizontal(|ui| {
                for (value, name) in settings.custom_size.iter_mut().zip(["W", "H"]) {
                    ui.label(name);
                    ui.add(egui::DragValue::new(value).range(16..=render_capture::MAX_OUTPUT_EDGE));
                }
            });
        }
        ui.label("Quality");
        egui::ComboBox::from_id_salt("render-quality")
            .width(ui.available_width())
            .selected_text(settings.quality.label())
            .show_ui(ui, |ui| {
                for quality in Quality::ALL {
                    ui.selectable_value(&mut settings.quality, quality, quality.label());
                }
            });
        ui.horizontal(|ui| {
            ui.label("Image name");
            ui.add(
                egui::TextEdit::singleline(&mut settings.name)
                    .hint_text("render")
                    .desired_width(f32::INFINITY),
            );
        });
        ui.horizontal_wrapped(|ui| {
            let ready = self.model.is_some() && !self.render_busy();
            if ui
                .add_enabled(ready, egui::Button::new("Save rendered image…"))
                .on_hover_text("Choose a folder; the image is saved there as <name>.png")
                .clicked()
            {
                self.open_file_dialog(crate::file_dialog::Purpose::RenderImage);
            }
            if self.render_busy() {
                ui.spinner();
            }
        });
        if let Some(error) = &self.still.error {
            ui.colored_label(Color32::from_rgb(255, 150, 135), error);
        }
        super::tool_rail::note(ui, "Uses the current camera; plane outlines and the view cube are not drawn. Existing files are never replaced.");
        self.view_controls(ui);
    }
}

/// Renders `callback` at `output` with the best supersampling the device allows.
pub(super) fn render_raw(
    state: &egui_wgpu::RenderState,
    callback: &MeshCallback,
    output: [u32; 2],
    quality: Quality,
) -> Result<(Vec<u8>, [u32; 2], u32), String> {
    let max_edge = state.device.limits().max_texture_dimension_2d;
    let settings = RenderSettings {
        size: OutputSize::Custom,
        custom_size: output,
        quality,
        ..RenderSettings::default()
    };
    let (output, factor) = render_capture::resolve_size(&settings, output, max_edge)?;
    let size = [output[0] * factor, output[1] * factor];
    render_capture::render_offscreen(state, callback, size).map(|raw| (raw, size, factor))
}

/// Worker step: resolves preset backdrops at output size and composes the image.
pub(super) fn compose_output(
    raw: &[u8],
    size: [u32; 2],
    factor: u32,
    background: BackgroundSpec,
) -> Result<image::RgbaImage, String> {
    let output = [size[0] / factor, size[1] / factor];
    let background = match background {
        BackgroundSpec::Ready(background) => background,
        BackgroundSpec::Preset(kind, spot) => {
            let scale = (PRESET_BACKDROP_EDGE as f64 / output[0].max(output[1]) as f64).min(1.);
            let preset = [output[0], output[1]].map(|v| ((v as f64 * scale) as usize).max(1));
            Background::Image(Arc::new(showroom::backdrop_image_sized(kind, preset, spot)))
        }
    };
    render_capture::compose(raw, size, factor, &background)
}
