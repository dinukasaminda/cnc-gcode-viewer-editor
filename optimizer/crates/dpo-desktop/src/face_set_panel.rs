//! Store and recall named source selections; saving to disk remains in Export.
use super::Viewer;
use crate::selection::Operation;
use dpo_core::FaceSet;
use eframe::egui;

impl Viewer {
    pub(super) fn face_set_controls(&mut self, ui: &mut egui::Ui) {
        let faces_shown = self.source_faces_shown();
        let Some(model) = &mut self.model else {
            return;
        };
        let mut changed = false;
        ui.scope(|ui| {
                ui.add_enabled_ui(faces_shown && self.pending.is_none() && !self.face_selection.is_painting(), |ui| {
                    ui.label("Face set name");
                    ui.add(egui::TextEdit::singleline(&mut self.face_sets.name).hint_text("e.g. Mounting surface").char_limit(128).desired_width(f32::INFINITY));
                    let can_store = self.face_selection.current.count > 0 && !self.face_sets.name.trim().is_empty();
                    if ui.add_enabled(can_store, egui::Button::new("Store face set")).clicked() {
                        let set = FaceSet {
                            name: self.face_sets.name.trim().to_owned(),
                            geometry_sha256: model.geometry_sha256.clone(),
                            triangle_count: model.mesh.triangles.len() as u32,
                            faces: self.face_selection.current.flags.iter().enumerate()
                                .filter_map(|(i, flag)| (*flag != 0).then_some(i as u32)).collect(),
                        };
                        match self.face_sets.add(&mut model.project, set) {
                            Ok(()) => changed = true,
                            Err(error) => self.error = Some(error),
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(self.face_sets.can_undo(), egui::Button::new("Undo saved face set")).clicked() {
                            self.face_sets.undo(&mut model.project);
                            changed = true;
                        }
                        if ui.add_enabled(self.face_sets.can_redo(), egui::Button::new("Redo saved face set")).clicked() {
                            self.face_sets.redo(&mut model.project);
                            changed = true;
                        }
                    });
                    let mut remove = None;
                    egui::ScrollArea::vertical().id_salt("saved-face-set-list").max_height(150.).show(ui, |ui| {
                        for (index, set) in model.project.face_sets.iter().enumerate() {
                            ui.label(format!("{} · {} faces", set.name, set.faces.len()));
                            ui.horizontal_wrapped(|ui| {
                                if ui.button(format!("Recall {}", set.name)).clicked() {
                                    if set.geometry_sha256 != model.geometry_sha256 || set.triangle_count as usize != model.mesh.triangles.len() {
                                        self.error = Some("Saved selection does not match this source geometry".into());
                                    } else {
                                        let faces: Vec<_> = set.faces.iter().map(|face| *face as usize).collect();
                                        match self.face_selection.apply(&model.mesh, &faces, Operation::Replace) {
                                            Ok(()) => {
                                                self.error = None;
                                                self.status = format!("Recalled {} · region permissions unchanged", set.name);
                                            }
                                            Err(error) => self.error = Some(error),
                                        }
                                    }
                                }
                                if ui.button(format!("Remove {}", set.name)).clicked() {
                                    remove = Some(index);
                                }
                            });
                        }
                    });
                    if let Some(index) = remove {
                        match self.face_sets.remove(&mut model.project, index) {
                            Ok(()) => changed = true,
                            Err(error) => self.error = Some(error),
                        }
                    }
                });
                if self.preview.is_some() {
                    ui.small("Return to the original model to use saved source selections.");
                }
                super::tool_rail::note(ui, "Recall replaces the current face selection and can be undone with Undo selection. Stored sets require the same indexed source geometry.");
            });
        if changed {
            self.cached_preview = None;
            self.optimizer.result = None;
            self.optimizer.chosen = None;
            self.error = None;
            self.status = "Saved face sets updated · save project in Export".into();
        }
    }
}
