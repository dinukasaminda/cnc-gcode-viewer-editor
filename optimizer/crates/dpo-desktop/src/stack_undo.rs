//! Session-only undo checkpoints retain report metadata, never meshes or scenes.
use super::stack_panel::{Completed, State};
use super::Viewer;
use dpo_optimize::stack::{Report, Step};
use dpo_optimize::SearchOptions;
use eframe::egui;
use std::collections::VecDeque;
use std::sync::Arc;

const MAX_CHANGES: usize = 32;

#[derive(Clone, Copy)]
pub(super) enum Direction {
    Undo,
    Redo,
}

pub(super) enum Transition {
    Commit,
    Preview,
    Restore,
    Navigate(Box<Ticket>),
}

#[derive(Default)]
pub(super) struct Journal {
    undo: VecDeque<Snapshot>,
    redo: VecDeque<Snapshot>,
}

#[derive(Clone)]
struct Snapshot {
    report: Arc<Report>,
    empty: bool,
    selected: Option<usize>,
    options: SearchOptions,
}

pub(super) struct Ticket {
    direction: Direction,
    expected_current: Option<String>,
    expected_options: SearchOptions,
    target: Snapshot,
}

fn current_id(state: &State) -> Option<&str> {
    state
        .result
        .as_ref()
        .filter(|r| !r.steps.is_empty())
        .map(|r| r.id.as_str())
}

impl Snapshot {
    fn capture(state: &State, fallback: &Arc<Report>, options: &SearchOptions) -> Self {
        let empty = state.steps.is_empty();
        let report = if empty {
            fallback
        } else {
            state.result.as_ref().unwrap_or(fallback)
        };
        let mut options = options.clone();
        if !empty {
            if let Some(last) = report.steps.last() {
                options.build_envelope_mm = last.step.options.build_envelope_mm;
                options.allow_reorientation = last.step.options.allow_reorientation;
            }
        }
        Self {
            report: report.clone(),
            empty,
            selected: state.selected,
            options,
        }
    }

    fn id(&self) -> Option<&str> {
        (!self.empty).then_some(self.report.id.as_str())
    }

    fn recipe(&self) -> Vec<Step> {
        if self.empty {
            Vec::new()
        } else {
            self.report.steps.iter().map(|r| r.step.clone()).collect()
        }
    }
}

impl Journal {
    fn entries(&self, direction: Direction) -> &VecDeque<Snapshot> {
        match direction {
            Direction::Undo => &self.undo,
            Direction::Redo => &self.redo,
        }
    }

    fn record(&mut self, snapshot: Snapshot) {
        self.redo.clear();
        self.undo.push_back(snapshot);
        if self.undo.len() > MAX_CHANGES {
            self.undo.pop_front();
        }
    }

    fn navigate(&mut self, direction: Direction, current: Snapshot) {
        let (from, to) = match direction {
            Direction::Undo => (&mut self.undo, &mut self.redo),
            Direction::Redo => (&mut self.redo, &mut self.undo),
        };
        from.pop_back();
        to.push_back(current);
    }
}

impl Viewer {
    pub(super) fn can_navigate_stack(&self, direction: Direction) -> bool {
        self.pending.is_none()
            && self.stack.edit.is_none()
            && self
                .stack
                .journal
                .entries(direction)
                .back()
                .is_some_and(|target| {
                    self.model.as_ref().is_some_and(|model| {
                        model.matches_engine_project(&target.report.input_project)
                            && model.base.geometry_sha256 == target.report.source_geometry_sha256
                            && !self.regions.draft_changed(&model.project)
                    })
                })
    }

    pub(super) fn navigate_stack(&mut self, direction: Direction, ctx: &egui::Context) {
        if !self.can_navigate_stack(direction) {
            return;
        }
        let Some(target) = self.stack.journal.entries(direction).back().cloned() else {
            return;
        };
        let recipe = target.recipe();
        let focus = target.selected;
        let ticket = Ticket {
            direction,
            expected_current: current_id(&self.stack).map(str::to_owned),
            expected_options: self.optimizer.options.clone(),
            target,
        };
        self.start_stack_request(recipe, Transition::Navigate(Box::new(ticket)), focus, ctx);
    }

    /// Validate a navigation before changing either the journal or live settings.
    pub(super) fn stack_transition_current(&self, completed: &Completed) -> bool {
        let Transition::Navigate(ticket) = &completed.transition else {
            return true;
        };
        let result_id =
            (!completed.report.steps.is_empty()).then_some(completed.report.id.as_str());
        self.stack.edit.is_none()
            && current_id(&self.stack) == ticket.expected_current.as_deref()
            && self.optimizer.options == ticket.expected_options
            && result_id == ticket.target.id()
            && self
                .stack
                .journal
                .entries(ticket.direction)
                .back()
                .is_some_and(|head| {
                    Arc::ptr_eq(&head.report, &ticket.target.report)
                        && head.empty == ticket.target.empty
                })
    }

    /// Called only after the replay and all source/settings guards have succeeded.
    /// Returns whether the checkpoint was displaying the original source.
    pub(super) fn commit_stack_transition(&mut self, completed: &Completed) -> bool {
        let current = Snapshot::capture(&self.stack, &completed.report, &self.optimizer.options);
        match &completed.transition {
            Transition::Preview => false,
            Transition::Navigate(ticket) => {
                self.stack.journal.navigate(ticket.direction, current);
                self.optimizer.options = ticket.target.options.clone();
                ticket.target.selected.is_none()
            }
            Transition::Commit | Transition::Restore => {
                let next_id =
                    (!completed.report.steps.is_empty()).then_some(completed.report.id.as_str());
                if current.id() != next_id {
                    self.stack.journal.record(current);
                }
                if matches!(completed.transition, Transition::Restore) {
                    if let Some(last) = completed.report.steps.last() {
                        self.optimizer.options = last.step.options.clone();
                    }
                }
                false
            }
        }
    }
}
