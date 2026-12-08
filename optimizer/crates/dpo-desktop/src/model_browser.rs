//! Persistent project browser. Rows open tools; they never change permissions or geometry.
use super::tool_rail::Tool;
use super::Viewer;
use eframe::egui::{self, RichText};

impl Viewer {
    pub(super) fn model_browser(&mut self, ctx: &egui::Context) {
        let compact = ctx.content_rect().width() < 1100. && self.section_open;
        if compact || !self.browser_open {
            egui::SidePanel::left("browser-collapsed")
                .exact_width(32.)
                .resizable(false)
                .show(ctx, |ui| {
                    if compact {
                        ui.menu_button("☰", |ui| {
                            ui.set_width(210.);
                            ui.strong("Browser");
                            self.browser_contents(ui);
                        })
                        .response
                        .on_hover_text("Model browser · compact layout");
                    } else if ui.button("»").on_hover_text("Show browser").clicked() {
                        self.browser_open = true;
                    }
                });
            return;
        }
        egui::SidePanel::left("model-browser")
            .default_width(190.)
            .min_width(160.)
            .max_width(270.)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("BROWSER");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("«").on_hover_text("Hide browser").clicked() {
                            self.browser_open = false;
                        }
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("model-browser-scroll")
                    .show(ui, |ui| self.browser_contents(ui));
            });
    }

    fn browser_row(&mut self, ui: &mut egui::Ui, label: &str, tool: Tool) {
        if ui
            .selectable_label(self.rail.open && self.active_tool() == Some(tool), label)
            .on_hover_text(format!("Open {}", tool.title()))
            .clicked()
        {
            self.open_tool(tool);
        }
    }

    fn browser_contents(&mut self, ui: &mut egui::Ui) {
        let Some(model) = &self.model else {
            ui.weak("No model loaded");
            self.browser_row(ui, "Open a model…", Tool::Load);
            return;
        };
        let name = model.project.name.clone();
        let source = model.source.original_name.clone();
        let object_count = model.base.mesh.objects.len();
        let objects: Vec<_> = model
            .base
            .mesh
            .objects
            .iter()
            .take(50)
            .map(|o| o.name.clone())
            .collect();
        let bodies: Vec<_> = model.base.bodies.iter().map(|b| b.name.clone()).collect();
        let sets: Vec<_> = model
            .project
            .face_sets
            .iter()
            .map(|s| s.name.clone())
            .collect();
        let cases: Vec<_> = self.loads.cases.iter().map(|c| c.name.clone()).collect();
        let generated = model.base.replacement.is_some();
        let oriented = model.base.oriented();
        ui.add(egui::Label::new(RichText::new(name).strong()).truncate())
            .on_hover_text(&source);
        ui.small("mm · source preserved");
        ui.add_space(6.);
        egui::CollapsingHeader::new("Document")
            .default_open(true)
            .show(ui, |ui| {
                self.browser_row(ui, "Imported source", Tool::Info);
                self.browser_row(
                    ui,
                    if generated {
                        "Generated Model base"
                    } else {
                        "Working model"
                    },
                    Tool::Bodies,
                );
                self.browser_row(
                    ui,
                    if oriented {
                        "Orientation · applied"
                    } else {
                        "Orientation · source pose"
                    },
                    Tool::Orient,
                );
            });
        egui::CollapsingHeader::new(format!("Bodies ({object_count})"))
            .default_open(true)
            .show(ui, |ui| {
                for name in &objects {
                    self.browser_row(ui, name, Tool::Bodies);
                }
                if object_count > 50 {
                    ui.weak("More objects in Mesh…");
                }
                for name in &bodies {
                    self.browser_row(ui, &format!("↳ {name}"), Tool::Bodies);
                }
            });
        egui::CollapsingHeader::new("Analysis")
            .default_open(true)
            .show(ui, |ui| {
                self.browser_row(ui, "Region permissions", Tool::Regions);
                self.browser_row(
                    ui,
                    &format!("Named selections ({})", sets.len()),
                    Tool::FaceSets,
                );
                for name in &sets {
                    self.browser_row(ui, &format!("↳ {name}"), Tool::FaceSets);
                }
                self.browser_row(ui, &format!("Load cases ({})", cases.len()), Tool::Loads);
                for name in &cases {
                    self.browser_row(ui, &format!("↳ {name}"), Tool::Loads);
                }
                self.browser_row(ui, "Topology study", Tool::Topology);
            });
        self.browser_row(ui, "Optimization recipe", Tool::History);
        self.browser_row(ui, "Printer setup", Tool::Setup);
        ui.separator();
        ui.small("Select a row to open its tool. Changes are applied in the tool panel.");
    }
}
