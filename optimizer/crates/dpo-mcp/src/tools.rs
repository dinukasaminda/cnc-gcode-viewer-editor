//! Tool catalogue, dispatch and the result envelope.
use crate::workspace::Workspace;
use crate::{edit_tools, joint_tools, model_tools, motion_tools, robot_tools, ToolError};
use serde_json::{json, Value};

/// How a tool's numbers were obtained (specification AG-005).
fn measurement_class(tool: &str) -> &'static str {
    match tool {
        "dpo_inspect_model" => "geometry: computed from the mesh; no slicing",
        "dpo_robot_simulate_gait"
        | "dpo_robot_simulate_motion"
        | "dpo_robot_fit_motion"
        | "dpo_robot_check_joints"
        | "dpo_robot_optimize_gait"
        | "dpo_robot_size_motors"
        | "dpo_robot_inspect" => {
            "simulated: quasi-static rigid-body model; no dynamics, friction, slip or servo \
             compliance; verify on hardware"
        }
        "dpo_robot_tune_pid" => {
            "simulated: single-joint rigid model with gravity and viscous damping; hobby \
             servos use their own controller"
        }
        _ => "file operation",
    }
}

/// Wraps a tool result in the specification's typed envelope.
pub fn envelope(tool: &str, result: Value) -> Value {
    json!({
        "ok": true,
        "result": result,
        "provenance": {
            "measurement_class": measurement_class(tool),
            "engine": concat!("dhorix-print-optimizer ", env!("CARGO_PKG_VERSION")),
        },
    })
}

fn path(description: &str) -> Value {
    json!({"type": "string", "description": description})
}

fn number(description: &str) -> Value {
    json!({"type": "number", "description": description})
}

fn gait_schema() -> Value {
    json!({
        "type": "object",
        "description": "Gait parameters; omitted fields use the stable default crawl.",
        "properties": {
            "kind": {"type": "string", "enum": ["crawl", "trot"]},
            "period_s": number("Cycle time, seconds (0.05–20)."),
            "step_length_mm": number("Stance stroke per step, mm."),
            "step_height_mm": number("Swing lift, mm."),
            "stance_knee_deg": number("Knee bend at mid-stance, degrees."),
            "duty": number("Fraction of the cycle each foot is down (0.05–0.99)."),
            "sway_mm": number("Fore-aft body sway amplitude, mm."),
            "sway_phase_deg": number("Sway phase, degrees."),
        },
        "additionalProperties": false,
    })
}

fn constraints_schema() -> Value {
    json!({
        "type": "object",
        "description": "Feasibility limits; omitted fields use the defaults.",
        "properties": {
            "min_margin_mm": number("Least static stability margin, mm (default 5)."),
            "torque_safety": number("Peak load torque × this must fit each rating (default 2)."),
            "min_clearance_mm": number("Least swing-foot lift, mm (default 5)."),
            "contact_tolerance_mm": number("Feet this close to the ground count as down (default 1)."),
        },
        "additionalProperties": false,
    })
}

fn motion_schema() -> Value {
    json!({
        "type": "object",
        "description": "Inline motion: keyframes ease from one to the next; omitted joints \
            keep their previous angle (starting at 0).",
        "properties": {
            "name": {"type": "string"},
            "keyframes": {"type": "array", "maxItems": 256, "items": {
                "type": "object",
                "properties": {
                    "time_s": number("Increasing time from 0, seconds."),
                    "angles_deg": {"type": "object", "description": "Joint name → degrees.",
                        "additionalProperties": {"type": "number"}},
                },
                "required": ["time_s", "angles_deg"],
                "additionalProperties": false,
            }},
        },
        "required": ["name", "keyframes"],
        "additionalProperties": false,
    })
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

fn tool(name: &str, title: &str, description: &str, schema: Value, read_only: bool) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": description,
        "inputSchema": schema,
        "annotations": {
            "title": title,
            "readOnlyHint": read_only,
            "destructiveHint": false,
            "idempotentHint": true,
            "openWorldHint": false,
        },
    })
}

