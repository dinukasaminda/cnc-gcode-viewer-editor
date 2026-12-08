//! Model → Load and Info tool contents.
use super::{unit_label, Viewer};
use crate::loader::Input;
use crate::scene;
use dpo_core::LengthUnit;
use eframe::egui::{self, Color32, RichText};
use std::path::PathBuf;

impl Viewer {
    /// Model → Load: path, units and the loaded model at a glance.
    pub(super) fn model_load_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.add(
            egui::TextEdit::singleline(&mut self.path)
                .hint_text("Paste a model path or drop a file")
                .desired_width(f32::INFINITY),
        );
        let project_path = crate::is_project(std::path::Path::new(self.path.trim()));
        let embedded =
            project_path || crate::uses_embedded_units(std::path::Path::new(self.path.trim()));
        if embedded {
            ui.label(if project_path {
                "Project uses recorded source units"
            } else {
                "3MF uses embedded units"
            });
        } else {
            egui::ComboBox::from_id_salt("units")
                .selected_text(self.units.map_or("Choose input units", unit_label))
                .show_ui(ui, |ui| {
                    for unit in [
                        LengthUnit::Millimetres,
                        LengthUnit::Centimetres,
                        LengthUnit::Metres,
                        LengthUnit::Inches,
                    ] {
                        ui.selectable_value(&mut self.units, Some(unit), unit_label(unit));
                    }
                });
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    self.pending.is_none()
                        && (embedded || self.units.is_some())
                        && !self.path.trim().is_empty(),
                    egui::Button::new("Load model"),
                )
                .clicked()
            {
                self.start_load(
                    Input::File(
                        PathBuf::from(self.path.trim()),
                        if embedded { None } else { self.units },
                    ),
                    ctx,
                );
            }
            if ui
                .add_enabled(self.pending.is_none(), egui::Button::new("Try sample"))
                .clicked()
            {
                self.start_load(Input::Demo, ctx);
            }
        });
        if let Some(model) = &self.model {
            ui.separator();
            ui.label(RichText::new(&model.source.original_name).strong());
            let d = model.report.dimensions_mm;
            ui.small(format!(
                "{:.1} × {:.1} × {:.1} mm · {} triangles · input {}",
                d[0],
                d[1],
                d[2],
                model.report.triangle_count,
                unit_label(model.source.input_units)
            ));
        } else {
            ui.small("Or drop a file on the window, or try the synthetic sample.");
        }
    }

    /// Model → Info: measurements, diagnostics, source hash and the clicked face.
    pub(super) fn model_info_controls(&mut self, ui: &mut egui::Ui) {
        if let Some(model) = &self.model {
            ui.label(
                RichText::new(&model.source.original_name)
                    .strong()
                    .size(17.),
            );
            ui.small(format!(
                "Input: {} · working geometry: mm",
                unit_label(model.source.input_units)
            ));
            ui.add_space(6.);
            let r = &model.report;
            egui::Grid::new("metrics")
                .num_columns(2)
                .spacing([18., 8.])
                .show(ui, |ui| {
                    for (name, value) in [
                        (
                            "Dimensions",
                            format!(
                                "{:.2} × {:.2} × {:.2} mm",
                                r.dimensions_mm[0], r.dimensions_mm[1], r.dimensions_mm[2]
                            ),
                        ),
                        ("Triangles", r.triangle_count.to_string()),
                        ("Vertices", r.vertex_count.to_string()),
                        ("Components", r.components.len().to_string()),
                        ("Area", format!("{:.2} mm²", r.surface_area_mm2)),
                        (
                            "Shell volume",
                            r.volume_mm3
                                .map_or("Unavailable".into(), |v| format!("{v:.2} mm³")),
                        ),
                    ] {
                        ui.label(RichText::new(name).weak());
                        ui.label(value);
                        ui.end_row();
                    }
                });
            ui.separator();
            ui.label(RichText::new("Mesh diagnostics").strong());
            for (label, count) in [
                ("Open edges", r.boundary_edges),
                ("Non-manifold edges", r.non_manifold_edges),
                ("Winding conflicts", r.inconsistent_winding_edges),
                ("Degenerate faces", r.degenerate_triangles),
                ("Duplicate faces", r.duplicate_triangles),
            ] {
                ui.horizontal(|ui| {
                    ui.label(label);
                    ui.colored_label(
                        if count == 0 {
                            Color32::from_rgb(115, 212, 177)
                        } else {
                            Color32::from_rgb(255, 175, 100)
                        },
                        count.to_string(),
                    );
                });
            }
            egui::CollapsingHeader::new("Inspection limits & warnings").show(ui, |ui| {
                for warning in &r.warnings {
                    ui.small(warning);
                }
                ui.small("No slicing or structural analysis has run.");
            });
            egui::CollapsingHeader::new("Source SHA-256").show(ui, |ui| {
                ui.add(
                    egui::Label::new(RichText::new(&model.source.sha256).monospace().small())
                        .wrap(),
                );
            });
            ui.separator();
            ui.label(RichText::new("Displayed face inspection").strong());
            if let Some(index) = self.selected {
                let mesh = self.preview.as_ref().map_or(&model.base.mesh, |p| &p.mesh);
                let (normal, area) = scene::face_info(mesh, index);
                ui.label(format!("Triangle {}", index + 1));
                if let Some(object) = model.mesh.objects.iter().find(|o| {
                    index >= o.first_triangle && index < o.first_triangle + o.triangle_count
                }) {
                    ui.label(format!("Object: {}", object.name));
                }
                ui.label(format!("Area: {area:.4} mm²"));
                ui.label(format!(
                    "Normal: [{:.3}, {:.3}, {:.3}]",
                    normal[0], normal[1], normal[2]
                ));
                if ui.button("Clear selection").clicked() {
                    self.selected = None;
                    self.face_selection = crate::selection::Selection::new();
                }
            } else {
                ui.small("Click a face in the viewport to inspect it.");
            }
        }
    }
}
