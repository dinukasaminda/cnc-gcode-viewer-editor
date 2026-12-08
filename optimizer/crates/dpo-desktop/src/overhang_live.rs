//! Background overhang maps for the displayed geometry, refreshed on demand.
//!
//! One worker runs at a time. A newer request (geometry or angle) cancels the
//! previous one, and results are only shown for the exact request they measured.
use dpo_mesh::Mesh;
use dpo_optimize::bridges::{self, BridgeMap};
use dpo_optimize::overhang::{self, FaceClass, OverhangMap};
use dpo_optimize::support_landing::{self, LandingMap};
use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

#[derive(Clone)]
pub struct Request {
    pub mesh: Arc<Mesh>,
    pub angle_deg: f64,
    pub max_bridge_mm: f64,
}

impl Request {
    pub fn matches(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.mesh, &other.mesh)
            && self.angle_deg == other.angle_deg
            && self.max_bridge_mm == other.max_bridge_mm
    }
}

pub struct Completed {
    pub request: Request,
    pub map: OverhangMap,
    pub bridges: BridgeMap,
    pub landing: LandingMap,
    /// Per face: -3 support columns rest here, -2 bridge candidate, -1 bed
    /// contact, 0 self-supporting, (0.05, 1] overhang severity.
    pub values: Arc<Vec<f32>>,
}

struct Worker {
    request: Request,
    receiver: Receiver<Result<Completed, String>>,
    cancel: Arc<AtomicBool>,
}

pub struct OverhangState {
    pub enabled: bool,
    /// Longest span classified as a bridge candidate, in millimetres.
    pub max_bridge_mm: f64,
    pub result: Option<Completed>,
    pub error: Option<String>,
    worker: Option<Worker>,
}

impl Default for OverhangState {
    fn default() -> Self {
        Self {
            enabled: false,
            max_bridge_mm: 20.,
            result: None,
            error: None,
            worker: None,
        }
    }
}

/// Encodes classes for the shader; overhangs stay strictly positive at the threshold.
pub fn face_values(map: &OverhangMap, bridges: &BridgeMap, landing: &LandingMap) -> Vec<f32> {
    map.faces
        .iter()
        .zip(bridges.bridge.iter().zip(&landing.landing))
        .map(|(face, (bridge, landed))| match face.class {
            FaceClass::BedContact => -1.,
            FaceClass::SelfSupporting if *landed => -3.,
            FaceClass::SelfSupporting => 0.,
            FaceClass::Overhang if *bridge => -2.,
            FaceClass::Overhang => 0.05 + 0.95 * face.severity as f32,
        })
        .collect()
}

impl OverhangState {
    pub fn running(&self) -> bool {
        self.worker.is_some()
    }

    pub fn current(&self, request: &Request) -> Option<&Completed> {
        self.result.as_ref().filter(|r| r.request.matches(request))
    }

    /// Polls the worker and starts one for `desired` when no matching result exists.
    pub fn update(&mut self, desired: Option<Request>, ctx: &egui::Context) {
        if let Some(worker) = &self.worker {
            let received = match worker.receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Overhang worker ended unexpectedly".into()))
                }
            };
            if let Some(result) = received {
                let cancelled = worker.cancel.load(Ordering::Relaxed);
                self.worker = None;
                if !cancelled {
                    match result {
                        Ok(completed) => {
                            self.result = Some(completed);
                            self.error = None;
                        }
                        Err(error) => self.error = Some(error),
                    }
                }
            }
        }
        let Some(request) = desired else {
            if let Some(worker) = self.worker.take() {
                worker.cancel.store(true, Ordering::Relaxed);
            }
            return;
        };
        if self.current(&request).is_some() {
            return;
        }
        if let Some(worker) = &self.worker {
            if worker.request.matches(&request) {
                return;
            }
            worker.cancel.store(true, Ordering::Relaxed);
            self.worker = None;
        }
        if self.error.is_some()
            && self
                .result
                .as_ref()
                .is_some_and(|r| r.request.matches(&request))
        {
            return;
        }
        let (tx, receiver) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let task = request.clone();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let result =
                overhang::overhang_map(&task.mesh, task.angle_deg, || flag.load(Ordering::Relaxed))
                    .and_then(|map| {
                        let bridges = bridges::classify_bridges(
                            &task.mesh,
                            &map,
                            task.max_bridge_mm,
                            || flag.load(Ordering::Relaxed),
                        )?;
                        let landing = support_landing::support_landing(
                            &task.mesh,
                            &map,
                            Some(&bridges),
                            || flag.load(Ordering::Relaxed),
                        )?;
                        Ok(Completed {
                            values: Arc::new(face_values(&map, &bridges, &landing)),
                            map,
                            bridges,
                            landing,
                            request: task,
                        })
                    })
                    .map_err(|e| e.to_string());
            let _ = tx.send(result);
            repaint.request_repaint();
        });
        self.worker = Some(Worker {
            request,
            receiver,
            cancel,
        });
    }
}
