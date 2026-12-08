use super::body_panel::BODIES_PAUSE_FACES;
use super::Viewer;
use crate::brush_disk;
use crate::selection::{Operation, Tool};
use eframe::egui;

impl Viewer {
    pub(super) fn selection_controls(&mut self, ui: &mut egui::Ui) {
        ui.scope(|ui| {
                if self.preview.is_some() {
                    ui.label("Return to the original model to select source faces.");
                    return;
                }
                if !self.source_faces_shown() {
                    ui.label(BODIES_PAUSE_FACES);
                    return;
                }
                if self.section_active() {
                    ui.small("Turn off Live section or close Section analysis to pick or paint source faces.");
                }
                let Some(model) = &self.model else { return; };
                ui.add_enabled_ui(self.pending.is_none() && !self.face_selection.is_painting(), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (tool, label) in [
                            (Tool::Face, "Single face"),
                            (Tool::Surface, "Surface patch"),
                            (Tool::Shell, "Connected shell"),
                            (Tool::Brush, "Face brush"),
                        ] {
                            ui.selectable_value(&mut self.face_selection.tool, tool, label);
                        }
                    });
                    if self.face_selection.tool == Tool::Surface {
                        ui.add(egui::Slider::new(&mut self.face_selection.angle_degrees, 0.0..=90.).text("Normal angle °"));
                        super::tool_rail::note(ui, "Grow across edges while normals stay within this angle of the clicked face. This is not a planarity test.");
                    }
                    ui.horizontal(|ui| {
                        for (operation, label) in [(Operation::Replace, "Replace"), (Operation::Add, "Add"), (Operation::Remove, "Remove")] {
                            ui.selectable_value(&mut self.face_selection.operation, operation, label);
                        }
                    });
                    if self.face_selection.tool == Tool::Brush {
                        ui.horizontal(|ui| {
                            let radius = &mut self.face_selection.brush_radius_pixels;
                            if ui.selectable_label(*radius == 0, "Point").clicked() { *radius = 0; }
                            if ui.selectable_label(*radius > 0, "Area").clicked() && *radius == 0 { *radius = 16; }
                        });
                        ui.add(egui::Slider::new(&mut self.face_selection.brush_radius_pixels, 0..=brush_disk::MAX_RADIUS).text("Brush radius (px)"));
                        super::tool_rail::note(ui, "Radius is in logical screen pixels; 0 uses point mode. The circle shows the area radius. Zoom in for smaller regions on the model.");
                        super::tool_rail::note(ui, "Left-drag paints visible faces. Right-drag orbits; middle-drag pans. Shift adds, Alt removes; Escape cancels.");
                        super::tool_rail::note(ui, "Whole faces are selected from samples spaced 4 pixels apart. Small faces can fall between samples; large faces may extend beyond the circle. Hidden faces are not painted through.");
                        super::tool_rail::note(ui, "One undo per stroke. Pending samples finish after release. Leaving the viewport breaks the path; resizing cancels it.");
                    } else {
                        ui.small("Click the model to select. Shift-click adds; Alt-click removes. Drag still orbits.");
                    }
                    ui.horizontal_wrapped(|ui| {
                        let can_select = self.selected.is_some() && self.face_selection.tool != Tool::Brush;
                        if ui.add_enabled(can_select, egui::Button::new("Select from inspected face")).clicked() {
                            if let Some(face) = self.selected {
                                match model.topology.grow(face, self.face_selection.tool, self.face_selection.angle_degrees)
                                    .and_then(|faces| self.face_selection.apply(&model.mesh, &faces, self.face_selection.operation)) {
                                    Ok(()) => self.error = None,
                                    Err(error) => self.error = Some(error),
                                }
                            }
                        }
                        if ui.add_enabled(self.face_selection.current.count > 0, egui::Button::new("Clear face set")).clicked() {
                            if let Err(error) = self.face_selection.apply(&model.mesh, &[], Operation::Replace) {
                                self.error = Some(error);
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.add_enabled(self.face_selection.can_undo(), egui::Button::new("Undo selection")).clicked() {
                            self.face_selection.undo();
                        }
                        if ui.add_enabled(self.face_selection.can_redo(), egui::Button::new("Redo selection")).clicked() {
                            self.face_selection.redo();
                        }
                    });
                });
                ui.label(format!("{} selected faces · {:.3} mm² surface area", self.face_selection.current.count, self.face_selection.current.area_mm2));
                super::tool_rail::note(ui, "Growth stops at open/non-manifold edges, degenerate faces and object boundaries. Vertex-only contact does not connect faces.");
                super::tool_rail::note(ui, "Current selection is temporary. Store a named face set below to keep exact face IDs with the project. Add selection box creates a conservative permission region that also includes extra faces/space inside its box.");
            });
    }
}
