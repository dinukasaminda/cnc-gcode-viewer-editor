use super::{JobResult, LeaveRequest, Panel, Pending, Viewer};
use crate::regions;
use dpo_core::RegionMode;
use eframe::egui::{self, Color32};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

impl Viewer {
    pub(super) fn region_controls(&mut self, ui: &mut egui::Ui) {
        if self.preview.is_some() {
            ui.label("Show the original model to edit its permission regions.");
            if ui
                .add_enabled(
                    self.pending.is_none(),
                    egui::Button::new("Return to original for regions"),
                )
                .clicked()
            {
                self.show_original();
            }
            return;
        }
        let Some(model) = &mut self.model else {
            return;
        };
        let mut changed = false;
        ui.add_enabled_ui(self.pending.is_none() && !self.face_selection.is_painting(), |ui| {
            let draft_changed = self.regions.draft_changed(&model.project);
            ui.add_enabled_ui(!draft_changed, |ui| {
                ui.horizontal(|ui| {
                    if ui.add_enabled(self.regions.can_undo(), egui::Button::new("Undo region edit")).clicked() { changed |= self.regions.undo(&mut model.project); }
                    if ui.add_enabled(self.regions.can_redo(), egui::Button::new("Redo region edit")).clicked() { changed |= self.regions.redo(&mut model.project); }
                });
                egui::ScrollArea::vertical().id_salt("region-list").max_height(100.).show(ui, |ui| {
                    for (index, region) in model.project.regions.iter().enumerate() {
                        if ui.selectable_label(self.regions.selected == Some(index), format!("{} · {}", region.id, regions::mode_label(region.mode))).clicked() {
                            self.regions.select(Some(index), &model.project);
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Add whole-model box").clicked() {
                        match self.regions.add(&mut model.project, model.report.bounds_mm) { Ok(c) => changed |= c, Err(e) => self.error = Some(e) }
                    }
                    if ui.add_enabled(self.face_selection.current.bounds.is_some(), egui::Button::new("Add selection box")).clicked() {
                        match self.regions.add(&mut model.project, self.face_selection.current.bounds.unwrap()) { Ok(c) => changed |= c, Err(e) => self.error = Some(e) }
                    }
                    let face_bounds = self.selected.and_then(|i| crate::regions::face_bounds(&model.mesh, i));
                    if ui.add_enabled(face_bounds.is_some(), egui::Button::new("Add selected-face box")).clicked() {
                        match self.regions.add(&mut model.project, face_bounds.unwrap()) { Ok(c) => changed |= c, Err(e) => self.error = Some(e) }
                    }
                });
                ui.collapsing("Selection clearance", |ui| {
                    super::tool_rail::note(ui, "Create a fully locked box around selected source faces. Margins extend both sides of each axis; the box also includes space between faces.");
                    ui.horizontal(|ui| {
                        ui.label("Margin (mm)");
                        for (axis, value) in ["X", "Y", "Z"].into_iter().zip(&mut self.regions.clearance_margin_mm) {
                            ui.label(axis);
                            ui.add(egui::DragValue::new(value).range(0.0..=1000.).speed(0.1));
                        }
                    });
                    if let Some(bounds) = self.face_selection.current.bounds {
                        match dpo_regions::clearance_bounds(bounds, self.regions.clearance_margin_mm) {
                            Ok(expanded) => {
                                let size = expanded.size();
                                ui.label(format!("Clearance size: {:.3} × {:.3} × {:.3} mm", size[0], size[1], size[2]));
                                if ui.button("Add locked clearance box").clicked() {
                                    match self.regions.add_clearance(&mut model.project, bounds) {
                                        Ok(c) => changed |= c,
                                        Err(e) => self.error = Some(e),
                                    }
                                }
                            }
                            Err(error) => { ui.colored_label(Color32::from_rgb(255, 175, 100), error.to_string()); }
                        }
                    } else {
                        ui.label("Select source faces or recall a saved face set first.");
                        ui.add_enabled(false, egui::Button::new("Add locked clearance box"));
                    }
                    super::tool_rail::note(ui, "Locks geometry and local process changes. This is a saved spatial box, not a hole fit check or an offset surface; it does not follow later selection changes.");
                });
            });
            let Some(draft) = &mut self.regions.draft else {
                ui.label("No regions. Uncovered space forbids local edits.");
                return;
            };
            ui.separator();
            ui.label("Region name");
            ui.add(egui::TextEdit::singleline(&mut draft.id).char_limit(256).desired_width(f32::INFINITY));
            egui::ComboBox::from_id_salt("region-mode").selected_text(regions::mode_label(draft.mode)).show_ui(ui, |ui| {
                for mode in [RegionMode::FullyLocked, RegionMode::ExteriorFrozen, RegionMode::SlicerOnly, RegionMode::FullyEditable] {
                    ui.selectable_value(&mut draft.mode, mode, regions::mode_label(mode));
                }
            });
            ui.small(match draft.mode {
                RegionMode::FullyLocked => "Forbid local geometry and process-setting changes.",
                RegionMode::ExteriorFrozen => "Permit internal/process changes; exterior stays protected.",
                RegionMode::SlicerOnly => "Permit process settings only; mesh geometry stays protected.",
                RegionMode::FullyEditable => "Permit local changes unless another overlapping restriction applies.",
            });
            ui.collapsing("Bounds, tolerance and protected features", |ui| {
            egui::Grid::new("region-bounds").num_columns(3).show(ui, |ui| {
                ui.label("Axis"); ui.label("Minimum mm"); ui.label("Maximum mm"); ui.end_row();
                for (axis, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                    ui.label(name);
                    for value in [&mut draft.bounds_mm.min[axis], &mut draft.bounds_mm.max[axis]] {
                        ui.add(egui::DragValue::new(value).range(-dpo_core::MAX_COORDINATE_MM..=dpo_core::MAX_COORDINATE_MM).speed(0.1));
                    }
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Boundary tolerance (mm)");
                ui.add(egui::DragValue::new(&mut draft.boundary_tolerance_mm).range(0.0..=1000.).speed(0.01));
            });
            super::tool_rail::note(ui, "Tolerance is stored for future boundary validation; it does not relax current box restrictions.");
            ui.label("Protected feature names (one per line)");
            ui.add(egui::TextEdit::multiline(&mut self.regions.features).desired_rows(2).char_limit(8192).desired_width(f32::INFINITY));
            ui.small("Named features conservatively protect this entire box from geometry changes.");
            });
            let draft_changed = self.regions.draft_changed(&model.project);
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(draft_changed, egui::Button::new("Apply region")).clicked() {
                    match self.regions.apply(&mut model.project) { Ok(c) => changed |= c, Err(e) => self.error = Some(e) }
                }
                if ui.add_enabled(draft_changed, egui::Button::new("Revert draft")).clicked() { self.regions.select(self.regions.selected, &model.project); }
                if ui.add_enabled(!draft_changed, egui::Button::new("Remove region")).clicked() {
                    match self.regions.remove(&mut model.project) { Ok(c) => changed |= c, Err(e) => self.error = Some(e) }
                }
            });
            if draft_changed { ui.colored_label(Color32::from_rgb(255, 175, 100), "Draft not applied. Apply or revert before other region actions, screening or saving."); }
            super::tool_rail::note(ui, "Orange box is a through-model outline of this draft. New boxes start locked; overlapping restrictions always win.");
            super::tool_rail::note(ui, "An editable box cannot override the initial whole-model lock. Change the whole-model policy explicitly when needed.");
        });
        if let Some(region) = self
            .regions
            .selected
            .and_then(|i| model.project.regions.get(i))
        {
            ui.collapsing("Applied policy preflight for this box", |ui| {
                policy_preflight(ui, &model.project.regions, region.bounds_mm);
            });
        }
        if let Some(bounds) = self.face_selection.current.bounds {
            ui.collapsing("Applied policy preflight for selection", |ui| {
                super::tool_rail::note(ui, "Checks the entire source selection's bounding box, including space between faces. Uses applied policies, not an unapplied draft. Selection itself grants no permissions.");
                policy_preflight(ui, &model.project.regions, bounds);
            });
        }
        if changed {
            self.cached_preview = None;
            self.optimizer.result = None;
            self.optimizer.chosen = None;
            self.error = None;
            self.status =
                "Region policies updated · rerun orientation screening · save project in Export"
                    .into();
        }
    }

