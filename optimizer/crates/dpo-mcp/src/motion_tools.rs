//! Keyframe motion simulation for robots that do not walk, and fitting a
//! source model's parts onto robot links in Blender.
use crate::robot_inputs::{
    available_motions, collider, motion, motion_summary, parse, robot, ConstraintsInput,
};
use crate::workspace::Workspace;
use crate::ToolError;
use dpo_io::robot_blender_fit::{fit_script, Fit, Front, SourceFrame, SourcePart};
use dpo_io::robot_parts::part_file;
use dpo_robot::motion::{simulate_motion_with, Motion};
use dpo_robot::motion_fit::fit_motion;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MotionArgs {
    robot: String,
    preset: Option<String>,
    motion: Option<Motion>,
    #[serde(default)]
    constraints: ConstraintsInput,
    samples: Option<usize>,
}

pub fn simulate(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: MotionArgs = parse(arguments)?;
    let folder = robot(workspace, &args.robot)?;
    let samples = args.samples.unwrap_or(240);
    if !(2..=2000).contains(&samples) {
        return Err(ToolError::InvalidInput("samples must be 2–2000".into()));
    }
    let available = available_motions(workspace, &args.robot, &folder.model);
    let chosen = motion(available, args.preset.as_deref(), args.motion)?.ok_or_else(|| {
        ToolError::InvalidInput("give a motion preset or an inline motion".into())
    })?;
    let mesh = collider(&folder)?;
    let report = simulate_motion_with(
        &folder.model,
        &chosen,
        &args.constraints.constraints()?,
        samples,
        mesh.as_ref(),
    )?;
    Ok(motion_summary(&folder.model, &report))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FitArgs {
    folder: String,
    source: String,
    mapping: BTreeMap<String, Vec<SourcePart>>,
    front: Option<String>,
    mm_per_unit: Option<f64>,
    target_triangles: Option<usize>,
    #[serde(default)]
    run_export: bool,
}

/// Blender script that fits a source model's objects onto robot links.
pub fn blender_fit_script(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: FitArgs = parse(arguments)?;
    let folder = workspace.input(&args.folder)?;
    let source = workspace.input(&args.source)?;
    let model = robot(workspace, &args.folder)?.model;
    let front = match args.front.as_deref().unwrap_or("-y") {
        "-y" => Front::NegativeY,
        "+y" => Front::PositiveY,
        "+x" => Front::PositiveX,
        "-x" => Front::NegativeX,
        other => {
            return Err(ToolError::InvalidInput(format!(
                "front must be -y, +y, +x or -x, not {other}"
            )))
        }
    };
    let scale = args.mm_per_unit.unwrap_or(1000.);
    let target = args.target_triangles.unwrap_or(20_000);
    let valid =
        scale.is_finite() && (1e-3..=1e6).contains(&scale) && (100..=200_000).contains(&target);
    if !valid {
        return Err(ToolError::InvalidInput(
            "mm_per_unit must be 0.001–1e6 and target_triangles 100–200000".into(),
        ));
    }
    let valid_part = |part: &SourcePart| {
        let name = part.object();
        let named = name.chars().all(|c| !c.is_control()) && !name.is_empty() && name.len() <= 200;
        let cut_ok = match part {
            SourcePart::Whole(_) => true,
            SourcePart::Cut { cut, .. } => {
                cut.point_mm
                    .iter()
                    .chain(&cut.normal)
                    .all(|v| v.is_finite())
                    && cut.normal.iter().map(|v| v * v).sum::<f64>() > 1e-12
            }
        };
        named && cut_ok
    };
    for (link, parts) in &args.mapping {
        if model.link_index(link).is_none() {
            return Err(ToolError::InvalidInput(format!("robot has no link {link}")));
        }
        if parts.is_empty() || parts.len() > 64 || !parts.iter().all(valid_part) {
            return Err(ToolError::InvalidInput(format!(
                "link {link} needs 1–64 source objects (cuts need a finite point and nonzero normal)"
            )));
        }
    }
    if args.mapping.is_empty() {
        return Err(ToolError::InvalidInput("mapping lists no links".into()));
    }
    let mapping: Vec<(String, Vec<SourcePart>)> = args.mapping.into_iter().collect();
    let files: Vec<String> = model.links.iter().map(|l| part_file(&l.name)).collect();
    let fit = Fit {
        source: &source,
        mapping: &mapping,
        frame: SourceFrame { front, scale },
        target_triangles: target,
        run_export: args.run_export,
    };
    Ok(json!({
        "language": "python",
        "runs_in": "Blender (Scripting workspace, `blender --python`, or a Blender tool)",
        "steps": [
            "Run this script in Blender; it opens the robot scene, imports the source and fits the parts.",
            "Check the fit (each link object should sit around its joint), then run blender_export.py \
             unless run_export was set.",
            format!("Call dpo_robot_import_parts with edited = {} and a new out folder.", workspace.show(&folder)),
        ],
        "script": fit_script(&model, &folder, &files, &fit),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FitMotionArgs {
    robot: String,
    preset: Option<String>,
    motion: Option<Motion>,
    #[serde(default)]
    constraints: ConstraintsInput,
    samples: Option<usize>,
    speed_margin: Option<f64>,
    #[serde(default)]
    allow_speedup: bool,
    save_motion: Option<String>,
}

/// Largest safe amplitude and servo-limited timing for a motion.
pub fn fit(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: FitMotionArgs = parse(arguments)?;
    let folder = robot(workspace, &args.robot)?;
    let save = args
        .save_motion
        .as_deref()
        .map(|p| workspace.output(p))
        .transpose()?;
    let samples = args.samples.unwrap_or(160);
    if !(2..=1000).contains(&samples) {
        return Err(ToolError::InvalidInput("samples must be 2–1000".into()));
    }
    let available = available_motions(workspace, &args.robot, &folder.model);
    let chosen = motion(available, args.preset.as_deref(), args.motion)?.ok_or_else(|| {
        ToolError::InvalidInput("give a motion preset or an inline motion".into())
    })?;
    let mesh = collider(&folder)?;
    let result = fit_motion(
        &folder.model,
        &chosen,
        &args.constraints.constraints()?,
        samples,
        mesh.as_ref(),
        args.speed_margin.unwrap_or(1.2),
        if args.allow_speedup { 0.25 } else { 1. },
    )?;
    let saved = match save {
        Some(path) => {
            let text = serde_json::to_string_pretty(&result.motion)
                .map_err(|e| ToolError::Engine(e.to_string()))?;
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes()))
                .map_err(|e| ToolError::Engine(e.to_string()))?;
            Some(workspace.show(&path))
        }
        None => None,
    };
    Ok(json!({
        "amplitude": result.amplitude,
        "amplitude_limited_by": result.amplitude_limit,
        "time_scale": result.time_scale,
        "timing_limited_by": result.timing_limit,
        "fitted_motion": result.motion,
        "fitted": motion_summary(&folder.model, &result.report),
        "saved_motion": saved,
        "note": "Quasi-static: faster playback adds inertial loads this model omits.",
    }))
}
