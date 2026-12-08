use super::manual_settings;
use super::{JobResult, Panel, Pending, Viewer};
use dpo_core::PrinterProfile;
use dpo_optimize::manual::{self, InfillPattern, Parameters, Request, Slicer};
use eframe::egui::{self, Color32};
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};

pub(super) struct State {
    pub request: Request,
    pub confirmed: bool,
    material_input: manual_settings::MaterialInput,
    pub plan: Option<Arc<manual::Plan>>,
    pub chosen: usize,
    pub out: String,
    pub results: super::manual_results::State,
    pub restore: super::manual_restore::State,
}

impl Default for State {
    fn default() -> Self {
        Self {
            request: Request {
                printer: printer(false),
                slicer: Slicer::BambuStudio,
                material: "PLA".into(),
                baseline: Parameters {
                    layer_height_mm: 0.2,
                    wall_loops: 2,
                    top_shell_layers: 5,
                    bottom_shell_layers: 3,
                    infill_percent: 15,
                    infill_pattern: InfillPattern::Grid,
                    enable_support: false,
                },
                trial_infill_percent: 10,
                trial_layer_height_mm: 0.24,
            },
            confirmed: false,
            material_input: manual_settings::MaterialInput::default(),
            plan: None,
            chosen: 0,
            out: String::new(),
            results: super::manual_results::State::default(),
            restore: super::manual_restore::State::default(),
        }
    }
}

pub(super) fn printer(creality: bool) -> PrinterProfile {
    PrinterProfile {
        schema_version: 1,
        name: if creality {
            "Creality Ender-3 V3 Plus"
        } else {
            "Bambu Lab A1 mini"
        }
        .into(),
        revision: "manual-1".into(),
        build_envelope_mm: if creality {
            [300., 300., 330.]
        } else {
            [180.; 3]
        },
        nozzle_diameter_mm: 0.4,
        layer_height_range_mm: [0.1, 0.3],
    }
}

impl State {
    pub fn reset_material_input(&mut self) {
        self.material_input = manual_settings::MaterialInput::default();
    }
}

impl Viewer {
    pub(super) fn manual_plan_current(&self) -> bool {
        self.manual.confirmed
            && self.manual.plan.as_ref().is_some_and(|plan| {
                plan.request == self.manual.request
                    && self.model.as_ref().is_some_and(|model| {
                        plan.source_geometry_sha256 == model.base.geometry_sha256
                            && model.matches_engine_project(&plan.input_project)
                            && !self.regions.draft_changed(&model.project)
                    })
            })
    }

