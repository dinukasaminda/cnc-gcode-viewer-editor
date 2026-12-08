//! Inspection: import, place and drag display-only reference models.
use super::{unit_label, Panel, Viewer};
use crate::pick_index::Ray;
use crate::prop_renderer::PropDraw;
use crate::props::{
    self, ShapeKind, MAX_PROPS, MAX_PROP_SCALE, MAX_PROP_TRIANGLES, MIN_PROP_SCALE,
};
use crate::props_shapes::{MAX_SHAPE_MM, MIN_SHAPE_MM};
use crate::scene::Scene;
use dpo_core::LengthUnit;
use eframe::egui::{self, Color32};

/// Placement coordinates stay well inside the importer's coordinate range.
const MAX_PLACEMENT_MM: f64 = 100_000.;

impl Viewer {
    /// Starts importing a reference model (STL/OBJ are read in millimetres).
    pub fn import_reference(&mut self, path: std::path::PathBuf, ctx: &egui::Context) {
        self.props.import_path = path.display().to_string();
        self.props.import_units = Some(LengthUnit::Millimetres);
        self.props.start_import(ctx);
    }

    fn props_shown(&self) -> bool {
        self.panel == Some(Panel::Inspect) && self.model.is_some()
    }

    /// Display-space bounds corners of visible reference models (for fit and table size).
    pub(super) fn prop_points(&self, scene: &Scene) -> Vec<[f64; 3]> {
        if !self.props_shown() {
            return Vec::new();
        }
        self.props
            .props
            .iter()
            .filter(|p| p.visible)
            .flat_map(|p| p.display_corners(scene))
            .collect()
    }

    pub(super) fn prop_draws(&self, scene: &Scene) -> Vec<PropDraw> {
        if !self.props_shown() {
            return Vec::new();
        }
        self.props
            .props
            .iter()
            .enumerate()
            .filter(|(_, p)| p.visible)
            .flat_map(|(i, p)| p.draws(scene, self.props.selected == Some(i)))
            .collect()
    }

    fn pointer_ray(&self, rect: egui::Rect, pos: egui::Pos2) -> Option<Ray> {
        let ndc = [
            ((pos.x - rect.left()) / rect.width() * 2. - 1.) as f64,
            (1. - (pos.y - rect.top()) / rect.height() * 2.) as f64,
        ];
        let aspect = rect.width().max(1.) as f64 / rect.height().max(1.) as f64;
        self.camera.posed_ray(ndc, aspect, &self.model_rotation())
    }

    /// Reference model under the pointer when it is nearer than the main model.
    pub(super) fn pick_prop(
        &self,
        scene: &Scene,
        rect: egui::Rect,
        pos: egui::Pos2,
    ) -> Option<usize> {
        if !self.props_shown() {
            return None;
        }
        let ray = self.pointer_ray(rect, pos)?;
        let (index, distance) = self.props.pick(scene, &ray)?;
        let model = scene.cast(&ray).map_or(f64::INFINITY, |(_, t)| t);
        (distance <= model).then_some(index)
    }

    /// Starts a drag when the press lands on a reference model; returns whether it did.
    pub(super) fn begin_prop_drag(
        &mut self,
        scene: &Scene,
        rect: egui::Rect,
        pos: egui::Pos2,
    ) -> bool {
        if !self.props.drag_to_move {
            return false;
        }
        let Some(index) = self.pick_prop(scene, rect, pos) else {
            return false;
        };
        self.props.selected = Some(index);
        self.props.dragging = Some(index);
        true
    }

    /// Slides the dragged model on its base plane; Shift moves it vertically.
    pub(super) fn drag_prop(&mut self, ctx: &egui::Context, scene: &Scene, rect: egui::Rect) {
        let Some(index) = self.props.dragging else {
            return;
        };
        let (delta, pos, vertical) =
            ctx.input(|i| (i.pointer.delta(), i.pointer.latest_pos(), i.modifiers.shift));
        let Some(pos) = pos else {
            return;
        };
        if delta == egui::Vec2::ZERO {
            return;
        }
        let (Some(from), Some(to)) = (
            self.pointer_ray(rect, pos - delta),
            self.pointer_ray(rect, pos),
        ) else {
            return;
        };
        let Some(prop) = self.props.props.get_mut(index) else {
            self.props.dragging = None;
            return;
        };
        let mut moved = [0.; 3];
        if vertical {
            moved[2] = -delta.y as f64 * 2. / (rect.height().max(1.) as f64 * self.camera.zoom);
        } else {
            let base = props::to_display(scene, prop.world_bounds().0)[2];
            let hit = |ray: &Ray| -> [f64; 3] {
                if ray.direction[2].abs() > 0.05 {
                    let t = (base - ray.origin[2]) / ray.direction[2];
                    std::array::from_fn(|i| ray.origin[i] + ray.direction[i] * t)
                } else {
                    ray.origin
                }
            };
            let (a, b) = (hit(&from), hit(&to));
            moved = [b[0] - a[0], b[1] - a[1], 0.];
        }
        for (position, step) in prop.placement.position_mm.iter_mut().zip(moved) {
            *position =
                (*position + step * scene.scale_mm).clamp(-MAX_PLACEMENT_MM, MAX_PLACEMENT_MM);
        }
    }

