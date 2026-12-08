use super::{JobResult, Pending, Viewer};
use dpo_optimize::{Outcome, ScreeningStatus, SearchOptions, SearchReport};
use eframe::egui::{self, Color32};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Model,
    Optimize,
    Inspect,
    Structure,
    Printer,
    Export,
}

impl Panel {
    pub const ORDER: [Self; 6] = [
        Self::Model,
        Self::Optimize,
        Self::Inspect,
        Self::Structure,
        Self::Printer,
        Self::Export,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Model => "1  Model",
            Self::Optimize => "2  Optimization",
            Self::Inspect => "3  Inspection",
            Self::Structure => "4  Structural analysis",
            Self::Printer => "5  Printer parameters",
            Self::Export => "6  Export",
        }
    }

    fn help(self) -> &'static str {
        match self {
            Self::Model => "Import and inspect the original model",
            Self::Optimize => "Screen orientations and select a candidate",
            Self::Inspect => "Check mirror symmetry by axis and review the model on a turntable",
            Self::Structure => "Review mesh structure; stress analysis is pending",
            Self::Printer => {
                "Review the build envelope; slicer-backed parameter optimization is pending"
            }
            Self::Export => "Export the selected candidate and report or an original geometry copy",
        }
    }
}

pub(super) struct Optimizer {
    pub options: SearchOptions,
    pub result: Option<Arc<SearchReport>>,
    pub chosen: Option<usize>,
    pub out: String,
    pub progress: Arc<AtomicUsize>,
}
impl Default for Optimizer {
    fn default() -> Self {
        Self {
            options: SearchOptions {
                build_envelope_mm: [180.; 3],
                max_candidates: 24,
                seed: 42,
                overhang_angle_from_vertical_deg: 45.,
                allow_reorientation: false,
            },
            result: None,
            chosen: None,
            out: String::new(),
            progress: Arc::new(AtomicUsize::new(0)),
        }
    }
}

/// Stage dropdown text when no stage panel is open.
pub const STAGE_PROMPT: &str = "Choose a stage";
/// Dropdown choice that closes the stage panel for more viewport space.
pub const HIDE_STAGE: &str = "Hide stage panel";

