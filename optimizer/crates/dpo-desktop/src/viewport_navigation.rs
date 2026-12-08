//! View controls below the canvas, above the design history.
use super::Viewer;
use crate::scene::Camera;
use eframe::egui;

impl Viewer {
    pub(super) fn viewport_navigation(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for (mode, label) in [
                (0, "Solid"),
                (1, "Solid + edges"),
                (2, "Wireframe"),
                (3, "Normals"),
            ] {
                ui.selectable_value(&mut self.mode, mode, label);
            }

            ui.checkbox(&mut self.bounds, "Bounds");
            if ui
                .add_enabled(
                    !self.face_selection.is_painting(),
                    egui::Button::new("Fit / F"),
                )
                .clicked()
            {
                self.camera = Camera::default();
                self.fit_requested = true;
            }
            if ui
                .add_enabled(
                    !self.face_selection.is_painting(),
                    egui::Button::new("Front"),
                )
                .clicked()
            {
                self.fit_requested = true;
                self.camera = Camera {
                    yaw: -std::f64::consts::FRAC_PI_2,
                    pitch: 0.,
                    ..Camera::default()
                };
            }
            if ui
                .add_enabled(!self.face_selection.is_painting(), egui::Button::new("Top"))
                .clicked()
            {
                self.fit_requested = true;
                self.camera = Camera {
                    yaw: -std::f64::consts::FRAC_PI_2,
                    pitch: std::f64::consts::FRAC_PI_2,
                    ..Camera::default()
                };
            }
        });
    }
}