/// Every tool with its input schema.
pub fn catalog() -> Vec<Value> {
    let robot = path("Robot folder or its robot.json, relative to the workspace.");
    vec![
        tool(
            "dpo_get_capabilities",
            "Capabilities",
            "Server version, workspace mode, tools and units.",
            object(json!({}), &[]),
            true,
        ),
        tool(
            "dpo_inspect_model",
            "Inspect model",
            "Inspect an STL, OBJ or 3MF: size, triangles, closed-shell volume and mesh defects.",
            object(
                json!({
                    "path": path("Model file in the workspace."),
                    "units": {"type": "string", "enum": ["mm", "cm", "m", "in"],
                              "description": "Required for STL/OBJ; 3MF carries its own units."},
                }),
                &["path"],
            ),
            true,
        ),
        tool(
            "dpo_robot_create_demo",
            "Create demo robot",
            "Write a built-in robot as a new parts folder: the four-legged demo walker or the \
             seated Axoten Wave V1 (head, arms, feet, tail).",
            object(
                json!({
                    "out": path("New folder to create."),
                    "model": {"type": "string", "enum": ["walker", "axoten_wave_v1"]},
                }),
                &["out"],
            ),
            false,
        ),
        tool(
            "dpo_robot_inspect",
            "Inspect robot",
            "Links, joints, masses, centre of mass and detected legs of a robot.",
            object(json!({"robot": robot}), &["robot"]),
            true,
        ),
        tool(
            "dpo_robot_simulate_gait",
            "Simulate gait",
            "Simulate one walking cycle: speed, stability margin, joint torques and speeds, \
             collisions and constraint violations.",
            object(
                json!({
                    "robot": robot, "gait": gait_schema(), "constraints": constraints_schema(),
                    "samples": {"type": "integer", "minimum": 8, "maximum": 720},
                }),
                &["robot"],
            ),
            true,
        ),
        tool(
            "dpo_robot_simulate_motion",
            "Simulate motion",
            "Play a keyframe motion (a preset listed by dpo_robot_inspect, or inline keyframes) \
             and report stability, rocking, joint torques and speeds, limits and box \
             collisions. For robots that sit or stand rather than walk.",
            object(
                json!({
                    "robot": robot,
                    "preset": {"type": "string", "description": "Preset name, e.g. wave_hello."},
                    "motion": motion_schema(),
                    "constraints": constraints_schema(),
                    "samples": {"type": "integer", "minimum": 2, "maximum": 2000},
                }),
                &["robot"],
            ),
            true,
        ),
        tool(
            "dpo_robot_fit_motion",
            "Fit motion",
            "Find the largest fraction of a motion's joint angles that keeps the robot \
             standing, within torque ratings and limits and collision-free, then slow it until \
             every servo is within its rated speed. Returns the fitted keyframes.",
            object(
                json!({
                    "robot": robot,
                    "preset": {"type": "string"},
                    "motion": motion_schema(),
                    "constraints": constraints_schema(),
                    "samples": {"type": "integer", "minimum": 2, "maximum": 1000},
                    "speed_margin": number("Rated speed ÷ this is the allowed speed (default 1.2)."),
                    "allow_speedup": {"type": "boolean", "description": "Also speed up slow motions (down to 0.25× time)."},
                    "save_motion": path("Optional new JSON file for the fitted motion."),
                }),
                &["robot"],
            ),
            false,
        ),
        tool(
            "dpo_robot_edit",
            "Edit robot",
            "Write a copy of a robot with weighed link masses, feet, joint limits, servo \
             ratings, pivots or axes changed by name, to a new folder. Moved pivots keep \
             every part where it is.",
            object(
                json!({
                    "robot": robot,
                    "out": path("New folder for the edited robot."),
                    "name": {"type": "string"},
                    "link_masses_kg": {"type": "object", "additionalProperties": {"type": "number"}},
                    "feet": {"type": "object", "additionalProperties": {"type": "boolean"}},
                    "joint_limits_deg": {"type": "object", "additionalProperties":
                        {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2}},
                    "joint_origins_mm": {"type": "object", "additionalProperties":
                        {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3}},
                    "joint_axes": {"type": "object", "additionalProperties":
                        {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3}},
                    "joint_ratings": {"type": "object", "additionalProperties": {"type": "object",
                        "properties": {"torque_nm": {"type": "number"}, "speed_dps": {"type": "number"}},
                        "required": ["torque_nm", "speed_dps"], "additionalProperties": false}},
                }),
                &["robot", "out"],
            ),
            false,
        ),
        tool(
            "dpo_robot_check_joints",
            "Check joints",
            "Sweep each joint across its limits and report whether its part stays attached \
             (contact ring within 1.5 mm of the parent's surface) and what it hits. Needs meshes.",
            object(
                json!({
                    "robot": robot,
                    "samples": {"type": "integer", "minimum": 3, "maximum": 181},
                }),
                &["robot"],
            ),
            true,
        ),
        tool(
            "dpo_robot_snap_joints",
            "Snap joints to contact rings",
            "Move each joint's pivot (and, by default, its axis) onto the ring where its part \
             touches the parent, keeping every part in place; writes a new folder and checks it.",
            object(
                json!({
                    "robot": robot,
                    "out": path("New folder for the snapped robot."),
                    "joints": {"type": "array", "items": {"type": "string"}},
                    "axes": {"type": "boolean", "description": "Also align axes with ring normals (default true)."},
                }),
                &["robot", "out"],
            ),
            false,
        ),
        tool(
            "dpo_robot_export_dhx",
            "Export .dhx project",
            "Write a robot as a .dhx project: a folder whose project.py builds the robot \
             with the dhorix Python module and CadQuery (components, parts, joints, \
             materials, servos, motions, PID), OBJ meshes for meshed parts, the build cache \
             and an HTML guide. Any robot tool accepts the project folder.",
            object(
                json!({
                    "robot": robot,
                    "out": path("New project folder, e.g. wave.dhx."),
                    "name": {"type": "string"},
                }),
                &["robot", "out"],
            ),
            false,
        ),
        tool(
            "dpo_robot_validate_dhx",
            "Validate .dhx project",
            "Run a .dhx project's project.py (or use its current build cache), check the \
             robot and summarize it; errors name the Python file and line.",
            object(
                json!({"project": path("Project folder or its project.py.")}),
                &["project"],
            ),
            true,
        ),
        tool(
            "dpo_robot_optimize_gait",
            "Optimize gait",
            "Search for the fastest gait meeting the constraints (seeded, deterministic).",
            object(
                json!({
                    "robot": robot, "start": gait_schema(), "constraints": constraints_schema(),
                    "budget": {"type": "integer", "minimum": 2, "maximum": 1500},
                    "seed": {"type": "integer", "minimum": 0},
                    "save_gait": path("Optional new JSON file for the best gait parameters."),
                }),
                &["robot"],
            ),
            false,
        ),
        tool(
            "dpo_robot_size_motors",
            "Size motors",
            "Pick the lightest catalog servo meeting each joint's peak torque and speed.",
            object(
                json!({
                    "robot": robot, "gait": gait_schema(),
                    "motion_preset": {"type": "string",
                        "description": "Size for this motion preset instead of a gait."},
                    "motion": motion_schema(),
                    "safety": number("Torque safety factor (default 2)."),
                    "catalog": {"type": "array", "description": "Optional motors \
                        {name, torque_nm, speed_dps, mass_g}; defaults to typical hobby servos.",
                        "items": {"type": "object"}},
                }),
                &["robot"],
            ),
            true,
        ),
        tool(
            "dpo_robot_tune_pid",
            "Tune joint PID",
            "Simulate a joint step response and auto-tune PID gains (lower ITAE).",
            object(
                json!({
                    "robot": robot,
                    "joint": {"type": "string", "description": "Joint name."},
                    "start_deg": number("Start angle (default 0)."),
                    "target_deg": number("Target angle."),
                    "duration_s": number("Simulated time, 0.05–20 s (default 1.5)."),
                    "gains": {"type": "object", "description": "Starting {kp, ki, kd} in N·m/rad."},
                    "max_overshoot_pct": number("Overshoot allowed before penalty (default 5)."),
                    "budget": {"type": "integer", "minimum": 4, "maximum": 400},
                }),
                &["robot", "joint", "target_deg"],
            ),
            true,
        ),
        tool(
            "dpo_robot_export_parts",
            "Export robot parts",
            "Write a new folder with one OBJ per link plus Blender import/export scripts.",
            object(
                json!({"robot": robot, "out": path("New folder to create.")}),
                &["robot", "out"],
            ),
            false,
        ),
        tool(
            "dpo_robot_import_parts",
            "Import edited parts",
            "Read a parts folder edited in Blender and write the updated robot to a new \
             folder; changed parts set link boxes, centres of mass and optionally masses.",
            object(
                json!({
                    "edited": path("Parts folder after blender_export.py ran."),
                    "out": path("New folder for the updated robot."),
                    "density_g_per_cm3": number("Optional effective density (solid × infill \
                        fraction) to set masses from volumes; omit to keep masses."),
                }),
                &["edited", "out"],
            ),
            false,
        ),
        tool(
            "dpo_robot_blender_script",
            "Blender script",
            "Return a parts folder's Blender import or export script so a Blender tool can \
             run it. Dhorix itself never launches Blender.",
            object(
                json!({
                    "folder": path("Parts folder."),
                    "which": {"type": "string", "enum": ["import", "export"]},
                }),
                &["folder", "which"],
            ),
            true,
        ),
        tool(
            "dpo_robot_blender_fit_script",
            "Blender fit script",
            "Return a Blender script that imports a source model (GLB, glTF, OBJ or STL in the \
             workspace), decimates the listed source objects and places them as the meshes of \
             robot links, e.g. {\"head\": [\"tripo_part_0\", \"tripo_part_6\"]}. Dhorix never \
             launches Blender.",
            object(
                json!({
                    "folder": path("Robot parts folder (from dpo_robot_export_parts or create_demo)."),
                    "source": path("Source model file in the workspace."),
                    "mapping": {"type": "object", "description": "Link name → source objects: a \
                        name, or {\"object\": name, \"cut\": {\"point_mm\": [x,y,z], \"normal\": \
                        [x,y,z], \"keep\": \"positive\"|\"negative\"}} to keep one side of a plane \
                        in robot millimetres (to split an arm from its hand).",
                        "additionalProperties": {"type": "array", "items": {"anyOf": [
                            {"type": "string"},
                            {"type": "object", "required": ["object", "cut"]}]}}},
                    "front": {"type": "string", "enum": ["-y", "+y", "+x", "-x"],
                        "description": "Blender axis the model faces (-y for glTF/GLB imports)."},
                    "mm_per_unit": number("Millimetres per Blender unit of the import (1000 for metres)."),
                    "target_triangles": {"type": "integer", "minimum": 100, "maximum": 200000},
                    "run_export": {"type": "boolean", "description": "Run blender_export.py after fitting."},
                }),
                &["folder", "source", "mapping"],
            ),
            true,
        ),
    ]
}

