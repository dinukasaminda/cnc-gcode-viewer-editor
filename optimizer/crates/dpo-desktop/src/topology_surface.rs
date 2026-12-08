//! Transactional surface extraction and permission-checked topology Model bases.
use super::orientation_panel;
use super::{JobResult, Panel, Pending, Viewer};
use crate::loader::{Base, OrientTask, Replacement};
use dpo_core::{Bounds, Project};
use dpo_regions::OperationKind;
use dpo_topology::extraction::{self, Surface};
use dpo_topology::Outcome;
use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

pub(super) struct SurfaceReady {
    pub source: String,
    pub index: usize,
    pub outcome: Arc<Outcome>,
    pub surface: Arc<Surface>,
}

pub(super) struct ModelReady {
    project: Project,
    previous_frame: String,
    outcome: Option<Arc<Outcome>>,
    base: Base,
}

fn union(a: Bounds, b: Bounds) -> Bounds {
    Bounds {
        min: std::array::from_fn(|i| a.min[i].min(b.min[i])),
        max: std::array::from_fn(|i| a.max[i].max(b.max[i])),
    }
}

impl Viewer {
    fn topology_inputs_current(&self) -> bool {
        self.topology.result.as_ref().is_some_and(|r| {
            self.model.as_ref().is_some_and(|m| {
                m.geometry_sha256 == r.source_sha256 && m.project.face_sets == r.face_sets
            }) && self.topology_loads_current(r)
                && self.topology.settings == r.settings
                && self.topology.regions == r.regions
        })
    }