impl Viewer {
    /// Ribbon group: a labelled stage dropdown with previous/next buttons and
    /// the unsaved-changes marker. Choosing a stage opens its panel.
    pub(super) fn stage_picker(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.small("STAGE");
            ui.horizontal(|ui| {
                let index = self
                    .panel
                    .and_then(|panel| Panel::ORDER.iter().position(|p| *p == panel));
                if ui
                    .add_enabled(index.is_some_and(|i| i > 0), egui::Button::new("◀"))
                    .on_hover_text("Previous stage")
                    .clicked()
                {
                    if let Some(i) = index {
                        self.set_panel(Panel::ORDER[i - 1]);
                    }
                }
                egui::ComboBox::from_id_salt("workflow-stage")
                    .selected_text(self.panel.map_or(STAGE_PROMPT, Panel::label))
                    .width(190.)
                    .show_ui(ui, |ui| {
                        for panel in Panel::ORDER {
                            if ui
                                .selectable_label(self.panel == Some(panel), panel.label())
                                .on_hover_text(panel.help())
                                .clicked()
                            {
                                self.set_panel(panel);
                            }
                        }
                        ui.separator();
                        if ui
                            .add_enabled(self.panel.is_some(), egui::Button::new(HIDE_STAGE))
                            .on_hover_text("Close the stage panel; the stage stays chosen")
                            .clicked()
                        {
                            self.panel = None;
                            self.fit_requested = true;
                        }
                    })
                    .response
                    .on_hover_text("Workflow stage");
                if ui
                    .add_enabled(
                        index.is_none_or(|i| i + 1 < Panel::ORDER.len()),
                        egui::Button::new("▶"),
                    )
                    .on_hover_text("Next stage")
                    .clicked()
                {
                    self.set_panel(index.map_or(Panel::ORDER[0], |i| Panel::ORDER[i + 1]));
                }
            });
            if self.has_unsaved_project_changes() {
                ui.colored_label(Color32::from_rgb(255, 175, 100), "● Unsaved")
                    .on_hover_text(
                        "Unsaved project changes: save a project copy in Export → Project",
                    );
            }
        });
        ui.separator();
    }

    pub fn set_panel(&mut self, panel: Panel) {
        self.panel = Some(panel);
        self.fit_requested = true;
    }

    /// The command ribbon (stage picker, tools, the independent section tool,
    /// the original/optimized toggle).
    pub(super) fn workspace_toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("workspace-tools").show(ctx, |ui| {
            ui.add_space(3.);
            self.command_ribbon(ui);
            ui.add_space(3.);
        });
    }

    /// Spinner, task name and cancel button for the running task.
    pub(super) fn task_status(&mut self, ui: &mut egui::Ui) {
        let Some(pending) = &self.pending else {
            return;
        };
        ui.spinner();
        ui.label(format!("Working: {}", pending.label));
        if let Some(cancel) = &pending.cancel {
            if ui.button(format!("Cancel {}", pending.label)).clicked() {
                cancel.store(true, Ordering::Relaxed);
                self.status = "Cancellation requested; finishing the current stage…".into();
            }
        }
    }

    /// Screening progress and the latest error, shown at the top of the tool panel.
    pub(super) fn task_feedback(&mut self, ui: &mut egui::Ui) {
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.label == "optimization")
        {
            let total = if self.optimizer.options.allow_reorientation {
                self.optimizer.options.max_candidates
            } else {
                1
            };
            let done = self.optimizer.progress.load(Ordering::Relaxed);
            ui.add(
                egui::ProgressBar::new(done as f32 / total.max(1) as f32)
                    .text(format!("{done} / {total} orientations")),
            );
        }
        if let Some(error) = &self.error {
            ui.colored_label(Color32::from_rgb(255, 150, 135), error);
        }
    }

    /// Structural analysis → Mesh: objects, edge diagnostics and the clicked face.
    pub(super) fn mesh_controls(&mut self, ui: &mut egui::Ui) {
        let Some(model) = &self.model else {
            return;
        };
        ui.colored_label(
            Color32::from_rgb(255, 175, 100),
            "Stress / strength solver: not implemented",
        );
        ui.label(format!(
            "{} · {} permission regions",
            model.source.original_name,
            model.project.regions.len()
        ));
        let mesh = self.preview.as_ref().map_or(&model.base.mesh, |p| &p.mesh);
        egui::ScrollArea::vertical()
            .id_salt("structure-objects")
            .max_height(100.)
            .show(ui, |ui| {
                for (index, object) in mesh.objects.iter().enumerate() {
                    let selected = self.selected.is_some_and(|face| {
                        face >= object.first_triangle
                            && face < object.first_triangle + object.triangle_count
                    });
                    let label = format!("{} · {} faces", object.name, object.triangle_count);
                    if ui
                        .selectable_label(selected, label)
                        .on_hover_text(format!("Object {}: inspect its first face", index + 1))
                        .clicked()
                        && object.triangle_count > 0
                    {
                        self.selected = Some(object.first_triangle);
                    }
                }
            });
        ui.separator();
        ui.scope(|ui| {
            ui.label(format!(
                "{} connected components",
                model.report.components.len()
            ));
            ui.label(format!("{} open edges", model.report.boundary_edges));
            ui.label(format!(
                "{} non-manifold edges",
                model.report.non_manifold_edges
            ));
            if let Some(face) = self.selected {
                let (normal, area) = crate::scene::face_info(mesh, face);
                ui.separator();
                ui.strong(format!("Displayed face {}", face + 1));
                ui.label(format!("Area: {area:.4} mm²"));
                ui.label(format!(
                    "Normal: {:.3}, {:.3}, {:.3}",
                    normal[0], normal[1], normal[2]
                ));
            }
        });
    }

    /// Optimization → Screen: envelope, rotation permission, search and candidates.
    pub(super) fn screening_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if ui.button("Edit region permissions").clicked() {
            self.open_tool(super::tool_rail::Tool::Regions);
        }
        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            ui.strong("Build envelope (mm)");
            ui.horizontal(|ui| {
                for (axis, value) in ["X", "Y", "Z"]
                    .into_iter()
                    .zip(&mut self.optimizer.options.build_envelope_mm)
                {
                    ui.label(axis);
                    ui.add(egui::DragValue::new(value).range(1.0..=10000.).speed(1.));
                }
            });
            ui.checkbox(
                &mut self.optimizer.options.allow_reorientation,
                "Allow whole-part rotation",
            );
            ui.collapsing("Search settings", |ui| {
                ui.add(
                    egui::Slider::new(&mut self.optimizer.options.max_candidates, 1..=24)
                        .text("Candidates"),
                );
                ui.add(
                    egui::Slider::new(
                        &mut self.optimizer.options.overhang_angle_from_vertical_deg,
                        1.0..=89.,
                    )
                    .text("Overhang angle °"),
                );
                ui.horizontal(|ui| {
                    ui.label("Seed");
                    ui.add(egui::DragValue::new(&mut self.optimizer.options.seed));
                });
            });
        });
        if ui
            .add_enabled(
                self.model.is_some() && self.pending.is_none(),
                egui::Button::new("Run orientation screening")
                    .min_size(egui::vec2(ui.available_width(), 32.)),
            )
            .clicked()
        {
            self.start_optimization(ctx);
        }
        let Some(report) = self.optimizer.result.clone() else {
            return;
        };
        ui.separator();
        ui.strong(match report.outcome {
            Outcome::NoFittingOrientation => "No orientation fits this envelope",
            Outcome::NoProxyImprovement => "No geometric improvement found",
            Outcome::ProxyTradeoffsFound => "Alternative orientations found",
            Outcome::FittingOrientationsFound => "Fitting orientations found",
        });
        ui.small(format!(
            "Last completed run · {} candidates · {} Pareto alternatives",
            report.candidates.len(),
            report.pareto_candidate_ids.len()
        ));
        ui.small(format!(
            "Envelope: {:.1} × {:.1} × {:.1} mm",
            report.options.build_envelope_mm[0],
            report.options.build_envelope_mm[1],
            report.options.build_envelope_mm[2]
        ));
        super::tool_rail::note(ui, "Pareto alternatives trade off estimated overhang area and height. Select a fitting candidate to preview it.");
        if let Some(index) = self.optimizer.chosen {
            let candidate = &report.candidates[index];
            ui.separator();
            ui.strong(format!("Selected candidate {:02}", index + 1));
            if let Some(metrics) = candidate.proxy_metrics {
                ui.label(format!(
                    "Overhang estimate: {:.2} mm²",
                    metrics.overhang_area_proxy_mm2
                ));
                ui.label(format!("Build height: {:.2} mm", metrics.build_height_mm));
                ui.label(format!(
                    "Bed contact: {:.2} mm²",
                    metrics.bed_contact_area_mm2
                ));
            }
            super::tool_rail::note(ui, "Continue through Inspection and Structural Analysis, then review printer parameters (stage 5) and export (stage 6).");
        }
        ui.separator();
        let mut chosen = None;
        for (index, candidate) in report.candidates.iter().enumerate() {
            let title = format!(
                "Candidate {:02}{}{}",
                index + 1,
                if candidate.baseline {
                    " · Baseline"
                } else {
                    ""
                },
                if candidate.on_proxy_pareto_front {
                    " · Pareto"
                } else {
                    ""
                }
            );
            let response = ui.add_enabled(
                candidate.status == ScreeningStatus::Screened && self.pending.is_none(),
                egui::Button::new(title).selected(self.optimizer.chosen == Some(index)),
            );
            if response.clicked() {
                chosen = Some(index);
            }
            if let Some(m) = candidate.proxy_metrics {
                ui.small(format!(
                    "Overhang {:.2} mm² · Height {:.2} mm",
                    m.overhang_area_proxy_mm2, m.build_height_mm
                ));
            } else {
                for reason in &candidate.rejection_reasons {
                    ui.colored_label(Color32::from_rgb(255, 175, 100), reason);
                }
            }
        }
        if let Some(index) = chosen {
            self.start_preview(index, ctx);
        }
        ui.collapsing("Screening limitations", |ui| {
            for warning in &report.warnings {
                ui.small(warning);
            }
        });
    }

    pub(super) fn start_optimization(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let Some(model) = &self.model else {
            return;
        };
        if self.regions.draft_changed(&model.project) {
            self.error = Some("Apply or revert the region draft before screening".into());
            return;
        }
        let project = match model.engine_project() {
            Ok(project) => project,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        let mesh = model.base.mesh.clone();
        let pose = model
            .base
            .oriented()
            .then(|| orientation_note(&model.base.orientation));
        let options = self.optimizer.options.clone();
        let progress = Arc::new(AtomicUsize::new(0));
        self.optimizer.progress = progress.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.error = None;
        self.status = "Screening print orientations…".into();
        std::thread::spawn(move || {
            let result = dpo_optimize::search_with_control(&project, &mesh, options, |done, _| {
                progress.store(done, Ordering::Relaxed);
                ctx.request_repaint();
                !flag.load(Ordering::Relaxed)
            })
            .map(|mut r| {
                r.warnings.extend(pose);
                JobResult::Optimized(Arc::new(r))
            })
            .map_err(|e| e.to_string());
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.pending = Some(Pending {
            receiver: rx,
            cancel: Some(cancel),
            label: "optimization",
        });
    }

    fn start_preview(&mut self, index: usize, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let (Some(model), Some(report)) = (&self.model, &self.optimizer.result) else {
            return;
        };
        let mesh = model.base.mesh.clone();
        let report = report.clone();
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.error = None;
        self.status = "Preparing candidate preview…".into();
        std::thread::spawn(move || {
            let result =
                crate::optimization::preview(&report, &mesh, index).map(JobResult::Previewed);
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.pending = Some(Pending {
            receiver: rx,
            cancel: None,
            label: "preview",
        });
    }

    pub(super) fn show_original(&mut self) {
        self.stack.selected = None;
        if let Some(preview) = self.preview.take() {
            self.cached_preview = Some(preview);
        }
        self.selected = None;
        self.face_selection = crate::selection::Selection::new();
        self.status = "Showing original source model".into();
    }

    pub(super) fn show_optimized(&mut self) {
        if self.pending.is_some() || !self.cached_preview_current() {
            return;
        }
        if let Some(preview) = self.cached_preview.take() {
            if let Some(count) = preview.stack_step {
                self.stack.selected = count.checked_sub(1);
            } else {
                self.optimizer.chosen = Some(preview.index);
            }
            self.preview = Some(preview);
            self.selected = None;
            self.face_selection = crate::selection::Selection::new();
            self.status = "Showing selected optimized candidate".into();
        }
    }

    pub(super) fn export_candidate(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() || self.search_settings_changed() {
            return;
        }
        let (Some(model), Some(report), Some(index)) =
            (&self.model, &self.optimizer.result, self.optimizer.chosen)
        else {
            return;
        };
        let mesh = model.base.mesh.clone();
        let report = report.clone();
        let out = PathBuf::from(self.optimizer.out.trim());
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.error = None;
        self.status = "Exporting selected candidate and report…".into();
        std::thread::spawn(move || {
            let result = crate::optimization::export(&report, &mesh, index, &out).map(|_| {
                JobResult::Exported(format!(
                    "Candidate and report exported to {}",
                    out.display()
                ))
            });
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.pending = Some(Pending {
            receiver: rx,
            cancel: None,
            label: "export",
        });
    }
}

/// Provenance line for engine reports that started from a Model-stage orientation.
pub(super) fn orientation_note(o: &dpo_optimize::orientation::ManualOrientation) -> String {
    let [x, y, z] = o.rotation_deg;
    format!(
        "Input pose: Model-stage orientation X {x:.3}°, Y {y:.3}°, Z {z:.3}° (applied X, then Y, then Z) resting on the bed; candidate placements are relative to it and source bytes are unchanged."
    )
}
