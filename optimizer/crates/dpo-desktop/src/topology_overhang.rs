//! Build-direction controls and discrete support diagnostics.
use super::super::tool_rail;
use dpo_topology::overhang::{Audit, Direction, Method, Overhang};
use eframe::egui::{self, Color32};

pub(super) fn settings(ui: &mut egui::Ui, settings: &mut Overhang) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Print-direction filter");
        egui::ComboBox::from_id_salt("topology-overhang")
            .selected_text(match settings.method {
                Method::Off => "Off (no overhang filter)",
                Method::Voxel45 => "Voxel support · 45°",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut settings.method,
                    Method::Off,
                    "Off (no overhang filter)",
                );
                ui.selectable_value(&mut settings.method, Method::Voxel45, "Voxel support · 45°");
            });
    });
    if settings.method == Method::Voxel45 {
        ui.horizontal(|ui| {
            ui.label("Build direction (source)");
            egui::ComboBox::from_id_salt("topology-build-direction")
                .selected_text(settings.direction.label())
                .show_ui(ui, |ui| {
                    for direction in Direction::ALL {
                        ui.selectable_value(&mut settings.direction, direction, direction.label());
                    }
                });
        });
        tool_rail::note(ui, "Experimental voxel constraint: limits design density to material in the preceding layer. Direction is in original source coordinates, independent of Model orientation. The first grid layer is the virtual bed. Kept-solid regions stay fixed and may still need support; results report exceptions. Extracted surfaces and real prints require separate checks.");
    }
}

pub(super) fn result(ui: &mut egui::Ui, audit: Audit, direction: Direction, fraction: f64) {
    ui.small(format!("Voxel support {} · physical material {:.1}% · {} unsupported design / {} kept voxels",
        direction.label(), fraction * 100., audit.unsupported_design_voxels, audit.unsupported_kept_voxels))
        .on_hover_text("Counts at density ≥0.5 against five cells in the preceding layer. This tests local voxel support, not the extracted surface, bridging, bed adhesion or slicer support requirements.");
    if audit.unsupported_kept_voxels > 0 {
        ui.colored_label(
            Color32::from_rgb(255, 175, 100),
            "Kept-solid regions need support review.",
        );
    }
}
