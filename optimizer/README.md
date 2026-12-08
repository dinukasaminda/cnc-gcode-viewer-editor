# Dhorix Print Optimizer

Local-first Rust tooling for print-aware model optimization. The current implementation provides **a native mesh viewer with toolbar panels and orientation optimization, command-line inspection and deterministic orientation screening**, following the [phased roadmap](docs/Dhorix_Print_Optimizer_Phased_Development_Roadmap_v0.1.md), [SRS](docs/Dhorix_Print_Optimizer_SRS_v0.1.md) and [testing plan](docs/Dhorix_Print_Optimizer_Testing_Benchmarking_Plan_v0.1.md).

## Run

Repository conventions live in [AGENTS.md](AGENTS.md): Google Rust style guidance,
Rust engineering practices, and an enforced 800-line limit for maintained text files.
Run `python3 scripts/check_file_lengths.py` to check the limit locally; CI checks it too.

Install Rust with rustup. The repository pins Rust 1.94.0 and commits `Cargo.lock`.

Launch the desktop viewer with the synthetic demo:

```sh
cargo run --locked -p dpo-desktop -- --demo
```

The viewer supports explicit-unit STL/OBJ and embedded-unit 3MF subset import, orbit/pan/zoom, solid/wireframe/normal-colour rendering, bounds, diagnostics, read-only face inspection and OBJ copy export. Click **Optimize** in the toolbar to run orientation screening, preview candidates and export a selected result with provenance; **Structure** opens object/mesh inspection. See [desktop usage and limits](docs/DESKTOP_VIEWER.md). The CLI remains independently runnable:

```sh
cargo run --locked -p dpo-app -- inspect tests/fixtures/synthetic/cube_20mm.obj --units mm --bed 180,180,180
cargo run --locked -p dpo-app -- inspect tests/fixtures/synthetic/cube_20mm.obj --units mm --json
cargo run --locked -p dpo-app -- inspect tests/fixtures/synthetic/cube_20mm.3mf --json
cargo run --locked -p dpo-app -- import tests/fixtures/synthetic/cube_20mm.obj --units mm --project cube.dpo
cargo run --locked -p dpo-app -- open cube.dpo --json
```

The supplied cube has 12 triangles, dimensions of 20 × 20 × 20 mm, a surface area of 2400 mm² and an oriented-shell volume of 8000 mm³. The optional `--bed` on inspection is an explicitly supplied rectangular envelope, not a validated printer/process profile. Inspection checks fit after translation; `optimize` can also search rotations. Neither accounts for keep-out areas, brims, purge towers or multiple-object packing.

`--units` is required for STL/OBJ: `mm`, `cm`, `m`, or `in`. 3MF uses its embedded units; a supplied `--units` must match. See [supported 3MF subset and archive limits](docs/3MF_IMPORT.md). Original bytes stay untouched; the working mesh is converted to millimetres. Commands return nonzero for malformed/unsupported input, invalid units/envelopes, incompatible projects and source-integrity failures. A successful inspection can still contain mesh defects: inspect its diagnostics rather than treating the exit code as printability approval.

## Implemented

| Crate | Responsibility |
|---|---|
| `dpo-core` | Versioned project/source records, length units, bounds, four region modes, face sets, load cases and body features |
| `dpo-io` | Bounded ASCII/binary STL, triangulated OBJ and Core 3MF subset imports; source preservation, project verification, saved orientation, non-overwriting OBJ export and 3MF writing in a chosen unit |
| `dpo-mesh` | Inspection (bounds, area, volume, edges, winding, components), symmetry, load resultants, primitive bodies and union/difference booleans of closed meshes |
| `dpo-regions` | Conservative spatial permission checks, overlapping restrictions and protected-feature precedence |
| `dpo-optimize` | Orientation screening and Pareto ranking, optimization stack, free-angle suggestions, footprint squaring, overhang/bridge/support-landing proxies, manual parameter lists |
| `dpo-topology` | Own voxel finite-element solver and SIMP topology optimization with keep regions and independent weighted load cases (unverified estimates) |
| `dpo-app` | `dpo inspect`, `dpo import`, `dpo open`, `dpo optimize`, `dpo support-map`, `dpo inspect-printer-profile`, JSON/Markdown reports and candidate bundles |
| `dpo-robot` | Robot lab engine: kinematics, statics and rocking, leg IK gaits and their optimizer, keyframe motions, motor sizing, joint PID (quasi-static simulations) |
| `dpo-mcp` | MCP server for Claude and other agents: model inspection, robot tools and the Blender part round trip, confined to one workspace folder |
| `dpo-desktop` | Native egui/wgpu app with the six-stage workflow: orientation and bodies, optimization stack, inspection and renders, structural load cases and topology, printer parameters and exports; plus the separate Robot lab |

