# Dhorix MCP server (`dpo-mcp`)

`dpo-mcp` lets Claude (Claude Code, Claude Desktop) and other MCP clients use
Dhorix tools: inspect print models, and create, simulate, optimize and edit robots
in the [Robot lab](ROBOT_LAB_PLAN.md), including a Blender round trip. It
implements the first slice of the
[agent/MCP specification](Dhorix_Print_Optimizer_Agent_MCP_Integration_Spec_v0.1.md)
(phase M1 plus robot tools). Added 2 December 2026; 19 tools. Every robot tool also accepts a
[`.dhx` project](dhx/index.html) folder.

Robots with imported meshes are checked for collisions with their meshes
(after a box test); results name the geometry used in `collision_geometry`.

## Build and connect

```sh
cargo build --release --locked -p dpo-mcp
./target/release/dpo-mcp --workspace dpo-workspace healthcheck
```

**Claude Code** reads the project's [`.mcp.json`](../.mcp.json), which starts
`./target/release/dpo-mcp --workspace dpo-workspace stdio` from the repository
root. Claude Code asks you to approve the server the first time. To add it for
another folder instead:

```sh
claude mcp add dhorix -- /ABS/PATH/target/release/dpo-mcp --workspace /ABS/PATH/dpo-workspace stdio
```

