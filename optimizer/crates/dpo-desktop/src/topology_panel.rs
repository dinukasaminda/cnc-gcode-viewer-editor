//! Structural Analysis → Topology optimization and generative variants.
//!
//! The problem is constructed from the selected load case (supports and
//! loads), a design space, keep-solid / keep-empty regions, a material baseline
//! and targets, then optimized by `dpo_topology` on a cancellable worker. The
//! source model is never changed; results are viewed beside it and exported.
use super::{JobResult, Panel, Pending, Viewer};
use crate::file_dialog::Purpose;
use crate::prop_renderer::{PropDraw, PropVertex};
use crate::scene::Scene;
use crate::shape_editor::{describe, mesh_vertices, shape_fields, BodyDraft, ShapeKind};
use dpo_core::{BodyOperation, LoadCase};
use dpo_topology::load_study::{Selection, WeightedCase};
use dpo_topology::projection::Method;
use dpo_topology::{DesignSpace, Outcome, Progress, Region, RegionRole, Settings};
use eframe::egui::{self, Color32};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};

const RESULT_COLOR: [f32; 3] = [0.95, 0.55, 0.15];

#[path = "topology_loads.rs"]
mod load_ui;
#[path = "topology_overhang.rs"]
mod overhang_ui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sweep {
    Single,
    /// Target fraction and 10 % either side (generative variants).
    Three,
}

pub(super) struct Variant {
    pub fraction: f64,
    pub outcome: Arc<Outcome>,
    pub surface: Option<Arc<dpo_topology::extraction::Surface>>,
}

impl Variant {
    pub fn mesh(&self) -> &dpo_mesh::Mesh {
        self.surface
            .as_ref()
            .map_or(&self.outcome.mesh, |s| &s.mesh)
    }
}

/// A finished run and exactly what it used.
pub(super) struct Ready {
    pub source_sha256: String,
    pub face_sets: Vec<dpo_core::FaceSet>,
    pub cases: Vec<(LoadCase, f64)>,
    pub load_selection: Selection,
    pub settings: Settings,
    pub regions: Vec<Region>,
    pub variants: Vec<Variant>,
}

pub(super) struct TopologyState {
    pub settings: Settings,
    pub loads: Selection,
    /// Margin kept when switching between design spaces.
    pub margin_mm: f64,
    pub sweep: Sweep,
    pub regions: Vec<Region>,
    pub draft: BodyDraft,
    pub draft_role: RegionRole,
    pub result: Option<Ready>,
    pub selected: usize,
    pub show_result: bool,
    pub hide_model: bool,
    progress: Arc<Mutex<Option<(usize, usize, Progress)>>>,
    ghost: Option<(String, usize, Arc<Vec<PropVertex>>)>,
}

impl Default for TopologyState {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            loads: Selection::default(),
            margin_mm: 5.,
            sweep: Sweep::Single,
            regions: Vec::new(),
            draft: BodyDraft {
                name: "Keep 1".into(),
                ..BodyDraft::default()
            },
            draft_role: RegionRole::KeepEmpty,
            result: None,
            selected: 0,
            show_result: true,
            hide_model: false,
            progress: Arc::new(Mutex::new(None)),
            ghost: None,
        }
    }
}

fn fractions(target: f64, sweep: Sweep) -> Vec<f64> {
    let mut list = match sweep {
        Sweep::Single => vec![target],
        Sweep::Three => vec![target - 0.1, target, target + 0.1],
    };
    for value in &mut list {
        *value = (value.clamp(0.05, 0.95) * 100.).round() / 100.;
    }
    list.dedup();
    list
}

impl Viewer {
    fn topology_shown(&self) -> bool {
        self.panel == Some(Panel::Structure)
            && self.topology.show_result
            && self.topology.result.is_some()
    }

    /// Whether the model is hidden so the topology result can be seen alone.
    pub(super) fn topology_hides_model(&self) -> bool {
        self.topology_shown() && self.topology.hide_model
    }

    pub(super) fn selected_variant(&self) -> Option<&Variant> {
        let result = self.topology.result.as_ref()?;
        result.variants.get(self.topology.selected)
    }

