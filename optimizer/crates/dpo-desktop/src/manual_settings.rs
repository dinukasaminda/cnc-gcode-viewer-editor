//! Compact selectors for the manual worksheet; choices never infer process settings.
use super::manual_panel;
use dpo_optimize::manual::{Request, Slicer};
use eframe::egui;

#[derive(Clone, Copy, Default, PartialEq)]
enum MaterialKind {
    #[default]
    Pla,
    Petg,
    Custom,
}

impl MaterialKind {
    fn label(self) -> &'static str {
        match self {
            Self::Pla => "PLA",
            Self::Petg => "PETG",
            Self::Custom => "Custom material",
        }
    }
}

#[derive(Default)]
pub(super) struct MaterialInput {
    kind: MaterialKind,
    /// Retain the user's custom name while temporarily choosing a standard material.
    custom_name: String,
}

impl MaterialInput {
    fn show(&mut self, ui: &mut egui::Ui, material: &mut String) {
        // Respect request values supplied outside this form. Once Custom is chosen,
        // keep its editor open even while typing a name such as "PLA blend".
        if self.kind != MaterialKind::Custom || !matches!(material.as_str(), "PLA" | "PETG") {
            self.kind = match material.as_str() {
                "PLA" => MaterialKind::Pla,
                "PETG" => MaterialKind::Petg,
                _ => MaterialKind::Custom,
            };
        }
        if self.kind == MaterialKind::Custom {
            self.custom_name.clone_from(material);
        }
        let previous = self.kind;
        ui.label("Material");
        egui::ComboBox::from_id_salt("manual-material")
            .width(ui.available_width())
            .selected_text(self.kind.label())
            .show_ui(ui, |ui| {
                for kind in [MaterialKind::Pla, MaterialKind::Petg, MaterialKind::Custom] {
                    ui.selectable_value(&mut self.kind, kind, kind.label());
                }
            });
        if previous != self.kind {
            *material = match self.kind {
                MaterialKind::Custom => self.custom_name.clone(),
                kind => kind.label().into(),
            };
        }
        if self.kind == MaterialKind::Custom {
            ui.label("Custom material / filament preset");
            ui.add(
                egui::TextEdit::singleline(material)
                    .hint_text("e.g. TPU 95A — your filament preset")
                    .char_limit(128)
                    .desired_width(f32::INFINITY),
            );
            self.custom_name.clone_from(material);
        }
        super::tool_rail::note(ui, "Use the matching filament preset in your slicer. Material selection does not set temperature or speed.");
    }
}

pub(super) fn target_and_material(
    ui: &mut egui::Ui,
    request: &mut Request,
    material_input: &mut MaterialInput,
    screening_envelope: &mut [f64; 3],
) {
    let mut slicer = request.slicer;
    ui.label("Printer");
    egui::ComboBox::from_id_salt("manual-printer")
        .width(ui.available_width())
        .selected_text(
            if request.printer.name == manual_panel::printer(slicer == Slicer::CrealityPrint).name {
                printer_label(slicer)
            } else {
                &request.printer.name
            },
        )
        .show_ui(ui, |ui| {
            for choice in [Slicer::BambuStudio, Slicer::CrealityPrint] {
                ui.selectable_value(&mut slicer, choice, printer_label(choice));
            }
        });
    if slicer != request.slicer {
        request.slicer = slicer;
        request.printer = manual_panel::printer(slicer == Slicer::CrealityPrint);
        *screening_envelope = request.printer.build_envelope_mm;
    }
    ui.small(format!("Slicer: {}", request.slicer.label()));
    material_input.show(ui, &mut request.material);
}

fn printer_label(slicer: Slicer) -> &'static str {
    match slicer {
        Slicer::BambuStudio => "Bambu A1 mini",
        Slicer::CrealityPrint => "Creality Ender-3 V3 Plus",
    }
}
