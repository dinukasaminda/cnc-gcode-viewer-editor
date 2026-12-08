//! Typed tool arguments and summaries shared by the robot tools.
use crate::workspace::Workspace;
use crate::ToolError;
use dpo_io::robot_parts::{load_robot, RobotFolder};
use dpo_robot::collision::{Collider, CollisionGeometry};
use dpo_robot::gait::{Constraints, GaitKind, GaitParams, GaitReport};
use dpo_robot::model::RobotModel;
use dpo_robot::motion::{presets, Motion, MotionReport};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Map, Value};

/// Parses tool arguments, rejecting unknown fields.
pub fn parse<T: DeserializeOwned>(arguments: &Value) -> Result<T, ToolError> {
    serde_json::from_value(arguments.clone())
        .map_err(|e| ToolError::InvalidInput(format!("invalid arguments: {e}")))
}

pub fn robot(workspace: &Workspace, path: &str) -> Result<RobotFolder, ToolError> {
    Ok(load_robot(&workspace.input(path)?)?)
}

/// Mesh collision geometry when the robot has imported meshes.
pub fn collider(folder: &RobotFolder) -> Result<Option<Collider>, ToolError> {
    Ok(dpo_io::robot_parts::collider(folder)?)
}

/// Gait summary labelled with the collision geometry used.
pub fn gait_result(model: &RobotModel, report: &GaitReport, collider: Option<&Collider>) -> Value {
    let mut summary = gait_summary(model, report);
    summary["collision_geometry"] = json!(CollisionGeometry::of(model, collider).label());
    summary
}

/// Gait parameters overlaid on the default crawl.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GaitInput {
    kind: Option<GaitKind>,
    period_s: Option<f64>,
    step_length_mm: Option<f64>,
    step_height_mm: Option<f64>,
    stance_knee_deg: Option<f64>,
    duty: Option<f64>,
    sway_mm: Option<f64>,
    sway_phase_deg: Option<f64>,
}

