//! Draft edits and adjacent moves over the committed stack recipe.
use super::Viewer;
use dpo_optimize::stack::{Method, Step};
use eframe::egui;

#[derive(Clone)]
pub(super) struct Draft {
    pub history_id: String,
    pub index: usize,
    pub step: Step,
}

#[derive(Clone, Copy)]
pub(super) enum Direction {
    Earlier,
    Later,
}

impl Viewer {
    pub(super) fn begin_stack_edit(&mut self) {
        if self.pending.is_some() || !self.stack_current() || self.stack.edit.is_some() {
            return;
        }
        let (Some(index), Some(report)) = (self.stack.selected, &self.stack.result) else {
            return;
        };
        let Some(step) = self.stack.steps.get(index) else {
            return;
        };
        self.stack.edit = Some(Draft {
            history_id: report.id.clone(),
            index,
            step: step.clone(),
        });
        self.error = None;
    }

    fn stack_edit_current(&self, draft: &Draft) -> bool {
        self.stack_current()
            && self
                .stack
                .result
                .as_ref()
                .is_some_and(|report| report.id == draft.history_id)
            && self.stack.steps.get(draft.index).is_some()
    }

    pub(super) fn apply_stack_edit(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let Some(draft) = &self.stack.edit else {
            return;
        };
        if !self.stack_edit_current(draft) {
            self.error = Some("Step edit became stale. Discard the draft and rebuild history before editing again.".into());
            return;
        }
        if self.stack.steps[draft.index] == draft.step {
            return;
        }
        // Envelope and rotation permission are shared controls, not per-step edit fields.
        let original = &self.stack.steps[draft.index].options;
        if original.build_envelope_mm != draft.step.options.build_envelope_mm
            || original.allow_reorientation != draft.step.options.allow_reorientation
        {
            self.error = Some("Change the envelope or rotation permission through Rebuild stack for current settings.".into());
            return;
        }
        let mut recipe = self.stack.steps.clone();
        recipe[draft.index] = draft.step.clone();
        self.start_stack_focused(recipe, true, Some(draft.index), ctx);
    }

    pub(super) fn move_stack_step(&mut self, direction: Direction, ctx: &egui::Context) {
        if self.pending.is_some() || self.stack.edit.is_some() || !self.stack_current() {
            return;
        }
        let Some(index) = self.stack.selected else {
            return;
        };
        let target = match direction {
            Direction::Earlier => index.checked_sub(1),
            Direction::Later => index
                .checked_add(1)
                .filter(|next| *next < self.stack.steps.len()),
        };
        let Some(target) = target else {
            return;
        };
        if index >= self.stack.steps.len() {
            return;
        }
        let mut recipe = self.stack.steps.clone();
        recipe.swap(index, target);
        if recipe.last().is_some_and(|last| {
            last.options.build_envelope_mm != self.optimizer.options.build_envelope_mm
                || last.options.allow_reorientation != self.optimizer.options.allow_reorientation
        }) {
            self.error = Some("Recorded printer constraints differ. Rebuild stack for current settings before moving this step to the end.".into());
            return;
        }
        self.start_stack_focused(recipe, true, Some(target), ctx);
    }

    pub(super) fn stack_edit_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.stack.edit.clone() else {
            return;
        };
        let current = self.stack_edit_current(&draft);
        let mut discard = false;
        let mut apply = false;
        egui::Modal::new(egui::Id::new("edit-optimization-step")).show(ctx, |ui| {
            ui.set_width(350.);
            ui.heading(format!("Edit optimization step {}", draft.index + 1));
            super::tool_rail::note(ui, "Changes stay in this draft until the complete stack rebuild succeeds. Following steps will be recomputed.");
            ui.horizontal_wrapped(|ui| self.task_status(ui));
            self.task_feedback(ui);
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                ui.label("Optimization method");
                egui::ComboBox::from_id_salt("edit-step-method")
                    .width(ui.available_width())
                    .selected_text(draft.step.method.label())
                    .show_ui(ui, |ui| {
                        for method in Method::ALL {
                            ui.selectable_value(&mut draft.step.method, method, method.label());
                        }
                    });
                ui.add(egui::Slider::new(&mut draft.step.options.max_candidates, 1..=24).text("Candidate budget"));
                ui.add(egui::Slider::new(&mut draft.step.options.overhang_angle_from_vertical_deg, 1.0..=89.).text("Overhang angle °"));
                ui.horizontal(|ui| {
                    ui.label("Search seed");
                    ui.add(egui::DragValue::new(&mut draft.step.options.seed));
                });
                let [x, y, z] = draft.step.options.build_envelope_mm;
                ui.small(format!("Recorded envelope: {x} × {y} × {z} mm · rotation {}", if draft.step.options.allow_reorientation { "allowed" } else { "not allowed" }));
                super::tool_rail::note(ui, "Change shared printer limits or rotation permission using Rebuild stack for current settings.");
                if !current { ui.colored_label(egui::Color32::from_rgb(255,175,100), "History changed. Discard this draft and rebuild before editing."); }
                let changed = self.stack.steps.get(draft.index) != Some(&draft.step);
                ui.horizontal_wrapped(|ui| {
                    discard = ui.button("Discard step edit").clicked();
                    apply = ui.add_enabled(current && changed, egui::Button::new("Apply step changes")).clicked();
                });
            });
        });
        self.stack.edit = if discard { None } else { Some(draft) };
        if discard {
            self.error = None;
        }
        if apply {
            self.apply_stack_edit(ctx);
        }
    }
}
