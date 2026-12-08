//! Inspection → Render: six axis-aligned product views rendered in one go,
//! previewed in a gallery, then saved together as `<prefix>_<view>.png`.
use super::render_panel::{compose_output, render_raw, BackgroundSpec};
use super::Viewer;
use crate::file_dialog::Purpose;
use crate::render_capture::{self, Quality, VIEWS};
use crate::renderer::MeshCallback;
use crate::scene::Camera;
use eframe::egui::{self, Color32};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

/// One view waiting for the GPU.
pub(super) struct ViewJob {
    pub name: &'static str,
    pub callback: MeshCallback,
}

pub(super) struct ViewImage {
    pub name: &'static str,
    pub image: image::RgbaImage,
    texture: egui::TextureHandle,
}

type Composed = (&'static str, Result<image::RgbaImage, String>);

#[derive(Default)]
pub(super) struct ViewBatch {
    pub queue: Vec<ViewJob>,
    output: [u32; 2],
    quality: Option<Quality>,
    background: Option<BackgroundSpec>,
    channel: Option<(Sender<Composed>, Receiver<Composed>)>,
    composing: usize,
    pub views: Vec<ViewImage>,
    pub enlarged: Option<usize>,
    pub error: Option<String>,
    announced: bool,
    save: Option<Receiver<Result<String, String>>>,
    /// `--render-views`: save without preview, then close.
    pub automatic: Option<PathBuf>,
    settle_frames: usize,
}

impl ViewBatch {
    pub fn busy(&self) -> bool {
        !self.queue.is_empty() || self.composing > 0 || self.save.is_some()
    }
}

impl Viewer {
    /// `--render-views`: render the six views after loading and save them under `prefix`.
    pub fn render_views_on_load(&mut self, prefix: PathBuf) {
        self.views.automatic = Some(prefix);
    }

    /// Camera looking from `direction`, fitted to the model and included references.
    fn view_camera(&self, direction: [f64; 3], scene: &crate::scene::Scene, aspect: f64) -> Camera {
        let (yaw, pitch) = crate::view_cube::orientation(direction).expect("views are unit axes");
        let mut camera = Camera {
            yaw,
            pitch,
            ..Camera::default()
        };
        let mut points: Vec<[f64; 3]> = if self.still.settings.include_model {
            scene
                .bounds_lines
                .iter()
                .map(|v| [v[0], v[1], v[2]].map(f64::from))
                .collect()
        } else {
            Vec::new()
        };
        points.extend(self.prop_points(scene));
        camera.fit_points(&points, aspect);
        camera
    }

    /// Builds the six view draws from the current content settings.
    pub(super) fn queue_view_batch(&mut self) -> Result<(), String> {
        if self.views.busy() || self.render_busy() {
            return Err("Wait for the current render to finish".into());
        }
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
        let aspect = output[0] as f64 / output[1] as f64;
        let mut queue = Vec::with_capacity(VIEWS.len());
        for (name, direction) in VIEWS {
            let camera = self.view_camera(direction, &scene, aspect);
            let mut callback = self.mesh_callback_for(&camera, &scene, aspect);
            self.apply_render_content(&mut callback, &scene);
            // Views are square to the model frame: undo any turntable angle.
            for (row, identity) in callback.presentation[..3]
                .iter_mut()
                .zip(crate::renderer::PLAIN_PRESENTATION)
            {
                *row = identity;
            }
            callback.presentation[3][3] = 0.;
            // Seen from below, the table would hide the part.
            if name == "bottom" {
                callback.show_table = false;
            }
            if !callback.show_model && callback.props.is_empty() {
                return Err("Choose the model or a reference model to include".into());
            }
            queue.push(ViewJob { name, callback });
        }
        self.views.views.clear();
        self.views.enlarged = None;
        self.views.error = None;
        self.views.output = output;
        self.views.quality = Some(self.still.settings.quality);
        self.views.background = Some(self.render_background());
        self.views.channel = Some(mpsc::channel());
        self.views.announced = false;
        self.views.queue = queue;
        self.status = "Rendering six views…".into();
        Ok(())
    }

    /// Native frames: renders one queued view per frame and composes it on a worker.
    pub(super) fn run_view_batch(&mut self, state: &egui_wgpu::RenderState, ctx: &egui::Context) {
        if self.views.queue.is_empty() {
            return;
        }
        let job = self.views.queue.remove(0);
        let (Some(quality), Some(background), Some((tx, _))) = (
            self.views.quality,
            self.views.background.clone(),
            &self.views.channel,
        ) else {
            return;
        };
        match render_raw(state, &job.callback, self.views.output, quality) {
            Ok((raw, size, factor)) => {
                let (tx, repaint, name) = (tx.clone(), ctx.clone(), job.name);
                self.views.composing += 1;
                std::thread::spawn(move || {
                    let _ = tx.send((name, compose_output(&raw, size, factor, background)));
                    repaint.request_repaint();
                });
            }
            Err(error) => {
                self.views.queue.clear();
                self.views.error = Some(error);
            }
        }
        ctx.request_repaint();
    }

    /// Collects composed views (kept in `VIEWS` order) and finishes saves.
    pub(super) fn view_batch_tick(&mut self, ctx: &egui::Context) {
        if let Some((_, rx)) = &self.views.channel {
            while let Ok((name, result)) = rx.try_recv() {
                self.views.composing = self.views.composing.saturating_sub(1);
                match result {
                    Ok(image) => {
                        let preview = egui::ColorImage::from_rgba_unmultiplied(
                            [image.width() as usize, image.height() as usize],
                            image.as_raw(),
                        );
                        let texture = ctx.load_texture(
                            format!("view-{name}"),
                            preview,
                            egui::TextureOptions::LINEAR,
                        );
                        self.views.views.push(ViewImage {
                            name,
                            image,
                            texture,
                        });
                        let order = |n: &str| VIEWS.iter().position(|(v, _)| *v == n);
                        self.views.views.sort_by_key(|v| order(v.name));
                    }
                    Err(error) => self.views.error = Some(error),
                }
            }
        }
        if self.views.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
        let complete = self.views.views.len() == VIEWS.len() && !self.views.busy();
        if let Some(rx) = &self.views.save {
            if let Ok(result) = rx.try_recv() {
                self.views.save = None;
                match result {
                    Ok(message) => self.status = message,
                    Err(error) => self.views.error = Some(error),
                }
                if self.still.close_when_done {
                    if let Some(error) = &self.views.error {
                        *self.failure.lock().unwrap() = Some(error.clone());
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        if complete && !self.views.announced {
            self.views.announced = true;
            self.status = "Six views ready · review them, then Save all views…".into();
            if let Some(prefix) = self.views.automatic.take() {
                self.save_views(prefix);
            }
        }
        if self.views.automatic.is_some() && self.views.views.is_empty() && !self.views.busy() {
            let ready = self.model.is_some() && !self.props.loading() && self.pending.is_none();
            if ready {
                self.views.settle_frames += 1;
                ctx.request_repaint();
                if self.views.settle_frames >= 3 {
                    self.still.close_when_done = true;
                    if let Err(error) = self.queue_view_batch() {
                        *self.failure.lock().unwrap() = Some(error);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }
    }

    /// Saves all six views as `<prefix>_<view>.png` on a worker, or none of them.
    pub(super) fn save_views(&mut self, prefix: PathBuf) {
        if self.views.views.len() != VIEWS.len() || self.views.save.is_some() {
            return;
        }
        let images: Vec<image::RgbaImage> =
            self.views.views.iter().map(|v| v.image.clone()).collect();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = render_capture::save_views_new(&prefix, &images).map(|paths| {
                format!(
                    "Saved six views: {} … {}",
                    paths
                        .first()
                        .map_or(String::new(), |p| p.display().to_string()),
                    paths
                        .last()
                        .map_or(String::new(), |p| p.display().to_string())
                )
            });
            let _ = tx.send(result);
        });
        self.views.save = Some(rx);
        self.status = "Saving six views…".into();
    }

    pub(super) fn view_controls(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.strong("Six views");
        super::tool_rail::note(ui, "Front, back, left, right, top and bottom, square to the model axes, with the same content, lighting, size and background.");
        ui.horizontal_wrapped(|ui| {
            let ready = self.model.is_some() && !self.views.busy() && !self.render_busy();
            if ui
                .add_enabled(ready, egui::Button::new("Render six views"))
                .clicked()
            {
                if let Err(error) = self.queue_view_batch() {
                    self.views.error = Some(error);
                }
            }
            if self.views.busy() {
                ui.spinner();
                ui.label(format!("{} of {}", self.views.views.len(), VIEWS.len()));
            }
        });
        if let Some(error) = &self.views.error {
            ui.colored_label(Color32::from_rgb(255, 150, 135), error);
        }
        if self.views.views.is_empty() {
            return;
        }
        let width = ((ui.available_width() - 12.) / 2.).max(60.);
        egui::Grid::new("six-view-gallery")
            .num_columns(2)
            .show(ui, |ui| {
                for (index, view) in self.views.views.iter().enumerate() {
                    let size = view.texture.size_vec2();
                    let height = width * size.y / size.x.max(1.);
                    ui.vertical(|ui| {
                        let image =
                            egui::Image::new((view.texture.id(), egui::vec2(width, height)))
                                .sense(egui::Sense::click());
                        if ui.add(image).on_hover_text("Click to enlarge").clicked() {
                            self.views.enlarged = Some(index);
                        }
                        ui.small(view.name);
                    });
                    if index % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
        ui.horizontal_wrapped(|ui| {
            let complete = self.views.views.len() == VIEWS.len() && !self.views.busy();
            if ui
                .add_enabled(complete, egui::Button::new("Save all views…"))
                .on_hover_text(
                    "Choose a folder and name prefix: <prefix>_front.png … <prefix>_bottom.png",
                )
                .clicked()
            {
                self.open_file_dialog(Purpose::SaveViews);
            }
            if ui
                .add_enabled(!self.views.busy(), egui::Button::new("Discard views"))
                .clicked()
            {
                self.views.views.clear();
                self.views.enlarged = None;
            }
        });
        self.enlarged_view(ui.ctx());
    }

    fn enlarged_view(&mut self, ctx: &egui::Context) {
        let Some(index) = self.views.enlarged.filter(|i| *i < self.views.views.len()) else {
            return;
        };
        let view = &self.views.views[index];
        let mut open = true;
        egui::Window::new(format!("View · {}", view.name))
            .open(&mut open)
            .collapsible(false)
            .default_width(820.)
            .show(ctx, |ui| {
                let size = view.texture.size_vec2();
                let width = ui.available_width().clamp(200., 1200.);
                ui.image((
                    view.texture.id(),
                    egui::vec2(width, width * size.y / size.x.max(1.)),
                ));
                ui.small(format!(
                    "{} × {} px",
                    view.image.width(),
                    view.image.height()
                ));
            });
        if !open {
            self.views.enlarged = None;
        }
    }
}

#[cfg(test)]
impl Viewer {
    /// Test seam: stands in for the GPU pass by delivering composed views.
    pub(super) fn inject_composed_views(&mut self, image: &image::RgbaImage) {
        let (tx, rx) = mpsc::channel();
        for (name, _) in VIEWS {
            let _ = tx.send((name, Ok(image.clone())));
        }
        self.views.composing = VIEWS.len();
        self.views.channel = Some((tx, rx));
        self.views.announced = false;
    }
}
