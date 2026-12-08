//! Opens the native Dhorix Print Optimizer window (egui) for the stages that are
//! not rebuilt in the web UI yet: structural analysis and topology, printer
//! parameters, section analysis and the robot lab.
//!
//! The current model goes with it: the source file when the pose is unchanged,
//! otherwise a posed millimetre 3MF copy written to the temp folder.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use dpo_core::{LengthUnit, MeshFormat};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::{err, CmdResult, OptimizerState};

const APP_BUNDLE: &str = "Dhorix Print Optimizer.app";
const BINARY: &str = "dpo-desktop";

/// Where the native viewer binary is looked for, in order.
fn candidates() -> Vec<PathBuf> {
    let mut list = Vec::new();
    if let Some(custom) = std::env::var_os("DPO_DESKTOP") {
        list.push(PathBuf::from(custom));
    }
    // Bundled next to this app's own executable (Contents/MacOS) when packaged together.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            list.push(dir.join(BINARY));
        }
    }
    list.push(
        Path::new("/Applications")
            .join(APP_BUNDLE)
            .join("Contents/MacOS")
            .join(BINARY),
    );
    if let Some(home) = std::env::var_os("HOME") {
        list.push(
            PathBuf::from(home)
                .join("Applications")
                .join(APP_BUNDLE)
                .join("Contents/MacOS")
                .join(BINARY),
        );
    }
    // Development checkout: optimizer/target/{release,debug}.
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../optimizer/target");
    list.push(workspace.join("release").join(BINARY));
    list.push(workspace.join("debug").join(BINARY));
    list
}

fn find_binary() -> Option<PathBuf> {
    candidates().into_iter().find(|p| p.is_file())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeStatus {
    available: bool,
    path: Option<String>,
    install_hint: &'static str,
}

const INSTALL_HINT: &str =
    "Build it once with: python3 optimizer/scripts/package_macos.py --install";

#[tauri::command]
pub fn optimizer_native_status() -> NativeStatus {
    let path = find_binary();
    NativeStatus {
        available: path.is_some(),
        path: path.map(|p| p.display().to_string()),
        install_hint: INSTALL_HINT,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NativeTarget {
    Model,
    Optimize,
    Inspect,
    Structure,
    Topology,
    Printer,
    Export,
    Section,
    RobotLab,
}

impl NativeTarget {
    fn panel(&self) -> Option<&'static str> {
        Some(match self {
            Self::Model => "model",
            Self::Optimize => "optimize",
            Self::Inspect => "inspect",
            Self::Structure => "structure",
            Self::Topology => "topology",
            Self::Printer => "printer",
            Self::Export => "export",
            Self::Section => "section",
            Self::RobotLab => return None,
        })
    }
}

fn unit_arg(unit: LengthUnit) -> Option<&'static str> {
    match unit {
        LengthUnit::Millimetres => Some("mm"),
        LengthUnit::Centimetres => Some("cm"),
        LengthUnit::Metres => Some("m"),
        LengthUnit::Inches => Some("in"),
        _ => None,
    }
}

/// Arguments that open the current model in the native viewer.
fn model_args(state: &OptimizerState) -> CmdResult<Vec<String>> {
    let Some(session) = state.0.lock().map_err(err)?.clone() else {
        return Ok(vec!["--demo".into()]);
    };
    let source = session.imported.source();
    if session.orientation.is_identity() {
        let mut args = vec![session.path.display().to_string()];
        if source.format != MeshFormat::ThreeMf {
            let unit = unit_arg(source.input_units).ok_or("unsupported source unit")?;
            args.extend(["--units".into(), unit.into()]);
        }
        return Ok(args);
    }
    let dir = std::env::temp_dir().join("dhorix-prints");
    std::fs::create_dir_all(&dir).map_err(err)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default();
    let posed = dir.join(format!("{}-posed-{stamp}.3mf", session.title()));
    dpo_io::write_3mf_new(
        &posed,
        &session.oriented,
        LengthUnit::Millimetres,
        &session.title(),
    )
    .map_err(err)?;
    Ok(vec![posed.display().to_string()])
}

/// Launches the native optimizer as its own window and returns immediately.
#[tauri::command]
pub fn optimizer_open_native(
    state: State<'_, OptimizerState>,
    target: NativeTarget,
) -> CmdResult<String> {
    let binary = find_binary()
        .ok_or_else(|| format!("Dhorix Print Optimizer is not installed. {INSTALL_HINT}"))?;
    let args = match target.panel() {
        Some(panel) => {
            let mut args = model_args(&state)?;
            args.extend(["--panel".into(), panel.into()]);
            if matches!(target, NativeTarget::Section) {
                args.push("--section".into());
            }
            args
        }
        None => vec!["--demo".into(), "--robot".into(), "default".into()],
    };
    let mut command = Command::new(&binary);
    command
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Same starting folder as a Finder launch (the viewer falls back to $HOME).
    if let Some(home) = std::env::var_os("HOME") {
        command.current_dir(home);
    }
    command.spawn().map_err(err)?;
    Ok(binary.display().to_string())
}