    /// Rebuilds the shown result's preview vertices when it or the base changed.
    pub(super) fn topology_tick(&mut self) {
        if !self.topology_shown() {
            return;
        }
        let (Some(model), Some(variant)) = (&self.model, self.selected_variant()) else {
            return;
        };
        let key = model.base.geometry_sha256.clone();
        let id = variant
            .surface
            .as_ref()
            .map_or(Arc::as_ptr(&variant.outcome) as usize, |s| {
                Arc::as_ptr(s) as usize
            });
        if self
            .topology
            .ghost
            .as_ref()
            .is_some_and(|(k, i, _)| *k == key && *i == id)
        {
            return;
        }
        let vertices = Arc::new(mesh_vertices(variant.mesh(), &model.base));
        self.topology.ghost = Some((key, id, vertices));
    }

    pub(super) fn topology_draws(&self, scene: &Scene) -> Vec<PropDraw> {
        let (Some(model), Some(variant), true) =
            (&self.model, self.selected_variant(), self.topology_shown())
        else {
            return Vec::new();
        };
        let Some((key, id, vertices)) = &self.topology.ghost else {
            return Vec::new();
        };
        if *key != model.base.geometry_sha256
            || *id
                != variant
                    .surface
                    .as_ref()
                    .map_or(Arc::as_ptr(&variant.outcome) as usize, |s| {
                        Arc::as_ptr(s) as usize
                    })
        {
            return Vec::new();
        }
        let (s, c) = (scene.scale_mm, scene.center_mm);
        vec![PropDraw {
            vertices: vertices.clone(),
            rows: [
                [(1. / s) as f32, 0., 0., (-c[0] / s) as f32],
                [0., (1. / s) as f32, 0., (-c[1] / s) as f32],
                [0., 0., (1. / s) as f32, (-c[2] / s) as f32],
                [RESULT_COLOR[0], RESULT_COLOR[1], RESULT_COLOR[2], 0.],
            ],
            texture: None,
        }]
    }

    pub(super) fn start_topology(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let Some(model) = &self.model else {
            return;
        };
        let cases = match self.capture_topology_cases() {
            Ok(cases) => cases,
            Err(message) => {
                self.error = Some(message);
                return;
            }
        };
        let load_selection = self.topology.loads.clone();
        let (mesh, sets, source_sha256) = (
            model.mesh.clone(),
            model.project.face_sets.clone(),
            model.geometry_sha256.clone(),
        );
        let settings = self.topology.settings;
        let regions = self.topology.regions.clone();
        let list = fractions(settings.volume_fraction, self.topology.sweep);
        let progress = self.topology.progress.clone();
        *progress.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let (tx, rx) = mpsc::channel();
        let repaint = ctx.clone();
        self.error = None;
        self.status = "Optimizing topology · source unchanged".into();
        std::thread::spawn(move || {
            let count = list.len();
            let result = (|| {
                let mut variants = Vec::with_capacity(count);
                let weighted: Vec<_> = cases
                    .iter()
                    .map(|(case, weight)| WeightedCase {
                        case,
                        weight: *weight,
                    })
                    .collect();
                let primary = weighted
                    .first()
                    .ok_or("Choose at least one load case")?
                    .case;
                for (index, fraction) in list.into_iter().enumerate() {
                    let problem = dpo_topology::Problem {
                        mesh: &mesh,
                        face_sets: &sets,
                        load_case: primary,
                        regions: &regions,
                        settings: Settings {
                            volume_fraction: fraction,
                            ..settings
                        },
                    };
                    let outcome = dpo_topology::optimize_weighted(
                        &problem,
                        &weighted,
                        |p| {
                            *progress.lock().unwrap_or_else(|e| e.into_inner()) =
                                Some((index, count, p));
                            repaint.request_repaint();
                            true
                        },
                        &|| flag.load(Ordering::Relaxed),
                    )
                    .map_err(|e| e.to_string())?;
                    variants.push(Variant {
                        fraction,
                        outcome: Arc::new(outcome),
                        surface: None,
                    });
                }
                Ok(JobResult::Topology(Box::new(Ready {
                    source_sha256,
                    face_sets: sets,
                    cases,
                    load_selection,
                    settings,
                    regions,
                    variants,
                })))
            })();
            let _ = tx.send(result);
            repaint.request_repaint();
        });
        self.pending = Some(Pending {
            receiver: rx,
            cancel: Some(cancel),
            label: "topology",
        });
    }

