//! Optimization: free-angle orientation suggestions applied as the Model-stage pose.
use super::{JobResult, Pending, Viewer};
use dpo_mesh::Mesh;
use dpo_optimize::orientation::{self, ManualOrientation};
use dpo_optimize::orientation_search::{self, Origin, Report, Request};
use dpo_optimize::{bridges, overhang, support_landing};
use eframe::egui::{self, Color32};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};

/// Bridge-aware vertical support columns for one pose (geometric proxy).
#[derive(Clone, Copy, Debug)]
pub(super) struct SupportSummary {
    pub bridge_mm2: f64,
    pub over_bed_mm2: f64,
    pub over_part_mm2: f64,
    pub tallest_mm: f64,
}

impl SupportSummary {
    fn line(&self) -> String {
        format!(
            "supports {:.1} mm² over the bed · {:.1} mm² on the part · tallest {:.1} mm · bridges {:.1} mm²",
            self.over_bed_mm2, self.over_part_mm2, self.tallest_mm, self.bridge_mm2
        )
    }
}

/// A finished search and exactly what it compared against.
pub(super) struct Ready {
    pub source_sha256: String,
    pub request: Request,
    pub max_bridge_mm: f64,
    pub report: Arc<Report>,
    /// The current pose's support summary, then one per suggestion.
    pub current_support: SupportSummary,
    pub supports: Vec<SupportSummary>,
}

/// Maps overhangs, bridge candidates and support landing for `pose` of `source`.
fn support_summary(
    source: &Mesh,
    pose: ManualOrientation,
    angle_deg: f64,
    max_bridge_mm: f64,
    cancelled: &impl Fn() -> bool,
) -> Result<SupportSummary, dpo_optimize::Error> {
    let posed;
    let mesh = if pose.is_identity() {
        source
    } else {
        posed = orientation::orient(source, pose)?.mesh;
        &posed
    };
    let map = overhang::overhang_map(mesh, angle_deg, cancelled)?;
    let bridged = bridges::classify_bridges(mesh, &map, max_bridge_mm, cancelled)?;
    let landing = support_landing::support_landing(mesh, &map, Some(&bridged), cancelled)?;
    Ok(SupportSummary {
        bridge_mm2: bridged.bridge_area_mm2,
        over_bed_mm2: landing.over_bed_area_mm2,
        over_part_mm2: landing.over_part_area_mm2,
        tallest_mm: landing.tallest_column_mm,
    })
}

#[derive(Default)]
pub(super) struct SuggestState {
    pub ready: Option<Ready>,
    progress: Arc<AtomicUsize>,
}

fn same_request(a: &Request, b: &Request) -> bool {
    a.build_envelope_mm == b.build_envelope_mm
        && a.overhang_angle_from_vertical_deg == b.overhang_angle_from_vertical_deg
        && a.current.normalized() == b.current.normalized()
}

impl Viewer {
    fn suggestion_request(&self) -> Option<Request> {
        let model = self.model.as_ref()?;
        Some(Request {
            build_envelope_mm: self.optimizer.options.build_envelope_mm,
            overhang_angle_from_vertical_deg: self
                .optimizer
                .options
                .overhang_angle_from_vertical_deg,
            current: model.base.orientation,
        })
    }

    /// The finished search, only while model, pose, envelope and angle are unchanged.
    pub(super) fn current_suggestions(&self) -> Option<&Ready> {
        let ready = self.suggest.ready.as_ref()?;
        let model = self.model.as_ref()?;
        let request = self.suggestion_request()?;
        (ready.source_sha256 == model.base.frame_sha256
            && same_request(&ready.request, &request)
            && ready.max_bridge_mm == self.overhang.max_bridge_mm)
            .then_some(ready)
    }