**Claude Desktop**: add to `claude_desktop_config.json` (Settings → Developer →
Edit config), with absolute paths. The installed macOS app (see
[README](../README.md#macos-app)) carries the server at
`/Applications/Dhorix Print Optimizer.app/Contents/MacOS/dpo-mcp`:

```json
{
  "mcpServers": {
    "dhorix": {
      "command": "/Applications/Dhorix Print Optimizer.app/Contents/MacOS/dpo-mcp",
      "args": ["--workspace", "/ABS/PATH/dpo-workspace", "stdio"]
    }
  }
}
```

Cursor and Codex use the same command and arguments (see the specification §6).
`dpo-workspace/` is git-ignored: robot folders, Blender round trips and copied
source models live there.

## Security model

- **One workspace folder.** Every path is resolved inside `--workspace` after
  following symbolic links; `..` is refused. Inputs must exist there; outputs must
  be new paths whose parent exists there. Existing files are never replaced or
  deleted.
- **No code execution.** The server runs no shell commands, scripts or external
  programs. It never launches Blender or a slicer; it returns Blender scripts for
  you, or a Blender tool you trust, to run.
- **`--read-only`** refuses every tool that writes.
- **Bounded work:** message size (4 MiB), robot files (1 MiB), part meshes
  (32 MiB, 250,000 triangles), samples, optimizer budgets and PID budgets are
  capped. Calls run synchronously and finish in seconds; there is no job queue or
  cancellation yet.
- **Honest results:** every result carries `provenance.measurement_class`:
  geometry computed from the mesh, or quasi-static simulation. Nothing is
  reported as measured, slicer-estimated or physically validated.
- stdout carries only protocol messages; diagnostics go to stderr.

## Tools

| Tool | Writes | Purpose |
|---|---|---|
| `dpo_get_capabilities` | — | Version, workspace mode, tools, units, what the server never does |
| `dpo_inspect_model` | — | STL/OBJ (with units) or 3MF: size, triangles, closed-shell volume, defects |
| `dpo_robot_create_demo` | folder | Demo walker or Axoten Wave V1 as a parts folder |
| `dpo_robot_inspect` | — | Links, joints, masses, centre of mass, legs, motion presets |
| `dpo_robot_simulate_gait` | — | One walking cycle: speed, stability margin, torques, speeds, collisions |
| `dpo_robot_optimize_gait` | optional JSON | Fastest feasible gait (seeded); optionally saves its parameters |
| `dpo_robot_simulate_motion` | — | Keyframe motion (preset or inline): stability, rocking, torques, collisions |
| `dpo_robot_fit_motion` | optional JSON | Largest safe fraction of a motion's angles, then servo-limited timing |
| `dpo_robot_edit` | folder | Copy with masses, feet, limits, ratings, pivots or axes changed by name (parts stay in place) |
| `dpo_robot_check_joints` | — | Does each part stay seated across its joint's range, and what does it hit? |
| `dpo_robot_export_dhx` | folder | Robot as a `.dhx` project: `project.py` (Python with the `dhorix` API and CadQuery), OBJ meshes, a build cache and a guide |
| `dpo_robot_validate_dhx` | — | Build `project.py` (cached when unchanged), listing its world's items; errors name the file and line |
| `dpo_robot_snap_joints` | folder | Pivots and axes moved onto the rings where parts touch, then checked |
| `dpo_robot_size_motors` | — | Lightest catalog servo per joint for a gait or a motion |
| `dpo_robot_tune_pid` | — | Joint step response and auto-tuned PID gains |
| `dpo_robot_export_parts` | folder | One OBJ per link, `robot.json`, manifest, `robot.urdf` and Blender scripts |
| `dpo_robot_import_parts` | folder | Edited parts → updated robot in a new folder |
| `dpo_robot_blender_script` | — | Text of a folder's Blender import or export script |
| `dpo_robot_blender_fit_script` | — | Blender script fitting a source model's objects onto links |

CLI parity without a client: `dpo-mcp --workspace DIR tools` lists the schemas and
`dpo-mcp --workspace DIR call TOOL '{"json": "arguments"}'` runs one tool.

## Robot editing with Blender through Claude

With both this server and a Blender MCP server connected, ask Claude, for
example: “Export the Wave robot's parts, make the left arm 10 mm longer in
Blender, re-import and simulate wave_hello.” Claude can then:

1. `dpo_robot_export_parts` (or `dpo_robot_create_demo`) → a parts folder.
2. `dpo_robot_blender_script` with `which: "import"` and run it in Blender: a new
   scene with one object per link, in millimetres.
3. Edit the link objects in Blender (keep their `dhorix_link` property).
4. Run the folder's export script (`which: "export"`): link meshes go back to
   `parts/*.obj` in their link frames, with modifiers applied.
5. `dpo_robot_import_parts` into a new folder, then `dpo_robot_simulate_motion`
   or `dpo_robot_simulate_gait` on the updated robot.

To dress a robot in an existing model (GLB, glTF, OBJ or STL), copy the file
into the workspace and call `dpo_robot_blender_fit_script` with a mapping of
link names to source object names; the script decimates each part, closes the
open loops where parts were cut apart and places it on its link. The
[Robot lab plan](ROBOT_LAB_PLAN.md#axoten-wave-v1) records the mapping used for
the Axoten Wave concept model.

You can run the same scripts yourself: Blender → Scripting → Open → Run Script,
or `blender --python FOLDER/blender_import.py`.

## Protocol notes and deviations

- Own dependency-free stdio transport (newline-delimited JSON-RPC 2.0):
  `initialize` (protocol revisions 2025-06-18, 2025-03-26, 2024-11-05), `ping`,
  `tools/list`, `tools/call`. Batches, resources and prompts are not offered.
  The specification recommends the `rmcp` SDK; it is not in the offline
  dependency set, so adopting it is an open decision.
- Tool failures are tool results with `isError: true` and the specification's
  error classes (`INVALID_INPUT`, `UNAUTHORIZED_PATH`, `SIMULATION_FAILED`,
  `UNSUPPORTED_CAPABILITY`); protocol errors are JSON-RPC errors.
- Not yet implemented from the specification: project/region tools, job IDs and
  cancellation, test-suite and benchmark tools, resources, HTTP transport and
  approval gates for policy changes.

Tests: `crates/dpo-mcp/tests/mcp.rs` covers the handshake, tool discovery,
JSON-RPC errors, end-to-end robot tools, workspace escapes (`..`, absolute paths,
symbolic links), no-overwrite outputs and read-only mode.
