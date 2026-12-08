//! Menu bar brand, View and Help menus (File lives in `file_menu.rs`).
use super::{Panel, Viewer};
use crate::scene::Camera;
use eframe::egui::{self, Color32, RichText};

impl Viewer {
    /// Small logo and product name at the start of the menu bar.
    pub(super) fn menu_brand(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let logo = self.logo.get_or_insert_with(|| {
            let icon = eframe::icon_data::from_png_bytes(crate::LOGO_PNG)
                .expect("embedded application logo is a valid PNG");
            ctx.load_texture(
                "dhorix-logo",
                egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                ),
                egui::TextureOptions::LINEAR,
            )
        });
        ui.add(egui::Image::new((logo.id(), egui::vec2(18., 18.))).alt_text("Dhorix logo"));
        ui.label(
            RichText::new("DHORIX")
                .strong()
                .color(Color32::from_rgb(113, 224, 204)),
        )
        .on_hover_text("Dhorix Print Optimizer");
    }

    pub(super) fn view_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("View", |ui| {
            for (mode, label) in [
                (0, "Solid"),
                (1, "Solid + edges"),
                (2, "Wireframe"),
                (3, "Normals"),
            ] {
                if ui.radio(self.mode == mode, label).clicked() {
                    self.mode = mode;
                    ui.close();
                }
            }
            ui.checkbox(&mut self.bounds, "Show bounds");
            ui.separator();
            let idle = !self.face_selection.is_painting();
            if ui
                .add_enabled(idle, egui::Button::new("Fit view").shortcut_text("F"))
                .clicked()
            {
                self.camera = Camera::default();
                self.fit_requested = true;
                ui.close();
            }
            for (label, pitch) in [
                ("Front view", 0.),
                ("Top view", std::f64::consts::FRAC_PI_2),
            ] {
                if ui.add_enabled(idle, egui::Button::new(label)).clicked() {
                    self.fit_requested = true;
                    self.camera = Camera {
                        yaw: -std::f64::consts::FRAC_PI_2,
                        pitch,
                        ..Camera::default()
                    };
                    ui.close();
                }
            }
            ui.separator();
            let mut section = self.section_open;
            if ui.checkbox(&mut section, "Section analysis").changed() {
                self.set_section_open(section);
            }
            ui.checkbox(&mut self.browser_open, "Model browser");
            let has_stage = self.panel.is_some();
            ui.add_enabled(
                has_stage,
                egui::Checkbox::new(&mut self.rail.open, "Tool panel"),
            );
            ui.separator();
            ui.menu_button("Go to stage", |ui| {
                for panel in Panel::ORDER {
                    if ui
                        .selectable_label(self.panel == Some(panel), panel.label())
                        .clicked()
                    {
                        self.set_panel(panel);
                        ui.close();
                    }
                }
            });
        });
    }

    pub(super) fn help_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Help", |ui| {
            ui.set_max_width(320.);
            ui.strong("Workflow");
            ui.small("Model → Optimization → Inspection → Structural analysis → Printer parameters → Export. Pick a stage at the top, then a tool in the ribbon. The left browser opens related tools; settings appear on the right. Hover a tool's ? to learn about it.");
            ui.separator();
            ui.strong("Mouse and keys");
            ui.small("Drag: orbit · right-drag: pan · scroll: zoom · click: inspect a face · F: fit · Ctrl/⌘+O: open · Ctrl/⌘+S: save project copy");
            ui.separator();
            ui.small(format!("Dhorix Print Optimizer {}", env!("CARGO_PKG_VERSION")));
            ui.small("Geometry estimates and unverified solver results only; slice and test before printing.");
        });
    }
}