    pub(super) fn start_suggestions(&mut self, ctx: &egui::Context) {
        let (Some(model), Some(request)) = (&self.model, self.suggestion_request()) else {
            return;
        };
        if self.pending.is_some() || !self.optimizer.options.allow_reorientation {
            return;
        }
        let (mesh, source_sha256) = (model.frame_mesh().clone(), model.base.frame_sha256.clone());
        let max_bridge_mm = self.overhang.max_bridge_mm;
        let progress = Arc::new(AtomicUsize::new(0));
        self.suggest.progress = progress.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let (tx, rx) = mpsc::channel();
        let repaint = ctx.clone();
        self.error = None;
        self.status = "Searching free-angle orientations…".into();
        std::thread::spawn(move || {
            let result = orientation_search::suggest(&mesh, &request, |done, _| {
                progress.store(done, Ordering::Relaxed);
                repaint.request_repaint();
                !flag.load(Ordering::Relaxed)
            })
            .and_then(|report| {
                let cancelled = || flag.load(Ordering::Relaxed);
                let angle = request.overhang_angle_from_vertical_deg;
                let summary = |pose| support_summary(&mesh, pose, angle, max_bridge_mm, &cancelled);
                let current_support = summary(report.current.orientation)?;
                let supports = report
                    .suggestions
                    .iter()
                    .map(|s| summary(s.orientation))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(JobResult::Suggested(Box::new(Ready {
                    source_sha256,
                    request,
                    max_bridge_mm,
                    report: Arc::new(report),
                    current_support,
                    supports,
                })))
            })
            .map_err(|e| e.to_string());
            let _ = tx.send(result);
            repaint.request_repaint();
        });
        self.pending = Some(Pending {
            receiver: rx,
            cancel: Some(cancel),
            label: "free-angle search",
        });
    }

    pub(super) fn accept_suggestions(&mut self, ready: Ready) {
        let fitting = ready
            .report
            .suggestions
            .iter()
            .filter(|s| s.fits_envelope)
            .count();
        self.status = format!(
            "{} orientation suggestions ({fitting} fit the envelope) from {} poses · geometric proxy",
            ready.report.suggestions.len(),
            ready.report.poses_evaluated
        );
        self.suggest.ready = Some(ready);
    }

    pub(super) fn suggestion_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let allowed = self.optimizer.options.allow_reorientation;
        if !allowed {
            ui.small("Tick Allow whole-part rotation above to search.");
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    allowed && self.model.is_some() && self.pending.is_none(),
                    egui::Button::new("Suggest orientations"),
                )
                .clicked()
            {
                self.start_suggestions(ctx);
            }
            if self
                .pending
                .as_ref()
                .is_some_and(|p| p.label == "free-angle search")
            {
                ui.spinner();
                ui.label(format!(
                    "{} poses",
                    self.suggest.progress.load(Ordering::Relaxed)
                ));
            }
        });
        let Some(ready) = self.current_suggestions() else {
            if self.suggest.ready.is_some() {
                ui.colored_label(
                    Color32::from_rgb(255, 175, 100),
                    "The model, pose, envelope, overhang angle or bridge span changed. Search again to compare.",
                );
            }
            return;
        };
        let report = ready.report.clone();
        let (current_support, supports) = (ready.current_support, ready.supports.clone());
        let line = |m: &dpo_optimize::ProxyMetrics| {
            format!(
                "overhang {:.1} mm² · height {:.1} mm · bed contact {:.1} mm²",
                m.overhang_area_proxy_mm2, m.build_height_mm, m.bed_contact_area_mm2
            )
        };
        ui.label(format!("Current pose: {}", line(&report.current.metrics)));
        ui.small(current_support.line());
        let locked = self.orientation_locked();
        let mut chosen = None;
        for (index, suggestion) in report.suggestions.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                let origin = match suggestion.origin {
                    Origin::FlatFace => "flat face down",
                    Origin::Sweep => "tilted",
                    Origin::Current => "current",
                };
                let mut tags = vec![origin];
                if suggestion.pareto {
                    tags.push("Pareto");
                }
                if !suggestion.fits_envelope {
                    tags.push("does not fit");
                }
                ui.label(format!("#{} · {}", index + 1, tags.join(" · ")));
                if ui
                    .add_enabled(
                        locked.is_none(),
                        egui::Button::new(format!("Use #{}", index + 1)),
                    )
                    .on_hover_text(
                        "Apply as the Model-stage orientation; later stages start from it",
                    )
                    .clicked()
                {
                    chosen = Some(suggestion.orientation);
                }
            });
            ui.small(format!(
                "{} · footprint {:.1} × {:.1} mm",
                line(&suggestion.metrics),
                suggestion.footprint_mm[0],
                suggestion.footprint_mm[1]
            ));
            if let Some(support) = supports.get(index) {
                ui.small(support.line());
            }
        }
        if let Some(reason) = locked {
            ui.colored_label(Color32::from_rgb(255, 175, 100), reason);
        }
        super::tool_rail::note(ui, "Geometric proxy: ranked by overhang area and height, resting on the lowest point. Support lines drop vertical columns from non-bridge overhangs at the overhang map's bridge span; no slicer supports, print time or strength.");
        if let Some(orientation) = chosen {
            self.request_orientation(orientation, ctx);
        }
    }
}