impl GaitInput {
    pub fn params(&self) -> GaitParams {
        let d = GaitParams {
            kind: self.kind.unwrap_or(GaitKind::Crawl),
            ..GaitParams::default()
        };
        GaitParams {
            kind: d.kind,
            period_s: self.period_s.unwrap_or(d.period_s),
            step_length_mm: self.step_length_mm.unwrap_or(d.step_length_mm),
            step_height_mm: self.step_height_mm.unwrap_or(d.step_height_mm),
            stance_knee_deg: self.stance_knee_deg.unwrap_or(d.stance_knee_deg),
            duty: self.duty.unwrap_or(d.duty),
            sway_mm: self.sway_mm.unwrap_or(d.sway_mm),
            sway_phase_deg: self.sway_phase_deg.unwrap_or(d.sway_phase_deg),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConstraintsInput {
    min_margin_mm: Option<f64>,
    torque_safety: Option<f64>,
    min_clearance_mm: Option<f64>,
    contact_tolerance_mm: Option<f64>,
}

impl ConstraintsInput {
    pub fn constraints(&self) -> Result<Constraints, ToolError> {
        let d = Constraints::default();
        let c = Constraints {
            min_margin_mm: self.min_margin_mm.unwrap_or(d.min_margin_mm),
            torque_safety: self.torque_safety.unwrap_or(d.torque_safety),
            min_clearance_mm: self.min_clearance_mm.unwrap_or(d.min_clearance_mm),
            contact_tolerance_mm: self.contact_tolerance_mm.unwrap_or(d.contact_tolerance_mm),
        };
        let ok = [c.min_margin_mm, c.min_clearance_mm]
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 1000.)
            && (0.1..=20.).contains(&c.torque_safety)
            && (0.01..=50.).contains(&c.contact_tolerance_mm);
        if ok {
            Ok(c)
        } else {
            Err(ToolError::InvalidInput(
                "constraints out of range (safety 0.1–20, tolerance 0.01–50 mm)".into(),
            ))
        }
    }
}

fn per_joint(model: &RobotModel, values: &[f64], digits: i32) -> Value {
    let scale = 10f64.powi(digits);
    let map: Map<String, Value> = model
        .joints
        .iter()
        .zip(values)
        .map(|(j, v)| (j.name.clone(), json!((v * scale).round() / scale)))
        .collect();
    Value::Object(map)
}

fn round(value: f64, digits: i32) -> f64 {
    let scale = 10f64.powi(digits);
    (value * scale).round() / scale
}

/// Compact report for an agent; per-sample traces are left out.
pub fn gait_summary(model: &RobotModel, report: &GaitReport) -> Value {
    let min_contacts = report
        .samples
        .iter()
        .map(|s| s.contacts.len())
        .min()
        .unwrap_or(0);
    json!({
        "feasible": report.feasible(),
        "violations": report.violations,
        "params": report.params,
        "speed_mm_s": round(report.speed_mm_s, 3),
        "stride_mm": round(report.stride_mm, 3),
        "min_stability_margin_mm": round(report.min_margin_mm, 2),
        "min_swing_clearance_mm": round(report.min_clearance_mm, 2),
        "stance_slip_mm": round(report.slip_mm, 4),
        "fewest_feet_down": min_contacts,
        "collision_samples": report.collision_samples,
        "joint_limit_excess_deg": round(report.limit_excess_deg, 2),
        "peak_load_torque_nm": per_joint(model, &report.peak_torque_nm, 4),
        "peak_speed_dps": per_joint(model, &report.peak_speed_dps, 1),
        "samples": report.samples.len(),
    })
}

/// Motions a robot offers: a `.dhx` project's own motions first, then the
/// built-in presets they do not replace.
pub fn available_motions(
    workspace: &Workspace,
    robot_path: &str,
    model: &RobotModel,
) -> Vec<Motion> {
    let mut motions = workspace
        .input(robot_path)
        .ok()
        .filter(|p| dpo_io::dhx::is_project(p))
        .and_then(|p| dpo_io::dhx::load(&p).ok())
        .map(|p| p.motions)
        .unwrap_or_default();
    let names: Vec<String> = motions.iter().map(|m| m.name.clone()).collect();
    motions.extend(
        presets(model)
            .into_iter()
            .filter(|m| !names.contains(&m.name)),
    );
    motions
}

/// The motion named by `preset` (from [`available_motions`]), or the inline
/// `motion`.
pub fn motion(
    available: Vec<Motion>,
    preset: Option<&str>,
    inline: Option<Motion>,
) -> Result<Option<Motion>, ToolError> {
    match (preset, inline) {
        (Some(_), Some(_)) => Err(ToolError::InvalidInput(
            "give either a motion preset or an inline motion, not both".into(),
        )),
        (Some(name), None) => {
            let names: Vec<String> = available.iter().map(|m| m.name.clone()).collect();
            available
                .into_iter()
                .find(|m| m.name == name)
                .map(Some)
                .ok_or_else(|| {
                    ToolError::InvalidInput(format!(
                        "no motion {name}; this robot has: {}",
                        names.join(", ")
                    ))
                })
        }
        (None, inline) => Ok(inline),
    }
}

/// Compact motion report for an agent; per-sample traces are left out.
pub fn motion_summary(model: &RobotModel, report: &MotionReport) -> Value {
    let pairs = |pairs: &[(String, String)]| -> Vec<String> {
        pairs.iter().map(|(a, b)| format!("{a}–{b}")).collect()
    };
    json!({
        "motion": report.name,
        "feasible": report.feasible(),
        "violations": report.violations,
        "duration_s": report.samples.last().map_or(0., |s| s.time_s),
        "min_stability_margin_mm": round(report.min_margin_mm, 2),
        "max_rocking_tilt_deg": round(report.max_tilt_deg, 2),
        "falls_over": report.fell,
        "peak_load_torque_nm": per_joint(model, &report.peak_torque_nm, 4),
        "peak_speed_dps": per_joint(model, &report.peak_speed_dps, 1),
        "joint_limit_excess_deg": round(report.limit_excess_deg, 2),
        "colliding_link_boxes": pairs(&report.colliding_pairs),
        "ignored_resting_overlaps": pairs(&report.resting_overlaps),
        "collision_geometry": report.collision_geometry.label(),
        "samples": report.samples.len(),
    })
}
