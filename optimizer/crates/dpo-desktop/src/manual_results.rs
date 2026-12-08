//! Explicitly recorded or reopened slicer observations bound to one manual plan.
use super::Viewer;
use dpo_optimize::manual_results::{self, Observation};
use eframe::egui;

#[derive(Clone, Default, PartialEq)]
pub(super) struct Draft {
    pub version: String,
    pub setup: String,
    pub reference: String,
    pub total: f64,
    pub support: f64,
    pub include_support: bool,
    pub hours: u32,
    pub minutes: u32,
    pub seconds: u32,
    pub confirmed: bool,
}

impl Draft {
    fn observation(&self) -> Observation {
        Observation {
            slicer_version: self.version.trim().into(),
            comparison_setup: self.setup.trim().into(),
            source_reference: self.reference.trim().into(),
            total_filament_g: self.total,
            support_filament_g: self.include_support.then_some(self.support),
            time_seconds: u64::from(self.hours) * 3600
                + u64::from(self.minutes) * 60
                + u64::from(self.seconds),
            matches_plan_and_setup: self.confirmed,
        }
    }
}

#[derive(Default)]
pub(super) struct State {
    pub drafts: Vec<Draft>,
    pub records: Vec<Option<Observation>>,
    saved: Vec<Option<Observation>>,
}

impl State {
    pub fn from_saved(records: Vec<Option<Observation>>) -> Self {
        let drafts = records
            .iter()
            .map(|record| match record {
                None => Draft::default(),
                Some(record) => Draft {
                    version: record.slicer_version.clone(),
                    setup: record.comparison_setup.clone(),
                    reference: record.source_reference.clone(),
                    total: record.total_filament_g,
                    support: record.support_filament_g.unwrap_or(0.),
                    include_support: record.support_filament_g.is_some(),
                    hours: (record.time_seconds / 3600) as u32,
                    minutes: (record.time_seconds % 3600 / 60) as u32,
                    seconds: (record.time_seconds % 60) as u32,
                    confirmed: record.matches_plan_and_setup,
                },
            })
            .collect();
        Self {
            drafts,
            saved: records.clone(),
            records,
        }
    }

    pub fn reset(&mut self, count: usize) {
        self.drafts = vec![Draft::default(); count];
        self.records = vec![None; count];
        self.saved = self.records.clone();
    }

    pub fn has_records(&self) -> bool {
        self.records.iter().any(Option::is_some)
    }
    pub fn unsaved(&self) -> bool {
        self.records != self.saved
    }
    pub fn mark_saved(&mut self, records: Vec<Option<Observation>>) {
        if self.records == records {
            self.saved = records;
        }
    }
}

impl Viewer {
    pub(super) fn reported_result_controls(&mut self, ui: &mut egui::Ui) {
        let Some(plan) = &self.manual.plan else {
            return;
        };
        ui.collapsing("Reported slicer results", |ui| {
            super::tool_rail::note(ui, "Enter estimates from your slicer for the selected trial. Dhorix does not verify these values or read the referenced files. Use the same orientation and unchanged settings for comparison.");
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                let Some(draft) = self.manual.results.drafts.get_mut(self.manual.chosen) else { return; };
                let before = draft.clone();
                for (label, value, limit) in [
                    ("Slicer version", &mut draft.version, 128),
                    ("Comparison setup ID", &mut draft.setup, 256),
                    ("Result source reference", &mut draft.reference, 512),
                ] {
                    ui.label(label);
                    ui.add(egui::TextEdit::singleline(value).char_limit(limit).desired_width(f32::INFINITY));
                }
                ui.horizontal(|ui| { ui.label("Total filament (g)"); ui.add(egui::DragValue::new(&mut draft.total).range(0.0..=1_000_000.).speed(0.1)); });
                ui.checkbox(&mut draft.include_support, "Support filament available");
                if draft.include_support { ui.horizontal(|ui| { ui.label("Support filament (g)"); ui.add(egui::DragValue::new(&mut draft.support).range(0.0..=1_000_000.).speed(0.1)); }); }
                ui.horizontal(|ui| {
                    ui.label("Time");
                    ui.add(egui::DragValue::new(&mut draft.hours).range(0..=8760).suffix(" h"));
                    ui.add(egui::DragValue::new(&mut draft.minutes).range(0..=59).suffix(" m"));
                    ui.add(egui::DragValue::new(&mut draft.seconds).range(0..=59).suffix(" s"));
                });
                if *draft != before { draft.confirmed = false; }
                ui.checkbox(&mut draft.confirmed, "I used this model, trial and comparison setup");
                if ui.button("Record slicer result").clicked() {
                    let record = draft.observation();
                    match record.validate() {
                        Ok(()) => { self.manual.results.records[self.manual.chosen] = Some(record); self.error = None; }
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
                if self.manual.results.records[self.manual.chosen].is_some() && ui.button("Remove recorded result").clicked() {
                    self.manual.results.records[self.manual.chosen] = None;
                }
            });
            super::tool_rail::note(ui, "Only recorded values are exported. Export the parameter list to save them; project copies do not contain these results.");
            match manual_results::text(plan, &self.manual.results.records) {
                Ok(text) => { ui.label(text); }
                Err(e) => { ui.label(e.to_string()); }
            }
        });
    }
}
