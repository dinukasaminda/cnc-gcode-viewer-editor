//! Stage 3: mirror-symmetry check and turntable showroom review.
use super::section_panel::{plane_outline, PlaneOutline};
use super::{Panel, Viewer};
use crate::renderer::{FaceOverlay, OverlayKind};
use crate::scene::Scene;
use crate::showroom::{self, Backdrop, Layout, Lighting, TableFinish};
use crate::symmetry_live::PlaneChoice;
use dpo_mesh::symmetry::Axis;
use dpo_mesh::Mesh;
use eframe::egui::{self, Color32};
use std::sync::Arc;

/// Inspection tools; each opens only its own controls in the panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum InspectTool {
    #[default]
    Symmetry,
    Turntable,
    Showroom,
    References,
    Render,
}

impl InspectTool {
    pub(super) const ALL: [Self; 5] = [
        Self::Symmetry,
        Self::Turntable,
        Self::Showroom,
        Self::References,
        Self::Render,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Symmetry => "Symmetry",
            Self::Turntable => "Turntable",
            Self::Showroom => "Showroom",
            Self::References => "References",
            Self::Render => "Render",
        }
    }

    pub(super) fn help(self) -> &'static str {
        match self {
            Self::Symmetry => "Mirror-symmetry check by axis with a deviation heatmap",
            Self::Turntable => "Rotate the displayed model about an axis",
            Self::Showroom => "Model colour, table, lighting and backdrop",
            Self::References => "Shapes and decorative models placed for context",
            Self::Render => "Save a high-quality image of the current view",
        }
    }
}

impl Viewer {
    pub(super) fn showroom_active(&self) -> bool {
        self.panel == Some(Panel::Inspect) && self.showroom.enabled && self.model.is_some()
    }

    /// Display-only model rotation; identity outside the showroom.
    pub(super) fn model_rotation(&self) -> [[f64; 3]; 3] {
        if self.showroom_active() {
            self.showroom.rotation()
        } else {
            showroom::IDENTITY
        }
    }

    /// Camera rows with the showroom rotation folded in, for CPU overlays.
    pub(super) fn view_uniform(&self, aspect: f64) -> [[f32; 4]; 5] {
        showroom::compose(self.camera.uniform(aspect, 0, None), &self.model_rotation())
    }

    pub(super) fn displayed_mesh(&self) -> Option<&Arc<Mesh>> {
        let model = self.model.as_ref()?;
        Some(self.preview.as_ref().map_or(&model.base.mesh, |p| &p.mesh))
    }

    /// Showroom uniform rows for the renderer, or the plain identity rows.
    pub(super) fn presentation(&self, scene: &Scene) -> [[f32; 4]; 7] {
        if self.showroom_active() {
            self.showroom.uniform_rows(&Layout::new(
                scene,
                self.showroom.axis,
                &self.prop_points(scene),
            ))
        } else {
            crate::renderer::PLAIN_PRESENTATION
        }
    }

    /// Current per-face deviation for the displayed mesh while Inspection shows it.
    /// The symmetry heatmap belongs to the Symmetry tool; other tools show the model's own colour.
    fn symmetry_view(&self) -> bool {
        self.panel == Some(Panel::Inspect) && self.inspect_tool == InspectTool::Symmetry
    }

    pub(super) fn deviation_overlay(&self) -> Option<FaceOverlay> {
        if !self.symmetry_view() || !self.symmetry.show_heatmap {
            return None;
        }
        let current = self.symmetry.current(self.displayed_mesh()?)?;
        Some(FaceOverlay {
            values: current.deviation.clone(),
            scale: self.symmetry.tolerance_mm as f32,
            kind: OverlayKind::Deviation,
        })
    }

    pub(super) fn inspection_tick(&mut self, ctx: &egui::Context) {
        self.symmetry.poll();
        let scene = self.model.as_ref().map(|m| {
            self.preview
                .as_ref()
                .map_or(m.base.scene.clone(), |p| p.scene.clone())
        });
        // Imports finish only once a model exists so they can be placed beside it.
        let was_loading = self.props.loading();
        if let Some(status) = scene.as_deref().and_then(|s| self.props.poll(Some(s))) {
            self.status = status;
        }
        if was_loading && !self.props.loading() {
            // Panels were drawn before this import finished; show its result now.
            ctx.request_repaint();
        }
        if self.props.loading() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        if self.symmetry.running() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        if self.showroom_active() {
            let seconds = ctx.input(|i| i.stable_dt) as f64;
            if self.showroom.advance(seconds) {
                ctx.request_repaint();
            }
        }
    }

