//! Review a bounded parameter report before replacing the current worksheet.
use super::manual_results::{Draft, State as Results};
use super::{JobResult, Pending, Viewer};
use dpo_optimize::manual::{Plan, Request};
use dpo_optimize::manual_restore;
use dpo_optimize::manual_results::Observation;
use eframe::egui;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

#[derive(Default)]
pub(super) struct State {
    pub path: String,
    pub ready: Option<Ready>,
    replacement: Option<Worksheet>,
}

pub(super) struct Ready {
    pub plan: Arc<Plan>,
    pub chosen: usize,
    pub records: Vec<Option<Observation>>,
    path: PathBuf,
    sha256: String,
    bytes: usize,
}

/// Bind replacement consent to all current worksheet inputs, records and drafts.
struct Worksheet {
    request: Request,
    confirmed: bool,
    plan: Option<Arc<Plan>>,
    chosen: usize,
    records: Vec<Option<Observation>>,
    drafts: Vec<Draft>,
}

impl Worksheet {
    fn capture(viewer: &Viewer) -> Self {
        let state = &viewer.manual;
        Self {
            request: state.request.clone(),
            confirmed: state.confirmed,
            plan: state.plan.clone(),
            chosen: state.chosen,
            records: state.results.records.clone(),
            drafts: state.results.drafts.clone(),
        }
    }

    fn matches(&self, viewer: &Viewer) -> bool {
        let state = &viewer.manual;
        self.request == state.request
            && self.confirmed == state.confirmed
            && self.chosen == state.chosen
            && self.records == state.results.records
            && self.drafts == state.results.drafts
            && match (&self.plan, &state.plan) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            }
    }
}

