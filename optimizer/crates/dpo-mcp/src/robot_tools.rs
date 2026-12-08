//! Robot tools: demo, inspection, gait simulation and optimization, motor
//! sizing, PID tuning and the Blender part round trip.
use crate::robot_inputs::{
    available_motions, collider, gait_result, motion, parse, robot, ConstraintsInput, GaitInput,
};
use crate::workspace::Workspace;
use crate::ToolError;
use dpo_io::robot_blender::{EXPORT_SCRIPT, IMPORT_SCRIPT};
use dpo_io::robot_parts::{export_parts_new, import_parts_new, MassMode, RobotFolder};
use dpo_robot::gait::{legs, simulate_with};
use dpo_robot::kinematics::{forward, mass_points};
use dpo_robot::model::demo_walker;
use dpo_robot::motion::{simulate_motion_with, Motion};
use dpo_robot::statics::center_of_mass;
use dpo_robot::wave::axoten_wave_v1;
use dpo_robot::{motor, optimize, pid};
use serde::Deserialize;
use serde_json::{json, Value};

const SCRIPT_BYTES: usize = 1 << 20;

fn next_steps(workspace: &Workspace, folder: &std::path::Path) -> Value {
    let shown = workspace.show(folder);
    json!([
        format!(
            "Run {shown}/{IMPORT_SCRIPT} inside Blender (dpo_robot_blender_script returns it)."
        ),
        "Edit the link objects; keep their names and the dhorix_link property.",
        format!("Run {shown}/{EXPORT_SCRIPT} inside Blender to write the parts back."),
        format!("Call dpo_robot_import_parts with edited = {shown} and a new out folder."),
    ])
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DemoArgs {
    out: String,
    #[serde(default)]
    model: DemoModel,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum DemoModel {
    #[default]
    Walker,
    AxotenWaveV1,
}

pub fn create_demo(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: DemoArgs = parse(arguments)?;
    let folder = workspace.output(&args.out)?;
    let model = match args.model {
        DemoModel::Walker => demo_walker(),
        DemoModel::AxotenWaveV1 => axoten_wave_v1(),
    };
    let parts = vec![None; model.links.len()];
    let export = export_parts_new(&RobotFolder { model, parts }, &folder)?;
    Ok(json!({
        "robot": workspace.show(&folder),
        "parts": export.parts.len(),
        "next_steps": next_steps(workspace, &folder),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RobotOnly {
    robot: String,
}

pub fn inspect(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: RobotOnly = parse(arguments)?;
    let folder = robot(workspace, &args.robot)?;
    let model = &folder.model;
    let posed = forward(model, [0.; 3], &vec![0.; model.joints.len()]);
    let com = center_of_mass(model, &mass_points(model, &posed));
    let links: Vec<Value> = model
        .links
        .iter()
        .map(|l| {
            json!({
                "name": l.name, "mass_kg": l.mass_kg, "shape": l.shape,
                "offset_mm": l.offset_mm, "foot": l.foot,
                "mesh": l.mesh.as_ref().map(|m| &m.file),
            })
        })
        .collect();
    let legs = match legs(model) {
        Ok(legs) => json!(legs
            .iter()
            .map(|leg| json!({
                "hip": model.joints[leg.hip].name, "knee": model.joints[leg.knee].name,
                "upper_mm": leg.upper_mm, "lower_mm": leg.lower_mm,
            }))
            .collect::<Vec<_>>()),
        Err(e) => json!(format!("no walking legs: {e}")),
    };
    Ok(json!({
        "name": model.name,
        "total_mass_kg": model.total_mass_kg(),
        "center_of_mass_mm_at_zero_pose": com,
        "links": links,
        "joints": model.joints,
        "legs": legs,
        "motion_presets": available_motions(workspace, &args.robot, model).into_iter().map(|m| m.name).collect::<Vec<_>>(),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SimulateArgs {
    robot: String,
    #[serde(default)]
    gait: GaitInput,
    #[serde(default)]
    constraints: ConstraintsInput,
    samples: Option<usize>,
}

pub fn simulate_gait(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: SimulateArgs = parse(arguments)?;
    let folder = robot(workspace, &args.robot)?;
    let samples = args.samples.unwrap_or(96);
    if !(8..=720).contains(&samples) {
        return Err(ToolError::InvalidInput("samples must be 8–720".into()));
    }
    let collider = collider(&folder)?;
    let report = simulate_with(
        &folder.model,
        &args.gait.params(),
        &args.constraints.constraints()?,
        samples,
        collider.as_ref(),
    )?;
    Ok(gait_result(&folder.model, &report, collider.as_ref()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OptimizeArgs {
    robot: String,
    #[serde(default)]
    start: GaitInput,
    #[serde(default)]
    constraints: ConstraintsInput,
    budget: Option<usize>,
    seed: Option<u64>,
    save_gait: Option<String>,
}

pub fn optimize_gait(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: OptimizeArgs = parse(arguments)?;
    let folder = robot(workspace, &args.robot)?;
    let save = args
        .save_gait
        .as_deref()
        .map(|p| workspace.output(p))
        .transpose()?;
    let budget = args.budget.unwrap_or(200);
    if !(2..=1500).contains(&budget) {
        return Err(ToolError::InvalidInput("budget must be 2–1500".into()));
    }
    let seed = args.seed.unwrap_or(7);
    let start = args.start.params();
    let bounds = optimize::Bounds::for_kind(start.kind);
    let collider = collider(&folder)?;
    let constraints = args.constraints.constraints()?;
    let search = optimize::Search {
        bounds: &bounds,
        constraints: &constraints,
        budget,
        seed,
        collider: collider.as_ref(),
    };
    let result = optimize::optimize_with(&folder.model, &start, &search, |_, _| true)?;
    let saved = match save {
        Some(path) => {
            let text = serde_json::to_string_pretty(&result.best.params)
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
        "seed": seed,
        "evaluations": result.evaluations,
        "baseline": gait_result(&folder.model, &result.baseline, collider.as_ref()),
        "best": gait_result(&folder.model, &result.best, collider.as_ref()),
        "saved_gait": saved,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MotorArgs {
    robot: String,
    #[serde(default)]
    gait: GaitInput,
    motion_preset: Option<String>,
    motion: Option<Motion>,
    safety: Option<f64>,
    catalog: Option<Vec<motor::Motor>>,
}

pub fn size_motors(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: MotorArgs = parse(arguments)?;
    let folder = robot(workspace, &args.robot)?;
    let safety = args.safety.unwrap_or(2.);
    if !(0.1..=20.).contains(&safety) {
        return Err(ToolError::InvalidInput("safety must be 0.1–20".into()));
    }
    let catalog = args.catalog.unwrap_or_else(motor::default_catalog);
    let valid = catalog.len() <= 200
        && catalog.iter().all(|m| {
            [m.torque_nm, m.speed_dps, m.mass_g]
                .iter()
                .all(|v| v.is_finite() && *v > 0.)
        });
    if !valid {
        return Err(ToolError::InvalidInput(
            "catalog needs at most 200 motors with positive ratings".into(),
        ));
    }
    let constraints = dpo_robot::gait::Constraints::default();
    let mesh = collider(&folder)?;
    let model = &folder.model;
    let available = available_motions(workspace, &args.robot, model);
    let (source, sizing) = match motion(available, args.motion_preset.as_deref(), args.motion)? {
        Some(m) => {
            let report = simulate_motion_with(model, &m, &constraints, 240, mesh.as_ref())?;
            let sizing = motor::size_from_peaks(
                model,
                &report.peak_torque_nm,
                &report.peak_speed_dps,
                safety,
                &catalog,
            );
            (format!("motion {}", m.name), sizing)
        }
        None => {
            let report =
                simulate_with(model, &args.gait.params(), &constraints, 96, mesh.as_ref())?;
            let sizing = motor::size_motors(model, &report, safety, &catalog);
            ("gait".to_string(), sizing)
        }
    };
    let rows: Vec<Value> = sizing
        .iter()
        .map(|s| {
            json!({
                "joint": s.joint, "peak_load_torque_nm": s.peak_torque_nm,
                "required_torque_nm": s.required_torque_nm,
                "required_speed_dps": s.required_speed_dps,
                "suggested_motor": s.choice, "configured_rating_use": s.rating_use,
            })
        })
        .collect();
    Ok(json!({
        "sized_for": source,
        "safety_factor": safety,
        "speed_margin": 1.2,
        "catalog_note": "Catalog values are typical datasheet figures; verify with the supplier.",
        "joints": rows,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GainsInput {
    kp: f64,
    ki: f64,
    kd: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PidArgs {
    robot: String,
    joint: String,
    start_deg: Option<f64>,
    target_deg: f64,
    duration_s: Option<f64>,
    gains: Option<GainsInput>,
    max_overshoot_pct: Option<f64>,
    budget: Option<usize>,
}

fn response_summary(r: &pid::StepResponse) -> Value {
    let stride = (r.time_s.len() / 60).max(1);
    let trace: Vec<[f64; 2]> = r
        .time_s
        .iter()
        .zip(&r.angle_deg)
        .step_by(stride)
        .map(|(t, a)| [(*t * 1e3).round() / 1e3, (*a * 100.).round() / 100.])
        .collect();
    json!({
        "overshoot_pct": r.overshoot_pct, "rise_s": r.rise_s, "settle_s": r.settle_s,
        "steady_error_deg": r.steady_error_deg, "peak_torque_nm": r.peak_torque_nm,
        "saturated_fraction": r.saturated_fraction, "itae": r.itae,
        "trace_time_s_angle_deg": trace,
    })
}

pub fn tune_pid(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: PidArgs = parse(arguments)?;
    let folder = robot(workspace, &args.robot)?;
    let model = &folder.model;
    let joint = model
        .joints
        .iter()
        .position(|j| j.name == args.joint)
        .ok_or_else(|| ToolError::InvalidInput(format!("no joint named {}", args.joint)))?;
    let budget = args.budget.unwrap_or(80);
    if !(4..=400).contains(&budget) {
        return Err(ToolError::InvalidInput("budget must be 4–400".into()));
    }
    let plant = pid::plant(model, joint, &vec![0.; model.joints.len()], 0.001)?;
    let rating = model.joints[joint].max_torque_nm;
    let initial = args.gains.map_or(
        pid::Gains {
            kp: 4. * rating,
            ki: 2. * rating,
            kd: 0.2 * rating,
        },
        |g| pid::Gains {
            kp: g.kp,
            ki: g.ki,
            kd: g.kd,
        },
    );
    let (start, duration) = (args.start_deg.unwrap_or(0.), args.duration_s.unwrap_or(1.5));
    let overshoot = args.max_overshoot_pct.unwrap_or(5.);
    let before = pid::step(&plant, &initial, start, args.target_deg, duration)?;
    let (tuned, after) = pid::autotune(
        &plant,
        &initial,
        start,
        args.target_deg,
        duration,
        overshoot,
        budget,
    )?;
    Ok(json!({
        "joint": args.joint,
        "inertia_kg_m2": plant.inertia_kg_m2,
        "max_torque_nm": plant.max_torque_nm,
        "initial_gains": {"kp": initial.kp, "ki": initial.ki, "kd": initial.kd},
        "initial_response": response_summary(&before),
        "tuned_gains": {"kp": tuned.kp, "ki": tuned.ki, "kd": tuned.kd},
        "tuned_response": response_summary(&after),
        "cost_before": pid::tuning_cost(&before, overshoot),
        "cost_after": pid::tuning_cost(&after, overshoot),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExportArgs {
    robot: String,
    out: String,
}

pub fn export_parts(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: ExportArgs = parse(arguments)?;
    let source = robot(workspace, &args.robot)?;
    let folder = workspace.output(&args.out)?;
    let export = export_parts_new(&source, &folder)?;
    Ok(json!({
        "folder": workspace.show(&folder),
        "parts": export.parts,
        "next_steps": next_steps(workspace, &folder),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ImportArgs {
    edited: String,
    out: String,
    density_g_per_cm3: Option<f64>,
}

pub fn import_parts(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: ImportArgs = parse(arguments)?;
    let edited = workspace.input(&args.edited)?;
    let out = workspace.output(&args.out)?;
    let mass = args
        .density_g_per_cm3
        .map_or(MassMode::Keep, |g_per_cm3| MassMode::Density { g_per_cm3 });
    let result = import_parts_new(&edited, &out, mass)?;
    Ok(json!({
        "robot": workspace.show(&out),
        "changed": result.changed,
        "missing_parts": result.missing,
        "note": "Changed parts set each link's collision box (bounds) and centre of mass \
                 (volume centroid); simulate again to see the effect.",
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScriptArgs {
    folder: String,
    which: Which,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Which {
    Import,
    Export,
}

pub fn blender_script(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: ScriptArgs = parse(arguments)?;
    let folder = workspace.input(&args.folder)?;
    let name = match args.which {
        Which::Import => IMPORT_SCRIPT,
        Which::Export => EXPORT_SCRIPT,
    };
    let path = workspace.input(&format!("{}/{name}", workspace.show(&folder)))?;
    let meta = std::fs::metadata(&path).map_err(|e| ToolError::NotFound(e.to_string()))?;
    if meta.len() > SCRIPT_BYTES as u64 {
        return Err(ToolError::InvalidInput("script exceeds 1 MiB".into()));
    }
    let text = std::fs::read_to_string(&path).map_err(|e| ToolError::NotFound(e.to_string()))?;
    Ok(json!({
        "file": workspace.show(&path),
        "language": "python",
        "runs_in": "Blender (Scripting workspace, `blender --python`, or a Blender tool)",
        "script": text,
    }))
}
