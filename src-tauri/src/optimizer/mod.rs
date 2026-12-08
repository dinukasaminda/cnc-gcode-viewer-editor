//! Dhorix Print Optimizer engine exposed to the web UI as Tauri commands.
//!
//! The optimizer crates (`optimizer/crates/*`) do the geometry work; this module
//! keeps one open model per app session and returns plain JSON (or raw bytes for
//! the render mesh). Heavy work runs on blocking worker threads so the window
//! stays responsive. Everything here is a geometric proxy, never slicer output.

pub(crate) mod analysis;
pub(crate) mod native;
mod session;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use dpo_core::LengthUnit;
use dpo_io::{import_file_with_units, ImportLimits};
use dpo_optimize::orientation::ManualOrientation;
use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::State;

use session::{ModelSummary, Session};

/// Shared state: the model currently open in the Print Optimizer tool.
#[derive(Default)]
pub struct OptimizerState(pub(crate) Mutex<Option<Session>>);

pub(crate) type CmdResult<T> = Result<T, String>;

pub(crate) fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl OptimizerState {
    /// Clone of the current session (meshes are shared, so this is cheap).
    pub(crate) fn snapshot(&self) -> CmdResult<Session> {
        self.0
            .lock()
            .map_err(err)?
            .clone()
            .ok_or_else(|| "open a model first".to_string())
    }

    pub(crate) fn store(&self, session: Session) -> CmdResult<()> {
        *self.0.lock().map_err(err)? = Some(session);
        Ok(())
    }
}

/// Runs `work` on a blocking worker thread.
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> CmdResult<T> + Send + 'static,
) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(err)?
}

fn parse_units(units: Option<&str>) -> CmdResult<Option<LengthUnit>> {
    Ok(match units {
        None | Some("") => None,
        Some("mm") => Some(LengthUnit::Millimetres),
        Some("cm") => Some(LengthUnit::Centimetres),
        Some("m") => Some(LengthUnit::Metres),
        Some("in") => Some(LengthUnit::Inches),
        Some(other) => return Err(format!("unknown unit '{other}'")),
    })
}

/// Import an STL/OBJ (explicit units) or 3MF (embedded units) and make it current.
#[tauri::command]
pub async fn optimizer_open(
    state: State<'_, OptimizerState>,
    path: String,
    units: Option<String>,
) -> CmdResult<ModelSummary> {
    let units = parse_units(units.as_deref())?;
    let session = blocking(move || {
        let path = PathBuf::from(path);
        let imported =
            import_file_with_units(&path, units, ImportLimits::default()).map_err(err)?;
        Session::new(path, Arc::new(imported), ManualOrientation::default())
    })
    .await?;
    let summary = session.summary()?;
    state.store(session)?;
    Ok(summary)
}

/// Summary of the open model, or `None` when nothing is open.
#[tauri::command]
pub fn optimizer_current(state: State<'_, OptimizerState>) -> CmdResult<Option<ModelSummary>> {
    let guard = state.0.lock().map_err(err)?;
    guard.as_ref().map(Session::summary).transpose()
}

#[tauri::command]
pub fn optimizer_close(state: State<'_, OptimizerState>) -> CmdResult<()> {
    *state.0.lock().map_err(err)? = None;
    Ok(())
}

/// Render mesh of the current pose, little-endian:
/// `u32 vertex_count, u32 triangle_count, f32 xyz × vertices, u32 abc × triangles`.
#[tauri::command]
pub fn optimizer_mesh(state: State<'_, OptimizerState>) -> CmdResult<Response> {
    let session = state.snapshot()?;
    let mesh = &session.oriented;
    let mut bytes = Vec::with_capacity(8 + mesh.vertices_mm.len() * 12 + mesh.triangles.len() * 12);
    bytes.extend_from_slice(&(mesh.vertices_mm.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(mesh.triangles.len() as u32).to_le_bytes());
    for v in &mesh.vertices_mm {
        for c in v {
            bytes.extend_from_slice(&(*c as f32).to_le_bytes());
        }
    }
    for t in &mesh.triangles {
        for i in t {
            bytes.extend_from_slice(&(*i as u32).to_le_bytes());
        }
    }
    Ok(Response::new(bytes))
}

/// Model-stage orientation changes. Each one rests the part on the bed again.
#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum OrientOp {
    /// Exact X, Y, Z angles in degrees (source frame).
    Set {
        rotation_deg: [f64; 3],
    },
    /// Turn the current pose about a print axis (0 = X, 1 = Y, 2 = Z).
    Turn {
        axis: usize,
        degrees: f64,
    },
    Reset,
    /// Turn about Z so the smallest footprint rectangle lines up with X/Y.
    Square,
    /// Put the face under a picked print-frame point down on the bed.
    LayFlatAt {
        point: [f64; 3],
    },
}

