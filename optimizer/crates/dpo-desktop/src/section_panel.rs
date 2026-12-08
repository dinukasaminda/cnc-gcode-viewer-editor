//! Live cutaway controls and an asynchronously refreshed intersection plot.
use super::Viewer;
use crate::section_live::Request;
use eframe::egui::{self, Color32};

impl Viewer {
    pub fn set_section_open(&mut self, open: bool) {
        if self.section_open != open {
            self.section_open = open;
            self.fit_requested = true;
        }
        if self.section_active() && self.face_selection.is_painting() {
            self.face_selection.cancel_stroke();
            self.brush_path = None;
            self.status = "Brush stroke cancelled · section preview opened".into();
        }
    }

    pub(super) fn section_active(&self) -> bool {
        self.section_open && self.section.enabled
    }

    pub(super) fn section_plane_outline(&self, ui: &egui::Ui, rect: egui::Rect, half: [f32; 3]) {
        if !self.section_active() || !self.section.show_plane {
            return;
        }
        let axis = self.section.axis;
        plane_outline(
            ui,
            rect,
            self.view_uniform(rect.aspect_ratio() as f64),
            &PlaneOutline {
                axis,
                offset: half[axis] * (2. * self.section.fraction as f32 - 1.),
                half,
                label: &format!("{} section plane", ["X", "Y", "Z"][axis]),
                color: Color32::from_rgb(255, 180, 75),
            },
        );
    }

    pub(super) fn section_panel(&mut self, ctx: &egui::Context) {
        if !self.section_open {
            return;
        }
        let mut close = false;
        egui::SidePanel::right("section-panel")
            .default_width(310.)
            .min_width(260.)
            .max_width(420.)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("Section analysis");
                    if ui.button("Close section panel").clicked() {
                        close = true;
                    }
                    ui.label("Live 3D cutaway");
                    ui.separator();
                    if self.model.is_none() {
                        ui.label("Load a model in stage 1 first.");
                        return;
                    }
                    ui.strong(self.displayed_geometry_label());
                    super::tool_rail::note(ui, "Use Show original / Show optimized above to compare the displayed candidate or history state. Available from every workflow stage.");
                    if self.preview.is_none() && self.cached_preview.is_none() {
                        ui.small("Select a candidate or add a history step in Optimization to enable comparison.");
                    }
                    ui.separator();
                    ui.checkbox(&mut self.section.enabled, "Live section");
                    ui.add_enabled_ui(self.section.enabled, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Plane normal");
                            for (axis, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                                ui.selectable_value(&mut self.section.axis, axis, name);
                            }
                        });
                        ui.add(egui::Slider::new(&mut self.section.fraction, 0.0..=1.0)
                            .text("Position (0–1)"));
                        super::tool_rail::note(ui, "Relative to each model's bounds: 0 = minimum · 1 = maximum. Candidate axes follow its print orientation.");
                        ui.checkbox(&mut self.section.flipped, "Flip cut side");
                        ui.checkbox(&mut self.section.show_plane, "Show section plane");
                        ui.checkbox(&mut self.section.fill_cut, "Fill cut surface");
                        if ui.button("Center section").clicked() {
                            self.section.fraction = 0.5;
                        }
                    });
                    self.live_section_tick(ctx);
                    ui.separator();
                    if let Some(error) = &self.section.error {
                        ui.colored_label(Color32::from_rgb(255, 175, 100), error);
                    }
                    if self.section.updating() {
                        ui.label("Updating section results…");
                    }
                    if self.section.enabled {
                        if let Some(section) = &self.section.result {
                            ui.strong(&section.geometry);
                            ui.label(format!("{} = {:.4} mm", ["X", "Y", "Z"][section.axis], section.offset_mm));
                            ui.label(format!("{} triangle intersections", section.segments.len()));
                            section_measurements(ui, section);
                            egui::CollapsingHeader::new("2D intersection plot")
                                .id_salt("section-intersection-plot")
                                .show(ui, |ui| section_plot(ui, section));
                            if section.segments.is_empty() {
                                ui.label("No crossing segments at this plane.");
                            }
                            if section.coplanar_faces > 0 {
                                ui.small(format!("{} coplanar faces omitted; move the plane for an interior section.", section.coplanar_faces));
                            }
                        }
                    }
                    ui.separator();
                    super::tool_rail::note(ui, "Display only: source and exported geometry stay whole. Closed profiles can show a hatched fill; nested contours use alternating solid/void regions. Measurements approximate that profile; they do not establish wall thickness, stress or printed strength.");
                });
            });
        if close {
            self.set_section_open(false);
        }
    }

    pub(super) fn displayed_geometry_label(&self) -> String {
        let (oriented, bodied) = self
            .model
            .as_ref()
            .map_or((false, false), |m| (m.base.oriented(), m.base.modified()));
        let base = match (oriented, bodied) {
            (true, true) => "Oriented model with bodies",
            (false, true) => "Model with bodies",
            (true, false) => "Oriented model",
            (false, false) => "Original model",
        };
        self.preview.as_ref().map_or(base.into(), |p| p.label())
    }

    pub(super) fn live_section_tick(&mut self, ctx: &egui::Context) {
        let desired = if self.section_active() {
            self.model.as_ref().map(|model| Request {
                mesh: self
                    .preview
                    .as_ref()
                    .map_or(&model.base.mesh, |p| &p.mesh)
                    .clone(),
                axis: self.section.axis,
                fraction: self.section.fraction,
                geometry: self.displayed_geometry_label(),
            })
        } else {
            None
        };
        self.section.update(desired, ctx);
    }
}

