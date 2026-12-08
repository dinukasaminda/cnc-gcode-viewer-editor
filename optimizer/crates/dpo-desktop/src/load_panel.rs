//! Structural Analysis: load cases on saved face sets with rigid-body reactions.
//!
//! Each saved face set takes one role per case: not used, fixed support, or a
//! hanging mass, force or pressure. Values typed for each load kind are kept
//! when switching kinds. Results are exact rigid-body totals from
//! `dpo_mesh::loads`; no stress, deflection or safety factor is computed.
use super::Viewer;
use crate::renderer::{FaceOverlay, OverlayKind};
use dpo_core::{FaceSet, Load, LoadCase, LoadKind, MAX_LOAD_CASES};
use dpo_mesh::loads::Resultants;
use eframe::egui::{self, Color32};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Unused,
    Fixed,
    Mass,
    Force,
    Pressure,
}

impl Role {
    const ALL: [Self; 5] = [
        Self::Unused,
        Self::Fixed,
        Self::Mass,
        Self::Force,
        Self::Pressure,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Unused => "Not used",
            Self::Fixed => "Fixed support",
            Self::Mass => "Hanging mass (kg)",
            Self::Force => "Force (N)",
            Self::Pressure => "Pressure (kPa)",
        }
    }
}

/// Last values entered per load kind for one face set.
#[derive(Clone, Copy)]
struct Drafts {
    kilograms: f64,
    newtons: [f64; 3],
    kilopascals: f64,
}

impl Default for Drafts {
    fn default() -> Self {
        Self {
            kilograms: 1.,
            newtons: [0., 0., -10.],
            kilopascals: 10.,
        }
    }
}

const GRAVITY_CHOICES: [(&str, [f64; 3]); 6] = [
    ("−Z (down in the source file)", [0., 0., -1.]),
    ("+Z", [0., 0., 1.]),
    ("−Y", [0., -1., 0.]),
    ("+Y", [0., 1., 0.]),
    ("−X", [-1., 0., 0.]),
    ("+X", [1., 0., 0.]),
];

struct Cached {
    case: LoadCase,
    face_sets: Vec<FaceSet>,
    geometry_sha256: String,
    result: Result<Resultants, String>,
    overlay: Arc<Vec<f32>>,
}

pub(super) struct LoadsState {
    pub cases: Vec<LoadCase>,
    pub selected: usize,
    pub new_name: String,
    pub show_overlay: bool,
    drafts: HashMap<String, Drafts>,
    custom_gravity: [f64; 3],
    cache: Option<Cached>,
}

impl Default for LoadsState {
    fn default() -> Self {
        Self {
            cases: Vec::new(),
            selected: 0,
            new_name: String::new(),
            show_overlay: true,
            drafts: HashMap::new(),
            custom_gravity: [0., 0., -1.],
            cache: None,
        }
    }
}

fn role(case: &LoadCase, name: &str) -> Role {
    if case.fixed.iter().any(|f| f == name) {
        return Role::Fixed;
    }
    match case.loads.iter().find(|l| l.face_set == name) {
        Some(load) => match load.applied {
            LoadKind::Mass { .. } => Role::Mass,
            LoadKind::Force { .. } => Role::Force,
            LoadKind::Pressure { .. } => Role::Pressure,
        },
        None => Role::Unused,
    }
}

/// Puts `name` in `role`, using `drafts` for load values.
fn assign(case: &mut LoadCase, name: &str, role: Role, drafts: Drafts) {
    case.fixed.retain(|f| f != name);
    let position = case.loads.iter().position(|l| l.face_set == name);
    let applied = match role {
        Role::Unused => None,
        Role::Fixed => {
            case.fixed.push(name.to_owned());
            None
        }
        Role::Mass => Some(LoadKind::Mass {
            kilograms: drafts.kilograms,
        }),
        Role::Force => Some(LoadKind::Force {
            newtons: drafts.newtons,
        }),
        Role::Pressure => Some(LoadKind::Pressure {
            kilopascals: drafts.kilopascals,
        }),
    };
    match (position, applied) {
        (Some(index), Some(applied)) => case.loads[index].applied = applied,
        (None, Some(applied)) => case.loads.push(Load {
            face_set: name.to_owned(),
            applied,
        }),
        (Some(index), None) => {
            case.loads.remove(index);
        }
        (None, None) => {}
    }
}

/// Formats a vector, printing values that round to zero without a minus sign.
fn vector(v: [f64; 3], digits: usize) -> String {
    let half_step = 0.5 * 10f64.powi(-(digits as i32));
    let [x, y, z] = v.map(|x| if x.abs() < half_step { 0. } else { x });
    format!("({x:.digits$}, {y:.digits$}, {z:.digits$})")
}

