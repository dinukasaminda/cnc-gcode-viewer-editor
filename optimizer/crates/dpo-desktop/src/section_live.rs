//! One bounded section worker; superseded requests never replace the current plot.
use crate::section::{self, Section};
use dpo_mesh::Mesh;
use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone)]
pub struct Request {
    pub mesh: Arc<Mesh>,
    pub axis: usize,
    pub fraction: f64,
    pub geometry: String,
}

impl Request {
    fn matches(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.mesh, &other.mesh)
            && self.axis == other.axis
            && self.fraction == other.fraction
            && self.geometry == other.geometry
    }
}

struct Worker {
    request: Request,
    receiver: Receiver<Result<Section, String>>,
    cancel: Arc<AtomicBool>,
}

pub struct SectionState {
    pub axis: usize,
    pub fraction: f64,
    pub enabled: bool,
    pub flipped: bool,
    pub show_plane: bool,
    pub fill_cut: bool,
    pub result: Option<Section>,
    pub error: Option<String>,
    current: Option<Request>,
    worker: Option<Worker>,
    attempted: bool,
}

impl Default for SectionState {
    fn default() -> Self {
        Self {
            axis: 2,
            fraction: 0.5,
            enabled: true,
            flipped: false,
            show_plane: true,
            fill_cut: true,
            result: None,
            error: None,
            current: None,
            worker: None,
            attempted: false,
        }
    }
}

impl SectionState {
    /// Plane equation in normalized scene space. Zero disables GPU clipping.
    pub fn clip_plane(&self, half_extent: [f32; 3]) -> [f32; 4] {
        if !self.enabled {
            return [0.; 4];
        }
        let sign = if self.flipped { -1. } else { 1. };
        let mut plane = [0.; 4];
        plane[self.axis] = sign;
        plane[3] = -sign * half_extent[self.axis] * (2. * self.fraction as f32 - 1.);
        plane
    }

    pub fn updating(&self) -> bool {
        self.current.is_some() && self.result.is_none() && self.error.is_none()
    }

    pub fn update(&mut self, desired: Option<Request>, ctx: &egui::Context) {
        let same = match (&desired, &self.current) {
            (Some(a), Some(b)) => a.matches(b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            if let Some(worker) = &self.worker {
                worker.cancel.store(true, Ordering::Relaxed);
            }
            self.current = desired;
            self.result = None;
            self.error = None;
            self.attempted = false;
        }
        if let Some(worker) = &self.worker {
            let received = match worker.receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Section worker ended unexpectedly".into()))
                }
            };
            if let Some(result) = received {
                if !worker.cancel.load(Ordering::Relaxed)
                    && self
                        .current
                        .as_ref()
                        .is_some_and(|r| r.matches(&worker.request))
                {
                    match result {
                        Ok(section) => self.result = Some(section),
                        Err(error) => self.error = Some(error),
                    }
                }
                self.worker = None;
            }
        }
        if self.worker.is_none() && !self.attempted {
            if let Some(request) = self.current.clone() {
                let (tx, receiver) = mpsc::channel();
                let cancel = Arc::new(AtomicBool::new(false));
                let flag = cancel.clone();
                let task = request.clone();
                let repaint = ctx.clone();
                std::thread::spawn(move || {
                    let result = section::intersect_with_control(
                        &task.mesh,
                        task.axis,
                        task.fraction,
                        task.geometry,
                        || flag.load(Ordering::Relaxed),
                    );
                    let _ = tx.send(result);
                    repaint.request_repaint();
                });
                self.worker = Some(Worker {
                    request,
                    receiver,
                    cancel,
                });
                self.attempted = true;
            }
        }
        if self.worker.is_some() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Scene;
    use std::time::Instant;

    #[test]
    fn gpu_plane_matches_mm_intersections_on_translated_nonuniform_mesh_and_both_sides() {
        let mesh = Mesh::single_object(
            vec![[10., -30., 100.], [30., -30., 100.], [10., 10., 160.]],
            vec![[0, 1, 2]],
        );
        let report = dpo_mesh::inspect(&mesh).expect("mesh report");
        let scene = Scene::build(&mesh, &report).expect("scene");
        let center: [f64; 3] =
            std::array::from_fn(|a| (report.bounds_mm.min[a] + report.bounds_mm.max[a]) / 2.);
        let scale = 30.;
        for axis in 0..3 {
            for fraction in [0., 0.25, 0.5, 1.] {
                let section =
                    section::intersect(&mesh, axis, fraction, "test".into()).expect("intersection");
                for flipped in [false, true] {
                    let state = SectionState {
                        axis,
                        fraction,
                        flipped,
                        ..SectionState::default()
                    };
                    let plane = state.clip_plane(scene.half_extent);
                    for delta in [-1., 0., 1.] {
                        let coordinate =
                            ((section.offset_mm + delta - center[axis]) / scale) as f32;
                        let distance = plane[axis] * coordinate + plane[3];
                        let expected = if flipped {
                            -delta / scale
                        } else {
                            delta / scale
                        };
                        assert!((distance as f64 - expected).abs() < 1e-6);
                    }
                }
            }
        }
        let state = SectionState {
            enabled: false,
            ..SectionState::default()
        };
        assert_eq!(state.clip_plane(scene.half_extent), [0.; 4]);
    }

    #[test]
    fn completed_stale_worker_is_discarded_and_latest_request_wins() {
        let mesh = Arc::new(Mesh::single_object(
            vec![[0., 0., 0.], [20., 0., 0.], [0., 20., 20.]],
            vec![[0, 1, 2]],
        ));
        let old = Request {
            mesh,
            axis: 2,
            fraction: 0.5,
            geometry: "Old model".into(),
        };
        let (tx, receiver) = mpsc::channel();
        tx.send(section::intersect(
            &old.mesh,
            old.axis,
            old.fraction,
            old.geometry.clone(),
        ))
        .expect("queued old result");
        let cancel = Arc::new(AtomicBool::new(false));
        let mut state = SectionState {
            current: Some(old.clone()),
            worker: Some(Worker {
                request: old.clone(),
                receiver,
                cancel: cancel.clone(),
            }),
            attempted: true,
            ..SectionState::default()
        };
        // A distinct model with the same label must also invalidate the old result.
        let latest = Request {
            mesh: Arc::new((*old.mesh).clone()),
            fraction: 0.8,
            ..old
        };
        let ctx = egui::Context::default();
        state.update(Some(latest.clone()), &ctx);
        assert!(cancel.load(Ordering::Relaxed));
        assert!(
            state.result.is_none(),
            "already completed stale data must not publish"
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        while state.result.is_none() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
            state.update(Some(latest.clone()), &ctx);
        }
        assert_eq!(
            state.result.as_ref().expect("latest section").offset_mm,
            16.
        );
        state.update(None, &ctx);
        assert!(state.result.is_none());
        assert!(!state.updating());
    }
}