    pub(super) fn has_unsaved_project_changes(&self) -> bool {
        self.model.as_ref().is_some_and(|m| {
            self.workspace_unsaved()
                || self.stack.unsaved()
                || self.manual.results.unsaved()
                || self.regions.unsaved(&m.project)
                || self.regions.draft_changed(&m.project)
                || self.face_sets.unsaved(&m.project)
                || m.base.orientation.normalized() != self.saved_orientation.normalized()
        })
    }

    pub(super) fn project_save_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(model) = &self.model else {
            return;
        };
        let draft = self.regions.draft_changed(&model.project)
            || self.bodies.list != model.base.bodies
            || self.bodies.editing.is_some();
        if draft {
            ui.colored_label(
                Color32::from_rgb(255, 175, 100),
                "Apply or revert region and body drafts before saving.",
            );
        }
        ui.add(
            egui::TextEdit::singleline(&mut self.project_out)
                .hint_text("New project folder ending in .dpo")
                .desired_width(f32::INFINITY),
        );
        if ui
            .add_enabled(
                self.pending.is_none() && !draft && !self.project_out.trim().is_empty(),
                egui::Button::new("Save project copy"),
            )
            .clicked()
        {
            self.save_project(ctx);
        }
        ui.small(
            "Open a saved .dpo folder from Model. Existing destinations are never overwritten.",
        );
    }

    pub(super) fn save_project(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let Some(model) = &self.model else {
            return;
        };
        if self.regions.draft_changed(&model.project)
            || self.bodies.list != model.base.bodies
            || self.bodies.editing.is_some()
        {
            self.error = Some("Apply or revert region and body drafts before saving".into());
            return;
        }
        let path = PathBuf::from(self.project_out.trim());
        if !crate::is_project(&path) {
            self.error = Some("Choose a new project folder ending in .dpo".into());
            return;
        }
        let stamp = self.workspace_stamp();
        let source = model.mesh.clone();
        let frame_hash = model.base.frame_sha256.clone();
        let project = model.project.clone();
        let bytes = model.source_bytes.clone();
        let orientation = model.base.orientation;
        let rotation = model.base.oriented().then_some(orientation.rotation_deg);
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.error = None;
        self.status = "Saving project and preserved source…".into();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let workspace = dpo_io::workspace::Workspace::capture(
                    &project,
                    &source,
                    stamp.state.clone(),
                    stamp.generated.as_deref(),
                    frame_hash,
                    &|| flag.load(Ordering::Relaxed),
                )?;
                dpo_io::workspace::save(&path, &project, &bytes, rotation, &workspace, &|| {
                    flag.load(Ordering::Relaxed)
                })?;
                Ok::<_, dpo_io::Error>(JobResult::SavedProject(
                    project,
                    path,
                    orientation,
                    Box::new(stamp),
                ))
            })()
            .map_err(|e| e.to_string());
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.pending = Some(Pending {
            receiver: rx,
            cancel: Some(cancel),
            label: "project save",
        });
    }

    pub(super) fn unsaved_dialog(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested())
            && !self.allow_close
            && self.has_unsaved_project_changes()
            && self.screenshot.is_none()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.leave_request = Some(LeaveRequest::Close);
        }
        if self.leave_request.is_none() {
            return;
        }
        let mut discard = false;
        let mut keep = false;
        egui::Modal::new(egui::Id::new("unsaved-project")).show(ctx, |ui| {
            ui.set_max_width(420.);
            ui.heading("Unsaved project changes");
            ui.label("Unsaved model geometry, bodies, load cases, topology settings, region edits, face sets, drafts, optimization history or recorded slicer results will be lost. Keep working to save a project copy and export the stack/history and parameter list with recorded results from Export.");
            ui.horizontal(|ui| {
                keep = ui.button("Keep working").clicked();
                discard = ui.button("Discard changes and continue").clicked();
            });
        });
        if keep {
            self.leave_request = None;
        }
        if discard {
            match self.leave_request.take().unwrap() {
                LeaveRequest::Load(input) => self.start_load_now(input, ctx),
                LeaveRequest::Close => {
                    self.allow_close = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    pub(super) fn region_outline(&self, ui: &egui::Ui, rect: egui::Rect) {
        if self.panel != Some(Panel::Structure) || self.preview.is_some() {
            return;
        }
        let (Some(model), Some(region)) = (&self.model, &self.regions.draft) else {
            return;
        };
        if region.bounds_mm.validate().is_err() {
            return;
        }
        // Boxes stay in source coordinates; draw them through the displayed base pose.
        let base = &model.base;
        let (center, scale) = (base.scene.center_mm, base.scene.scale_mm);
        let matrix = self
            .camera
            .uniform((rect.width() / rect.height()) as f64, self.mode, None);
        let points: [egui::Pos2; 8] = std::array::from_fn(|corner| {
            let source: [f64; 3] = std::array::from_fn(|a| {
                if corner & (1 << a) == 0 {
                    region.bounds_mm.min[a]
                } else {
                    region.bounds_mm.max[a]
                }
            });
            let placed = base.point(source);
            let p: [f64; 3] = std::array::from_fn(|a| (placed[a] - center[a]) / scale);
            let ndc: [f64; 2] = std::array::from_fn(|a| {
                (0..3).map(|i| matrix[a][i] as f64 * p[i]).sum::<f64>() + matrix[a][3] as f64
            });
            egui::pos2(
                rect.left() + (ndc[0] as f32 + 1.) * rect.width() / 2.,
                rect.top() + (1. - ndc[1] as f32) * rect.height() / 2.,
            )
        });
        if points.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
            return;
        }
        let painter = ui.painter_at(rect);
        for corner in 0..8 {
            for axis in 0..3 {
                let next = corner ^ (1 << axis);
                if corner < next {
                    painter.line_segment(
                        [points[corner], points[next]],
                        egui::Stroke::new(1.5, Color32::from_rgb(255, 175, 100)),
                    );
                }
            }
        }
    }
}

fn policy_preflight(ui: &mut egui::Ui, regions: &[dpo_core::RegionMask], bounds: dpo_core::Bounds) {
    for (label, kind) in [
        (
            "Exterior changes",
            dpo_regions::OperationKind::ExteriorGeometry,
        ),
        (
            "Interior changes",
            dpo_regions::OperationKind::InteriorGeometry,
        ),
        (
            "Process settings",
            dpo_regions::OperationKind::LocalProcessSettings,
        ),
    ] {
        match dpo_regions::preflight(regions, bounds, kind) {
            Ok(denials) if denials.is_empty() => {
                ui.label(format!("{label}: permitted by box policies"));
            }
            Ok(denials) => {
                ui.label(format!("{label}: blocked")).on_hover_text(
                    denials
                        .iter()
                        .map(|d| {
                            format!(
                                "{}: {}",
                                d.region_id.as_deref().unwrap_or("Coverage"),
                                d.reason
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
            }
            Err(error) => {
                ui.label(error.to_string());
            }
        }
    }
    super::tool_rail::note(ui, "Adjacent permitted boxes can cover the extent together. Gaps and overlapping restrictions still block changes.");
    ui.small("Permission checks only. No geometry edit, slicing or stress solver has run.");
}