    pub(super) fn manual_parameter_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.manual_restore_controls(ui, ctx);
        let blocked_records = self.manual.results.has_records() && !self.manual_plan_current();
        if blocked_records {
            ui.label("Recorded results belong to the previous plan. Restore its settings to export, or explicitly clear results before regenerating.");
            if ui
                .add_enabled(
                    self.pending.is_none(),
                    egui::Button::new("Clear recorded slicer results"),
                )
                .clicked()
            {
                let count = self.manual.results.records.len();
                self.manual.results.reset(count);
            }
        }
        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            let before = self.manual.request.clone();
            let request = &mut self.manual.request;
            manual_settings::target_and_material(
                ui, request, &mut self.manual.material_input,
                &mut self.optimizer.options.build_envelope_mm,
            );
            ui.collapsing("Nozzle and declared layer limits", |ui| {
                super::tool_rail::note(ui, "Verify these limits for the installed nozzle and selected material; these are not manufacturer-qualified process presets.");
                egui::Grid::new("manual-nozzle").num_columns(2).show(ui, |ui| {
                    ui.label("Nozzle diameter (mm)"); ui.add(egui::DragValue::new(&mut request.printer.nozzle_diameter_mm).range(0.05..=5.).speed(0.05)); ui.end_row();
                    ui.label("Minimum layer (mm)"); ui.add(egui::DragValue::new(&mut request.printer.layer_height_range_mm[0]).range(0.001..=5.).speed(0.01)); ui.end_row();
                    ui.label("Maximum layer (mm)"); ui.add(egui::DragValue::new(&mut request.printer.layer_height_range_mm[1]).range(0.001..=5.).speed(0.01)); ui.end_row();
                });
            });
            ui.collapsing("Baseline settings", |ui| {
                egui::Grid::new("manual-baseline").num_columns(2).show(ui, |ui| {
                    ui.label("Layer height (mm)"); ui.add(egui::DragValue::new(&mut request.baseline.layer_height_mm).range(0.001..=5.).speed(0.01)); ui.end_row();
                    for (label, value) in [("Wall loops", &mut request.baseline.wall_loops), ("Top shell layers", &mut request.baseline.top_shell_layers), ("Bottom shell layers", &mut request.baseline.bottom_shell_layers)] {
                        ui.label(label); ui.add(egui::DragValue::new(value).range(1..=100)); ui.end_row();
                    }
                    ui.label("Infill (%)"); ui.add(egui::DragValue::new(&mut request.baseline.infill_percent).range(0..=100)); ui.end_row();
                });
                ui.label("Infill pattern");
                egui::ComboBox::from_id_salt("manual-infill")
                    .width(ui.available_width())
                    .selected_text(request.baseline.infill_pattern.label())
                    .show_ui(ui, |ui| {
                        for pattern in [InfillPattern::Grid, InfillPattern::Gyroid] {
                            ui.selectable_value(&mut request.baseline.infill_pattern, pattern, pattern.label());
                        }
                    });
                ui.checkbox(&mut request.baseline.enable_support, "Enable support");
                super::tool_rail::note(ui, "Keep the selected filament preset's temperature, speed, cooling and other settings. Support type and placement stay as configured in your slicer.");
            });
            ui.collapsing("Optional parameter trials", |ui| {
                super::tool_rail::note(ui, "Only infill density and layer height vary. Trials are not ranked and may reduce strength or surface quality. Locked regions prevent whole-model trials.");
                ui.horizontal(|ui| { ui.label("Trial infill (%)"); ui.add(egui::DragValue::new(&mut request.trial_infill_percent).range(0..=100)); });
                ui.horizontal(|ui| { ui.label("Trial layer (mm)"); ui.add(egui::DragValue::new(&mut request.trial_layer_height_mm).range(0.001..=5.).speed(0.01)); });
            });
            if before != *request { self.manual.confirmed = false; }
            ui.checkbox(&mut self.manual.confirmed, "I entered my current slicer settings");
            let valid = match request.validate() { Ok(()) => true, Err(e) => { ui.colored_label(Color32::from_rgb(255,175,100), e.to_string()); false } };
            let draft = self.model.as_ref().is_some_and(|model| self.regions.draft_changed(&model.project));
            if draft { ui.label("Apply or revert the region draft before generating a list."); }
            if self.preview.is_some() { ui.label("Show the original model to generate its parameter list."); }
            if ui.add_enabled(valid && !blocked_records && self.manual.confirmed && self.model.is_some() && !draft && self.preview.is_none(), egui::Button::new("Generate parameter list")).clicked() { self.generate_manual_plan(ctx); }
        });
        if let Some(plan) = &self.manual.plan {
            if !self.manual_plan_current() {
                ui.colored_label(
                    Color32::from_rgb(255, 175, 100),
                    "Settings or source changed. Regenerate the parameter list before export.",
                );
                return;
            }
            if !plan.policy_denials.is_empty() {
                ui.label("Only baseline available: region permissions block whole-model trials.");
                ui.collapsing("Blocked trial details", |ui| {
                    for denial in &plan.policy_denials {
                        ui.label(format!(
                            "{}: {}",
                            denial.region_id.as_deref().unwrap_or("Uncovered space"),
                            denial.reason
                        ));
                    }
                });
                if ui.button("Review process permissions").clicked() {
                    self.set_panel(Panel::Structure);
                    return;
                }
            }
            if !plan.fits_envelope_after_translation {
                ui.label("Original dimensions exceed this printer envelope; review orientation and fit in your slicer.");
            }
            ui.separator();
            ui.label("Parameter trial");
            egui::ComboBox::from_id_salt("manual-trial")
                .width(ui.available_width())
                .selected_text(
                    plan.trials
                        .get(self.manual.chosen)
                        .map_or("Choose a trial", |trial| &trial.name),
                )
                .show_ui(ui, |ui| {
                    for (index, trial) in plan.trials.iter().enumerate() {
                        ui.selectable_value(&mut self.manual.chosen, index, &trial.name);
                    }
                });
            if let Some(trial) = plan.trials.get(self.manual.chosen) {
                ui.label(format!(
                    "Layer {} mm · {} walls · {}% {} infill",
                    trial.parameters.layer_height_mm,
                    trial.parameters.wall_loops,
                    trial.parameters.infill_percent,
                    trial.parameters.infill_pattern.label()
                ));
                ui.label(format!(
                    "Top / bottom layers: {} / {} · Support: {}",
                    trial.parameters.top_shell_layers,
                    trial.parameters.bottom_shell_layers,
                    trial.parameters.enable_support
                ));
            }
            super::tool_rail::note(ui, "Copy or save the full list in Export. Record your slicer estimates below; structural strength is not validated.");
            self.reported_result_controls(ui);
        }
    }

    fn generate_manual_plan(&mut self, ctx: &egui::Context) {
        if self.pending.is_some()
            || !self.manual.confirmed
            || self.preview.is_some()
            || (self.manual.results.has_records() && !self.manual_plan_current())
        {
            return;
        }
        let Some(model) = &self.model else {
            return;
        };
        if self.regions.draft_changed(&model.project) {
            return;
        }
        let (project, mesh, request) = (
            match model.engine_project() {
                Ok(project) => project,
                Err(error) => {
                    self.error = Some(error);
                    return;
                }
            },
            model.base.mesh.clone(),
            self.manual.request.clone(),
        );
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        self.error = None;
        std::thread::spawn(move || {
            let result = manual::generate(&project, &mesh, request)
                .map(|plan| JobResult::ManualPlan(Arc::new(plan)))
                .map_err(|e| e.to_string());
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.pending = Some(Pending {
            receiver: rx,
            cancel: Some(Arc::new(AtomicBool::new(false))),
            label: "manual parameter list",
        });
    }
}