    pub(super) fn accept_topology(&mut self, ready: Ready) {
        if self
            .model
            .as_ref()
            .is_none_or(|m| m.geometry_sha256 != ready.source_sha256)
        {
            self.status = "Topology result discarded: the model changed meanwhile".into();
            return;
        }
        let target = ready.settings.volume_fraction;
        self.topology.selected = ready
            .variants
            .iter()
            .position(|v| (v.fraction - target).abs() < 1e-9)
            .unwrap_or(0);
        self.status = format!(
            "Topology: {} variant(s) · linear-elastic voxel estimates · source unchanged",
            ready.variants.len()
        );
        self.topology.result = Some(ready);
        self.topology.show_result = true;
        self.topology.ghost = None;
    }

    /// Writes the shown variant as a new 3MF in the source frame and unit.
    pub(super) fn export_topology_3mf(&mut self, path: PathBuf, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let (Some(model), Some(result)) = (&self.model, &self.topology.result) else {
            return;
        };
        let Some(variant) = result.variants.get(self.topology.selected) else {
            return;
        };
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("3mf"))
        {
            self.error = Some("Choose a new .3mf file path".into());
            return;
        }
        let outcome = variant.outcome.clone();
        let surface = variant.surface.clone();
        let unit = model.source.input_units;
        let title = format!(
            "{} topology {:.0} %",
            model.source.original_name,
            variant.fraction * 100.
        );
        let repaint = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.status = "Exporting topology result…".into();
        std::thread::spawn(move || {
            let result = dpo_io::write_3mf_new(
                &path,
                surface.as_ref().map_or(&outcome.mesh, |s| &s.mesh),
                unit,
                &title,
            )
            .map(|output| {
                JobResult::Exported(format!(
                    "Exported {} ({unit:?}, source frame) · SHA-256 {}",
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

    pub(super) fn topology_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.model.is_none() {
            return;
        }
        ui.scope(|ui| {
                ui.small("Unverified linear-elastic estimates.");
                self.topology_load_controls(ui);
                if self.model.as_ref().is_some_and(|m| m.base.modified()) {
                    ui.small("Uses the original model; applied bodies are not included.");
                }
                self.topology_settings(ui);
                self.topology_regions(ui);
                ui.horizontal_wrapped(|ui| {
                    let ready = self.capture_topology_cases().is_ok() && self.pending.is_none();
                    if ui.add_enabled(ready, egui::Button::new("Optimize")).clicked() {
                        self.start_topology(ctx);
                    }
                    if self.pending.as_ref().is_some_and(|p| p.label == "topology") {
                        ui.spinner();
                        if let Some((index, count, p)) = *self.topology.progress.lock().unwrap_or_else(|e| e.into_inner()) {
                            ui.label(format!(
                                "Variant {}/{count} · iteration {} · compliance {:.4} N·mm · material {:.1} %",
                                index + 1, p.iteration, p.compliance_nmm, p.volume_fraction * 100.
                            ));
                            if p.projection_beta > 0. { ui.label(format!("Projection β {:.1}", p.projection_beta)); }
                        }
                    }
                });
                self.topology_results(ui);
                self.topology_surface_controls(ui, ctx);
            });
    }

    fn topology_settings(&mut self, ui: &mut egui::Ui) {
        let state = &mut self.topology;
        let block = matches!(state.settings.design_space, DesignSpace::BoundingBox { .. });
        let mut choice = block;
        ui.horizontal(|ui| {
            ui.label("Design space");
            egui::ComboBox::from_id_salt("topology-space")
                .selected_text(if block {
                    "Bounding box + margin"
                } else {
                    "Inside the model"
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut choice, false, "Inside the model");
                    ui.selectable_value(&mut choice, true, "Bounding box + margin");
                });
        });
        if choice {
            ui.horizontal(|ui| {
                ui.label("Margin");
                ui.add(
                    egui::DragValue::new(&mut state.margin_mm)
                        .speed(0.5)
                        .range(0.0..=1000.0)
                        .suffix(" mm"),
                );
            });
            state.settings.design_space = DesignSpace::BoundingBox {
                margin_mm: state.margin_mm,
            };
        } else {
            state.settings.design_space = DesignSpace::ModelSolid;
        }
        let s = &mut state.settings;
        egui::Grid::new("topology-targets")
            .num_columns(2)
            .spacing([10., 6.])
            .show(ui, |ui| {
                let mut percent = s.volume_fraction * 100.;
                ui.label("Keep");
                ui.add(
                    egui::DragValue::new(&mut percent)
                        .speed(0.5)
                        .range(5.0..=95.0)
                        .suffix(" % material"),
                );
                s.volume_fraction = percent / 100.;
                ui.end_row();
                ui.label("Voxel");
                ui.add(
                    egui::DragValue::new(&mut s.voxel_mm)
                        .speed(0.05)
                        .range(0.05..=100.0)
                        .suffix(" mm"),
                );
                ui.end_row();
                ui.label("Min member");
                ui.add(
                    egui::DragValue::new(&mut s.min_member_mm)
                        .speed(0.1)
                        .range(0.0..=1000.0)
                        .suffix(" mm"),
                );
                ui.end_row();
                ui.label("Iterations");
                ui.add(
                    egui::DragValue::new(&mut s.max_iterations)
                        .range(1..=dpo_topology::MAX_ITERATIONS),
                );
                ui.end_row();
            });
        ui.horizontal_wrapped(|ui| {
            ui.label("Density projection");
            egui::ComboBox::from_id_salt("topology-projection")
                .selected_text(match s.projection.method {
                    Method::Off => "Off (density filter only)",
                    Method::SmoothHeaviside => "Smooth Heaviside",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut s.projection.method,
                        Method::Off,
                        "Off (density filter only)",
                    );
                    ui.selectable_value(
                        &mut s.projection.method,
                        Method::SmoothHeaviside,
                        "Smooth Heaviside",
                    );
                });
        });
        if s.projection.method == Method::SmoothHeaviside {
            ui.horizontal_wrapped(|ui| {
                ui.label("Target sharpness β");
                ui.add(
                    egui::DragValue::new(&mut s.projection.sharpness)
                        .speed(0.25)
                        .range(1.0..=16.0),
                );
                ui.label("Threshold η");
                ui.add(
                    egui::DragValue::new(&mut s.projection.threshold)
                        .speed(0.01)
                        .range(0.1..=0.9),
                );
            });
            super::tool_rail::note(ui, "Gradually sharpens filtered densities toward solid or empty while constraining projected material. Short runs may stop before target sharpness; this does not enforce printability or an exact minimum feature size.");
        }
        overhang_ui::settings(ui, &mut s.overhang);
        ui.horizontal_wrapped(|ui| {
            ui.label("Material E");
            ui.add(egui::DragValue::new(&mut s.material.youngs_modulus_mpa).speed(10.).range(1.0..=1e7).suffix(" MPa"));
            ui.label("Poisson");
            ui.add(egui::DragValue::new(&mut s.material.poissons_ratio).speed(0.01).range(0.0..=0.45));
        })
        .response
        .on_hover_text("Default 3500 MPa / 0.35 is a typical PLA datasheet value; enter measured values when known.");
        ui.horizontal(|ui| {
            ui.label("Variants");
            egui::ComboBox::from_id_salt("topology-sweep")
                .selected_text(match state.sweep {
                    Sweep::Single => "Single result",
                    Sweep::Three => "Generative: target ±10 % material",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut state.sweep, Sweep::Single, "Single result");
                    ui.selectable_value(
                        &mut state.sweep,
                        Sweep::Three,
                        "Generative: target ±10 % material",
                    );
                });
        });
    }

    fn topology_regions(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(format!("Keep regions · {}", self.topology.regions.len()))
            .id_salt("topology-regions")
            .show(ui, |ui| {
                super::tool_rail::note(ui, "Faces in the load case always keep a solid skin. Add bodies that must stay solid (bosses) or empty (bolt access, mating parts).");
                let state = &mut self.topology;
                ui.horizontal(|ui| {
                    ui.label("Role");
                    egui::ComboBox::from_id_salt("topology-role")
                        .selected_text(match state.draft_role {
                            RegionRole::KeepSolid => "Keep solid",
                            RegionRole::KeepEmpty => "Keep empty",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut state.draft_role, RegionRole::KeepSolid, "Keep solid");
                            ui.selectable_value(&mut state.draft_role, RegionRole::KeepEmpty, "Keep empty");
                        });
                    ui.label("Shape");
                    egui::ComboBox::from_id_salt("topology-shape")
                        .selected_text(state.draft.kind.label())
                        .show_ui(ui, |ui| {
                            for kind in ShapeKind::ALL {
                                ui.selectable_value(&mut state.draft.kind, kind, kind.label());
                            }
                        });
                });
                shape_fields(ui, &mut state.draft);
                let mut body = state.draft.feature();
                body.operation = BodyOperation::Add;
                let valid = body.validate().is_ok() && state.regions.len() < dpo_topology::MAX_REGIONS;
                if ui.add_enabled(valid, egui::Button::new("Add keep region")).clicked() {
                    state.regions.push(Region { role: state.draft_role, body });
                    state.draft.name = format!("Keep {}", state.regions.len() + 1);
                }
                let mut remove = None;
                for (index, region) in state.regions.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        let role = match region.role {
                            RegionRole::KeepSolid => "solid",
                            RegionRole::KeepEmpty => "empty",
                        };
                        ui.small(format!("Keep {role}: {}", describe(&region.body)));
                        if ui.small_button("Remove").clicked() {
                            remove = Some(index);
                        }
                    });
                }
                if let Some(index) = remove {
                    state.regions.remove(index);
                }
            });
    }

    fn topology_results(&mut self, ui: &mut egui::Ui) {
        let Some(result) = &self.topology.result else {
            return;
        };
        let stale = !self.topology_loads_current(result)
            || result.settings != self.topology.settings
            || result.regions != self.topology.regions;
        let mut selected = self.topology.selected;
        for (index, variant) in result.variants.iter().enumerate() {
            let o = &variant.outcome;
            let label = format!(
                "{:.0} % material · compliance {:.4} N·mm · max displacement {:.4} mm · {:.0} mm³ · {} iterations{}",
                variant.fraction * 100.,
                o.compliance_nmm,
                o.max_displacement_mm,
                o.solid_volume_mm3,
                o.iterations,
                if o.converged { "" } else { " (iteration limit)" }
            );
            ui.radio_value(&mut selected, index, label);
            if result.load_selection.mode == dpo_topology::load_study::Mode::Weighted {
                ui.small("Combined compliance is a normalized weighted mean; displacement is the largest across cases.");
                for case in &o.load_cases {
                    ui.small(format!(
                        "{} · weight {:.1}% · compliance {:.4} N·mm · displacement {:.4} mm",
                        case.name,
                        case.normalized_weight * 100.,
                        case.compliance_nmm,
                        case.max_displacement_mm
                    ));
                }
            }
            if result.settings.projection.method == Method::SmoothHeaviside {
                ui.small(format!("Projection β {:.1} / {:.1} target · projected material {:.1}% · gray density score {:.3}",
                    o.projection_beta, result.settings.projection.sharpness, o.volume_fraction * 100., o.grayness))
                    .on_hover_text("Gray density score: 0 is solid/empty voxels; 1 is all design voxels at density 0.5. This is not a print or strength metric.");
            }
            if let Some(audit) = o.overhang_audit {
                overhang_ui::result(
                    ui,
                    audit,
                    result.settings.overhang.direction,
                    o.volume_fraction,
                );
            }
        }
        self.topology.selected = selected;
        if stale {
            ui.colored_label(
                Color32::from_rgb(255, 175, 100),
                "Inputs changed since this result; optimize again to update it.",
            );
        }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.topology.show_result, "Show result (orange)");
            ui.checkbox(&mut self.topology.hide_model, "Hide model");
            if ui
                .add_enabled(
                    self.pending.is_none(),
                    egui::Button::new("Export result 3MF…"),
                )
                .clicked()
            {
                self.open_file_dialog(Purpose::ExportTopology);
            }
        });
        super::tool_rail::note(ui, "Lower compliance is stiffer for this load case. Solver estimates belong to the voxel problem; extracted surfaces have not been re-solved or checked for overhangs. Stress limits remain pending. Slice and test before relying on a result.");
    }
}
