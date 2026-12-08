//! Viewport rendering and camera/selection input dispatch.
use super::{Panel, Viewer};
use crate::renderer;
use crate::scene::Camera;
use eframe::egui::{self, Color32};

impl Viewer {
    /// GPU draw description of the current view; offscreen renders adjust a copy.
    pub(super) fn mesh_callback(
        &self,
        scene: &std::sync::Arc<crate::scene::Scene>,
        aspect: f64,
    ) -> renderer::MeshCallback {
        self.mesh_callback_for(&self.camera, scene, aspect)
    }

    /// Like `mesh_callback`, seen through `camera` (for fixed product views).
    pub(super) fn mesh_callback_for(
        &self,
        camera: &Camera,
        scene: &std::sync::Arc<crate::scene::Scene>,
        aspect: f64,
    ) -> renderer::MeshCallback {
        let mut uniform = camera.uniform(
            aspect,
            self.mode,
            if self.section_active()
                || (self.panel == Some(Panel::Structure) && self.preview.is_none())
            {
                None
            } else {
                self.selected
            },
        );
        if self.section_active() {
            uniform[4] = self.section.clip_plane(scene.half_extent);
        }
        let mut callback = renderer::MeshCallback {
            scene: scene.clone(),
            cap: if self.section_active() && self.section.fill_cut {
                self.section.result.as_ref().and_then(|s| s.cap.vertices())
            } else {
                None
            },
            uniform,
            show_bounds: self.bounds,
            selection: self.face_selection.current.flags.clone(),
            show_selection: self.panel == Some(Panel::Structure) && self.source_faces_shown(),
            presentation: self.presentation(scene),
            face_overlay: self
                .deviation_overlay()
                .or_else(|| self.overhang_overlay())
                .or_else(|| self.load_overlay()),
            props: {
                let mut draws = self.prop_draws(scene);
                draws.extend(self.body_draws(scene));
                draws.extend(self.topology_draws(scene));
                draws
            },
            show_model: !self.topology_hides_model(),
            show_table: true,
            model_color: (self.panel == Some(Panel::Inspect) && self.showroom.highlight).then(
                || {
                    let [r, g, b, _] = self.showroom.model_color.to_normalized_gamma_f32();
                    [r, g, b].map(crate::showroom::srgb_to_linear)
                },
            ),
        };
        if self.render_preview_active() {
            self.apply_render_content(&mut callback, scene);
        }
        callback
    }