#[tauri::command]
pub async fn optimizer_orient(
    state: State<'_, OptimizerState>,
    op: OrientOp,
) -> CmdResult<ModelSummary> {
    let session = state.snapshot()?;
    let next = blocking(move || {
        let current = session.orientation;
        let pose = match op {
            OrientOp::Set { rotation_deg } => ManualOrientation { rotation_deg }.normalized(),
            OrientOp::Turn { axis, degrees } => {
                if axis > 2 {
                    return Err("axis must be 0, 1 or 2".into());
                }
                current.turned(axis, degrees)
            }
            OrientOp::Reset => ManualOrientation::default(),
            OrientOp::Square => {
                dpo_optimize::footprint::square_to_axes(&session.imported.mesh, current)
                    .map_err(err)?
            }
            OrientOp::LayFlatAt { point } => {
                let face = session::nearest_face(&session.oriented, point)
                    .ok_or("no face near the picked point")?;
                let n = session::face_normal(&session.oriented, face)
                    .ok_or("picked face has no defined normal")?;
                // Back to the source frame: n_src = Rᵀ · n_print.
                let r = current.matrix();
                let n_src: [f64; 3] = std::array::from_fn(|j| (0..3).map(|i| r[i][j] * n[i]).sum());
                ManualOrientation::lay_flat(n_src).map_err(err)?
            }
        };
        session.with_orientation(pose)
    })
    .await?;
    let summary = next.summary()?;
    state.store(next)?;
    Ok(summary)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportGeometry {
    /// The current pose, resting on the bed, in millimetres.
    Posed,
    /// The source geometry as imported, in millimetres.
    Source,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    path: String,
    sha256: String,
    byte_length: u64,
}

/// Write geometry as a new OBJ or 3MF (millimetres), or an exact copy of the source bytes.
/// The path comes from the native Save dialog, which already confirmed any replacement.
#[tauri::command]
pub async fn optimizer_export(
    state: State<'_, OptimizerState>,
    path: String,
    format: String,
    geometry: ExportGeometry,
) -> CmdResult<ExportResult> {
    let session = state.snapshot()?;
    blocking(move || {
        let target = PathBuf::from(&path);
        if target.is_dir() {
            return Err("choose a file, not a folder".into());
        }
        if target.exists() {
            std::fs::remove_file(&target).map_err(err)?;
        }
        let mesh = match geometry {
            ExportGeometry::Posed => session.oriented.as_ref(),
            ExportGeometry::Source => &session.imported.mesh,
        };
        let (sha256, byte_length) = match format.as_str() {
            "obj" => {
                let out = dpo_io::write_obj_new(&target, mesh).map_err(err)?;
                (out.sha256, out.byte_length)
            }
            "3mf" => {
                let title = session.title();
                let out = dpo_io::write_3mf_new(&target, mesh, LengthUnit::Millimetres, &title)
                    .map_err(err)?;
                (out.sha256, out.byte_length)
            }
            "source" => {
                let bytes = session.imported.source_bytes();
                std::fs::write(&target, bytes).map_err(err)?;
                (dpo_io::sha256(bytes), bytes.len() as u64)
            }
            other => return Err(format!("unknown export format '{other}'")),
        };
        Ok(ExportResult {
            path,
            sha256,
            byte_length,
        })
    })
    .await
}
