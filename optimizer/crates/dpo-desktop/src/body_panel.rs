//! Model → Bodies: add (+) or cut (−) boxes, cylinders, spheres and tubes.
//!
//! Bodies are listed in the source frame (millimetres) and applied in order on
//! a worker before the Model orientation, so every later stage starts from the
//! result. Each body's bounds must pass the region permission preflight for
//! exterior geometry. The source file and project are never changed.
use super::{orientation_panel, JobResult, Panel, Pending, Viewer};
use crate::file_dialog::Purpose;
use crate::loader;
use crate::prop_renderer::{PropDraw, PropVertex};
use crate::scene::Scene;
use crate::shape_editor::{describe, mesh_vertices, shape_fields, BodyDraft, ShapeKind};
use dpo_core::{BodyFeature, BodyOperation, Bounds, MAX_BODY_FEATURES};
use dpo_regions::{preflight, OperationKind};
use eframe::egui::{self, Color32};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};

pub(super) const BODIES_PAUSE_FACES: &str = "Generated geometry is applied, so source face selections and load overlays are paused. Remove bodies and restore imported geometry in Model to use them.";

#[derive(Default)]
pub(super) struct BodiesState {
    /// Bodies being prepared; `Apply bodies` makes them the Model geometry.
    pub list: Vec<BodyFeature>,
    pub draft: BodyDraft,
    pub editing: Option<usize>,
    pub hide_preview: bool,
    ghost: Option<(BodyFeature, String, Arc<Vec<PropVertex>>)>,
}

#[derive(Default)]
pub(super) struct BodyCheck {
    pub messages: Vec<String>,
    /// Union of affected bounds that no editable region covers.
    pub uncovered: Option<Bounds>,
}

fn union(a: &Bounds, b: &Bounds) -> Bounds {
    Bounds {
        min: std::array::from_fn(|i| a.min[i].min(b.min[i])),
        max: std::array::from_fn(|i| a.max[i].max(b.max[i])),
    }
}

/// Where a body can change material: all of an added body; for a cut only
/// its overlap with the model's extent (`None` when they do not overlap).
fn affected_bounds(feature: &BodyFeature, extent: &Bounds) -> Result<Option<Bounds>, String> {
    let body = body_bounds(feature)?;
    if feature.operation == BodyOperation::Add {
        return Ok(Some(body));
    }
    let min: [f64; 3] = std::array::from_fn(|i| body.min[i].max(extent.min[i]));
    let max: [f64; 3] = std::array::from_fn(|i| body.max[i].min(extent.max[i]));
    Ok((0..3)
        .all(|i| min[i] <= max[i])
        .then_some(Bounds { min, max }))
}

fn body_bounds(feature: &BodyFeature) -> Result<Bounds, String> {
    let mesh = dpo_mesh::primitives::body_mesh(feature).map_err(|e| e.0)?;
    let (min, max) = mesh.vertices_mm.iter().fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(lo, hi), p| {
            (
                std::array::from_fn(|i| lo[i].min(p[i])),
                std::array::from_fn(|i| hi[i].max(p[i])),
            )
        },
    );
    Ok(Bounds { min, max })
}

impl Viewer {
    /// Source triangle indices apply to what is displayed (no preview, no bodies).
    pub(super) fn source_faces_shown(&self) -> bool {
        self.preview.is_none() && !self.model.as_ref().is_some_and(|m| m.base.modified())
    }

