use super::{JobResult, Pending, Viewer};
use dpo_optimize::{manual, manual_results};
use eframe::egui;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

impl Viewer {
    pub(super) fn manual_export_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.strong("Manual parameter list");
        let Some(plan) = &self.manual.plan else {
            ui.label("Generate a parameter list in Printer Parameters first.");
            return;
        };
        if !self.manual_plan_current() {
            ui.label(
                "Regenerate the parameter list in Printer Parameters; settings or source changed.",
            );
            return;
        }
        let text = match combined_text(plan, self.manual.chosen, &self.manual.results.records) {
            Ok(text) => text,
            Err(e) => {
                ui.label(e.to_string());
                return;
            }
        };
        ui.collapsing("View complete parameter list", |ui| {
            ui.label(&text);
        });
        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            if ui.button("Copy parameter list").clicked() {
                ctx.copy_text(text);
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.manual.out)
                    .hint_text("New parameter-list folder")
                    .desired_width(f32::INFINITY),
            );
            if ui
                .add_enabled(
                    !self.manual.out.trim().is_empty(),
                    egui::Button::new("Export parameter list"),
                )
                .clicked()
            {
                let (plan, index, out) = (
                    plan.clone(),
                    self.manual.chosen,
                    PathBuf::from(self.manual.out.trim()),
                );
                let records = self.manual.results.records.clone();
                let (tx, rx) = mpsc::channel();
                let ctx = ctx.clone();
                self.error = None;
                std::thread::spawn(move || {
                    let result = write_new(&out, &plan, index, &records)
                        .map(|()| JobResult::SavedManualResults(records));
                    let _ = tx.send(result);
                    ctx.request_repaint();
                });
                self.pending = Some(Pending {
                    receiver: rx,
                    cancel: None,
                    label: "parameter list export",
                });
            }
        });
        super::tool_rail::note(ui, "Writes parameters.txt and parameters.json to a new folder. Enter settings manually in your slicer; this is not an importable slicer preset. No external app runs.");
    }
}

fn combined_text(
    plan: &manual::Plan,
    index: usize,
    records: &[Option<manual_results::Observation>],
) -> Result<String, String> {
    let mut text = manual::parameter_text(plan, index).map_err(|e| e.to_string())?;
    text.push_str(&manual_results::text(plan, records).map_err(|e| e.to_string())?);
    Ok(text)
}

pub(super) fn write_new(
    out: &Path,
    plan: &manual::Plan,
    index: usize,
    records: &[Option<manual_results::Observation>],
) -> Result<(), String> {
    let text = combined_text(plan, index, records)?;
    let report = manual_results::report(plan, records).map_err(|e| e.to_string())?;
    let json =
        serde_json::to_vec_pretty(&serde_json::json!({"selected_trial": index, "plan": plan, "reported_slicer_results": report}))
            .map_err(|e| e.to_string())?;
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    for (name, bytes) in [
        ("parameters.txt", text.as_bytes()),
        ("parameters.json", json.as_slice()),
    ] {
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(out.join(name))
            .map_err(|e| e.to_string())?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