/// Runs one tool.
pub fn call(workspace: &Workspace, name: &str, arguments: &Value) -> Result<Value, ToolError> {
    match name {
        "dpo_get_capabilities" => Ok(model_tools::capabilities(workspace)),
        "dpo_inspect_model" => model_tools::inspect_model(workspace, arguments),
        "dpo_robot_create_demo" => robot_tools::create_demo(workspace, arguments),
        "dpo_robot_inspect" => robot_tools::inspect(workspace, arguments),
        "dpo_robot_simulate_gait" => robot_tools::simulate_gait(workspace, arguments),
        "dpo_robot_optimize_gait" => robot_tools::optimize_gait(workspace, arguments),
        "dpo_robot_simulate_motion" => motion_tools::simulate(workspace, arguments),
        "dpo_robot_fit_motion" => motion_tools::fit(workspace, arguments),
        "dpo_robot_edit" => edit_tools::edit(workspace, arguments),
        "dpo_robot_check_joints" => joint_tools::check(workspace, arguments),
        "dpo_robot_snap_joints" => joint_tools::snap(workspace, arguments),
        "dpo_robot_export_dhx" => joint_tools::export_dhx(workspace, arguments),
        "dpo_robot_validate_dhx" => joint_tools::validate_dhx(workspace, arguments),
        "dpo_robot_size_motors" => robot_tools::size_motors(workspace, arguments),
        "dpo_robot_tune_pid" => robot_tools::tune_pid(workspace, arguments),
        "dpo_robot_export_parts" => robot_tools::export_parts(workspace, arguments),
        "dpo_robot_import_parts" => robot_tools::import_parts(workspace, arguments),
        "dpo_robot_blender_script" => robot_tools::blender_script(workspace, arguments),
        "dpo_robot_blender_fit_script" => motion_tools::blender_fit_script(workspace, arguments),
        _ => Err(ToolError::UnknownTool(name.into())),
    }
}
