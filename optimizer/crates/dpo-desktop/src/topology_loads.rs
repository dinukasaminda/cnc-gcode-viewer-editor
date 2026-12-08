//! Weighted load selection, captured inputs and result presentation.
use super::super::tool_rail;
use super::super::Viewer;
use super::Ready;
use dpo_core::LoadCase;
use dpo_topology::load_study::{Mode, Weight};
use eframe::egui::{self, Color32};

impl Viewer {
    pub(super) fn capture_topology_cases(&self) -> Result<Vec<(LoadCase, f64)>, String> {
        self.topology
            .loads
            .resolve(&self.loads.cases, self.loads.selected)
            .map(|cases| {
                cases
                    .into_iter()
                    .map(|c| (c.case.clone(), c.weight))
                    .collect()
            })
            .map_err(|e| e.to_string())
    }

    pub(in crate::app) fn topology_loads_current(&self, result: &Ready) -> bool {
        self.topology.loads == result.load_selection
            && self
                .topology
                .loads
                .resolve(&self.loads.cases, self.loads.selected)
                .is_ok_and(|cases| {
                    cases.len() == result.cases.len()
                        && cases
                            .iter()
                            .zip(&result.cases)
                            .all(|(a, (b, weight))| a.case == b && a.weight == *weight)
                })
    }

    pub(super) fn topology_load_controls(&mut self, ui: &mut egui::Ui) {
        let selection = &mut self.topology.loads;
        ui.horizontal_wrapped(|ui| {
            ui.label("Load combination");
            egui::ComboBox::from_id_salt("topology-load-mode")
                .selected_text(match selection.mode {
                    Mode::Selected => "Selected load case",
                    Mode::Weighted => "Weighted load cases",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut selection.mode, Mode::Selected, "Selected load case");
                    ui.selectable_value(&mut selection.mode, Mode::Weighted, "Weighted load cases");
                });
        });
        if selection.mode == Mode::Selected {
            if let Some(case) = self.loads.cases.get(self.loads.selected) {
                ui.label(format!("Supports and loads: load case '{}'", case.name));
            } else {
                ui.colored_label(
                    Color32::from_rgb(255, 175, 100),
                    "Define a load case first (Loads tool): fixed faces and loads on saved face sets.",
                );
            }
        } else {
            let mut remove = None;
            for (i, entry) in selection.weights.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(&entry.case_name);
                        ui.label("Weight");
                        ui.add(
                            egui::DragValue::new(&mut entry.weight)
                                .range(0.001..=1000.)
                                .speed(0.1),
                        );
                        if ui.small_button("Remove case").clicked() {
                            remove = Some(i);
                        }
                    });
                    if !self.loads.cases.iter().any(|c| c.name == entry.case_name) {
                        ui.colored_label(
                            Color32::from_rgb(255, 175, 100),
                            "Case missing or renamed — remove and add it again.",
                        );
                    }
                });
            }
            if let Some(i) = remove {
                selection.weights.remove(i);
            }
            egui::ComboBox::from_id_salt("topology-add-case")
                .selected_text("Add load case…")
                .show_ui(ui, |ui| {
                    for case in &self.loads.cases {
                        if !selection.weights.iter().any(|w| w.case_name == case.name)
                            && ui.selectable_label(false, &case.name).clicked()
                        {
                            selection.weights.push(Weight {
                                case_name: case.name.clone(),
                                weight: 1.,
                            });
                        }
                    }
                });
            tool_rail::note(ui, "Weights are normalized relative importance, not force multipliers. Each case is solved separately with its own supports. All included load/support faces keep solid skins. Larger force magnitudes can dominate compliance. Estimates are not strength or safety factors.");
        }
        if let Err(message) = selection.resolve(&self.loads.cases, self.loads.selected) {
            tool_rail::note(ui, &message.to_string());
        }
    }
}
