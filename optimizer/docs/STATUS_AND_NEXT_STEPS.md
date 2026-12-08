# Status and next steps — 2 December 2026

A one-page summary of what works today and what comes next. Detailed evidence
per slice is in [implementation status](IMPLEMENTATION_STATUS.md) (slices 1–33)
[part 2](IMPLEMENTATION_STATUS_Part_2.md) (slices 34–58) and
[part 3](IMPLEMENTATION_STATUS_Part_3.md) (slices 59–); usage is in the
[desktop guide](DESKTOP_VIEWER.md); the stage order is in [workflow](WORKFLOW.md).
Nothing here closes a roadmap phase's full exit gate.

The desktop now uses a Fusion-style layout: top command ribbon, left model browser,
right tool settings, canvas navigation and bottom history. The six-stage order and
independent Section Analysis are preserved.

## What works now, by workflow stage

| Stage | Implemented (locally tested) |
|---|---|
| 1 Model | STL/OBJ/3MF import (bounded subset, ZIP64, Production parts), `.dpo` projects, diagnostics; orientation (±90°, angles, lay face flat, square to X/Y) saved in project copies; **bodies**: add/cut boxes, cylinders, spheres, hollow boxes and tubes with own mesh booleans, region-permission checks and 3MF export in the source unit; generated topology bases with source restoration; applied geometry and analysis inputs saved in project copies |
| 2 Optimization | Axis-aligned orientation screening with proxy Pareto; ordered optimization stack with undo/redo, edit/reorder, export and verified reopening; free-angle orientation suggestions with support lines; overhang map with bridge candidates and support landing; methods: lowest height, least overhang, largest bed contact, fewest support marks |
| 3 Inspection | Mirror symmetry, turntable showroom with backdrops and lighting, display-only reference models (GLB/glTF/STL/OBJ/3MF) and shapes, view cube, still renders and six-view renders |
| 4 Structural analysis | Face selection and brushes, region permissions with undo/redo, named face sets; **load cases** (fixed faces, mass, force, pressure) with rigid-body reactions; **topology optimization** with generative fraction variants on our own voxel SIMP solver (unverified estimates), smoother density extraction, optional Heaviside projection, experimental print-direction voxel filter, independent weighted load cases and permission-checked Model use |
| 5 Printer parameters | User-declared printer constraint profiles; manual parameter lists for A1 mini/Bambu Studio and Ender-3 V3 Plus/Creality Print (PLA, PETG, custom); user-reported slicer estimates and comparisons |
| 6 Export | OBJ copies, candidate and history bundles, project copies, 3MF with bodies, topology result 3MF |
| Section analysis | Live X/Y/Z sections with caps, alongside every stage |
| CLI (`dpo`) | `inspect`, `import`, `open`, `optimize`, `inspect-printer-profile`, `support-map` |
| Robot lab | Separate desktop workspace and `dpo-robot` engine: poses, crawl/trot gaits with an optimizer, keyframe motions with rocking, custom keyframes and motion fitting, mesh collisions, servo sizing, joint PID, mass/rating edits, joint pivots on contact rings with a seating check, URDF export and the Blender part round trip; demo walker and Axoten Wave V1 ([plan](ROBOT_LAB_PLAN.md)); quasi-static simulations |
| Robot projects (`.dhx`) | Versioned JSON files per component, joint, material, rig, motion and PID, with schemas and an HTML guide; generated geometry (mesh, primitives, extrude, revolve) |
| MCP (`dpo-mcp`) | 19 tools for Claude and other agents in one workspace folder: model inspection, robot simulation and optimization, Blender scripts ([guide](MCP_SERVER.md)) |
| macOS app | `scripts/package_macos.py --install` builds an ad-hoc-signed app bundle with the desktop app, MCP server and CLI |

## Known gaps (honest limits)

- **No slicer runs or physical tests yet.** Support, time, material and strength
  values are geometric proxies or unverified solver estimates.
- **Session-only data:** solver results/variant history, display references and
  transient drafts are not saved. Bodies, load cases, topology settings and an
  applied generated base now persist; stack/parameter reports remain separate.
- **Topology results** can be extracted to a smoother density surface and used as
  Model geometry after permission checks. An optional source-direction voxel
  support filter reports kept-solid exceptions. Studies support up to eight
  independent weighted load cases, ignore FDM anisotropy, and get slow on large
  grids or with more cases. Extracted
  surfaces have not been mechanically re-solved; support boundaries may round.
- **Face-based tools pause** while bodies or generated topology bases are applied (they refer to original
  triangles).
- **Stress/deflection maps** (Phase 7 FEA) are not implemented beyond topology
  compliance and maximum displacement.
- **Exported 3MF files** have not been opened in Bambu Studio or Creality Print.
- **Robot lab results are quasi-static:** no dynamics, friction or servo
  compliance; mesh collisions miss parts fully inside others or passing through
  between samples; Axoten Wave masses and shoulder pivots are estimates. The MCP server has no job queue, project/region tools or `rmcp`.
- **Phase 1 qualification** (other operating systems, sustained fuzzing) and
  **face-based permission enforcement** (Phase 2) remain open.

## Next steps, in order

T6 now provides bounded marching-tetrahedra extraction, closed edge/vertex-manifold
checks, a 20% voxel-volume-change rejection gate and **Use as Model geometry**.
T7 density projection, weighted load cases and experimental print-direction voxel filtering are implemented
with physical-volume control; extracted-surface overhang qualification remains open.
Workspace persistence is implemented with bounded replay; see [project format](PROJECT_FORMAT.md).
See [T6 usage and limits](TOPOLOGY_OPTIMIZATION_PLAN.md#t6-surface-and-model-workflow).

1. **Robot lab next:** weighed Axoten Wave masses; decide whether arms should
   roll on their socket rings (as modelled) or lift (a new joint); URDF import,
   then rigid-body dynamics (R3).
2. **MCP next:** project/region tools with revision checks, job IDs and
   cancellation, and a decision on the `rmcp` SDK.
3. **Remaining topology T7:** extracted-surface overhang qualification,
   multigrid or sparse direct solves (`faer`, after
   dependency approval).
4. **Phase 7 FEA views:** stress and displacement maps on the voxel solver,
   checked against analytic beams and an independent solver.
5. **CLI parity:** `dpo bodies` and `dpo topology` with JSON reports, ahead of
   more MCP tools (Phase 8).
6. **Phase 5 redesign features:** chamfers, ribs, gussets and teardrop openings
   using the boolean engine, with added-volume accounting.
7. **Slicer evidence:** qualified printer/material profiles and an adapter;
   running a slicer needs a new explicit request. Then slice benchmarks and
   compare results (Phase 3/6 gates).
8. **Qualification:** Phase 1 platform checks and fuzzing; Phase 2 face-based
   permissions and frozen-boundary validation.

## Open decisions for the user

- Further solver dependencies (`faer`, `nalgebra`) remain optional decisions.
  T6 uses our own extraction code and adds no dependency.
- Permission to run a slicer locally for evidence (not done without a request).
- Real benchmark parts and physical test plans for the Phase 5/7/7A exit gates.
- Weighed Axoten Wave parts and servo choice; whether to adopt `rmcp` for MCP.

Documentation reconciliation: [19 November audit](DOCUMENTATION_AUDIT_2026-11-19.md).
