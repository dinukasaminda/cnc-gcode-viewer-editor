use super::Viewer;
use eframe::egui::{self, Color32};

impl Viewer {
    pub(super) fn search_settings_changed(&self) -> bool {
        self.optimizer.result.as_ref().is_some_and(|r| {
            r.options != self.optimizer.options
                || self.model.as_ref().is_none_or(|m| {
                    !m.matches_engine_project(&r.input_project)
                        || self.regions.draft_changed(&m.project)
                })
        })
    }

    /// Export → Files: history bundle, selected candidate and an OBJ geometry copy.
    pub(super) fn export_files_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.model.is_none() {
            return;
        }
        self.stack_export_controls(ui, ctx);
        ui.strong("Selected optimization candidate");
        if let (Some(index), Some(report)) = (self.optimizer.chosen, &self.optimizer.result) {
            ui.label(format!(
                "Candidate {:02} · screened envelope {:.1} × {:.1} × {:.1} mm",
                index + 1,
                report.options.build_envelope_mm[0],
                report.options.build_envelope_mm[1],
                report.options.build_envelope_mm[2]
            ));
            let changed = self.search_settings_changed();
            if changed {
                ui.colored_label(Color32::from_rgb(255, 175, 100), "Settings changed. Rerun orientation screening and select a candidate before export.");
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.optimizer.out)
                    .hint_text("New export folder")
                    .desired_width(f32::INFINITY),
            );
            if ui.add_enabled(self.pending.is_none() && !changed && !self.optimizer.out.trim().is_empty(), egui::Button::new("Export candidate + report"))
                .on_hover_text("Writes candidate.obj in mm and report.json with screening settings, source provenance and artifact hash")
                .clicked() { self.export_candidate(ctx); }
        } else {
            ui.label(
                "Select a fitting candidate in Optimization to export its geometry and report.",
            );
        }
        ui.separator();
        ui.strong("Export model geometry copy");
        if self.model.as_ref().is_some_and(|m| m.base.oriented()) {
            ui.checkbox(
                &mut self.export_oriented,
                "Use the Model-stage orientation (resting on the bed)",
            );
        }
        ui.add(
            egui::TextEdit::singleline(&mut self.export_path)
                .hint_text("New output path ending in .obj")
                .desired_width(f32::INFINITY),
        );
        if ui
            .add_enabled(
                self.pending.is_none() && !self.export_path.trim().is_empty(),
                egui::Button::new("Export OBJ in mm"),
            )
            .clicked()
        {
            self.export(ctx);
        }
    }
}
