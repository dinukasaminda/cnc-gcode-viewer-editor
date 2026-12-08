//! Bounded, read-only history loading with a review before replacing current work.
use super::stack_panel::Completed;
use super::{JobResult, Pending, Viewer};
use crate::optimization::Preview;
use crate::scene::Scene;
use dpo_optimize::history;
use eframe::egui;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

#[derive(Default)]
pub(super) struct State {
    pub path: String,
    pub ready: Option<Ready>,
    pub replace_id: Option<String>,
}

pub(super) struct Ready {
    pub completed: Completed,
    pub path: PathBuf,
    pub sha256: String,
    pub byte_length: usize,
}

impl Viewer {
    pub(super) fn restore_history_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.collapsing("Reopen saved history", |ui| {
            super::tool_rail::note(ui, "Load the original model or matching project first, then review its exported stack.json. Source geometry and permissions will not be replaced.");
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                if ui.add(egui::TextEdit::singleline(&mut self.stack.restore.path)
                    .hint_text("Path to exported stack.json").desired_width(f32::INFINITY)).changed() {
                    self.stack.restore.ready = None;
                    self.stack.restore.replace_id = None;
                }
                if ui.add_enabled(self.model.is_some() && !self.stack.restore.path.trim().is_empty(), egui::Button::new("Review saved history")).clicked() {
                    self.start_history_review(ctx);
                }
            });
            let Some(ready) = &self.stack.restore.ready else { return; };
            let report = &ready.completed.report;
            ui.strong(format!("Verified replay · {} steps", report.steps.len()));
            ui.label(format!("File: {}", ready.path.display()));
            if let Some(last) = report.steps.last() {
                let options = &last.step.options;
                ui.label(format!("Recorded envelope: {} × {} × {} mm", options.build_envelope_mm[0], options.build_envelope_mm[1], options.build_envelope_mm[2]));
                ui.label(format!("Whole-part rotation: {}", if options.allow_reorientation { "allowed" } else { "not allowed" }));
            }
            ui.collapsing("Recorded methods and file identity", |ui| {
                for (index, record) in report.steps.iter().enumerate() { ui.label(format!("{} · {}", index + 1, record.step.method.label())); }
                ui.small(format!("{} bytes · SHA-256 {}", ready.byte_length, ready.sha256));
            });
            super::tool_rail::note(ui, "Restore replaces the current stack and applies the last step's screening settings. Replay is verified against this model; the exported OBJ file is not inspected. Print performance and strength remain unverified.");
            let current = self.history_review_current(ready);
            if !current { ui.label("The model or project changed. Restore its original state or review the history again."); }
            let unsaved = self.stack.unsaved();
            let id = self.stack.result.as_ref().map(|report| report.id.clone());
            let mut replace = self.stack.restore.replace_id.is_some() && self.stack.restore.replace_id == id;
            if unsaved {
                ui.colored_label(egui::Color32::from_rgb(255,175,100), "Current history has unexported changes.");
                if ui.checkbox(&mut replace, "Replace my unexported history").changed() {
                    self.stack.restore.replace_id = if replace { id } else { None };
                }
            }
            if ui.add_enabled(current && self.pending.is_none() && (!unsaved || replace), egui::Button::new("Restore reviewed history")).clicked() {
                self.restore_reviewed_history();
            }
        });
    }

    fn history_review_current(&self, ready: &Ready) -> bool {
        self.model.as_ref().is_some_and(|model| {
            model.matches_engine_project(&ready.completed.report.input_project)
                && model.base.geometry_sha256 == ready.completed.report.source_geometry_sha256
                && !self.regions.draft_changed(&model.project)
        })
    }

    pub(super) fn start_history_review(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let Some(model) = &self.model else {
            return;
        };
        if self.regions.draft_changed(&model.project) {
            self.error = Some("Apply or revert the region draft before reviewing history".into());
            return;
        }
        let path = PathBuf::from(self.stack.restore.path.trim());
        let (project, source) = (
            match model.engine_project() {
                Ok(project) => project,
                Err(error) => {
                    self.error = Some(error);
                    return;
                }
            },
            model.base.mesh.clone(),
        );
        let flag = Arc::new(AtomicBool::new(false));
        let cancel = flag.clone();
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.error = None;
        self.stack.restore.ready = None;
        self.stack.restore.replace_id = None;
        self.status = "Reading and replaying saved history…".into();
        std::thread::spawn(move || {
            let result = (|| {
                let bytes = read_history(&path)?;
                let evaluated = history::restore(&bytes, &project, &source, |_, _| {
                    !flag.load(Ordering::Relaxed)
                })
                .map_err(|e| e.to_string())?;
                let count = evaluated.report.steps.len();
                let inspected = dpo_mesh::inspect(&evaluated.mesh).map_err(|e| e.to_string())?;
                let scene = Scene::build(&evaluated.mesh, &inspected).map_err(|e| e.to_string())?;
                let preview = Preview {
                    index: count - 1,
                    stack_step: Some(count),
                    mesh: Arc::new(evaluated.mesh),
                    scene: Arc::new(scene),
                };
                Ok(JobResult::ReviewedHistory(Box::new(Ready {
                    completed: Completed {
                        report: Arc::new(evaluated.report),
                        preview: Some(preview),
                        transition: super::stack_undo::Transition::Restore,
                    },
                    path,
                    sha256: dpo_io::sha256(&bytes),
                    byte_length: bytes.len(),
                })))
            })();
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.pending = Some(Pending {
            receiver: rx,
            cancel: Some(cancel),
            label: "history review",
        });
    }

    pub(super) fn accept_history_review(&mut self, ready: Ready) {
        if !self.history_review_current(&ready) {
            self.error = Some("History review became stale; current work retained".into());
            return;
        }
        self.stack.restore.ready = Some(ready);
        self.stack.restore.replace_id = None;
        self.status = "History replay verified · review settings before restoring".into();
    }

    pub(super) fn restore_reviewed_history(&mut self) {
        if self.pending.is_some() {
            return;
        }
        let Some(ready) = &self.stack.restore.ready else {
            return;
        };
        if !self.history_review_current(ready) {
            self.error = Some("History review became stale; review again".into());
            return;
        }
        if self.stack.unsaved()
            && self.stack.restore.replace_id.as_ref()
                != self.stack.result.as_ref().map(|report| &report.id)
        {
            self.error = Some("Confirm replacement of the current unexported history".into());
            return;
        }
        let Some(ready) = self.stack.restore.ready.take() else {
            return;
        };
        let id = ready.completed.report.id.clone();
        self.accept_stack(ready.completed);
        if self
            .stack
            .result
            .as_ref()
            .is_some_and(|report| report.id == id)
        {
            self.stack.saved_id = Some(id);
            self.error = None;
            self.status =
                "Saved optimization history restored · original model and permissions unchanged"
                    .into();
        }
        self.stack.restore.replace_id = None;
    }
}

/// Reads only the explicitly selected regular JSON file; never follows artifact paths.
pub(super) fn read_history(path: &Path) -> Result<Vec<u8>, String> {
    let metadata = std::fs::metadata(path).map_err(|e| format!("Cannot read history: {e}"))?;
    if !metadata.is_file() || metadata.len() > history::MAX_HISTORY_BYTES as u64 {
        return Err("History must be a regular file no larger than 8 MiB".into());
    }
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("History must be a regular file".into());
    }
    let mut bytes = Vec::new();
    file.take(history::MAX_HISTORY_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > history::MAX_HISTORY_BYTES {
        return Err("History exceeds 8 MiB".into());
    }
    Ok(bytes)
}