Input limits default to 64 MiB, one million vertex records/unique vertices, one million triangles and 10,000 object groups. Exact duplicate positions are indexed together within the working mesh (within each leaf instance for 3MF), including negative zero; no tolerance-based welding, repair or source rewrite occurs. OBJ object/group names and ASCII STL solid names are retained. Binary STL has a single unnamed model group. Stored STL normals are not authoritative: orientation diagnostics use triangle winding.

OBJ must already be triangulated. Vertex weights other than 1, vertex colors, curves, and unknown directives are explicitly rejected. Texture/normal references and material metadata are ignored for this geometry-only import; referenced files are never opened. ASCII STL accepts conventional line-based solid/facet records. No external binaries, model downloads or remote services are required at runtime.

## Robot lab and MCP

The **Robot lab** (desktop ribbon, beside Section analysis) simulates robots made of
rigid links and revolute joints: poses, crawl/trot gaits with an optimizer, keyframe
motions such as waving, servo sizing and joint PID tuning. It opens the default project, a
robot skeleton: a bare servo frame (plates, standoffs, strut links, a servo at each of
12 joints, sensor head and grippers) defined in
[`examples/robots/dhorix_skeleton.dhx`](examples/robots/dhorix_skeleton.dhx). Link meshes round-trip through Blender. Agents such as
Claude use the same tools through `dpo-mcp`:

```sh
cargo build --release --locked -p dpo-mcp     # the project .mcp.json then works in Claude Code
cargo run --locked -p dpo-desktop -- --demo --robot default --robot-play wave_hello
```

Robots can also be kept as `.dhx` projects: a folder whose `project.py` builds the robot
in Python with the `dhorix` API and CadQuery (materials, components and parts, joints,
servos, motions and PID settings), plus any part modules it imports. A project can also
build a playground world (`dx.World`: floors, pits, steps, walls) for the robot to stand in.
Edit the Python and the Robot lab reloads it; see the [.dhx guide](docs/dhx/index.html). CadQuery
v2.8.0 is vendored in [`third_party/cadquery`](third_party/cadquery/VENDORED.md); its
OpenCascade runtime installs into a git-ignored `.venv-cad` (about 1.3 GB) with:

```sh
python3 scripts/setup_cadquery.py
```

Projects that ship their generated mesh cache, like the default biped, load without it. See the [Robot lab plan](docs/ROBOT_LAB_PLAN.md)
and the [MCP server guide](docs/MCP_SERVER.md).
Results are quasi-static simulations, not hardware measurements.

## macOS app

```sh
python3 scripts/package_macos.py --install            # build, sign ad hoc, copy to /Applications
python3 scripts/package_macos.py --install --replace  # update an installed copy
```

This builds **Dhorix Print Optimizer.app** (`com.dhorix.print-optimizer`) with
`dpo-desktop`, `dpo-mcp` and `dpo` in `Contents/MacOS` and the logo as its icon.
It is signed ad hoc for this Mac, not notarized. Installing never replaces another
app, and updates an earlier copy only with `--replace`.

## Project prototype

`cube.dpo` is currently a **directory**, not the final ZIP bundle proposed in the SRS:

```text
cube.dpo/
  project.json  # schema_version: 2, source metadata, regions and named face sets
  source.bin    # exact unmodified input bytes, independent of original filename
```

New CLI imports create one fully locked region covering the model. Saving refuses existing destinations and never writes to the original source. Opening verifies length and SHA-256 before parsing. Unknown fields, unknown modes and unsupported schema versions fail explicitly. Manifest reads are capped at 4 MiB. Source filenames are descriptive metadata, never filesystem paths. Symlinked project entries are rejected.

Schema-1 projects open through a read-only migration; saving a new copy writes schema 2. Named face sets are checked against the ordered source geometry and do not change region permissions. See [project format and compatibility](docs/PROJECT_FORMAT.md).

The source file is written and synced before the manifest. A failed save may leave an incomplete new directory; opening it fails, and existing projects remain unchanged. Crash-atomic saves, attaching candidate history to projects and ZIP packaging remain future work. Orientation candidates are saved in separate run directories. This is not a secure archive format for directories concurrently modified by another local process.

## Start orientation optimization

```sh
cargo run --locked -p dpo-app -- import tests/fixtures/synthetic/overhang_ledge.obj --units mm --project ledge.dpo
cargo run --locked -p dpo-app -- optimize ledge.dpo --bed 180,180,180 --allow-reorientation --max-candidates 24 --seed 42 --out ledge-run-001
```

The destination must not exist. The original file and project remain unchanged. Each run contains:

- `report.json`: the project/region snapshot, source and geometry hashes, options, algorithm version, every candidate and rejection, the proxy Pareto front, placement transforms, and exported file hashes.
- `comparison.md`: a readable comparison with units and explicit limitations.
- `candidate-<id>.obj`: every screened candidate, including the baseline if it fits, exported in millimetres. Rejected candidates have no mesh artifact.

