//! Joint checks and snapping pivots to where parts touch.
use crate::robot_inputs::{collider, parse, robot};
use crate::workspace::Workspace;
use crate::ToolError;
use dpo_io::robot_parts::{edit_folder, export_parts_new};
use dpo_robot::edit::RobotEdits;
use dpo_robot::joints::{attachment, check_joints, kind, snap_target};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckArgs {
    robot: String,
    samples: Option<usize>,
}

/// Whether each part stays attached across its joint's range.
pub fn check(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: CheckArgs = parse(arguments)?;
    let folder = robot(workspace, &args.robot)?;
    let mesh = collider(&folder)?;
    let checks = check_joints(&folder.model, mesh.as_ref(), args.samples.unwrap_or(25));
    let broken = checks.iter().filter(|c| !c.attached).count();
    Ok(json!({
        "joints": checks,
        "broken": broken,
        "method": "Each joint sweeps alone across its limits; its part's contact ring must stay \
                   within 1.5 mm of the parent's surface. Needs link meshes.",
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SnapArgs {
    robot: String,
    out: String,
    /// Joints to snap; all by default.
    joints: Option<Vec<String>>,
    /// Also turn each axis to the contact ring's normal (default true).
    axes: Option<bool>,
}

/// Moves pivots (and optionally axes) onto the contact rings; new folder.
pub fn snap(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: SnapArgs = parse(arguments)?;
    let folder = robot(workspace, &args.robot)?;
    let out = workspace.output(&args.out)?;
    let mesh = collider(&folder)?
        .ok_or_else(|| ToolError::InvalidInput("snapping needs link meshes".into()))?;
    let model = &folder.model;
    let mut edits = RobotEdits::default();
    let mut snapped = Vec::new();
    for (j, joint) in model.joints.iter().enumerate() {
        if args
            .joints
            .as_ref()
            .is_some_and(|names| !names.contains(&joint.name))
        {
            continue;
        }
        let (Some(ring), Some((pivot, axis))) =
            (attachment(model, &mesh, j), snap_target(model, &mesh, j))
        else {
            snapped.push(json!({"joint": joint.name, "snapped": false,
                                 "note": "the parts do not touch at rest"}));
            continue;
        };
        edits.joint_origins_mm.insert(joint.name.clone(), pivot);
        if args.axes.unwrap_or(true) {
            edits.joint_axes.insert(joint.name.clone(), axis);
        }
        snapped.push(json!({"joint": joint.name, "snapped": true, "ring": ring,
                             "kind": kind(joint.axis, &ring),
                             "previous_pivot_mm": joint.origin_mm,
                             "previous_axis": joint.axis}));
    }
    if edits.is_empty() {
        return Err(ToolError::InvalidInput("no joint could be snapped".into()));
    }
    let edited = edit_folder(&folder, &edits)?;
    export_parts_new(&edited, &out)?;
    let mesh = dpo_io::robot_parts::collider(&edited)?;
    let checks = check_joints(&edited.model, mesh.as_ref(), 25);
    Ok(json!({
        "robot": workspace.show(&out),
        "snapped": snapped,
        "check": checks,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DhxArgs {
    robot: String,
    out: String,
    name: Option<String>,
}

/// Writes a robot as a `.dhx` Python project.
pub fn export_dhx(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: DhxArgs = parse(arguments)?;
    let folder = robot(workspace, &args.robot)?;
    let out = workspace.output(&args.out)?;
    let name = args.name.unwrap_or_else(|| folder.model.name.clone());
    let files = dpo_io::dhx::export_new(&folder, &out, &name)?;
    Ok(json!({
        "project": workspace.show(&out),
        "files": files,
        "guide": format!("{}/docs/index.html", workspace.show(&out)),
        "note": "Edit project.py (Python with CadQuery), then use the folder with any robot \
                 tool: it is run and checked on load.",
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ValidateArgs {
    project: String,
}

/// Loads a `.dhx` project (running `project.py` when its build is stale) and
/// summarizes it.
pub fn validate_dhx(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: ValidateArgs = parse(arguments)?;
    let path = workspace.input(&args.project)?;
    let project = dpo_io::dhx::load(&path)?;
    let model = &project.folder.model;
    Ok(json!({
        "valid": true,
        "name": project.name,
        "robot": model.name,
        "files": project.files,
        "ran_python": project.rebuilt,
        "components": model.links.iter().map(|l| &l.name).collect::<Vec<_>>(),
        "joints": model.joints.iter().map(|j| &j.name).collect::<Vec<_>>(),
        "total_mass_kg": model.total_mass_kg(),
        "motions": project.motions.iter().map(|m| &m.name).collect::<Vec<_>>(),
        "pid_settings": project.pid.len(),
        "joints_without_servo": project.unrated_joints,
        "world": project.world.as_ref().map(|w| json!({
            "name": w.name,
            "spawn_mm": w.spawn_mm,
            "spawn_yaw_deg": w.spawn_yaw_deg,
            "items": w.items.iter().map(|i| &i.name).collect::<Vec<_>>(),
        })),
    }))
}