    /// Why the listed bodies cannot be applied, and the bounds an editable
    /// region would need to cover where only coverage is missing.
    pub(super) fn body_check(&self) -> BodyCheck {
        let mut check = BodyCheck::default();
        let Some(model) = &self.model else {
            return check;
        };
        if let Err(error) = dpo_core::validate_body_features(&self.bodies.list) {
            check.messages.push(error.0);
        }
        let mut extent = model
            .base
            .replacement
            .as_ref()
            .map_or(model.report.bounds_mm, |r| r.bounds);
        for feature in &self.bodies.list {
            let affected = match affected_bounds(feature, &extent) {
                Ok(affected) => affected,
                Err(error) => {
                    check.messages.push(format!("{}: {error}", feature.name));
                    continue;
                }
            };
            if feature.operation == BodyOperation::Add {
                if let Some(bounds) = &affected {
                    extent = union(&extent, bounds);
                }
            }
            let Some(bounds) = affected else {
                continue;
            };
            match preflight(
                &model.project.regions,
                bounds,
                OperationKind::ExteriorGeometry,
            ) {
                Ok(found) => {
                    for denial in found {
                        match denial.region_id {
                            Some(id) => check.messages.push(format!(
                                "{}: region '{id}' — {}",
                                feature.name, denial.reason
                            )),
                            None => {
                                check
                                    .messages
                                    .push(format!("{}: {}", feature.name, denial.reason));
                                check.uncovered = Some(match &check.uncovered {
                                    Some(previous) => union(previous, &bounds),
                                    None => bounds,
                                });
                            }
                        }
                    }
                }
                Err(error) => check
                    .messages
                    .push(format!("{}: {}", feature.name, error.0)),
            }
        }
        check
    }

