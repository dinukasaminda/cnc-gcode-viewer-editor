//! Optimization: overhang map of the displayed geometry (Phase 5 support proxy).
use super::{Panel, Viewer};
use crate::overhang_live::Request;
use crate::renderer::{FaceOverlay, OverlayKind};
use eframe::egui::{self, Color32};

impl Viewer {
    fn overhang_request(&self) -> Option<Request> {
        if self.panel != Some(Panel::Optimize) || !self.overhang.enabled {
            return None;
        }
        Some(Request {
            mesh: self.displayed_mesh()?.clone(),
            angle_deg: self.optimizer.options.overhang_angle_from_vertical_deg,
            max_bridge_mm: self.overhang.max_bridge_mm,
        })
    }

    pub(super) fn overhang_tick(&mut self, ctx: &egui::Context) {
        let request = self.overhang_request();
        self.overhang.update(request, ctx);
        if self.overhang.running() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    pub(super) fn overhang_overlay(&self) -> Option<FaceOverlay> {
        let current = self.overhang.current(&self.overhang_request()?)?;
        Some(FaceOverlay {
            values: current.values.clone(),
            scale: 1.,
            kind: OverlayKind::Overhang,
        })
    }

    pub(super) fn overhang_controls(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(
            &mut self.overhang.enabled,
            "Show overhang map on the displayed geometry",
        );
        if !self.overhang.enabled {
            ui.small("Colours faces that would need support at the screening overhang angle.");
            return;
        }
        ui.small(format!(
            "Faces steeper than {:.0}° from vertical, resting on the lowest point",
            self.optimizer.options.overhang_angle_from_vertical_deg
        ));
        ui.horizontal(|ui| {
            ui.label("Max bridge span");
            ui.add(
                egui::DragValue::new(&mut self.overhang.max_bridge_mm)
                    .speed(0.5)
                    .range(1.0..=200.0)
                    .suffix(" mm"),
            )
            .on_hover_text("Flat undersides supported at both ends within this span are shown as bridge candidates");
        });
        if let Some(error) = &self.overhang.error {
            ui.colored_label(Color32::from_rgb(255, 150, 135), error);
        }
        let Some(request) = self.overhang_request() else {
            return;
        };
        let Some(current) = self.overhang.current(&request) else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Mapping overhangs…");
            });
            return;
        };
        let map = &current.map;
        let share = if map.surface_area_mm2 > 0. {
            map.overhang_area_mm2 / map.surface_area_mm2 * 100.
        } else {
            0.
        };
        ui.label(format!(
            "{}: {:.1} mm² overhang ({share:.1}% of surface, {} faces)",
            self.displayed_geometry_label(),
            map.overhang_area_mm2,
            map.overhang_faces
        ));
        ui.label(format!("Bed contact {:.1} mm²", map.bed_contact_area_mm2));
        let bridges = &current.bridges;
        if bridges.spans_mm.is_empty() {
            ui.label(format!(
                "No bridge candidates within {:.0} mm",
                bridges.max_span_mm
            ));
        } else {
            let longest = bridges.spans_mm.iter().copied().fold(0., f64::max);
            ui.label(format!(
                "Bridge candidates {:.1} mm² in {} region(s), longest span {longest:.1} mm · remaining overhang {:.1} mm²",
                bridges.bridge_area_mm2,
                bridges.spans_mm.len(),
                (map.overhang_area_mm2 - bridges.bridge_area_mm2).max(0.)
            ));
        }
        let landing = &current.landing;
        if landing.samples > 0 {
            ui.label(format!(
                "Support columns: {:.1} mm² over the bed, {:.1} mm² resting on the part ({} face(s) marked), tallest {:.1} mm",
                landing.over_bed_area_mm2,
                landing.over_part_area_mm2,
                landing.landing_faces,
                landing.tallest_column_mm
            ));
        } else {
            ui.label("No support columns needed outside bridge candidates");
        }
        if let (Some(report), Some(index)) = (&self.optimizer.result, self.optimizer.chosen) {
            let baseline = report.candidates.first().and_then(|c| c.proxy_metrics);
            let chosen = report.candidates.get(index).and_then(|c| c.proxy_metrics);
            if let (Some(before), Some(after)) = (baseline, chosen) {
                ui.label(format!(
                    "Screened: original {:.1} mm² → candidate {:02} {:.1} mm²",
                    before.overhang_area_proxy_mm2,
                    index + 1,
                    after.overhang_area_proxy_mm2
                ));
                ui.small("Use Show original / Show optimized above to compare the maps.");
            }
        }
        ui.horizontal_wrapped(|ui| {
            for (color, text) in [
                (Color32::from_rgb(255, 158, 38), "overhang"),
                (Color32::from_rgb(224, 31, 31), "steepest"),
                (Color32::from_rgb(158, 92, 235), "bridge candidate"),
                (Color32::from_rgb(245, 107, 184), "support rests on part"),
                (Color32::from_rgb(64, 115, 242), "bed contact"),
            ] {
                ui.colored_label(color, "■");
                ui.small(text);
            }
        });
        super::tool_rail::note(ui, "Geometric proxy: bridge candidates are flat undersides supported at both ends; slicer bridge settings, cooling and material decide. Support columns drop straight down from the remaining overhangs (no tree supports, interface gaps or slicer results); not support grams or print time.");
    }
}
