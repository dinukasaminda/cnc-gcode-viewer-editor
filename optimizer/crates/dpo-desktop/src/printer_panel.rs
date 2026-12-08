use super::{JobResult, Pending, Viewer};
use eframe::egui::{self, Color32};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};

#[derive(Default)]
pub(super) struct State {
    pub path: String,
    pub loaded: Option<dpo_io::LoadedPrinterProfile>,
}

impl Viewer {
    /// Printer parameters → Setup: constraint profile and the shared build envelope.
    pub(super) fn printer_setup_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.printer_profile_controls(ui, ctx);
        ui.separator();
        ui.strong("Build envelope (mm)");
        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            ui.horizontal(|ui| {
                for (axis, value) in ["X", "Y", "Z"]
                    .into_iter()
                    .zip(&mut self.optimizer.options.build_envelope_mm)
                {
                    ui.label(axis);
                    ui.add(egui::DragValue::new(value).range(1.0..=10000.).speed(1.));
                }
            });
        });
        if self.search_settings_changed() {
            ui.colored_label(Color32::from_rgb(255, 175, 100), "Settings changed since screening. Run optimization again before exporting a candidate.");
        }
        if ui.button("Review orientation screening").clicked() {
            self.open_tool(super::tool_rail::Tool::Screen);
        }
        ui.separator();
        ui.colored_label(
            Color32::from_rgb(255, 175, 100),
            "Manual transfer to Bambu Studio or Creality Print",
        );
    }

    fn printer_profile_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.strong("Printer constraint profile");
        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.printer.path)
                    .hint_text("Printer constraint JSON path")
                    .desired_width(f32::INFINITY),
            );
            if ui
                .add_enabled(
                    !self.printer.path.trim().is_empty(),
                    egui::Button::new("Load printer profile"),
                )
                .clicked()
            {
                self.load_printer_profile(ctx);
            }
        });
        let Some(loaded) = &self.printer.loaded else {
            ui.label("No printer profile loaded");
            return;
        };
        let profile = loaded.profile();
        ui.label(format!("{} · revision {}", profile.name, profile.revision));
        let [x, y, z] = profile.build_envelope_mm;
        ui.label(format!("Profile envelope: {x} × {y} × {z} mm"));
        ui.label(format!(
            "Nozzle: {} mm · layer range: {}–{} mm",
            profile.nozzle_diameter_mm,
            profile.layer_height_range_mm[0],
            profile.layer_height_range_mm[1]
        ));
        let matches = self.optimizer.options.build_envelope_mm == profile.build_envelope_mm;
        ui.label(if matches {
            "Screening envelope matches loaded profile"
        } else {
            "Screening envelope differs from loaded profile"
        });
        let mut clear = false;
        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            if ui
                .add_enabled(!matches, egui::Button::new("Use profile envelope"))
                .clicked()
            {
                self.optimizer.options.build_envelope_mm = profile.build_envelope_mm;
                self.status =
                    "Profile envelope applied · rerun screening if settings changed".into();
            }
            clear = ui.button("Unload printer profile").clicked();
        });
        ui.collapsing("Profile provenance", |ui| {
            ui.label(format!("SHA-256: {}", loaded.sha256()));
            ui.label(format!(
                "{} original bytes · profile schema {}",
                loaded.source_bytes().len(),
                profile.schema_version
            ));
            ui.small("This snapshot is retained even if the file changes. Reload to read changes.");
        });
        super::tool_rail::note(ui, "Only the envelope affects screening. Nozzle/layer values are informational. Profiles stay in this session and are not saved in projects or candidate reports. Unloading keeps the current envelope as manual dimensions.");
        if clear {
            self.printer.loaded = None;
        }
    }

    fn load_printer_profile(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() || self.printer.path.trim().is_empty() {
            return;
        }
        let path = PathBuf::from(self.printer.path.trim());
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.error = None;
        self.status = "Loading printer constraints…".into();
        std::thread::spawn(move || {
            let result = dpo_io::load_printer_profile(&path)
                .map(JobResult::PrinterProfile)
                .map_err(|e| e.to_string());
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        // Bounded file/parse work is short; poll_job rejects even already-completed
        // results when cancellation wins the UI acceptance race.
        self.pending = Some(Pending {
            receiver: rx,
            cancel: Some(cancel),
            label: "printer profile load",
        });
    }
}
