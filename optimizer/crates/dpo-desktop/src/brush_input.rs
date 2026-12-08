//! Pointer-event routing and bounded per-frame work for interpolated brush strokes.
use super::{Panel, Viewer};
use crate::brush_disk::Sample;
use crate::brush_path::BrushPath;
use crate::selection::{Operation, Tool};
use eframe::egui::{self, Event, PointerButton, Rect, Response};
use std::time::{Duration, Instant};

const MAX_SAMPLES_PER_FRAME: usize = 32;
const MAX_SITES_PER_FRAME: usize = 512;
const QUERY_BUDGET: Duration = Duration::from_millis(4);

impl Viewer {
    pub(super) fn brush_input(&mut self, ctx: &egui::Context, rect: Rect, response: &Response) {
        let available = !self.section_active()
            && self.panel == Some(Panel::Structure)
            && self.preview.is_none()
            && self.pending.is_none()
            && self.model.is_some()
            && self.face_selection.tool == Tool::Brush;
        if !self.face_selection.is_painting() {
            self.brush_path = None;
        }
        if !available
            || !ctx.input(|i| i.focused)
            || ctx.input(|i| i.key_pressed(egui::Key::Escape))
            || self.brush_path.as_ref().is_some_and(|p| p.rect != rect)
        {
            if self.face_selection.is_painting() {
                self.cancel_brush();
            }
            return;
        }
        // Preserve every pointer event in a frame. Read the input before querying
        // layers or requesting focus, which need a separate egui context lock.
        let events: Vec<_> = ctx.input(|input| {
            input
                .events
                .iter()
                .filter(|event| {
                    matches!(
                        event,
                        Event::PointerButton { .. } | Event::PointerMoved(_) | Event::PointerGone
                    )
                })
                .cloned()
                .collect()
        });
        let mut request_focus = false;
        let result = (|| -> Result<(), String> {
            for event in &events {
                match event {
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers,
                    } if self.brush_path.is_none()
                        && response.enabled()
                        && response.interact_rect.contains(*pos)
                        && ctx.layer_id_at(*pos) == Some(response.layer_id) =>
                    {
                        request_focus = true;
                        let operation = if modifiers.alt {
                            Operation::Remove
                        } else if modifiers.shift {
                            Operation::Add
                        } else {
                            self.face_selection.operation
                        };
                        self.face_selection.begin_stroke(operation);
                        let mut path =
                            BrushPath::new(rect, self.face_selection.brush_radius_pixels)?;
                        path.push(Some(*pos))?;
                        self.brush_path = Some(path);
                    }
                    Event::PointerMoved(pos) => {
                        if let Some(path) = &mut self.brush_path {
                            path.push(Some(*pos))?;
                        }
                    }
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: false,
                        ..
                    } => {
                        if let Some(path) = &mut self.brush_path {
                            path.push(Some(*pos))?;
                            path.released = true;
                        }
                    }
                    Event::PointerGone => {
                        if let Some(path) = &mut self.brush_path {
                            path.push(None)?;
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })();
        if request_focus {
            response.request_focus();
        }
        if let Err(error) = result {
            self.cancel_brush();
            self.error = Some(error);
            return;
        }
        let (Some(path), Some(model)) = (&mut self.brush_path, &self.model) else {
            return;
        };
        path.released |= !ctx.input(|i| i.pointer.primary_down());
        let started = Instant::now();
        let aspect = rect.width().max(1.) as f64 / rect.height().max(1.) as f64;
        let mut faces = Vec::new();
        let mut queries = 0;
        for _ in 0..MAX_SITES_PER_FRAME {
            let point = match path.next_sample() {
                Ok(Sample::Point(point)) => point,
                Ok(Sample::Skipped) => {
                    if started.elapsed() >= QUERY_BUDGET {
                        break;
                    }
                    continue;
                }
                Ok(Sample::Done) => break,
                Err(error) => {
                    self.cancel_brush();
                    self.error = Some(error);
                    return;
                }
            };
            queries += 1;
            let ndc = [
                ((point.x - rect.left()) / rect.width() * 2. - 1.) as f64,
                (1. - (point.y - rect.top()) / rect.height() * 2.) as f64,
            ];
            if let Some(face) = self.camera.pick(&model.base.scene, ndc, aspect) {
                self.selected = Some(face);
                faces.push(face);
            }
            // Cooperative budget: an individual query cannot be preempted.
            if queries >= MAX_SAMPLES_PER_FRAME || started.elapsed() >= QUERY_BUDGET {
                break;
            }
        }
        faces.sort_unstable();
        faces.dedup();
        if let Err(error) = self.face_selection.paint(&model.mesh, &faces) {
            self.cancel_brush();
            self.error = Some(error);
            return;
        }
        if path.released && path.is_empty() {
            self.face_selection.finish_stroke();
            self.brush_path = None;
            self.status = format!(
                "{} source faces selected · brush stroke complete",
                self.face_selection.current.count
            );
            self.error = None;
        } else if !path.is_empty() {
            self.status = if path.released {
                "Finishing brush stroke · Escape cancels"
            } else {
                "Painting sampled path · Escape cancels"
            }
            .into();
            ctx.request_repaint();
        }
    }

    fn cancel_brush(&mut self) {
        self.face_selection.cancel_stroke();
        self.brush_path = None;
        self.status = "Brush stroke cancelled · previous selection restored".into();
    }
}
