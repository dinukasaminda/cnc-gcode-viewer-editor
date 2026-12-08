//! Model → Orientation: rotate the part once; later stages start from that pose.
use super::{JobResult, Panel, Pending, Viewer};
use crate::loader::{self, Base};
use dpo_optimize::orientation::ManualOrientation;
use eframe::egui::{self, Color32};
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};

pub(super) struct Ready {
    pub source_sha256: String,
    pub base: Base,
}

/// Draft angles shown in the panel; applied explicitly.
#[derive(Default)]
pub(super) struct OrientationDraft {
    pub degrees: [f64; 3],
}

impl Viewer {
    /// Why orientation cannot change right now, if it cannot.
    pub(super) fn orientation_locked(&self) -> Option<&'static str> {
        if self.pending.is_some() {
            Some("Wait for the current task to finish.")
        } else if !self.stack.steps.is_empty() {
            Some("Clear the optimization history first; its steps start from the current orientation.")
        } else if self.stack.edit.is_some() {
            Some("Apply or discard the optimization step edit first.")
        } else {
            None
        }
    }

    /// Rotates the base on a worker. Identity restores the source as imported.
    pub(super) fn request_orientation(
        &mut self,
        orientation: ManualOrientation,
        ctx: &egui::Context,
    ) {
        self.start_orientation(orientation, false, ctx);
    }

    /// Turns the current pose about Z (on the worker) so its footprint is square to X/Y.
    pub(super) fn square_orientation(&mut self, ctx: &egui::Context) {
        if let Some(model) = &self.model {
            let current = model.base.orientation;
            self.start_orientation(current, true, ctx);
        }
    }

    fn start_orientation(
        &mut self,
        orientation: ManualOrientation,
        square: bool,
        ctx: &egui::Context,
    ) {
        let Some(model) = &self.model else {
            return;
        };
        if let Some(reason) = self.orientation_locked() {
            self.error = Some(reason.into());
            return;
        }
        if let Err(error) = orientation.validate() {
            self.error = Some(error.to_string());
            return;
        }
        let orientation = orientation.normalized();
        if !square && orientation == model.base.orientation.normalized() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let task = loader::OrientTask::new(model);
        let repaint = ctx.clone();
        self.error = None;
        self.status = "Applying orientation · source unchanged".into();
        std::thread::spawn(move || {
            let target = if square {
                task.squared(orientation)
            } else {
                Ok(orientation)
            };
            let result = target
                .and_then(|target| task.run(target, &flag))
                .map(|base| {
                    JobResult::Oriented(Box::new(Ready {
                        source_sha256: task.geometry_sha256.clone(),
                        base,
                    }))
                });
            let _ = tx.send(result);
            repaint.request_repaint();
        });
        self.pending = Some(Pending {
            receiver: rx,
            cancel: Some(cancel),
            label: "orientation",
        });
    }

    /// Accepts a finished orientation for the same source; dependent results are cleared.
    pub(super) fn accept_orientation(&mut self, ready: Ready) {
        let Some(model) = &mut self.model else {
            return;
        };
        if model.geometry_sha256 != ready.source_sha256 || !self.stack.steps.is_empty() {
            self.status = "Orientation discarded: the model or history changed meanwhile".into();
            return;
        }
        self.orientation.degrees = ready.base.orientation.rotation_deg;
        let oriented = ready.base.oriented();
        let bodies_changed = model.base.bodies != ready.base.bodies;
        let bodies = ready.base.bodies.len();
        model.base = ready.base;
        self.optimizer.result = None;
        self.optimizer.chosen = None;
        self.preview = None;
        self.cached_preview = None;
        self.stack.result = None;
        self.manual.plan = None;
        self.symmetry.clear();
        self.fit_requested = true;
        self.status = if bodies_changed && bodies > 0 {
            format!(
                "{bodies} bodies applied · later stages start from the result · source unchanged"
            )
        } else if bodies_changed {
            "Bodies removed · source geometry restored".into()
        } else if oriented {
            "Orientation applied · later stages start from it · source unchanged".into()
        } else {
            "Original orientation restored · source unchanged".into()
        };
    }

    pub(super) fn orientation_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(model) = &self.model else {
            return;
        };
        let current = model.base.orientation;
        let oriented = model.base.oriented();
        let locked = self.orientation_locked();
        let face = self.selected;
        ui.small(if oriented {
            "Rotated and resting on the bed; later stages start from this pose."
        } else {
            "As imported."
        });
        let mut request = None;
        let mut square = false;
        ui.add_enabled_ui(locked.is_none(), |ui| {
            egui::Grid::new("orientation-turns")
                .num_columns(3)
                .show(ui, |ui| {
                    for (axis, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                        if ui.button(format!("{name} −90°")).clicked() {
                            request = Some(current.turned(axis, -90.));
                        }
                        if ui.button(format!("{name} +90°")).clicked() {
                            request = Some(current.turned(axis, 90.));
                        }
                        ui.end_row();
                    }
                });
            ui.horizontal(|ui| {
                ui.label("Angles (°)");
                for (value, name) in self.orientation.degrees.iter_mut().zip(["X", "Y", "Z"]) {
                    ui.add(
                        egui::DragValue::new(value)
                            .speed(1.)
                            .range(-360.0..=360.0)
                            .prefix(format!("{name} ")),
                    );
                }
            });
            ui.horizontal_wrapped(|ui| {
                let draft = ManualOrientation {
                    rotation_deg: self.orientation.degrees,
                };
                if ui
                    .add_enabled(
                        draft.normalized() != current.normalized(),
                        egui::Button::new("Apply angles"),
                    )
                    .clicked()
                {
                    request = Some(draft);
                }
                let lay_flat = ui
                    .add_enabled(
                        face.is_some(),
                        egui::Button::new("Lay selected face on bed"),
                    )
                    .on_hover_text("Click a face in the viewport first; it becomes the bottom");
                if lay_flat.clicked() {
                    if let Some(face) = face {
                        let (normal, _) = crate::scene::face_info(model.frame_mesh(), face);
                        match ManualOrientation::lay_flat(normal) {
                            Ok(orientation) => request = Some(orientation),
                            Err(error) => self.error = Some(error.to_string()),
                        }
                    }
                }
                if ui
                    .button("Square to X/Y axes")
                    .on_hover_text("Turn about the vertical axis so the footprint's edges line up with X and Y")
                    .clicked()
                {
                    square = true;
                }
                if ui
                    .add_enabled(oriented, egui::Button::new("Reset orientation"))
                    .clicked()
                {
                    request = Some(ManualOrientation::default());
                }
            });
        });
        if let Some(reason) = locked {
            ui.colored_label(Color32::from_rgb(255, 175, 100), reason);
        } else if self.optimizer.result.is_some() {
            ui.small("Changing orientation clears screening results and parameter lists.");
        }
        super::tool_rail::note(ui, "Regions and named selections stay in source coordinates. Save project copy stores this orientation; reopening restores it.");
        if let Some(orientation) = request {
            self.set_panel(Panel::Model);
            self.request_orientation(orientation, ctx);
        } else if square {
            self.square_orientation(ctx);
        }
    }
}
