use super::{JobResult, Pending, Viewer};
use dpo_mesh::Mesh;
use dpo_optimize::stack::{self, Report};
use eframe::egui;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

impl Viewer {
    pub(super) fn stack_export_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.stack.steps.is_empty() {
            return;
        }
        ui.separator();
        ui.strong("Optimization stack export");
        ui.label(format!(
            "Complete history · {} steps",
            self.stack.steps.len()
        ));
        super::tool_rail::note(ui, "Exports the final stack state, even when an earlier state or the source is displayed. Saves stack.obj and stack.json. Reopen stack.json in Optimization with the matching source/project loaded.");
        let current = self.stack_current();
        if !current {
            ui.label("Rebuild history in Optimization before exporting.");
        }
        ui.add(
            egui::TextEdit::singleline(&mut self.stack.out)
                .hint_text("New stack export folder")
                .desired_width(f32::INFINITY),
        );
        if ui
            .add_enabled(
                current && self.pending.is_none() && !self.stack.out.trim().is_empty(),
                egui::Button::new("Export stack + history"),
            )
            .clicked()
        {
            let (Some(report), Some(model)) = (&self.stack.result, &self.model) else {
                return;
            };
            let (report, source, out) = (
                report.clone(),
                model.base.mesh.clone(),
                PathBuf::from(self.stack.out.trim()),
            );
            let ctx = ctx.clone();
            let (tx, rx) = mpsc::channel();
            self.error = None;
            std::thread::spawn(move || {
                let result = write_new(&report, &source, &out)
                    .map(|()| JobResult::SavedStack(report.id.clone()));
                let _ = tx.send(result);
                ctx.request_repaint();
            });
            self.pending = Some(Pending {
                receiver: rx,
                cancel: None,
                label: "history export",
            });
        }
    }
}

pub(super) fn write_new(report: &Report, source: &Mesh, out: &Path) -> Result<(), String> {
    if dpo_optimize::geometry_sha256(source) != report.source_geometry_sha256 {
        return Err("History belongs to a different source".into());
    }
    let recipe: Vec<_> = report.steps.iter().map(|r| r.step.clone()).collect();
    let evaluated = stack::evaluate(&report.input_project, source, &recipe, |_, _| true)
        .map_err(|e| e.to_string())?;
    if evaluated.report.id != report.id
        || evaluated.report.output_geometry_sha256 != report.output_geometry_sha256
    {
        return Err("History replay differs from recorded result".into());
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let artifact = dpo_io::write_obj_new(&out.join("stack.obj"), &evaluated.mesh)
        .map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec_pretty(&serde_json::json!({
        "history": report,
        "artifact": {"path": "stack.obj", "sha256": artifact.sha256, "byte_length": artifact.byte_length, "units": "millimetres"}
    })).map_err(|e| e.to_string())?;
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(out.join("stack.json"))
        .map_err(|e| e.to_string())?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())
}
