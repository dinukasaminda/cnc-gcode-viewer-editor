//! Background mirror-symmetry checks for the displayed geometry.
//!
//! One worker runs at a time. Results are bound to the exact mesh and plane
//! settings they measured; changed settings or geometry hide them as stale.
use dpo_mesh::symmetry::{self, Axis, MirrorPlane, SymmetryReport};
use dpo_mesh::Mesh;
use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaneChoice {
    BoundsCenter,
    SurfaceCentroid,
    Custom,
}

impl PlaneChoice {
    pub const ALL: [Self; 3] = [Self::BoundsCenter, Self::SurfaceCentroid, Self::Custom];

    pub fn label(self) -> &'static str {
        match self {
            Self::BoundsCenter => "Bounding-box centre",
            Self::SurfaceCentroid => "Surface centroid",
            Self::Custom => "Custom offset (mm)",
        }
    }
}

/// Settings that determine which plane a check measures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub axis: Axis,
    pub plane: PlaneChoice,
    pub custom_offset_mm: f64,
}

pub struct Completed {
    pub mesh: Arc<Mesh>,
    pub settings: Settings,
    pub geometry: String,
    pub report: SymmetryReport,
    pub deviation: Arc<Vec<f32>>,
}

struct Worker {
    receiver: Receiver<Result<Completed, String>>,
    cancel: Arc<AtomicBool>,
}

pub struct SymmetryState {
    pub settings: Settings,
    pub tolerance_mm: f64,
    pub show_heatmap: bool,
    pub show_plane: bool,
    pub result: Option<Completed>,
    pub error: Option<String>,
    worker: Option<Worker>,
}

impl Default for SymmetryState {
    fn default() -> Self {
        Self {
            settings: Settings {
                axis: Axis::X,
                plane: PlaneChoice::BoundsCenter,
                custom_offset_mm: 0.,
            },
            tolerance_mm: 0.1,
            show_heatmap: true,
            show_plane: true,
            result: None,
            error: None,
            worker: None,
        }
    }
}

/// Resolves the measured plane for `settings` on `mesh`.
pub fn plane(mesh: &Mesh, settings: Settings) -> Result<MirrorPlane, String> {
    let offset_mm = match settings.plane {
        PlaneChoice::BoundsCenter => symmetry::bounds_center_mm(mesh, settings.axis),
        PlaneChoice::SurfaceCentroid => symmetry::surface_centroid_mm(mesh, settings.axis),
        PlaneChoice::Custom => Ok(settings.custom_offset_mm),
    }
    .map_err(|e| e.to_string())?;
    Ok(MirrorPlane {
        axis: settings.axis,
        offset_mm,
    })
}

impl SymmetryState {
    pub fn running(&self) -> bool {
        self.worker.is_some()
    }

    /// The result, only while it still describes `mesh` with the current settings.
    pub fn current(&self, mesh: &Arc<Mesh>) -> Option<&Completed> {
        self.result
            .as_ref()
            .filter(|r| Arc::ptr_eq(&r.mesh, mesh) && r.settings == self.settings)
    }

    pub fn start(&mut self, mesh: Arc<Mesh>, geometry: String, ctx: &egui::Context) {
        self.cancel();
        self.error = None;
        let (tx, receiver) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let settings = self.settings;
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let result = plane(&mesh, settings).and_then(|plane| {
                symmetry::mirror_deviation(&mesh, plane, || flag.load(Ordering::Relaxed))
                    .map_err(|e| e.to_string())
                    .map(|report| Completed {
                        deviation: Arc::new(report.face_deviation_mm.clone()),
                        mesh,
                        settings,
                        geometry,
                        report,
                    })
            });
            let _ = tx.send(result);
            repaint.request_repaint();
        });
        self.worker = Some(Worker { receiver, cancel });
    }

    /// Cancels unfinished work; the last completed result is retained.
    pub fn cancel(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Drops results and work tied to replaced geometry.
    pub fn clear(&mut self) {
        self.cancel();
        self.result = None;
        self.error = None;
    }

    pub fn poll(&mut self) {
        let Some(worker) = &self.worker else {
            return;
        };
        let result = match worker.receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Symmetry worker ended unexpectedly".into()),
        };
        // A cancellation may race with the worker's final send.
        let cancelled = worker.cancel.load(Ordering::Relaxed);
        self.worker = None;
        if cancelled {
            return;
        }
        match result {
            Ok(completed) => self.result = Some(completed),
            Err(error) => self.error = Some(error),
        }
    }
}