    pub(super) fn viewport(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(13, 19, 28))
                    .inner_margin(12.),
            )
            .show(ctx, |ui| {
                if self.robot_lab.open {
                    let (rect, response) =
                        ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
                    self.robot_canvas(ui, rect, &response);
                    return;
                }
                egui::TopBottomPanel::bottom("canvas-navigation")
                    .frame(
                        egui::Frame::new()
                            .fill(Color32::from_rgb(22, 29, 38))
                            .inner_margin(6.),
                    )
                    .show_inside(ui, |ui| self.viewport_navigation(ui));
                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
                // Arrow keys orbit the focused canvas instead of moving UI focus
                // into the adjacent tool panel. Tab remains available to leave it.
                if response.has_focus() {
                    ui.memory_mut(|memory| {
                        memory.set_focus_lock_filter(
                            response.id,
                            egui::EventFilter {
                                horizontal_arrows: true,
                                vertical_arrows: true,
                                ..Default::default()
                            },
                        );
                    });
                }
                let brush_available = !self.section_active()
                    && self.panel == Some(Panel::Structure)
                    && self.source_faces_shown()
                    && self.pending.is_none()
                    && self.face_selection.tool == crate::selection::Tool::Brush;
                if self.face_selection.is_painting()
                    && (!brush_available
                        || !ctx.input(|i| i.focused)
                        || ctx.input(|i| i.key_pressed(egui::Key::Escape)))
                {
                    self.face_selection.cancel_stroke();
                    self.status = "Brush stroke cancelled · previous selection restored".into();
                }
                if !self.face_selection.is_painting()
                    && (!ctx.wants_keyboard_input() || response.has_focus())
                    && ctx.input(|i| i.key_pressed(egui::Key::F))
                {
                    self.camera = Camera::default();
                    self.fit_requested = true;
                }
                let displayed = self.model.as_ref().map(|m| {
                    self.preview
                        .as_ref()
                        .map_or(m.base.scene.clone(), |p| p.scene.clone())
                });
                if let Some(scene) = &displayed {
                    if !brush_available && response.drag_started_by(egui::PointerButton::Primary) {
                        if let Some(origin) = ctx.input(|i| i.pointer.press_origin()) {
                            self.begin_prop_drag(scene, rect, origin);
                        }
                    }
                    if self.props.dragging.is_some() {
                        if response.dragged_by(egui::PointerButton::Primary) {
                            self.drag_prop(ctx, scene, rect);
                        } else {
                            self.props.dragging = None;
                        }
                    }
                }
                if !self.face_selection.is_painting()
                    && self.props.dragging.is_none()
                    && ((!brush_available && response.dragged_by(egui::PointerButton::Primary))
                        || (brush_available && response.dragged_by(egui::PointerButton::Secondary))
                        || (response.dragged_by(egui::PointerButton::Middle)
                            && !ctx.input(|i| i.modifiers.shift)))
                {
                    let delta = ctx.input(|i| i.pointer.delta());
                    self.camera.orbit([delta.x as f64, delta.y as f64]);
                }
                if !self.face_selection.is_painting()
                    && ((!brush_available && response.dragged_by(egui::PointerButton::Secondary))
                        || (response.dragged_by(egui::PointerButton::Middle)
                            && ctx.input(|i| i.modifiers.shift)))
                {
                    let delta = ctx.input(|i| i.pointer.delta());
                    self.camera
                        .pan_pixels([delta.x as f64, delta.y as f64], rect.height() as f64);
                }
                if response.hovered() && !self.face_selection.is_painting() {
                    // Blender-style wheel: zoom; Shift+wheel pans up/down (macOS
                    // sends Shift+wheel as sideways); sideways scrolling pans.
                    let (scroll, shift) = ctx.input(|i| (i.smooth_scroll_delta, i.modifiers.shift));
                    let height = rect.height() as f64;
                    if shift {
                        let dy = (scroll.y + scroll.x) as f64;
                        self.camera.pan_pixels([0., dy], height);
                    } else {
                        self.camera.zoom_by(scroll.y as f64 * 0.002);
                        self.camera.pan_pixels([scroll.x as f64, 0.], height);
                    }
                }
                if response.has_focus() && !self.face_selection.is_painting() {
                    for (key, delta) in [
                        (egui::Key::ArrowLeft, [-8., 0.]),
                        (egui::Key::ArrowRight, [8., 0.]),
                        (egui::Key::ArrowUp, [0., -8.]),
                        (egui::Key::ArrowDown, [0., 8.]),
                    ] {
                        if ctx.input(|i| i.key_pressed(key)) {
                            self.camera.orbit(delta);
                        }
                    }
                    if ctx.input(|i| i.key_pressed(egui::Key::Plus)) {
                        self.camera.zoom_by(0.15);
                    }
                    if ctx.input(|i| i.key_pressed(egui::Key::Minus)) {
                        self.camera.zoom_by(-0.15);
                    }
                }
                let pixels_per_point = ctx.pixels_per_point();
                self.still.viewport_px =
                    [rect.width(), rect.height()].map(|v| (v * pixels_per_point).round() as u32);
                let showroom = self.showroom_active();
                if let Some(model) = &self.model {
                    let scene = self
                        .preview
                        .as_ref()
                        .map_or(&model.base.scene, |p| &p.scene);
                    let aspect = rect.width().max(1.) as f64 / rect.height().max(1.) as f64;
                    if self.fit_requested {
                        if showroom {
                            let layout = crate::showroom::Layout::new(
                                scene,
                                self.showroom.axis,
                                &self.prop_points(scene),
                            );
                            self.camera.fit_points(&layout.fit_points(), aspect);
                        } else {
                            let mut points: Vec<[f64; 3]> = scene
                                .bounds_lines
                                .iter()
                                .map(|v| [v[0], v[1], v[2]].map(f64::from))
                                .collect();
                            points.extend(self.prop_points(scene));
                            self.camera.fit_points(&points, aspect);
                        }
                        self.fit_requested = false;
                    }
                }
                self.paint_view_background(ui, rect);
                let rotation = self.model_rotation();
                self.brush_input(ctx, rect, &response);
                if let Some(model) = &self.model {
                    let scene = self
                        .preview
                        .as_ref()
                        .map_or(&model.base.scene, |p| &p.scene);
                    let aspect = rect.width().max(1.) as f64 / rect.height().max(1.) as f64;
                    if response.clicked() && !brush_available && !self.section_active() {
                        response.request_focus();
                        if let Some(index) = response
                            .interact_pointer_pos()
                            .and_then(|p| self.pick_prop(scene, rect, p))
                        {
                            self.props.selected = Some(index);
                            self.selected = None;
                        } else if let Some(p) = response.interact_pointer_pos() {
                            self.selected = self.camera.pick_posed(
                                scene,
                                [
                                    ((p.x - rect.left()) / rect.width() * 2. - 1.) as f64,
                                    (1. - (p.y - rect.top()) / rect.height() * 2.) as f64,
                                ],
                                aspect,
                                &rotation,
                            );
                        }
                    }
                    if response.clicked()
                        && self.face_selection.tool != crate::selection::Tool::Brush
                        && self.panel == Some(Panel::Structure)
                        && !self.section_active()
                        && self.source_faces_shown()
                        && self.pending.is_none()
                    {
                        let operation = ctx.input(|i| {
                            if i.modifiers.alt {
                                crate::selection::Operation::Remove
                            } else if i.modifiers.shift {
                                crate::selection::Operation::Add
                            } else {
                                self.face_selection.operation
                            }
                        });
                        let faces = self.selected.map_or(Ok(Vec::new()), |seed| {
                            model.topology.grow(
                                seed,
                                self.face_selection.tool,
                                self.face_selection.angle_degrees,
                            )
                        });
                        match faces.and_then(|faces| {
                            self.face_selection.apply(&model.mesh, &faces, operation)
                        }) {
                            Ok(()) => {
                                self.status = format!(
                                    "{} source faces selected · permissions unchanged",
                                    self.face_selection.current.count
                                )
                            }
                            Err(error) => self.error = Some(error),
                        }
                    }
                    ui.painter().add(egui_wgpu::Callback::new_paint_callback(
                        rect,
                        self.mesh_callback(scene, aspect),
                    ));
                    let clean = self.render_preview_active();
                    if !clean {
                        self.mirror_plane_outline(ui, rect, scene);
                        self.region_outline(ui, rect);
                        self.section_plane_outline(ui, rect, scene.half_extent);
                    }
                    if brush_available && response.hovered() {
                        if let Some(p) = response.hover_pos() {
                            let radius = self.brush_path.as_ref().map_or(
                                self.face_selection.brush_radius_pixels,
                                crate::brush_path::BrushPath::radius,
                            );
                            ui.painter_at(rect).circle_stroke(
                                p,
                                if radius == 0 { 5. } else { radius as f32 },
                                egui::Stroke::new(1.5, Color32::WHITE),
                            );
                            ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                        }
                    }
                    if !self.face_selection.is_painting() {
                        let cube = crate::view_cube::widget_rect(rect);
                        if let crate::view_cube::Action::Snapped =
                            crate::view_cube::show(ui, cube, &mut self.camera)
                        {
                            self.fit_requested = true;
                        }
                    }
                    if !clean {
                        let origin = rect.left_bottom() + egui::vec2(54., -48.);
                        let [right, up, _] = self.camera.basis();
                        for (axis, label, color) in [
                            (0, "X", Color32::from_rgb(255, 130, 120)),
                            (1, "Y", Color32::from_rgb(130, 220, 160)),
                            (2, "Z", Color32::from_rgb(135, 175, 255)),
                        ] {
                            let end = origin
                                + egui::vec2(right[axis] as f32 * 30., -up[axis] as f32 * 30.);
                            ui.painter()
                                .line_segment([origin, end], egui::Stroke::new(2., color));
                            ui.painter().text(
                                end + egui::vec2(5., -5.),
                                egui::Align2::CENTER_CENTER,
                                label,
                                egui::FontId::proportional(12.),
                                color,
                            );
                        }
                        ui.painter().text(
                            rect.right_bottom() - egui::vec2(12., 14.),
                            egui::Align2::RIGHT_BOTTOM,
                            if self.preview.is_some() {
                                "Optimized preview · mm · original preserved"
                            } else if model.base.modified() {
                                "Model with bodies · mm · source preserved"
                            } else if model.base.oriented() {
                                "Oriented model · mm · source preserved"
                            } else {
                                "Original model · mm · source preserved"
                            },
                            egui::FontId::proportional(12.),
                            Color32::from_gray(135),
                        );
                    }
                } else {
                    ui.painter().text(
                        rect.center() - egui::vec2(0., 20.),
                        egui::Align2::CENTER_CENTER,
                        "Inspect before you optimize",
                        egui::FontId::proportional(26.),
                        Color32::from_rgb(180, 205, 215),
                    );
                    ui.painter().text(
                        rect.center() + egui::vec2(0., 20.),
                        egui::Align2::CENTER_CENTER,
                        "Drop STL / OBJ / 3MF, then load",
                        egui::FontId::proportional(15.),
                        Color32::from_gray(145),
                    );
                }
            });
    }
}