impl Viewer {
    pub(super) fn manual_restore_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.collapsing("Reopen parameter report", |ui| {
            super::tool_rail::note(ui, "Open the matching original model/project, then review its exported parameters.json. Recorded slicer estimates remain unverified.");
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                if ui.add(egui::TextEdit::singleline(&mut self.manual.restore.path)
                    .hint_text("Path to parameters.json").desired_width(f32::INFINITY)).changed() {
                    self.manual.restore.ready = None;
                    self.manual.restore.replacement = None;
                }
                if ui.add_enabled(self.model.is_some() && !self.manual.restore.path.trim().is_empty(), egui::Button::new("Review parameter report")).clicked() {
                    self.start_manual_review(ctx);
                }
            });
            let Some(ready) = &self.manual.restore.ready else { return; };
            ui.strong("Parameter plan checked against this source");
            ui.label(format!("{} · {}", ready.plan.request.printer.name, ready.plan.request.slicer.label()));
            ui.label(format!("Material: {} · Nozzle: {} mm", ready.plan.request.material, ready.plan.request.printer.nozzle_diameter_mm));
            ui.label(format!("{} trials · {} user-reported results", ready.plan.trials.len(), ready.records.iter().flatten().count()));
            ui.label(format!("Selected: {}", ready.plan.trials[ready.chosen].name));
            ui.collapsing("Review imported parameters and estimates", |ui| {
                if let Ok(text) = dpo_optimize::manual::parameter_text(&ready.plan, ready.chosen) { ui.label(text); }
                if let Ok(text) = dpo_optimize::manual_results::text(&ready.plan, &ready.records) { ui.label(text); }
                ui.small(format!("{} · {} bytes · SHA-256 {}", ready.path.display(), ready.bytes, ready.sha256));
            });
            super::tool_rail::note(ui, "Restore replaces worksheet settings, trials, recorded results and result drafts. It does not change the optimization stack or its printer envelope. Referenced slicer files are not inspected.");
            let current = self.manual_review_current(ready);
            if !current { ui.label("Show the matching original model and apply/revert region drafts before restoring."); }
            let mut replace = self.manual.restore.replacement.as_ref().is_some_and(|snapshot| snapshot.matches(self));
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                if ui.checkbox(&mut replace, "Replace current parameter worksheet").changed() {
                    self.manual.restore.replacement = replace.then(|| Worksheet::capture(self));
                }
                if ui.add_enabled(current && replace, egui::Button::new("Restore parameter report")).clicked() {
                    self.restore_manual_report();
                }
            });
        });
    }

    fn manual_review_current(&self, ready: &Ready) -> bool {
        self.preview.is_none()
            && self.model.as_ref().is_some_and(|model| {
                model.matches_engine_project(&ready.plan.input_project)
                    && ready.plan.source_geometry_sha256 == model.base.geometry_sha256
                    && !self.regions.draft_changed(&model.project)
            })
    }

    pub(super) fn start_manual_review(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let Some(model) = &self.model else {
            return;
        };
        if self.preview.is_some() || self.regions.draft_changed(&model.project) {
            self.error = Some("Show the original model and apply/revert region drafts before reviewing parameters".into());
            return;
        }
        let path = PathBuf::from(self.manual.restore.path.trim());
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
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        self.manual.restore.ready = None;
        self.manual.restore.replacement = None;
        self.error = None;
        self.status = "Reading and checking parameter report…".into();
        std::thread::spawn(move || {
            let result = (|| {
                let bytes = read_report(&path)?;
                let restored = manual_restore::restore(&bytes, &project, &source, || {
                    !flag.load(Ordering::Relaxed)
                })
                .map_err(|e| e.to_string())?;
                Ok(JobResult::ReviewedParameters(Box::new(Ready {
                    plan: Arc::new(restored.plan),
                    chosen: restored.selected_trial,
                    records: restored.observations,
                    path,
                    sha256: dpo_io::sha256(&bytes),
                    bytes: bytes.len(),
                })))
            })();
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.pending = Some(Pending {
            receiver: rx,
            cancel: Some(cancel),
            label: "parameter report review",
        });
    }

    pub(super) fn accept_manual_review(&mut self, ready: Ready) {
        if !self.manual_review_current(&ready) {
            self.error = Some("Parameter review became stale; current worksheet retained".into());
            return;
        }
        self.manual.restore.ready = Some(ready);
        self.manual.restore.replacement = None;
        self.status =
            "Parameter report checked · review before replacing worksheet · estimates unverified"
                .into();
    }

    pub(super) fn restore_manual_report(&mut self) {
        if self.pending.is_some() {
            return;
        }
        let Some(ready) = &self.manual.restore.ready else {
            return;
        };
        if !self.manual_review_current(ready) {
            self.error = Some("Parameter review became stale; current worksheet retained".into());
            return;
        }
        if !self
            .manual
            .restore
            .replacement
            .as_ref()
            .is_some_and(|snapshot| snapshot.matches(self))
        {
            self.error =
                Some("Review and confirm replacement of the current parameter worksheet".into());
            return;
        }
        let Some(ready) = self.manual.restore.ready.take() else {
            return;
        };
        self.manual.request = ready.plan.request.clone();
        self.manual.confirmed = true;
        self.manual.reset_material_input();
        self.manual.plan = Some(ready.plan);
        self.manual.chosen = ready.chosen;
        self.manual.results = Results::from_saved(ready.records);
        self.manual.restore.replacement = None;
        self.error = None;
        self.status =
            "Parameter worksheet restored · user-reported estimates remain unverified".into();
    }
}

/// Reads only the selected regular JSON file. References inside it are never opened.
pub(super) fn read_report(path: &Path) -> Result<Vec<u8>, String> {
    let metadata =
        std::fs::metadata(path).map_err(|e| format!("Cannot read parameter report: {e}"))?;
    if !metadata.is_file() || metadata.len() > manual_restore::MAX_REPORT_BYTES as u64 {
        return Err("Parameter report must be a regular file no larger than 8 MiB".into());
    }
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Parameter report must be a regular file".into());
    }
    let mut bytes = Vec::new();
    file.take(manual_restore::MAX_REPORT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > manual_restore::MAX_REPORT_BYTES {
        return Err("Parameter report exceeds 8 MiB".into());
    }
    Ok(bytes)
}
