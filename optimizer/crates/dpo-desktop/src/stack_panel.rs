//! Transactional stack edits and a persistent bottom timeline for this session.
use super::stack_undo::{Direction, Transition};
use super::{JobResult, Pending, Viewer};
use crate::optimization::Preview;
use crate::scene::Scene;
use dpo_optimize::stack::{self, Method, Report, Step};
use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

#[derive(Default)]
pub(super) struct State {
    pub steps: Vec<Step>,
    pub result: Option<Arc<Report>>,
    pub selected: Option<usize>,
    method: Method,
    focus_controls: bool,
    pub out: String,
    pub saved_id: Option<String>,
    pub restore: super::stack_restore::State,
    pub edit: Option<super::stack_edit::Draft>,
    pub journal: super::stack_undo::Journal,
}

impl State {
    pub fn unsaved(&self) -> bool {
        self.result.as_ref().is_some_and(|report| {
            !report.steps.is_empty() && self.saved_id.as_ref() != Some(&report.id)
        }) || self
            .edit
            .as_ref()
            .is_some_and(|draft| self.steps.get(draft.index) != Some(&draft.step))
    }
}

pub(super) struct Completed {
    pub report: Arc<Report>,
    pub preview: Option<Preview>,
    pub transition: Transition,
}

impl Viewer {
    pub(super) fn stack_current(&self) -> bool {
        self.stack.result.as_ref().is_some_and(|report| {
            self.model.as_ref().is_some_and(|model| {
                model.matches_engine_project(&report.input_project)
                    && report.source_geometry_sha256 == model.base.geometry_sha256
                    && !self.regions.draft_changed(&model.project)
            }) && report.steps.last().is_none_or(|last| {
                last.step.options.build_envelope_mm == self.optimizer.options.build_envelope_mm
                    && last.step.options.allow_reorientation
                        == self.optimizer.options.allow_reorientation
            })
        })
    }

    pub(super) fn cached_preview_current(&self) -> bool {
        self.cached_preview.as_ref().is_some_and(|preview| {
            if preview.stack_step.is_some() {
                self.stack_current()
            } else {
                self.optimizer.result.is_some() && !self.search_settings_changed()
            }
        })
    }

