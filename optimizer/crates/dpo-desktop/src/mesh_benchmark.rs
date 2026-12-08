//! Headless synthetic qualification of the real desktop preparation and picking paths.
use crate::scene::{self, Camera, Scene};
use crate::selection::{Tool, Topology};
use dpo_core::{LengthUnit, MeshFormat};
use dpo_mesh::{Mesh, MeshReport};
use serde::Serialize;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Instant;

#[derive(Serialize)]
struct Sample {
    import_ms: f64,
    inspect_ms: f64,
    scene_ms: f64,
    topology_ms: f64,
    pick_batch_ms: f64,
    picks: usize,
    pick_hits: usize,
    connected_faces: usize,
    scene_cancel: Cancellation,
    topology_cancel: Cancellation,
}

#[derive(Serialize)]
struct Cancellation {
    observed: bool,
    /// Request flag set to worker join; includes cleanup and scheduling, not just polling.
    request_to_join_ms: f64,
    checkpoints: usize,
}

#[derive(Serialize)]
struct Report {
    schema_version: u32,
    application_version: &'static str,
    os: &'static str,
    architecture: &'static str,
    debug_assertions: bool,
    fixture: &'static str,
    source_sha256: String,
    geometry_sha256: String,
    triangles: usize,
    vertices: usize,
    source_bytes: usize,
    source_preserved: bool,
    warmup_runs: usize,
    samples: Vec<Sample>,
    limits: Vec<&'static str>,
}

/// Reserve a new report before doing work. Never reads or writes user model files.
/// Failed qualification can leave the reserved file empty; it cannot overwrite it.
pub(super) fn run(path: &Path, triangles: usize, repeats: usize) -> Result<(), String> {
    validate_size(triangles, repeats)?;
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    let bytes = grid_obj(triangles);
    let source_sha256 = dpo_io::sha256(&bytes);
    let limits = dpo_io::ImportLimits {
        max_triangles: scene::MAX_DISPLAY_TRIANGLES,
        ..Default::default()
    };
    let original = dpo_io::import_bytes(&bytes, MeshFormat::Obj, LengthUnit::Millimetres, limits)
        .map_err(|e| e.to_string())?;
    let hash = dpo_mesh::geometry_sha256(&original);
    let vertices = original.vertices_mm.len();
    drop(original);
    let mut samples = Vec::with_capacity(repeats);
    for iteration in 0..=repeats {
        let sample = sample(&bytes, limits, &hash)?;
        if iteration > 0 {
            samples.push(sample);
        }
    }
    let report = Report {
        schema_version: 1, application_version: env!("CARGO_PKG_VERSION"),
        os: std::env::consts::OS, architecture: std::env::consts::ARCH,
        debug_assertions: cfg!(debug_assertions), fixture: "open-planar-grid-v1",
        source_preserved: dpo_io::sha256(&bytes) == source_sha256,
        source_sha256, geometry_sha256: hash, triangles, vertices, source_bytes: bytes.len(),
        warmup_runs: 1, samples,
        limits: vec![
            "Synthetic open planar grid; not representative of arbitrary solid models",
            "CPU preparation and picking only; no GPU upload, frames, UI input, slicer or solver",
            "Cancellation requested by another thread after preparation begins; a completed race is reported as observed=false",
            "Validation and sorting are indivisible; cancellation latency includes scheduling and cleanup",
            "Import and diagnostics have no internal cancellation checkpoints; their full durations remain possible cancellation delays",
            "Peak process memory, if measured by a wrapper, includes fixture generation, warmup and all probes",
        ],
    };
    let json = serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?;
    file.write_all(&json)
        .and_then(|_| file.write_all(b"\n"))
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())
}

fn validate_size(triangles: usize, repeats: usize) -> Result<(), String> {
    if !(2..=scene::MAX_DISPLAY_TRIANGLES).contains(&triangles)
        || !triangles.is_multiple_of(2)
        || !(1..=10).contains(&repeats)
    {
        return Err(
            "benchmark requires an even triangle count from 2 to 250000 and 1–10 repeats".into(),
        );
    }
    Ok(())
}

fn grid_obj(triangles: usize) -> Vec<u8> {
    let cells = triangles / 2;
    let columns = cells.min(500);
    let rows = cells.div_ceil(columns);
    let mut text = String::new();
    for y in 0..=rows {
        for x in 0..=columns {
            text.push_str(&format!("v {x} {y} 0\n"));
        }
    }
    for cell in 0..cells {
        let a = cell / columns * (columns + 1) + cell % columns + 1;
        let b = a + 1;
        let c = a + columns + 1;
        let d = c + 1;
        text.push_str(&format!("f {a} {b} {d}\nf {a} {d} {c}\n"));
    }
    text.into_bytes()
}