fn section_measurements(ui: &mut egui::Ui, section: &crate::section::Section) {
    let Some(measurements) = section.cap.measurements() else {
        if let crate::section_cap::Cap::Unavailable(reason) = &section.cap {
            ui.label("Profile measurements unavailable");
            ui.small(*reason);
        }
        return;
    };
    ui.strong("Approximate profile measurements");
    ui.label(format!(
        "Area: {} mm²",
        measurement_text(measurements.area_mm2)
    ));
    ui.label(format!(
        "Boundary length: {} mm",
        measurement_text(measurements.boundary_length_mm)
    ));
    let axes = crate::section::plane_axes(section.axis);
    ui.label(format!(
        "Centroid: {} {} · {} {} mm",
        ["X", "Y", "Z"][axes[0]],
        measurement_text(measurements.centroid_mm[0]),
        ["X", "Y", "Z"][axes[1]],
        measurement_text(measurements.centroid_mm[1]),
    ));
    super::tool_rail::note(ui, "Boundary includes holes and islands. Values use the displayed model's coordinates and the closed profile's alternating solid/void regions.");
}

fn measurement_text(value: f64) -> String {
    if value != 0. && (value.abs() < 0.001 || value.abs() >= 10_000_000.) {
        format!("{value:.3e}")
    } else {
        format!("{value:.3}")
    }
}

fn section_plot(ui: &mut egui::Ui, section: &crate::section::Section) {
    let axes = crate::section::plane_axes(section.axis);
    ui.small(format!(
        "Horizontal: {} · Vertical: {} · mm · equal scale",
        ["X", "Y", "Z"][axes[0]],
        ["X", "Y", "Z"][axes[1]]
    ));
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 230.), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4., Color32::from_rgb(13, 19, 28));
    let Some([min, max]) = section.plot_bounds else {
        return;
    };
    let scale = ((rect.width() - 32.) as f64 / (max[0] - min[0]).max(1e-7))
        .min((rect.height() - 32.) as f64 / (max[1] - min[1]).max(1e-7));
    let project = |p: [f64; 2]| {
        rect.center()
            + egui::vec2(
                ((p[0] - (min[0] + max[0]) / 2.) * scale) as f32,
                (-(p[1] - (min[1] + max[1]) / 2.) * scale) as f32,
            )
    };
    // Bound egui shape generation; the GPU cutaway still renders every source face.
    const MAX_PLOT_SEGMENTS: usize = 4096;
    let stride = section.segments.len().div_ceil(MAX_PLOT_SEGMENTS).max(1);
    for segment in section.segments.iter().step_by(stride) {
        painter.line_segment(
            segment.map(project),
            egui::Stroke::new(1.5, Color32::from_rgb(113, 224, 204)),
        );
    }
    if let Some(measurements) = section.cap.measurements() {
        let center = project(measurements.centroid_mm);
        painter.circle_stroke(center, 4., egui::Stroke::new(1.5, Color32::WHITE));
        painter.line_segment(
            [center - egui::vec2(7., 0.), center + egui::vec2(7., 0.)],
            egui::Stroke::new(1., Color32::WHITE),
        );
        painter.line_segment(
            [center - egui::vec2(0., 7.), center + egui::vec2(0., 7.)],
            egui::Stroke::new(1., Color32::WHITE),
        );
        ui.small("White cross: area-weighted centroid (may lie outside filled material).");
    }
    if stride > 1 {
        ui.small("Dense 2D plot: displaying sampled segments. The 3D cutaway uses the full mesh.");
    }
    ui.small(format!(
        "Intersection extents: {:.3} × {:.3} mm",
        max[0] - min[0],
        max[1] - min[1]
    ));
}

/// An axis-normal plane at a normalized display offset.
pub(super) struct PlaneOutline<'a> {
    pub axis: usize,
    pub offset: f32,
    pub half: [f32; 3],
    pub label: &'a str,
    pub color: Color32,
}

/// Outlines `plane` slightly beyond the displayed bounds.
pub(super) fn plane_outline(
    ui: &egui::Ui,
    rect: egui::Rect,
    uniform: [[f32; 4]; 5],
    plane: &PlaneOutline<'_>,
) {
    let PlaneOutline {
        axis,
        offset,
        half,
        label,
        color,
    } = *plane;
    let axes = crate::section::plane_axes(axis);
    let project = |p: [f32; 3]| {
        let dot = |row: [f32; 4]| row[0] * p[0] + row[1] * p[1] + row[2] * p[2] + row[3];
        rect.center()
            + egui::vec2(
                dot(uniform[0]) * rect.width() / 2.,
                -dot(uniform[1]) * rect.height() / 2.,
            )
    };
    let corners = [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]].map(|signs| {
        let mut p = [0.; 3];
        p[axis] = offset;
        for i in 0..2 {
            p[axes[i]] = signs[i] * (half[axes[i]] + 0.08);
        }
        project(p)
    });
    let painter = ui.painter_at(rect);
    for i in 0..4 {
        painter.line_segment(
            [corners[i], corners[(i + 1) % 4]],
            egui::Stroke::new(1.5, color),
        );
    }
    painter.text(
        corners[3],
        egui::Align2::LEFT_BOTTOM,
        label,
        egui::FontId::proportional(12.),
        color,
    );
}