    pub(super) fn stack_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.stack.focus_controls {
            ui.scroll_to_cursor(Some(egui::Align::Center));
            self.stack.focus_controls = false;
        }
        super::tool_rail::note(ui, "Add orientation objectives in order. Each uses the preceding result. Later steps may undo earlier gains; repeating a method may make no change.");
        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            ui.label("Method / objective");
            egui::ComboBox::from_id_salt("stack-method")
                .width(ui.available_width())
                .selected_text(self.stack.method.label())
                .show_ui(ui, |ui| {
                    for method in Method::ALL {
                        ui.selectable_value(&mut self.stack.method, method, method.label());
                    }
                });
            super::tool_rail::note(ui, "All four use axis-aligned orientation screening; support marks also drop vertical columns from every overhang (geometric proxy). Shape-changing algorithms are pending.");
            let can_add = self.model.is_some()
                && self.stack.steps.len() < stack::MAX_STEPS
                && (self.stack.steps.is_empty() || self.stack_current());
            if ui
                .add_enabled(can_add, egui::Button::new("Add optimization step"))
                .clicked()
            {
                let mut recipe = self.stack.steps.clone();
                recipe.push(Step {
                    method: self.stack.method,
                    options: self.optimizer.options.clone(),
                });
                self.start_stack(recipe, true, ctx);
            }
            if !self.stack.steps.is_empty() && ui.button("Rebuild stack for current settings").clicked() {
                let recipe = self.stack_recipe_for_current_settings();
                self.start_stack(recipe, true, ctx);
            }
        });
        ui.small(format!(
            "{} / {} steps · appends to the end even when an earlier state is displayed",
            self.stack.steps.len(),
            stack::MAX_STEPS
        ));
        if !self.stack.steps.is_empty() && !self.stack_current() {
            ui.colored_label(
                egui::Color32::from_rgb(255, 175, 100),
                "History needs rebuild: policies, printer envelope or rotation permission changed.",
            );
        }
        super::tool_rail::note(ui, "Rebuild updates every step's envelope and rotation permission; its objective, seed, budget and angle stay recorded. Apply region drafts first.");
        if let (Some(index), Some(report)) = (self.stack.selected, &self.stack.result) {
            if let Some(record) = report.steps.get(index) {
                ui.strong(format!(
                    "Step {} · {}",
                    index + 1,
                    record.step.method.label()
                ));
                if let Some(metrics) = record.selected.proxy_metrics {
                    ui.label(format!(
                        "Height {:.2} mm · Overhang {:.2} mm² · Contact {:.2} mm²",
                        metrics.build_height_mm,
                        metrics.overhang_area_proxy_mm2,
                        metrics.bed_contact_area_mm2
                    ));
                }
                if record.selected.geometry_sha256.as_deref()
                    == Some(record.input_geometry_sha256.as_str())
                {
                    ui.small("This step left placement unchanged.");
                }
            }
        }
        super::tool_rail::note(ui, "Export saves a reopenable stack.json history. Project copies keep source and annotations separately.");
        self.restore_history_controls(ui, ctx);
    }

    fn stack_recipe_for_current_settings(&self) -> Vec<Step> {
        self.stack
            .steps
            .iter()
            .cloned()
            .map(|mut step| {
                step.options.build_envelope_mm = self.optimizer.options.build_envelope_mm;
                step.options.allow_reorientation = self.optimizer.options.allow_reorientation;
                step
            })
            .collect()
    }

    pub(super) fn stack_timeline(&mut self, ctx: &egui::Context) {
        if self.model.is_none() {
            return;
        }
        let current = self.stack.steps.is_empty() || self.stack_current();
        let mut navigation = None;
        let mut inspect = None;
        let mut remove = false;
        let mut edit = false;
        let mut move_step = None;
        egui::TopBottomPanel::bottom("optimization-history").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong("Optimization history");
                for (direction, label) in [(Direction::Undo, "Undo stack"), (Direction::Redo, "Redo stack")] {
                    if ui.add_enabled(self.can_navigate_stack(direction), egui::Button::new(label))
                        .on_hover_text("Restore a previous stack and selected step. Up to 32 changes this session; source and project policies must still match. Close the step editor first.")
                        .clicked() { navigation = Some(direction); }
                }
                if ui.button("Add step…").clicked() {
                    self.stack.focus_controls = true;
                    self.open_tool(super::tool_rail::Tool::History);
                }
                if ui
                    .add_enabled(
                        self.pending.is_none() && self.stack.selected.is_some(),
                        egui::Button::new("Remove selected step"),
                    )
                    .clicked()
                {
                    remove = true;
                }
                let editable = self.pending.is_none() && current && self.stack.selected.is_some();
                if ui.add_enabled(editable, egui::Button::new("Edit selected step")).clicked() { edit = true; }
                if ui.add_enabled(editable && self.stack.selected.is_some_and(|index| index > 0), egui::Button::new("Move earlier")).clicked() { move_step = Some(super::stack_edit::Direction::Earlier); }
                if ui.add_enabled(editable && self.stack.selected.is_some_and(|index| index + 1 < self.stack.steps.len()), egui::Button::new("Move later")).clicked() { move_step = Some(super::stack_edit::Direction::Later); }
                if !current {
                    ui.colored_label(egui::Color32::from_rgb(255,175,100), "Needs rebuild");
                }
                if self.stack.unsaved() {
                    ui.weak("Unexported history");
                }
            });
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                egui::ScrollArea::horizontal().id_salt("history-scroll").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new("0 · Source").selected(self.preview.is_none()).min_size(egui::vec2(100., 36.))).clicked() {
                            self.stack.selected = None;
                            self.show_original();
                        }
                        for (index, step) in self.stack.steps.iter().enumerate() {
                            ui.weak("→");
                            let shown = self.preview.as_ref().and_then(|p| p.stack_step) == Some(index + 1);
                            if ui.add_enabled(current, egui::Button::new(format!("{} · {}", index + 1, step.method.short_label())).selected(shown).min_size(egui::vec2(100., 36.)))
                                .on_hover_text(format!("{} · preview through this step · seed {} · up to {} orientations", step.method.label(), step.options.seed, step.options.max_candidates)).clicked() {
                                inspect = Some(index + 1);
                            }
                        }
                    });
                });
            });
        });
        if let Some(direction) = navigation {
            self.navigate_stack(direction, ctx);
        } else if edit {
            self.begin_stack_edit();
        } else if let Some(direction) = move_step {
            self.move_stack_step(direction, ctx);
        } else if remove {
            if let Some(index) = self.stack.selected {
                let mut recipe = self.stack_recipe_for_current_settings();
                if index < recipe.len() {
                    recipe.remove(index);
                    self.start_stack(recipe, true, ctx);
                }
            }
        } else if let Some(count) = inspect {
            self.start_stack(self.stack.steps[..count].to_vec(), false, ctx);
        }
    }

    pub(super) fn start_stack(&mut self, recipe: Vec<Step>, commit: bool, ctx: &egui::Context) {
        self.start_stack_focused(recipe, commit, None, ctx);
    }

    pub(super) fn start_stack_focused(
        &mut self,
        recipe: Vec<Step>,
        commit: bool,
        focus: Option<usize>,
        ctx: &egui::Context,
    ) {
        let transition = if commit {
            Transition::Commit
        } else {
            Transition::Preview
        };
        self.start_stack_request(recipe, transition, focus, ctx);
    }

    pub(super) fn start_stack_request(
        &mut self,
        recipe: Vec<Step>,
        transition: Transition,
        focus: Option<usize>,
        ctx: &egui::Context,
    ) {
        if self.pending.is_some() {
            return;
        }
        let Some(model) = &self.model else {
            return;
        };
        if self.regions.draft_changed(&model.project) {
            self.error = Some("Apply or revert the region draft before rebuilding history".into());
            return;
        }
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
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.error = None;
        self.status = "Replaying optimization history…".into();
        std::thread::spawn(move || {
            let result = (|| {
                let evaluation = stack::evaluate(&project, &source, &recipe, |_, _| {
                    !flag.load(Ordering::Relaxed)
                })
                .map_err(|e| e.to_string())?;
                let stack::Evaluation {
                    report,
                    mesh: final_mesh,
                } = evaluation;
                let count = report.steps.len();
                let shown = match focus {
                    Some(index) => index
                        .checked_add(1)
                        .filter(|count_shown| *count_shown <= count)
                        .ok_or("Unknown history preview state")?,
                    None => count,
                };
                let mesh = if shown == count {
                    final_mesh
                } else {
                    drop(final_mesh);
                    let mut mesh = (*source).clone();
                    // The full replay succeeded. Reconstruct the selected prefix
                    // from its verified placements without running search again.
                    for record in report.steps.iter().take(shown) {
                        if flag.load(Ordering::Relaxed) {
                            return Err("History preview cancelled".into());
                        }
                        if record.input_geometry_sha256 != dpo_optimize::geometry_sha256(&mesh) {
                            return Err("History preview input changed".into());
                        }
                        mesh = record
                            .selected
                            .placement
                            .apply_mesh(&mesh)
                            .map_err(|e| e.to_string())?;
                        if record.selected.geometry_sha256.as_deref()
                            != Some(dpo_optimize::geometry_sha256(&mesh).as_str())
                        {
                            return Err("History preview output changed".into());
                        }
                    }
                    mesh
                };
                let preview = if shown == 0 {
                    None
                } else {
                    let inspected = dpo_mesh::inspect(&mesh).map_err(|e| e.to_string())?;
                    let scene = Scene::build(&mesh, &inspected).map_err(|e| e.to_string())?;
                    Some(Preview {
                        index: shown - 1,
                        stack_step: Some(shown),
                        mesh: Arc::new(mesh),
                        scene: Arc::new(scene),
                    })
                };
                Ok(JobResult::Stacked(Box::new(Completed {
                    report: Arc::new(report),
                    preview,
                    transition,
                })))
            })();
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.pending = Some(Pending {
            receiver: rx,
            cancel: Some(cancel),
            label: "history rebuild",
        });
    }

    pub(super) fn accept_stack(&mut self, completed: Completed) {
        let count = completed.report.steps.len();
        let matches = self.model.as_ref().is_some_and(|model| {
            model.matches_engine_project(&completed.report.input_project)
                && model.base.geometry_sha256 == completed.report.source_geometry_sha256
                && !self.regions.draft_changed(&model.project)
        });
        let recipe: Vec<_> = completed
            .report
            .steps
            .iter()
            .map(|r| r.step.clone())
            .collect();
        let settings_match = completed.report.steps.last().is_none_or(|last| {
            last.step.options.build_envelope_mm == self.optimizer.options.build_envelope_mm
                && last.step.options.allow_reorientation
                    == self.optimizer.options.allow_reorientation
        });
        let commit = !matches!(completed.transition, Transition::Preview);
        let restores_settings = matches!(
            completed.transition,
            Transition::Restore | Transition::Navigate(_)
        );
        if !matches
            || (!restores_settings && !settings_match)
            || !self.stack_transition_current(&completed)
            || (!commit && self.stack.steps.get(..count) != Some(recipe.as_slice()))
        {
            self.error = Some("History result became stale; previous history retained".into());
            return;
        }
        let show_source = self.commit_stack_transition(&completed);
        if commit {
            self.stack.edit = None;
            self.stack.steps = recipe;
            self.stack.result = Some(completed.report);
        }
        let shown = completed
            .preview
            .as_ref()
            .and_then(|preview| preview.stack_step)
            .unwrap_or(0);
        self.stack.selected = shown.checked_sub(1);
        self.preview = completed.preview;
        self.cached_preview = None;
        self.selected = None;
        self.face_selection = crate::selection::Selection::new();
        if show_source {
            self.show_original();
        }
        self.fit_requested = true;
        let shown = if show_source { 0 } else { shown };
        self.status = format!(
            "History state {shown} of {} · original source preserved · geometry proxies only",
            self.stack.steps.len()
        );
    }
}