The baseline keeps its original orientation and is translated so its minimum X/Y/Z is zero. `--allow-reorientation` explicitly permits rigid placement of the **entire part**, including fully locked parts. Local geometry, dimensions and source-space region permissions remain unchanged. Without the flag only the baseline is evaluated. Masks remain in original model coordinates in the report; `p_print = rotation * p_model + translation_mm` maps the part and its regions into the print frame. This does not authorize changing a hole, shell, lattice or local process setting.

The candidate budget is 1–24 including the baseline. The remaining proper axis-aligned rotations are deterministically shuffled using the seed; there are no reflections or scaling. Smaller budgets cover a subset, and symmetry-equivalent candidates are retained. The prototype accepts up to 250,000 triangles and requires the baseline to pass existing closed-shell/winding checks. Every placement is re-inspected and rejected if it exceeds the envelope, invalidates topology, or changes an edge length by more than `1e-7 mm` due to numeric precision. Invalid requests/source data fail before creating a run. If every candidate is rejected, the CLI saves the reasons and exits nonzero.

The two Pareto objectives are **overhang-area proxy** and **build height**, both minimized. `--overhang-angle 45` sets the threshold in degrees **from vertical**, strictly between 0 and 90. A downward-facing triangle counts when its normalized Z normal is less than `-sin(angle)`; facets wholly within `1e-7 mm` of the bed are excluded. Bed-contact area is reported separately. Dominance uses a `1e-9 × max(1, magnitude)` noise tolerance, and identical objectives do not dominate one another.

On the synthetic ledge, the original placement has 200 mm² of overhang proxy and 40 mm height. Side placements have 0 mm² and 10 mm height with the same 6000 mm³ volume and 2600 mm² surface area. A cube reports `no_proxy_improvement`. These are analytic geometry checks, **not measured support or printing-time improvements**. Occlusion, bridges, adhesion, stability, manufacturing restrictions and anisotropic strength are not evaluated. Slicer and structural metrics remain `null`; the front is a shortlist for slicing, not a print recommendation.

### Support map

```sh
cargo run --locked -p dpo-app -- support-map tests/fixtures/synthetic/support_shelf.obj --units mm
cargo run --locked -p dpo-app -- support-map ledge.dpo --rotation 0,90,0 --max-bridge 20 --json
```

`support-map` reports the overhang map, bridge candidates (flat undersides anchored at both ends within `--max-bridge` mm) and where vertical support columns from the remaining overhangs land: area over the bed, area resting on the part, marked faces and the tallest column. It takes a model file or a project; a project uses its saved Model-stage orientation unless `--rotation X,Y,Z` (degrees) is given. The desktop overhang map uses the same engine. It is a geometric proxy (`"evidence": "geometric_proxy"`, `slicer_metrics: null`), not slicer supports, material or print time.

Run contents are written with create-new semantics and synced; `report.json` is written last. Only a complete, parseable report with matching artifact hashes represents a completed bundle. An interrupted write may leave a partial new directory. Reuse neither partial nor complete destinations: choose a fresh path. Real slicer integration remains a later evidence gate; see the current priority list below.

## Geometry and permission limits

Volume is unavailable when a shell is open, inconsistently wound, inward oriented, degenerate, duplicated, or has non-manifold edges. Otherwise the result is an **oriented-shell volume**, not filament consumption. Self-intersections, shell nesting and non-manifold vertices are not yet checked. Every report discloses this; the diagnostic is not a printability or strength certificate.

Permission preflight uses axis-aligned spatial masks and an operation's complete affected bounds. All overlapping restrictions apply. An operation must be fully covered by the union of permitting boxes. Coverage checks are bounded and fail closed on unresolved coverage; gaps are never bridged by tolerance. See [region coverage contracts](docs/REGION_COVERAGE.md). Selection clearance creates fully locked boxes with per-axis millimetre margins, undo/redo and project persistence. Named protected features lock geometry across their entire mask until precise feature geometry is implemented. There are no mesh-editing operations yet. Passing preflight will still require post-edit surface-distance, protected-feature and manufacturability validation once editing exists.

## Checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

The checks run offline with dependencies cached by adding `--offline` to Cargo build/test commands. Rust formatting, Clippy, tests and smoke runs are local checks; GitHub CI only runs the repository file-length and script tests. Tests include parser truncation/resource limits, deterministic malformed input, analytic geometry, overlapping region permissions, source tampering, project roundtrips, orientation invariants, reproducibility, proxy ranking and CLI/export integration. They do not replace a dedicated fuzz campaign or real-model benchmarks.

## Next work