    /// Applies `bodies` (possibly none) as the Model geometry on a worker.
    pub(super) fn start_bodies(&mut self, bodies: Vec<BodyFeature>, ctx: &egui::Context) {
        let Some(model) = &self.model else {
            return;
        };
        if let Some(reason) = self.orientation_locked() {
            self.error = Some(reason.into());
            return;
        }
        if self.regions.draft_changed(&model.project) {
            self.error = Some("Apply or revert the region draft before applying bodies".into());
            return;
        }
        let check = self.body_check();
        if !bodies.is_empty() && !check.messages.is_empty() {
            self.error = Some(check.messages.join("\n"));
            return;
        }
        let task = loader::OrientTask::with_bodies(model, bodies);
        let orientation = model.base.orientation;
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let repaint = ctx.clone();
        self.error = None;
        self.status = "Applying bodies · source unchanged".into();
        std::thread::spawn(move || {
            let result = task.run(orientation, &flag).map(|base| {
                JobResult::Oriented(Box::new(orientation_panel::Ready {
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
            label: "bodies",
        });
    }

    fn ghost_shown(&self) -> bool {
        self.active_tool() == Some(super::tool_rail::Tool::Bodies)
            && self.rail.open
            && !self.bodies.hide_preview
            && self.model.is_some()
    }

    /// Rebuilds the draft body's preview vertices (base frame, mm) when it changed.
    pub(super) fn bodies_tick(&mut self) {
        let Some(model) = self.model.as_ref().filter(|_| self.ghost_shown()) else {
            return;
        };
        let feature = self.bodies.draft.feature();
        let key = &model.base.geometry_sha256;
        if self
            .bodies
            .ghost
            .as_ref()
            .is_some_and(|(f, k, _)| *f == feature && k == key)
        {
            return;
        }
        let Ok(mesh) = dpo_mesh::primitives::body_mesh(&feature) else {
            self.bodies.ghost = None;
            return;
        };
        let vertices = mesh_vertices(&mesh, &model.base);
        self.bodies.ghost = Some((feature, key.clone(), Arc::new(vertices)));
    }

    /// The draft body as a preview draw: green to add, red to cut.
    pub(super) fn body_draws(&self, scene: &Scene) -> Vec<PropDraw> {
        let (Some(model), true) = (&self.model, self.ghost_shown()) else {
            return Vec::new();
        };
        let Some((feature, key, vertices)) = &self.bodies.ghost else {
            return Vec::new();
        };
        if *key != model.base.geometry_sha256 || *feature != self.bodies.draft.feature() {
            return Vec::new();
        }
        let (s, c) = (scene.scale_mm, scene.center_mm);
        let color = match feature.operation {
            BodyOperation::Add => [0.12, 0.62, 0.22],
            BodyOperation::Subtract => [0.85, 0.12, 0.10],
        };
        vec![PropDraw {
            vertices: vertices.clone(),
            rows: [
                [(1. / s) as f32, 0., 0., (-c[0] / s) as f32],
                [0., (1. / s) as f32, 0., (-c[1] / s) as f32],
                [0., 0., (1. / s) as f32, (-c[2] / s) as f32],
                [color[0], color[1], color[2], 0.],
            ],
            texture: None,
        }]
    }

    /// Writes the source-frame geometry with bodies as a new 3MF in the source unit.
    pub(super) fn export_bodies_3mf(&mut self, path: PathBuf, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let Some(model) = &self.model else {
            return;
        };
        if !model.base.modified() {
            self.error = Some("Apply bodies before exporting them".into());
            return;
        }
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
        {
            self.error = Some("Choose a new .3mf file path".into());
            return;
        }
        let mesh = model.frame_mesh().clone();
        let unit = model.source.input_units;
        let title = std::path::Path::new(&model.source.original_name)
            .file_stem()
            .map_or_else(|| "model".to_owned(), |s| s.to_string_lossy().into_owned());
        let repaint = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.error = None;
        self.status = "Exporting 3MF with bodies…".into();
        std::thread::spawn(move || {
            let result = dpo_io::write_3mf_new(&path, &mesh, unit, &title)
                .map(|output| {
                    JobResult::Exported(format!(
                        "Exported {} ({unit:?}, source frame, orientation not applied) · SHA-256 {}",
                        path.display(),
                        output.sha256
                    ))
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(result);
            repaint.request_repaint();
        });
        self.pending = Some(Pending {
            receiver: rx,
            cancel: None,
            label: "export",
        });
    }

    pub(super) fn body_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.topology_model_controls(ui, ctx);
        let Some(model) = &self.model else {
            return;
        };
        let applied = model.base.bodies.clone();
        let reports = model.base.body_reports.clone();
        let source_bounds = model.report.bounds_mm;
        ui.scope(|ui| {
            let draft = &mut self.bodies.draft;
            ui.horizontal(|ui| {
                ui.label("Operation");
                egui::ComboBox::from_id_salt("body-operation")
                    .selected_text(match draft.operation {
                        BodyOperation::Add => "+ Add body",
                        BodyOperation::Subtract => "− Cut body",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut draft.operation, BodyOperation::Add, "+ Add body");
                        ui.selectable_value(
                            &mut draft.operation,
                            BodyOperation::Subtract,
                            "− Cut body",
                        );
                    });
            });
            ui.horizontal(|ui| {
                ui.label("Shape");
                egui::ComboBox::from_id_salt("body-shape")
                    .selected_text(draft.kind.label())
                    .show_ui(ui, |ui| {
                        for kind in ShapeKind::ALL {
                            ui.selectable_value(&mut draft.kind, kind, kind.label());
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.label("Name");
                ui.add(
                    egui::TextEdit::singleline(&mut draft.name)
                        .char_limit(128)
                        .desired_width(160.),
                );
            });
            shape_fields(ui, &mut self.bodies.draft);
            let draft = &mut self.bodies.draft;
            ui.horizontal_wrapped(|ui| {
                let centre: [f64; 3] =
                    std::array::from_fn(|i| (source_bounds.min[i] + source_bounds.max[i]) / 2.);
                if ui.button("Centre on model").clicked() {
                    draft.center_mm = centre;
                }
                if ui
                    .button("Sit on top")
                    .on_hover_text("Rest the body's centre height on the model's top, half above")
                    .clicked()
                {
                    draft.center_mm = [centre[0], centre[1], source_bounds.max[2]];
                }
            });
            if let Err(error) = draft.feature().validate() {
                ui.colored_label(Color32::from_rgb(255, 175, 100), error.0);
            }
            let feature = draft.feature();
            ui.horizontal_wrapped(|ui| {
                let valid = feature.validate().is_ok();
                match self.bodies.editing {
                    Some(index) => {
                        if ui
                            .add_enabled(valid, egui::Button::new(format!("Update #{}", index + 1)))
                            .clicked()
                        {
                            if let Some(slot) = self.bodies.list.get_mut(index) {
                                *slot = feature.clone();
                            }
                            self.bodies.editing = None;
                        }
                        if ui.button("Cancel edit").clicked() {
                            self.bodies.editing = None;
                        }
                    }
                    None => {
                        let room = self.bodies.list.len() < MAX_BODY_FEATURES;
                        if ui
                            .add_enabled(valid && room, egui::Button::new("Add to list"))
                            .clicked()
                        {
                            self.bodies.list.push(feature.clone());
                            self.bodies.draft.name = format!("Body {}", self.bodies.list.len() + 1);
                        }
                    }
                }
                ui.checkbox(&mut self.bodies.hide_preview, "Hide preview");
            });
            self.body_list(ui);
            self.body_apply_row(ui, ctx, &applied, &reports);
        });
    }

    fn body_list(&mut self, ui: &mut egui::Ui) {
        let mut remove = None;
        let mut edit = None;
        for (index, feature) in self.bodies.list.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.small(format!("#{} {}", index + 1, describe(feature)));
                if ui.small_button("Edit").clicked() {
                    edit = Some(index);
                }
                if ui.small_button("Remove").clicked() {
                    remove = Some(index);
                }
            });
        }
        if let Some(index) = edit {
            let feature = self.bodies.list[index].clone();
            self.bodies.draft.load(&feature);
            self.bodies.editing = Some(index);
        }
        if let Some(index) = remove {
            self.bodies.list.remove(index);
            self.bodies.editing = None;
        }
    }

    fn body_apply_row(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        applied: &[BodyFeature],
        reports: &[dpo_mesh::bodies::FeatureReport],
    ) {
        let check = self.body_check();
        for message in &check.messages {
            ui.colored_label(Color32::from_rgb(255, 150, 135), message);
        }
        if !check.messages.is_empty() {
            super::tool_rail::note(ui, "Bodies change exterior geometry, so an editable region must cover them (cuts: where they meet the model). Locked regions are changed in 4 Structural analysis → Region permissions.");
            ui.horizontal_wrapped(|ui| {
                if let Some(bounds) = check.uncovered {
                    if ui
                        .button("Add editable region for these bodies")
                        .on_hover_text("Adds a fully editable region box around the uncovered bodies; overlapping locked regions still apply")
                        .clicked()
                    {
                        if let Some(model) = &mut self.model {
                            match self.regions.add_editable(&mut model.project, bounds) {
                                Ok(_) => self.status = "Editable region added for the bodies · undo in Region permissions".into(),
                                Err(error) => self.error = Some(error),
                            }
                        }
                    }
                }
                if ui.button("Open region permissions").clicked() {
                    self.set_panel(Panel::Structure);
                }
            });
        }
        let denials = check.messages;
        let unapplied = self.bodies.list != applied;
        let locked = self.orientation_locked();
        let mut request = None;
        ui.horizontal_wrapped(|ui| {
            let ready = unapplied
                && locked.is_none()
                && (denials.is_empty() || self.bodies.list.is_empty());
            let label = if self.bodies.list.is_empty() {
                "Remove all bodies"
            } else {
                "Apply bodies"
            };
            if ui.add_enabled(ready, egui::Button::new(label)).clicked() {
                request = Some(self.bodies.list.clone());
            }
            if ui
                .add_enabled(
                    !applied.is_empty() && self.pending.is_none(),
                    egui::Button::new("Export 3MF…"),
                )
                .on_hover_text(
                    "Write the model with its bodies as a new 3MF in the source file's unit",
                )
                .clicked()
            {
                self.open_file_dialog(Purpose::Export3mf);
            }
        });
        if let Some(reason) = locked {
            ui.colored_label(Color32::from_rgb(255, 175, 100), reason);
        } else if unapplied {
            ui.small("The list differs from the applied bodies.");
        }
        for report in reports {
            let what = if report.new_object {
                "stands alone as a new object".to_owned()
            } else if report.changed_objects.is_empty() {
                "touched no object".to_owned()
            } else {
                format!("changed {}", report.changed_objects.join(", "))
            };
            let nudge = if report.nudge_mm > 0. {
                format!(
                    " · moved {:.3} µm to resolve an exact contact",
                    report.nudge_mm * 1000.
                )
            } else {
                String::new()
            };
            ui.small(format!("{}: {what}{nudge}", report.name));
        }
        if !applied.is_empty() {
            super::tool_rail::note(ui, "Bodies are kept for this session; export a 3MF to keep the result. Face selections and load overlays pause while bodies are applied.");
        }
        if let Some(bodies) = request {
            self.start_bodies(bodies, ctx);
        }
    }
}