    pub(super) fn reference_model_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        super::tool_rail::note(ui, "Decorative context such as books, a TV or furniture. Display only: never exported, saved, analysed or optimized.");
        self.shape_controls(ui);
        ui.separator();
        ui.label("Import a file");
        ui.add(
            egui::TextEdit::singleline(&mut self.props.import_path)
                .hint_text("GLB, glTF, STL, OBJ or 3MF path")
                .desired_width(f32::INFINITY),
        );
        let path = std::path::PathBuf::from(self.props.import_path.trim());
        if props::needs_units(&path) {
            egui::ComboBox::from_id_salt("reference-units")
                .selected_text(
                    self.props
                        .import_units
                        .map_or("Choose input units", unit_label),
                )
                .show_ui(ui, |ui| {
                    for unit in [
                        LengthUnit::Millimetres,
                        LengthUnit::Centimetres,
                        LengthUnit::Metres,
                        LengthUnit::Inches,
                    ] {
                        ui.selectable_value(
                            &mut self.props.import_units,
                            Some(unit),
                            unit_label(unit),
                        );
                    }
                });
        } else if crate::uses_embedded_units(&path) {
            ui.small("3MF uses its embedded units");
        } else {
            ui.small("glTF: metres and +Y up, converted to mm and +Z up; materials and PNG/JPEG textures kept");
        }
        ui.horizontal_wrapped(|ui| {
            let ready = !self.props.loading()
                && !self.props.import_path.trim().is_empty()
                && (!props::needs_units(&path) || self.props.import_units.is_some());
            if ui
                .add_enabled(ready, egui::Button::new("Import reference model"))
                .clicked()
            {
                self.props.start_import(ctx);
            }
            if self.props.loading() {
                ui.spinner();
            }
        });
        if let Some(error) = &self.props.error {
            ui.colored_label(Color32::from_rgb(255, 150, 135), error);
        }
        ui.small(format!(
            "{} / {MAX_PROPS} placed · {} / {MAX_PROP_TRIANGLES} triangles",
            self.props.props.len(),
            self.props.total_triangles()
        ));
        let mut toggled = None;
        for (index, prop) in self.props.props.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut prop.visible, "").on_hover_text("Show");
                let label = format!(
                    "{} · {} faces",
                    prop.label,
                    prop.geometry.mesh.triangles.len()
                );
                if ui
                    .selectable_label(self.props.selected == Some(index), label)
                    .clicked()
                {
                    toggled = Some(index);
                }
            });
        }
        if let Some(index) = toggled {
            self.props.selected = (self.props.selected != Some(index)).then_some(index);
        }
        ui.checkbox(
            &mut self.props.drag_to_move,
            "Drag reference models in the viewport",
        );
        ui.small("Drag slides a model on its base; Shift+drag lifts it; drag elsewhere orbits.");
        self.selected_prop_controls(ui);
        super::tool_rail::note(ui, "Tip: export decorative assets from Blender as GLB (File → Export → glTF 2.0). FBX, .blend and OBJ .mtl textures are not read.");
    }

    fn shape_controls(&mut self, ui: &mut egui::Ui) {
        ui.label("Add a shape");
        let spec = &mut self.props.new_shape;
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("new-shape-kind")
                .selected_text(spec.kind.label())
                .show_ui(ui, |ui| {
                    for kind in ShapeKind::ALL {
                        ui.selectable_value(&mut spec.kind, kind, kind.label());
                    }
                });
            let fields: &[(usize, &str)] = match spec.kind {
                ShapeKind::Box => &[(0, "W"), (1, "D"), (2, "H")],
                ShapeKind::Cylinder => &[(0, "Ø"), (2, "H")],
            };
            for (axis, name) in fields {
                ui.label(*name);
                ui.add(
                    egui::DragValue::new(&mut spec.size_mm[*axis])
                        .speed(0.5)
                        .range(MIN_SHAPE_MM..=MAX_SHAPE_MM)
                        .suffix(" mm"),
                );
            }
        });
        if ui
            .add_enabled(self.model.is_some(), egui::Button::new("Add shape"))
            .clicked()
        {
            let scene = self.model.as_ref().map(|m| {
                self.preview
                    .as_ref()
                    .map_or(m.base.scene.clone(), |p| p.scene.clone())
            });
            match self.props.add_shape(self.props.new_shape, scene.as_deref()) {
                Ok(name) => self.status = format!("Added {name} · display only, not exported"),
                Err(error) => self.props.error = Some(error),
            }
        }
    }

    fn selected_prop_controls(&mut self, ui: &mut egui::Ui) {
        let Some(index) = self.props.selected.filter(|i| *i < self.props.props.len()) else {
            return;
        };
        let nudge = self.props.nudge_mm;
        let prop = &mut self.props.props[index];
        ui.separator();
        ui.add(egui::TextEdit::singleline(&mut prop.label).desired_width(f32::INFINITY));
        if let Some(mut spec) = prop.shape {
            ui.horizontal(|ui| {
                ui.label("Size (mm)");
                let fields: &[(usize, &str)] = match spec.kind {
                    ShapeKind::Box => &[(0, "W"), (1, "D"), (2, "H")],
                    ShapeKind::Cylinder => &[(0, "Ø"), (2, "H")],
                };
                for (axis, name) in fields {
                    ui.label(*name);
                    ui.add(
                        egui::DragValue::new(&mut spec.size_mm[*axis])
                            .speed(0.5)
                            .range(MIN_SHAPE_MM..=MAX_SHAPE_MM),
                    );
                }
            });
            if Some(spec.clamped()) != prop.shape {
                prop.resize(spec);
            }
        } else {
            ui.small(format!(
                "{} · SHA-256 {}…",
                prop.geometry.file_name,
                &prop.geometry.sha256[..12.min(prop.geometry.sha256.len())]
            ));
        }
        egui::Grid::new("reference-placement")
            .num_columns(4)
            .show(ui, |ui| {
                ui.label("Position (mm)");
                for value in &mut prop.placement.position_mm {
                    ui.add(
                        egui::DragValue::new(value)
                            .speed(0.5)
                            .range(-MAX_PLACEMENT_MM..=MAX_PLACEMENT_MM),
                    );
                }
                ui.end_row();
                ui.label("Rotation (°)");
                for value in &mut prop.placement.rotation_deg {
                    ui.add(egui::DragValue::new(value).speed(1.).range(-360.0..=360.0));
                }
                ui.end_row();
            });
        ui.horizontal(|ui| {
            ui.label("Scale");
            ui.add(
                egui::DragValue::new(&mut prop.placement.scale)
                    .speed(0.01)
                    .range(MIN_PROP_SCALE..=MAX_PROP_SCALE),
            );
            if ui.button("Turn 90°").clicked() {
                prop.placement.rotation_deg[2] = (prop.placement.rotation_deg[2] + 90.) % 360.;
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (axis, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                if ui.small_button(format!("−{name}")).clicked() {
                    prop.placement.position_mm[axis] -= nudge;
                }
                if ui.small_button(format!("+{name}")).clicked() {
                    prop.placement.position_mm[axis] += nudge;
                }
            }
        });
        if prop.geometry.has_materials {
            ui.checkbox(&mut prop.use_materials, "Use file materials and textures");
        }
        if !prop.use_materials {
            ui.horizontal(|ui| {
                ui.label("Colour");
                egui::color_picker::color_edit_button_srgba(
                    ui,
                    &mut prop.color,
                    egui::color_picker::Alpha::Opaque,
                );
            });
        }
        for note in &prop.geometry.notes {
            ui.small(note);
        }
        ui.horizontal(|ui| {
            ui.label("Nudge step");
            ui.add(
                egui::DragValue::new(&mut self.props.nudge_mm)
                    .speed(0.1)
                    .range(0.1..=1000.)
                    .suffix(" mm"),
            );
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Drop onto model").clicked() {
                let scene = self.model.as_ref().map(|m| {
                    self.preview
                        .as_ref()
                        .map_or(m.base.scene.clone(), |p| p.scene.clone())
                });
                if let Some(z) = scene.and_then(|s| self.props.drop_onto(index, &s)) {
                    self.status = format!("Reference model rests at Z = {z:.2} mm · display only");
                }
            }
            if ui.button("Duplicate").clicked() {
                if let Err(error) = self.props.duplicate_selected() {
                    self.props.error = Some(error);
                }
            }
            if ui.button("Remove").clicked() {
                self.props.remove_selected();
            }
        });
    }
}