fn sample(
    bytes: &[u8],
    limits: dpo_io::ImportLimits,
    expected_hash: &str,
) -> Result<Sample, String> {
    let start = Instant::now();
    let mesh = dpo_io::import_bytes(bytes, MeshFormat::Obj, LengthUnit::Millimetres, limits)
        .map_err(|e| e.to_string())?;
    let import_ms = millis(start);
    let start = Instant::now();
    let report = dpo_mesh::inspect(&mesh).map_err(|e| e.to_string())?;
    let inspect_ms = millis(start);
    if report.triangle_count != mesh.triangles.len()
        || report.non_manifold_edges != 0
        || report.degenerate_triangles != 0
    {
        return Err("synthetic grid inspection invariant failed".into());
    }
    let start = Instant::now();
    let scene = Scene::build(&mesh, &report).map_err(|e| e.to_string())?;
    let scene_ms = millis(start);
    let start = Instant::now();
    let topology = Topology::build(&mesh)?;
    let topology_ms = millis(start);
    let connected_faces = topology.grow(0, Tool::Shell, 0.)?.len();
    if connected_faces != mesh.triangles.len() {
        return Err("grid selection is disconnected".into());
    }
    let mut camera = Camera {
        yaw: 0.,
        pitch: std::f64::consts::FRAC_PI_2,
        zoom: 1.,
        pan: [0.; 2],
    };
    camera.fit(&scene, 1.);
    // Rays through known face centroids provide an analytic face-ID oracle.
    let [right, up, _] = camera.basis();
    let expected: Vec<_> = (0..64).map(|i| i * mesh.triangles.len() / 64).collect();
    let queries: Vec<_> = expected
        .iter()
        .map(|face| {
            let points = scene.triangles[*face].map(|index| scene.positions[index]);
            let center = std::array::from_fn(|axis| {
                points.iter().map(|p| f64::from(p[axis])).sum::<f64>() / 3.
            });
            [
                scene::dot(center, right) * camera.zoom,
                scene::dot(center, up) * camera.zoom,
            ]
        })
        .collect();
    let start = Instant::now();
    let picks: Vec<_> = queries
        .iter()
        .map(|p| camera.pick(&scene, *p, 1.))
        .collect();
    let pick_batch_ms = millis(start);
    let pick_hits = picks.iter().flatten().count();
    if !picks
        .iter()
        .zip(&expected)
        .all(|(hit, face)| *hit == Some(*face))
    {
        return Err("grid picking disagrees with known face centroids".into());
    }
    drop(topology);
    drop(scene);
    let scene_cancel = cancellation(&mesh, &report, false)?;
    let topology_cancel = cancellation(&mesh, &report, true)?;
    if dpo_mesh::geometry_sha256(&mesh) != expected_hash {
        return Err("source geometry changed".into());
    }
    Ok(Sample {
        import_ms,
        inspect_ms,
        scene_ms,
        topology_ms,
        pick_batch_ms,
        picks: queries.len(),
        pick_hits,
        connected_faces,
        scene_cancel,
        topology_cancel,
    })
}

fn millis(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.
}

fn cancellation(mesh: &Mesh, report: &MeshReport, topology: bool) -> Result<Cancellation, String> {
    let flag = AtomicBool::new(false);
    let (tx, rx) = mpsc::sync_channel(0);
    std::thread::scope(|scope| {
        let cancel_flag = &flag;
        let worker = scope.spawn(move || {
            let mut checkpoints = 0;
            let mut cancelled = || {
                checkpoints += 1;
                // The second check occurs after validation, once preparation is underway.
                if checkpoints == 2 {
                    let _ = tx.send(());
                }
                cancel_flag.load(Ordering::Relaxed)
            };
            let result = if topology {
                Topology::build_with_control(mesh, &mut cancelled).map(|_| ())
            } else {
                Scene::build_with_control(mesh, report, &mut cancelled)
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            };
            (result, checkpoints)
        });
        rx.recv().map_err(|e| e.to_string())?;
        let requested = Instant::now();
        flag.store(true, Ordering::Relaxed);
        let (result, checkpoints) = worker
            .join()
            .map_err(|_| "benchmark worker panicked".to_owned())?;
        let request_to_join_ms = millis(requested);
        let observed = match result {
            Ok(()) => false,
            Err(error) if error.contains("cancelled") => true,
            Err(error) => return Err(error),
        };
        Ok(Cancellation {
            observed,
            request_to_join_ms,
            checkpoints,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_headless_report_checks_geometry_and_refuses_overwrite() {
        let dir = tempfile::tempdir().expect("temp");
        let path = dir.path().join("report.json");
        run(&path, 200, 2).expect("benchmark");
        let bytes = std::fs::read(&path).expect("report");
        let report: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
        assert_eq!(report["triangles"], 200);
        assert_eq!(report["samples"].as_array().expect("samples").len(), 2);
        assert_eq!(report["source_preserved"], true);
        assert_eq!(report["samples"][0]["connected_faces"], 200);
        assert!(run(&path, 200, 1).is_err());
        assert_eq!(std::fs::read(path).expect("unchanged report"), bytes);
        for size in [0, 1, 3, 250_002, usize::MAX] {
            assert!(run(&dir.path().join("invalid.json"), size, 1).is_err());
        }
        assert!(!dir.path().join("invalid.json").exists());
        assert!(validate_size(2, 0).is_err());
        assert!(validate_size(2, 11).is_err());
    }

    #[test]
    fn topology_cancellation_never_publishes_partial_neighbors_and_retries() {
        let bytes = grid_obj(4096);
        let mesh = dpo_io::import_bytes(
            &bytes,
            MeshFormat::Obj,
            LengthUnit::Millimetres,
            dpo_io::ImportLimits::default(),
        )
        .expect("grid");
        let hash = dpo_mesh::geometry_sha256(&mesh);
        let mut checks = 0;
        Topology::build_with_control(&mesh, || {
            checks += 1;
            false
        })
        .expect("complete topology");
        for stop in [1, 2, checks / 2, checks - 1, checks] {
            let mut seen = 0;
            let result = Topology::build_with_control(&mesh, || {
                seen += 1;
                seen == stop
            });
            assert!(result.err().expect("cancelled").contains("cancelled"));
            assert_eq!(seen, stop);
        }
        let topology = Topology::build(&mesh).expect("retry");
        assert_eq!(
            topology.grow(0, Tool::Shell, 0.).expect("connected").len(),
            4096
        );
        assert_eq!(dpo_mesh::geometry_sha256(&mesh), hash);
    }
}