fn magnitude(v: [f64; 3]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

impl Viewer {
    /// Recomputes resultants and the overlay when the case, face sets or model change.
    fn refresh_loads(&mut self) {
        let (Some(model), Some(case)) = (&self.model, self.loads.cases.get(self.loads.selected))
        else {
            self.loads.cache = None;
            return;
        };
        let current = self.loads.cache.as_ref().is_some_and(|c| {
            c.case == *case
                && c.geometry_sha256 == model.geometry_sha256
                && c.face_sets == model.project.face_sets
        });
        if current {
            return;
        }
        let sets = &model.project.face_sets;
        let result = dpo_mesh::loads::resultants(&model.mesh, sets, case).map_err(|e| e.0);
        let mut overlay = vec![0f32; model.mesh.triangles.len()];
        for set in sets {
            let value = match role(case, &set.name) {
                Role::Unused => continue,
                Role::Fixed => -1.,
                _ => 1.,
            };
            for face in &set.faces {
                if let Some(slot) = overlay.get_mut(*face as usize) {
                    *slot = value;
                }
            }
        }
        self.loads.cache = Some(Cached {
            case: case.clone(),
            face_sets: sets.clone(),
            geometry_sha256: model.geometry_sha256.clone(),
            result,
            overlay: Arc::new(overlay),
        });
    }

    pub(super) fn load_resultants(&self) -> Option<&Result<Resultants, String>> {
        self.loads.cache.as_ref().map(|c| &c.result)
    }

    /// Blue fixed supports and orange loaded faces, shown in Structural Analysis.
    pub(super) fn load_overlay(&self) -> Option<FaceOverlay> {
        if self.panel != Some(super::Panel::Structure)
            || !self.loads.show_overlay
            || !self.source_faces_shown()
        {
            return None;
        }
        let cache = self.loads.cache.as_ref()?;
        Some(FaceOverlay {
            values: cache.overlay.clone(),
            scale: 1.,
            kind: OverlayKind::Loads,
        })
    }

    pub(super) fn load_case_controls(&mut self, ui: &mut egui::Ui) {
        let Some(model) = &self.model else {
            return;
        };
        let names: Vec<String> = model
            .project
            .face_sets
            .iter()
            .map(|s| s.name.clone())
            .collect();
        if names.is_empty() {
            ui.small(
                "Store face sets above (for example a wall plate and a hook tip) to use them here.",
            );
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.loads.new_name)
                    .hint_text("Case name, e.g. Coat on hook")
                    .char_limit(128)
                    .desired_width(180.),
            );
            let name = self.loads.new_name.trim().to_owned();
            let unique = !self.loads.cases.iter().any(|c| c.name == name);
            let can_add = !name.is_empty() && unique && self.loads.cases.len() < MAX_LOAD_CASES;
            if ui
                .add_enabled(can_add, egui::Button::new("New load case"))
                .clicked()
            {
                self.loads.cases.push(LoadCase::new(name));
                self.loads.selected = self.loads.cases.len() - 1;
                self.loads.new_name.clear();
            }
        });
        if self.loads.cases.is_empty() {
            return;
        }
        self.loads.selected = self.loads.selected.min(self.loads.cases.len() - 1);
        ui.horizontal(|ui| {
            ui.label("Load case");
            egui::ComboBox::from_id_salt("load-case")
                .selected_text(self.loads.cases[self.loads.selected].name.clone())
                .show_ui(ui, |ui| {
                    for (index, case) in self.loads.cases.iter().enumerate() {
                        ui.selectable_value(&mut self.loads.selected, index, &case.name);
                    }
                });
            if ui.button("Remove load case").clicked() {
                self.loads.cases.remove(self.loads.selected);
                self.loads.selected = self.loads.selected.saturating_sub(1);
            }
        });
        if self.loads.cases.is_empty() {
            self.loads.cache = None;
            return;
        }
        self.gravity_controls(ui);
        self.role_controls(ui, &names);
        self.refresh_loads();
        ui.checkbox(
            &mut self.loads.show_overlay,
            "Show supports (blue) and loads (orange) on the model",
        );
        self.resultant_summary(ui);
        ui.small("Load cases stay in this session; saving them to projects is pending.");
    }

    fn gravity_controls(&mut self, ui: &mut egui::Ui) {
        let index = self.loads.selected;
        let gravity = self.loads.cases[index].gravity;
        let chosen = GRAVITY_CHOICES.iter().position(|(_, v)| *v == gravity);
        let mut choice = chosen.unwrap_or(GRAVITY_CHOICES.len());
        ui.horizontal(|ui| {
            ui.label("Gravity");
            egui::ComboBox::from_id_salt("load-gravity")
                .selected_text(
                    GRAVITY_CHOICES
                        .get(choice)
                        .map_or("Custom direction", |(label, _)| *label),
                )
                .show_ui(ui, |ui| {
                    for (i, (label, _)) in GRAVITY_CHOICES.iter().enumerate() {
                        ui.selectable_value(&mut choice, i, *label);
                    }
                    ui.selectable_value(&mut choice, GRAVITY_CHOICES.len(), "Custom direction");
                });
        });
        let case = &mut self.loads.cases[index];
        if Some(choice) != chosen {
            if chosen.is_none() {
                self.loads.custom_gravity = case.gravity;
            }
            case.gravity = GRAVITY_CHOICES
                .get(choice)
                .map_or(self.loads.custom_gravity, |(_, v)| *v);
        }
        if choice == GRAVITY_CHOICES.len() {
            ui.horizontal(|ui| {
                for (axis, value) in ["X", "Y", "Z"].iter().zip(case.gravity.iter_mut()) {
                    ui.label(*axis);
                    ui.add(egui::DragValue::new(value).speed(0.01).range(-1.0..=1.0));
                }
            });
            self.loads.custom_gravity = case.gravity;
            ui.small("Direction in the source frame; it is normalized.");
        }
    }

    fn role_controls(&mut self, ui: &mut egui::Ui, names: &[String]) {
        let index = self.loads.selected;
        for name in names {
            let case = &mut self.loads.cases[index];
            let current = role(case, name);
            let drafts = self.loads.drafts.entry(name.clone()).or_default();
            let mut chosen = current;
            ui.horizontal(|ui| {
                ui.label(name);
                egui::ComboBox::from_id_salt(("load-role", name))
                    .selected_text(current.label())
                    .show_ui(ui, |ui| {
                        for option in Role::ALL {
                            ui.selectable_value(&mut chosen, option, option.label());
                        }
                    });
            });
            if chosen != current {
                assign(case, name, chosen, *drafts);
            }
            let Some(load) = case.loads.iter_mut().find(|l| l.face_set == *name) else {
                continue;
            };
            ui.horizontal(|ui| {
                ui.add_space(12.);
                match &mut load.applied {
                    LoadKind::Mass { kilograms } => {
                        ui.add(
                            egui::DragValue::new(kilograms)
                                .speed(0.05)
                                .range(0.001..=dpo_core::MAX_MASS_KG)
                                .suffix(" kg"),
                        );
                        drafts.kilograms = *kilograms;
                    }
                    LoadKind::Force { newtons } => {
                        for (axis, value) in ["X", "Y", "Z"].iter().zip(newtons.iter_mut()) {
                            ui.label(*axis);
                            ui.add(
                                egui::DragValue::new(value)
                                    .speed(0.5)
                                    .range(-dpo_core::MAX_FORCE_N..=dpo_core::MAX_FORCE_N)
                                    .suffix(" N"),
                            );
                        }
                        drafts.newtons = *newtons;
                    }
                    LoadKind::Pressure { kilopascals } => {
                        ui.add(
                            egui::DragValue::new(kilopascals)
                                .speed(0.5)
                                .range(-dpo_core::MAX_PRESSURE_KPA..=dpo_core::MAX_PRESSURE_KPA)
                                .suffix(" kPa"),
                        );
                        drafts.kilopascals = *kilopascals;
                    }
                }
            });
        }
    }

    fn resultant_summary(&self, ui: &mut egui::Ui) {
        match self.load_resultants() {
            None => {}
            Some(Err(error)) => {
                ui.colored_label(Color32::from_rgb(255, 175, 100), error);
            }
            Some(Ok(r)) => {
                for load in &r.applied {
                    ui.small(format!(
                        "{}: {:.2} N over {:.1} mm² · {} N",
                        load.face_set,
                        magnitude(load.force_n),
                        load.area_mm2,
                        vector(load.force_n, 2)
                    ));
                }
                ui.label(format!(
                    "Total applied {} N · {:.2} N",
                    vector(r.total_force_n, 2),
                    magnitude(r.total_force_n)
                ));
                ui.label(format!(
                    "Supports ({:.1} mm², centroid {} mm) must provide:",
                    r.support_area_mm2,
                    vector(r.support_centroid_mm, 1)
                ));
                ui.label(format!(
                    "Reaction force {} N · {:.2} N",
                    vector(r.reaction_force_n, 2),
                    magnitude(r.reaction_force_n)
                ));
                ui.label(format!(
                    "Reaction moment {} N·m · {:.3} N·m",
                    vector(r.reaction_moment_n_m, 3),
                    magnitude(r.reaction_moment_n_m)
                ));
                super::tool_rail::note(ui, "Exact totals for a rigid part. How they spread over the supports, stresses, deflection and the part's own weight are not computed.");
            }
        }
    }
}
