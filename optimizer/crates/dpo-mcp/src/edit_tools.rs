//! Robot edits (weighed masses, feet, limits, ratings, pivots, axes) saved to a
//! new folder; moved pivots keep every part where it is.
use crate::robot_inputs::{parse, robot};
use crate::workspace::Workspace;
use crate::ToolError;
use dpo_io::robot_parts::{edit_folder, export_parts_new};
use dpo_robot::edit::RobotEdits;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditArgs {
    robot: String,
    out: String,
    #[serde(flatten)]
    edits: RobotEdits,
}

pub fn edit(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: EditArgs = parse(arguments)?;
    if args.edits.is_empty() {
        return Err(ToolError::InvalidInput("no edits given".into()));
    }
    let source = robot(workspace, &args.robot)?;
    let out = workspace.output(&args.out)?;
    let edited = edit_folder(&source, &args.edits)?;
    let mass = edited.model.total_mass_kg();
    export_parts_new(&edited, &out)?;
    Ok(json!({
        "robot": workspace.show(&out),
        "total_mass_kg": mass,
        "applied": args.edits,
    }))
}