    pub(super) fn mirror_plane_outline(&self, ui: &egui::Ui, rect: egui::Rect, scene: &Scene) {
        if !self.symmetry_view() || !self.symmetry.show_plane {
            return;
        }
        let Some(mesh) = self.displayed_mesh() else {
            return;
        };
        // Prefer the measured plane so the outline matches the reported numbers.
        let plane = match self.symmetry.current(mesh) {
            Some(current) => current.report.plane,
            None => match crate::symmetry_live::plane(mesh, self.symmetry.settings) {
                Ok(plane) => plane,
                Err(_) => return,
            },
        };
        let axis = plane.axis.index();
        let offset = ((plane.offset_mm - scene.center_mm[axis]) / scene.scale_mm) as f32;
        if !offset.is_finite() {
            return;
        }
        plane_outline(
            ui,
            rect,
            self.view_uniform(rect.aspect_ratio() as f64),
            &PlaneOutline {
                axis,
                offset,
                half: scene.half_extent,
                label: &format!("{} mirror plane", plane.axis.label()),
                color: Color32::from_rgb(120, 200, 255),
            },
        );
    }

    pub(super) fn paint_backdrop(&mut self, ui: &egui::Ui, rect: egui::Rect) {
        if !self.showroom_active() {
            return;
        }
        let texture = self.showroom.backdrop_texture(ui.ctx());
        let uv = showroom::cover_uv(texture.size(), rect);
        ui.painter_at(rect)
            .image(texture.id(), rect, uv, Color32::WHITE);
    }