The current one-page summary of what works and what comes next is [status and next steps](docs/STATUS_AND_NEXT_STEPS.md) (2 December 2026). Details follow.

See [implementation status](docs/IMPLEMENTATION_STATUS.md) for requirement coverage and explicit gaps. Following the roadmap, Phase 1 now has the native viewer; bounded 3MF subset import is implemented, and the three real-world fixtures pass local import/render/roundtrip checks; headless UI interaction and 250k-triangle boundary tests also pass, while OS/platform and instrumented large-model qualification remain before closing that phase. Phase 2 now has a desktop bounding-box region policy editor with undo/redo and source-preserving project Save As/Open; named source face sets now persist, while face-based permission enforcement and post-edit validation remain pending. Versioned user-declared [printer constraint profiles](docs/PRINTER_PROFILES.md) can now be inspected in the CLI and loaded in Printer Parameters, with explicit application of the screening envelope. Project copies persist bodies, load cases, topology settings and generated geometry with permission checks and replay verification. T7 density projection is implemented; print-direction constraints and multiple load cases are next. A versioned slicer adapter and qualified profiles remain later evidence work; external slicers require a new explicit request. The [agent/MCP specification](docs/Dhorix_Print_Optimizer_Agent_MCP_Integration_Spec_v0.1.md)'s first slice is implemented as `dpo-mcp` ([guide](docs/MCP_SERVER.md)); project, region, job and benchmark tools remain pending. The Model stage can add or cut primitive bodies (closed-mesh booleans, permission-checked) and export the result as 3MF in the source unit. Structural Analysis can run topology optimization with generative variants on our own voxel SIMP solver (`dpo-topology`; unverified linear-elastic estimates); smoother density extraction and permission-checked **Use as Model geometry** are implemented, with source restoration. Generated Model geometry is saved in project copies; see the [topology optimization plan](docs/TOPOLOGY_OPTIMIZATION_PLAN.md). Real slicing, support-aware redesign features, FEA, AI and Bambu/Creality compatibility are not implemented. No material/time/strength improvements or real-world benchmark results are claimed.

The [Phase 1 benchmark guide](docs/PHASE1_BENCHMARKS.md) records exact original-file hashes, source licenses, opt-in tests and reproducible local timing/render checks. Third-party models and user downloads stay in ignored local folders.

The desktop follows **Model → Optimization → Inspection → Structural Analysis → Printer Parameters → Export**. See the [saved workflow requirements and stage availability](docs/WORKFLOW.md). Inspection checks mirror symmetry about a chosen X/Y/Z plane and shows the model on a display-only turntable with a black, white or custom table, spotlight and changeable backdrop, and places display-only reference models (textured GLB/glTF or STL/OBJ/3MF, such as books on a shelf) for context. Printer tuning and structural strength evaluation remain pending; section intersections and geometry export are available.

In **Structural Analysis**, edit bounding-box region permissions with undo/redo. Use **Export → Save project copy** to preserve the source and policies in a new `.dpo` folder, then reopen it from Model. [Region/project workflow](docs/DESKTOP_VIEWER.md#region-permissions-and-project-saveopen).

Structural Analysis also offers single-face, normal-angle surface-patch and connected-shell selection with add/remove and selection undo/redo. **Saved face sets → Store face set** keeps named exact selections in the project; persist them through **Export → Save project copy** and recall them after reopening. **Add selection box** creates an enclosing permission region. See [selection tools](docs/DESKTOP_VIEWER.md#face-selection-tools).

**Face brush** in Structural Analysis offers **Point** and **Area** modes with a 0–32 logical-pixel radius control. Left-drag paints visible faces along the path, supports add/remove and one undo per stroke, and cancels with Escape. Pending samples finish in bounded batches after release; camera controls return after completion or cancellation. Right-drag and middle-drag orbit; Shift+middle-drag pans. The area brush selects whole faces from sampled points inside the circle; saved permissions still use enclosing boxes.

The independent **Section analysis** toolbar panel is available alongside every workflow stage. It provides a live 3D cutaway with X/Y/Z position, flip-side
and plane-display controls, plus optional hatched fills for closed section profiles. The toolbar’s **Show original / Show optimized**
comparison keeps the selected candidate and camera. Approximate closed-profile area,
boundary length and centroid update automatically; expand the 2D plot for its centroid marker. See [live section comparison](docs/DESKTOP_VIEWER.md#live-section-comparison).

Printer Parameters now prepares [manual settings lists](docs/MANUAL_PARAMETERS.md)
for A1 mini/Bambu Studio and Ender-3 V3 Plus/Creality Print, with PLA, PETG or custom
filaments. Enter a baseline, optionally generate permission-checked infill/layer
trials, then copy or export the selected list from Export. No external slicer runs;
these trials do not establish time/material savings or retained strength.