    pub(super) fn topology_surface_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(variant) = self.selected_variant() else {
            return;
        };
        if let Some(surface) = &variant.surface {
            ui.label(format!(
                "Extracted surface: {} triangles · {:.1} mm³ · {:+.1}% versus voxels",
                surface.mesh.triangles.len(),
                surface.volume_mm3,
                surface.relative_volume_change * 100.
            ));
            super::tool_rail::note(ui, "Closed, manifold density surface. Rounded support/keep boundaries and mechanical performance require independent checks.");
        } else {
            super::tool_rail::note(ui, "Voxel boundary shown. Extract a smoother density surface before using it as Model geometry.");
        }
        let has_surface = variant.surface.is_some();
        let current = self.topology_inputs_current();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.pending.is_none() && current,
                    egui::Button::new("Extract smooth surface"),
                )
                .clicked()
            {
                self.start_topology_surface(ctx);
            }
            if ui
                .add_enabled(
                    self.pending.is_none() && current && has_surface,
                    egui::Button::new("Use as Model geometry"),
                )
                .clicked()
            {
                self.use_topology_model(ctx);
            }
        });
        super::tool_rail::note(ui, "Model use requires exterior-edit permission over the complete old and new bounds. Source annotations remain attached to the imported model. Save a project copy to retain the geometry and settings.");
    }

    pub(super) fn start_topology_surface(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() || !self.topology_inputs_current() {
            return;
        }
        let Some(variant) = self.selected_variant() else {
            return;
        };
        let outcome = variant.outcome.clone();
        let Some(model) = &self.model else {
            return;
        };
        let source = model.geometry_sha256.clone();
        let index = self.topology.selected;
        let (tx, rx) = mpsc::channel();
        let flag = Arc::new(AtomicBool::new(false));
        let cancel = flag.clone();
        let ctx = ctx.clone();
        self.error = None;
        std::thread::spawn(move || {
            let result = extraction::smooth_surface(&outcome.grid, &outcome.density, &|| {
                flag.load(Ordering::Relaxed)
            })
            .map(|surface| {
                JobResult::TopologySurface(Box::new(SurfaceReady {
                    source,
                    index,
                    outcome,
                    surface: Arc::new(surface),
                }))
            })
            .map_err(|e| e.to_string());
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.pending = Some(Pending {
            receiver: rx,
            cancel: Some(cancel),
            label: "surface extraction",
        });
    }

    pub(super) fn accept_topology_surface(&mut self, ready: SurfaceReady) {
        if self
            .model
            .as_ref()
            .is_none_or(|m| m.geometry_sha256 != ready.source)
            || !self.topology_inputs_current()
        {
            self.error = Some("Surface result became stale; previous geometry retained".into());
            return;
        }
        let Some(variant) = self
            .topology
            .result
            .as_mut()
            .and_then(|r| r.variants.get_mut(ready.index))
        else {
            return;
        };
        if !Arc::ptr_eq(&variant.outcome, &ready.outcome) {
            return;
        }
        variant.surface = Some(ready.surface);
        self.status =
            "Density surface extracted · mechanical estimates still refer to voxels".into();
    }

    pub(super) fn use_topology_model(&mut self, ctx: &egui::Context) {
        if !self.topology_inputs_current() {
            self.error =
                Some("Topology inputs changed; optimize again before using this result".into());
            return;
        }
        let Some(variant) = self.selected_variant() else {
            return;
        };
        let Some(surface) = &variant.surface else {
            self.error = Some("Extract a smooth surface first".into());
            return;
        };
        self.start_topology_model(Some((variant.outcome.clone(), surface.clone())), ctx);
    }

    fn start_topology_model(
        &mut self,
        result: Option<(Arc<Outcome>, Arc<Surface>)>,
        ctx: &egui::Context,
    ) {
        if let Some(reason) = self.orientation_locked() {
            self.error = Some(reason.into());
            return;
        }
        let Some(model) = &self.model else {
            return;
        };
        if !model.base.bodies.is_empty() || !self.bodies.list.is_empty() {
            self.error =
                Some("Remove applied and draft bodies before replacing the Model base".into());
            return;
        }
        if self.regions.draft_changed(&model.project) {
            self.error =
                Some("Apply or revert region drafts before replacing Model geometry".into());
            return;
        }
        let project = model.project.clone();
        let previous_frame = model.base.frame_sha256.clone();
        let old_bounds = model
            .base
            .replacement
            .as_ref()
            .map_or(model.report.bounds_mm, |r| {
                union(model.report.bounds_mm, r.bounds)
            });
        let model_task = OrientTask::with_replacement(model, None);
        let orientation = model.base.orientation;
        let ctx = ctx.clone();
        let flag = Arc::new(AtomicBool::new(false));
        let cancel = flag.clone();
        let (tx, rx) = mpsc::channel();
        self.error = None;
        std::thread::spawn(move || {
            let work = (|| {
                let (replacement, outcome) = if let Some((outcome, surface)) = result {
                    let report = dpo_mesh::inspect(&surface.mesh).map_err(|e| e.to_string())?;
                    let affected = union(old_bounds, report.bounds_mm);
                    let denials = dpo_regions::preflight(
                        &project.regions,
                        affected,
                        OperationKind::ExteriorGeometry,
                    )
                    .map_err(|e| e.to_string())?;
                    if !denials.is_empty() {
                        return Err(format!(
                            "Topology Model use blocked by region permissions: {}",
                            denials
                                .iter()
                                .map(|d| d.reason.as_str())
                                .collect::<Vec<_>>()
                                .join("; ")
                        ));
                    }
                    (
                        Some(Replacement {
                            mesh: Arc::new(surface.mesh.clone()),
                            bounds: report.bounds_mm,
                        }),
                        Some(outcome),
                    )
                } else {
                    (None, None)
                };
                let base = model_task.run_replacement(replacement, orientation, &flag)?;
                Ok(JobResult::TopologyModel(Box::new(ModelReady {
                    project,
                    previous_frame,
                    outcome,
                    base,
                })))
            })();
            let _ = tx.send(work);
            ctx.request_repaint();
        });
        self.pending = Some(Pending {
            receiver: rx,
            cancel: Some(cancel),
            label: "topology Model geometry",
        });
    }

    pub(super) fn accept_topology_model(&mut self, ready: ModelReady) {
        let matches = self.model.as_ref().is_some_and(|m| {
            m.project == ready.project
                && m.base.frame_sha256 == ready.previous_frame
                && !self.regions.draft_changed(&m.project)
        });
        let current_result = ready.outcome.as_ref().is_none_or(|outcome| {
            self.topology_inputs_current()
                && self
                    .selected_variant()
                    .is_some_and(|v| Arc::ptr_eq(&v.outcome, outcome))
        });
        if !matches
            || !current_result
            || self.orientation_locked().is_some()
            || !self.bodies.list.is_empty()
        {
            self.error = Some("Model geometry result became stale; previous base retained".into());
            return;
        }
        let Some(model) = &self.model else {
            return;
        };
        let source_sha256 = model.geometry_sha256.clone();
        let applied = ready.base.replacement.is_some();
        self.accept_orientation(orientation_panel::Ready {
            source_sha256,
            base: ready.base,
        });
        self.stack = super::stack_panel::State::default();
        self.selected = None;
        self.face_selection = crate::selection::Selection::new();
        self.topology.show_result = false;
        self.set_panel(Panel::Model);
        self.status = if applied {
            "Topology geometry is the Model base · imported source preserved · save a project copy to retain it"
        } else {
            "Imported geometry restored · source annotations available"
        }
        .into();
    }

    pub(super) fn topology_model_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self
            .model
            .as_ref()
            .is_none_or(|m| m.base.replacement.is_none())
        {
            return;
        }
        ui.strong("Topology geometry applied");
        super::tool_rail::note(ui, "Later stages use the extracted surface. Source bytes and annotations are preserved; save a project copy to retain this generated base.");
        if ui
            .add_enabled(
                self.orientation_locked().is_none(),
                egui::Button::new("Restore imported geometry"),
            )
            .clicked()
        {
            self.start_topology_model(None, ctx);
        }
    }
}