    /// Inspection tool contents for the tool chosen in the rail.
    pub(super) fn inspection_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(mesh) = self.displayed_mesh().cloned() else {
            return;
        };
        ui.small(self.displayed_geometry_label());
        match self.inspect_tool {
            InspectTool::Symmetry => self.symmetry_controls(ui, ctx, &mesh),
            InspectTool::Turntable => self.turntable_controls(ui),
            InspectTool::Showroom => {
                self.model_colour_controls(ui);
                ui.separator();
                self.showroom_controls(ui, ctx);
            }
            InspectTool::References => self.reference_model_controls(ui, ctx),
            InspectTool::Render => self.render_controls(ui),
        }
    }

    /// Lighting for the showroom view and renders; shared by the Showroom and Render tools.
    pub(super) fn lighting_controls(&mut self, ui: &mut egui::Ui) {
        ui.label("Lighting");
        egui::ComboBox::from_id_salt(ui.id().with("showroom-lighting"))
            .width(ui.available_width())
            .selected_text(self.showroom.lighting.label())
            .show_ui(ui, |ui| {
                for lighting in Lighting::ALL {
                    ui.selectable_value(&mut self.showroom.lighting, lighting, lighting.label());
                }
            });
        ui.add_enabled(
            self.showroom.lighting != Lighting::Off,
            egui::Slider::new(&mut self.showroom.spotlight, 0.0..=2.0).text("Light intensity"),
        );
    }

    fn model_colour_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.showroom.highlight, "Highlight model colour");
            let picked = egui::color_picker::color_edit_button_srgba(
                ui,
                &mut self.showroom.model_color,
                egui::color_picker::Alpha::Opaque,
            );
            // Choosing a colour is a clear request to see it.
            if picked.changed() {
                self.showroom.highlight = true;
            }
        });
        ui.small("Shown in Inspection and renders. The symmetry heatmap appears only in the Symmetry tool.");
    }

    fn symmetry_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, mesh: &Arc<Mesh>) {
        super::tool_rail::note(ui, "Axes follow the displayed model frame. Use Show original / Show optimized above to compare.");
        let settings = &mut self.symmetry.settings;
        axis_dropdown(
            ui,
            "symmetry-axis",
            "Mirror axis",
            &mut settings.axis,
            |a| format!("{} (plane normal)", a.label()),
        );
        ui.label("Mirror plane position");
        egui::ComboBox::from_id_salt("symmetry-plane")
            .width(ui.available_width())
            .selected_text(settings.plane.label())
            .show_ui(ui, |ui| {
                for choice in PlaneChoice::ALL {
                    ui.selectable_value(&mut settings.plane, choice, choice.label());
                }
            });
        if settings.plane == PlaneChoice::Custom {
            ui.add(
                egui::DragValue::new(&mut settings.custom_offset_mm)
                    .speed(0.1)
                    .suffix(" mm")
                    .prefix(format!("{} = ", settings.axis.label())),
            );
        }
        ui.horizontal(|ui| {
            ui.label("Tolerance");
            ui.add(
                egui::DragValue::new(&mut self.symmetry.tolerance_mm)
                    .speed(0.01)
                    .range(0.001..=100.)
                    .suffix(" mm"),
            );
        });
        ui.checkbox(&mut self.symmetry.show_heatmap, "Colour faces by deviation");
        ui.checkbox(&mut self.symmetry.show_plane, "Show mirror plane");
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    !self.symmetry.running(),
                    egui::Button::new("Check symmetry"),
                )
                .clicked()
            {
                self.symmetry
                    .start(mesh.clone(), self.displayed_geometry_label(), ctx);
                self.status = "Checking mirror symmetry · source unchanged".into();
            }
            if self.symmetry.running() {
                ui.spinner();
                if ui.button("Cancel check").clicked() {
                    self.symmetry.cancel();
                    self.status = "Symmetry check cancelled · previous result retained".into();
                }
            }
        });
        if let Some(error) = &self.symmetry.error {
            ui.colored_label(Color32::from_rgb(255, 150, 135), error);
        }
        let tolerance = self.symmetry.tolerance_mm;
        let Some(result) = &self.symmetry.result else {
            ui.small("Reflects every vertex and face centroid and measures the gap to the original surface.");
            return;
        };
        if self.symmetry.current(mesh).is_none() {
            ui.colored_label(
                Color32::from_rgb(255, 175, 100),
                "Geometry or plane settings changed. Run the check again.",
            );
            return;
        }
        let report = &result.report;
        let within = report.area_fraction_within(tolerance);
        let verdict = if report.max_deviation_mm <= tolerance {
            (
                Color32::from_rgb(120, 220, 160),
                "Symmetric within tolerance",
            )
        } else {
            (
                Color32::from_rgb(255, 175, 100),
                "Asymmetric beyond tolerance",
            )
        };
        ui.colored_label(verdict.0, verdict.1);
        ui.label(format!(
            "{} plane at {} = {:.4} mm",
            report.plane.axis.label(),
            report.plane.axis.label(),
            report.plane.offset_mm
        ));
        egui::Grid::new("symmetry-metrics")
            .num_columns(2)
            .show(ui, |ui| {
                for (name, value) in [
                    ("Max deviation", report.max_deviation_mm),
                    ("95% of faces ≤", report.p95_face_deviation_mm),
                    ("Mean", report.mean_deviation_mm),
                    ("RMS", report.rms_deviation_mm),
                ] {
                    ui.label(name);
                    ui.label(format!("{value:.4} mm"));
                    ui.end_row();
                }
                ui.label("Area within tolerance");
                ui.label(format!("{:.1}%", within * 100.));
                ui.end_row();
            });
        ui.small(format!(
            "{} samples on {} · sampled surface distance, not certified Hausdorff, deformation or strength evidence.",
            report.sample_count, result.geometry
        ));
        let worst = report.worst_face;
        if ui.button("Highlight worst face").clicked() {
            self.selected = Some(worst);
            self.status = format!(
                "Face {} deviates {:.4} mm from its mirror image",
                worst + 1,
                report.max_deviation_mm
            );
        }
        ui.horizontal_wrapped(|ui| {
            for (color, text) in [
                (Color32::from_rgb(41, 179, 107), "≤ tolerance"),
                (Color32::from_rgb(245, 214, 56), "at tolerance"),
                (Color32::from_rgb(235, 51, 43), "≥ 3× tolerance"),
            ] {
                ui.colored_label(color, "■");
                ui.small(text);
            }
        });
    }

    fn turntable_controls(&mut self, ui: &mut egui::Ui) {
        let previous = self.showroom.axis;
        axis_dropdown(
            ui,
            "turntable-axis",
            "Rotation axis",
            &mut self.showroom.axis,
            |a| match a {
                Axis::Z => "Z · vertical turntable".into(),
                other => format!("{} · tumble above the table", other.label()),
            },
        );
        if previous != self.showroom.axis {
            self.showroom.angle_rad = 0.;
            self.fit_requested = true;
        }
        ui.horizontal_wrapped(|ui| {
            let label = if self.showroom.playing {
                "Pause"
            } else {
                "Play turntable"
            };
            if ui.button(label).clicked() {
                self.showroom.playing = !self.showroom.playing;
            }
            if ui.button("Step 45°").clicked() {
                self.showroom.step(45.);
            }
            if ui.button("Reset angle").clicked() {
                self.showroom.angle_rad = 0.;
            }
        });
        ui.add(
            egui::Slider::new(&mut self.showroom.speed_deg_per_s, 5.0..=180.0).text("Speed (°/s)"),
        );
        ui.checkbox(&mut self.showroom.reverse, "Reverse direction");
        ui.label(format!(
            "Angle {:.0}° · one turn in {:.1} s",
            self.showroom.angle_rad.to_degrees(),
            360. / self.showroom.speed_deg_per_s
        ));
        super::tool_rail::note(ui, "Display-only rotation: visual review for distortion or defects, not a measurement. Exports and projects are unchanged.");
    }

    fn showroom_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if ui
            .checkbox(&mut self.showroom.enabled, "Table, lighting and backdrop")
            .changed()
        {
            self.fit_requested = true;
        }
        ui.add_enabled_ui(self.showroom.enabled, |ui| {
            ui.label("Table finish");
            egui::ComboBox::from_id_salt("showroom-table")
                .width(ui.available_width())
                .selected_text(self.showroom.table.label())
                .show_ui(ui, |ui| {
                    for finish in TableFinish::ALL {
                        ui.selectable_value(&mut self.showroom.table, finish, finish.label());
                    }
                });
            if self.showroom.table == TableFinish::Custom {
                ui.horizontal(|ui| {
                    ui.label("Table colour");
                    egui::color_picker::color_edit_button_srgba(
                        ui,
                        &mut self.showroom.custom_table,
                        egui::color_picker::Alpha::Opaque,
                    );
                });
            }
            self.lighting_controls(ui);
            ui.label("Backdrop");
            egui::ComboBox::from_id_salt("showroom-backdrop")
                .width(ui.available_width())
                .selected_text(self.showroom.backdrop.label())
                .show_ui(ui, |ui| {
                    for backdrop in Backdrop::ALL {
                        ui.selectable_value(
                            &mut self.showroom.backdrop,
                            backdrop,
                            backdrop.label(),
                        );
                    }
                });
            if self.showroom.backdrop == Backdrop::Custom {
                ui.add(
                    egui::TextEdit::singleline(&mut self.showroom.image_path)
                        .hint_text("PNG or JPEG image path")
                        .desired_width(f32::INFINITY),
                );
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !self.showroom.loading_image(),
                            egui::Button::new("Load backdrop image"),
                        )
                        .clicked()
                    {
                        self.showroom.load_custom_image(ctx);
                    }
                    if self.showroom.loading_image() {
                        ui.spinner();
                    }
                });
                match self.showroom.custom_image_name() {
                    Some(name) => ui.small(format!("Showing {name}")),
                    None => ui.small("Charcoal studio is shown until an image loads."),
                };
                ui.small(format!(
                    "Up to {} MiB; large images are downscaled for display only.",
                    showroom::MAX_BACKDROP_BYTES / 1024 / 1024
                ));
                if let Some(error) = &self.showroom.image_error {
                    ui.colored_label(Color32::from_rgb(255, 150, 135), error);
                }
            }
        });
    }
}

fn axis_dropdown(
    ui: &mut egui::Ui,
    id: &str,
    label: &str,
    axis: &mut Axis,
    name: impl Fn(Axis) -> String,
) {
    ui.label(label);
    egui::ComboBox::from_id_salt(id)
        .width(ui.available_width())
        .selected_text(name(*axis))
        .show_ui(ui, |ui| {
            for candidate in Axis::ALL {
                ui.selectable_value(axis, candidate, name(candidate));
            }
        });
}
