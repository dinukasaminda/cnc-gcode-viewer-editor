# Implementation status — part 2

Continues [implementation status](IMPLEMENTATION_STATUS.md), which keeps slices one
to thirty-three, implementation decisions and validation scope. The current
done/next overview is [status and next steps](STATUS_AND_NEXT_STEPS.md).

## Thirty-fourth slice: instrumented large-mesh qualification

Roadmap Phase 1 called for instrumented large-model memory, latency and
cancellation checks. `dpo-desktop --benchmark-mesh` runs a headless synthetic
OBJ grid through the real import, inspection, scene, selection-topology and
indexed-picking paths, with one discarded warmup, bounded repeats and cancellation
probes for scene and topology preparation. Topology preparation now has
cooperative cancellation checkpoints and never publishes a partial result.
`scripts/benchmark_large_mesh.py` records binary/lockfile/harness hashes, the
child's peak RSS and per-stage summaries in a new output directory.

The local release run on an Apple M4 Pro (24 GiB) at 250,000 triangles passed:
median import 28.3 ms, inspection 60.2 ms, scene 19.9 ms, topology 18.0 ms and
64 picks in 0.21 ms; cancellation was observed in all five samples with a median
request-to-join of 0.03 ms (scene and topology); peak RSS 162 MiB; whole harness
1.9 s. See [Phase 1 benchmarks](PHASE1_BENCHMARKS.md#large-mesh-qualification).
GPU memory, frame time, thermal state, other platforms and hosted CI remain
unmeasured, so Phase 1 is still not closed.

## Thirty-fifth slice: overhang map (Phase 5 support visualization proxy)

`dpo_optimize::overhang` now classifies every face as bed contact, overhang (with
severity from the threshold to straight down) or self-supporting. Screening's
overhang-area proxy uses the same classifier, so maps and reports cannot diverge;
an integration test reproduces every screened ledge candidate's proxy from its
map. The Optimization panel's **Overhang map** colours the displayed original or
candidate/history state (orange → red overhang, blue bed contact) at the shared
screening angle, reports area, share and faces, and shows screened original →
candidate values. **Show original / Show optimized** gives the before/after view.
A bounded background worker recomputes when geometry or the angle changes and
discards superseded results.

This is a geometric proxy: no bridges, occlusion, existing supports, slicer
supports or print-time/material evidence. Phase 5's exit gate (actual slicer
metrics on a hook and a support-heavy fixture, and generated support-reducing
features) remains open.

Local validation passed 287 Rust tests with cached fixtures (286 plus one
ignored in the standard run), the eight Python tests, Clippy with warnings denied, rustfmt, the 800-line audit and whitespace
checks. A native screenshot (`runs/optimization-overhang-map.png`, viewed from
below) showed the red ledge underside and the blue bed-contact foot.

## Thirty-sixth slice: view cube and still renders

A view cube in every stage's viewport snaps the camera to the clicked face, edge
or corner (refitting like Front/Top) and orbits when dragged; it is hit-tested on
the same orthographic basis as the scene and never picks model faces.

Inspection's **Render image** draws the current view offscreen with the viewport
pipelines at up to 3×3 supersampling, reads it back, averages coverage in linear
light and composites over the showroom backdrop, transparency or a solid colour on
a worker before writing a new PNG. Checkboxes include or exclude the model, each
reference model, the table, edges and analysis overlays; sizes reach 8192 px with
supersampling reduced to fit device texture limits and a 64-megapixel budget.
`--render-image` renders the loaded view and exits for automation.

Tests cover cube orientation/hit-testing and headless snap/orbit isolation, size
and supersampling limits, new-file-only destinations, linear coverage blending,
transparent alpha, backdrop cover cropping and render-content selection. The
native GPU pass produced a 1920 × 1080 render
(`runs/render-showroom-book.png`) with backdrop, table, textured GLB book and the
model; `runs/inspection-view-cube.png` shows the cube. A `u8` overflow in the
cube's face shading, found by that native run, was fixed. GPU readback is not
exercised by headless tests. Local validation passed 295 Rust tests with cached
fixtures (294 plus one ignored in the standard run), eight Python tests, Clippy
with warnings denied, rustfmt, the 800-line audit and whitespace checks.

## Thirty-seventh slice: real-world 3MF, File menu, shapes and Inspection tools

User-reported 3MF failures were reproduced on local Fusion 360 and Bambu Studio
exports. `dpo-io` now accepts consistent ZIP64 packages, Production-extension
multi-part models (`p:path`), colour/material resources, vendor annotations and
unknown relationship types; it decompresses only the parts geometry needs and
still rejects unsafe paths, inconsistent ZIP64 records, unknown namespaces and
geometry-changing extensions. Fifteen of sixteen local files now import (four
before); the remaining one exceeds the geometry budget. See [3MF import](3MF_IMPORT.md).

The desktop gained a **File** menu with an in-app, bounded file browser (no native
dialog dependency is available offline) for open, import, backdrop, project save,
OBJ/candidate export and render, plus ⌘/Ctrl+O and ⌘/Ctrl+S. Inspection is now a
tool strip of five panels, can highlight the model in a chosen colour and can add
editable boxes and cylinders as display-only references.

Tests cover the ZIP64/Production/vendor layouts and their rejections, file-browser
filtering/sorting/save naming/unit requirements, menu-driven open/save/export/render
and reference import, shape geometry (closed, outward, sized), in-place resizing,
tool-strip visibility and Inspection-only highlighting. Native runs opened the
user's Fusion `remote-shelf.3mf` in Inspection and rendered it highlighted; they
also exposed and fixed a uniform-row copy bug the headless tests cannot reach. Local
validation passed 308 Rust tests with cached fixtures (307 plus one ignored in the
standard run), eight Python tests, Clippy with warnings denied, rustfmt, the 800-line
audit and whitespace checks.

## Thirty-eighth slice: Model-stage orientation and rendered preview

At the user's request the Model stage sets the part's starting pose.
`dpo_optimize::orientation` provides exact quarter turns, X-Y-Z angles, world-axis
turn composition, lay-a-face-flat (Rodrigues) and bed placement with an
edge-length preservation check, plus a validation-only face-set rebinding for the
rotated copy and a matching comparison for recorded projects. The desktop keeps
the source mesh, permissions and face sets untouched and adds an oriented *base*
that Optimization (screening, history, previews, candidate export), Inspection,
Section Analysis, overhang maps, printer fit, parameter reports and model export
start from; region boxes are drawn through the pose. Orientation runs on the job
worker, rejects stale results, clears dependent results and is locked while the
history has steps. Screening reports record the pose. Orientation is not yet
persisted in project copies.

The Render tool now opens in a rendered preview that applies the same include,
edge and overlay choices and background as the saved image (shared code), with a
Work view toggle; the image is named without an extension and saved through the
location picker.

Tests cover quarter-turn exactness, Euler round trips, lay-flat for arbitrary
normals, bed placement and shape preservation, face-set rebinding, UI turns,
lay-flat and reset, screening/preview/export from the pose with named face sets,
history locking, stale-result rejection, preview content and the toggle. Native
screenshots showed the Orientation controls and the rendered preview. Local
validation passed 318 Rust tests with cached fixtures (317 plus one ignored in the
standard run), eight Python tests, Clippy with warnings denied, rustfmt, the 800-line
audit and whitespace checks.

## Thirty-ninth slice: lighting modes and six-view renders

Showroom lighting is now Spotlight, Soft spread light (no cone, beam or pool;
spot-free preset backdrops) or No extra light, chosen in the Showroom or Render
tool and passed to the shader through one more uniform row. **Render six views**
builds front/back/left/right/top/bottom cameras from the view-cube axes, fits
them to the included content, neutralises the turntable angle, hides the table
from below, renders one view per native frame and composes on workers. A gallery
previews the results; saving writes `<prefix>_<view>.png` for all six only when
none exists. `--render-views` automates it.

Tests cover lighting codes and spot-free backdrop features, Render-tool lighting
selection, view naming and all-or-nothing saving, per-view camera directions,
turntable neutralisation, bottom-view table hiding, and the gallery → prefix →
save flow including refusal of existing names. Native runs rendered the user's
`remote-shelf.3mf` in soft and no-light modes and as six axis-aligned views
(`runs/shelf_*.png`, ignored). Local validation passed 324 Rust tests with cached
fixtures (323 plus one ignored in the standard run), eight Python tests, Clippy
with warnings denied, rustfmt, the 800-line audit and whitespace checks.

## Repository CI scope (2026-11-04)

At the user's request GitHub CI no longer runs Rust checks on push or merge. The
workflow (`.github/workflows/ci.yml`, "Repository checks") runs only the 800-line
audit and the Python script tests on Ubuntu. Formatting, Clippy, workspace tests,
CLI smoke runs and desktop screenshots remain the local verification set in
[AGENTS.md](../AGENTS.md); Linux and Windows builds are no longer exercised by CI.

## Fortieth slice: free-angle orientation suggestions (Phase 5)

`dpo_optimize::orientation_search` extends orientation search beyond the 24
axis-aligned screening turns. It evaluates the current pose, the largest
area-weighted flat-face groups laid on the bed and a deterministic Fibonacci
sweep, deduplicated by down direction, with the shared overhang classifier,
height, bed contact and screening's Pareto rule, plus an envelope check. Search
is bounded (250,000 triangles, about 120 poses), cancellable and reports
progress. The Optimization panel lists ranked suggestions and applies one as the
Model-stage orientation through the existing locked, stale-checked pose flow;
suggestions are gated by the whole-part rotation permission.

Tests show a 20 mm cube modelled at a compound 30°/20° tilt, where the best of
the 24 axis turns keeps more than 1 mm² of overhang proxy, is laid on a whole
face (400 mm² contact, 20 mm tall, no overhang); the ledge's documented 200 mm²
baseline drops to zero; results are deterministic; envelope misses rank last;
invalid requests and cancellation return no partial results; and UI tests cover
permission gating, applying a suggestion, stale results and the history lock.
Rotation about Z is not optimized and no slicer validation exists, so the Phase
5 exit gate (support-reducing features with actual slicer metrics) stays open.
Local validation passed 330 Rust tests with cached fixtures, eight Python tests,
Clippy with warnings denied, rustfmt, the 800-line audit and whitespace checks.

## Forty-first slice: saved Model-stage orientation

Project copies now keep the Model-stage pose. `dpo_io::save_project_oriented`
writes an optional, versioned `orientation.json` bound to the source SHA-256
beside an unchanged `project.json` (no schema bump, identical project hashes), and
`load_project_orientation` reads it with size, symlink, unknown-field, version,
range and source-binding checks. The desktop restores the pose on the load worker,
shows it in the angle fields and counts pose changes as unsaved project work until
a copy is saved. See [saved orientation](PROJECT_FORMAT.md#saved-orientation-optional).

Tests cover the round trip with a byte-identical manifest, older-reader
compatibility, refusal of invalid angles before output, rejection of tampered,
foreign, future, malformed and symlinked files, and the desktop save → reopen →
unsaved-tracking flow.

The full run also exposed nondeterminism in the fortieth slice: flat-face groups
were collected in a randomly ordered hash map, so equal-area ties changed which
poses were tried and their ranking between runs. Groups now use an ordered map and
a stable sort; the determinism test passes repeatedly. Local validation passed 333
Rust tests with cached fixtures, eight Python tests, Clippy with warnings denied,
rustfmt, the 800-line audit and whitespace checks.

## Forty-second slice: footprint squaring about Z

`dpo_optimize::footprint` finds the smallest enclosing footprint rectangle of a
pose (monotone-chain convex hull, rotating calipers over hull edges) and the
smallest turn about Z, in (-45°, 45°], that aligns it with X/Y. Free-angle
suggestions now apply it, so their envelope check and reported footprint use the
tight rectangle; the current pose keeps its own turn. **Model → Square to X/Y
axes** squares the current pose on the orientation worker, leaving height and
overhang unchanged.

Tests cover hull degeneracies, exact yaws and extents for rotated rectangles,
squaring a ledge skewed 25° back to 30 × 10 mm, a laid-flat compound-tilted cube
fitting a 20.5 mm envelope only after squaring, and the desktop button on skewed
and already square parts. Local validation passed 338 Rust tests with cached
fixtures, eight Python tests, Clippy with warnings denied, rustfmt, the 800-line
audit and whitespace checks.

## Forty-third slice: bridge candidates in the overhang map (Phase 5)

`dpo_optimize::bridges::classify_bridges` groups near-flat downward overhang faces
(≤ 10° from facing down) into edge-connected regions. A region edge is anchored
when an adjacent face outside it continues downward; a region is a bridge
candidate when anchored edges lying across some horizontal direction (15° steps)
bound both ends and the span is within the limit (default 20 mm, at most
1000 mm). Cantilevers anchored on one side stay overhangs. The desktop overhang
worker classifies bridges after mapping, colours them purple, adds **Max bridge
span** and reports bridge area, regions, longest span and remaining overhang.
Screening's overhang proxy and Pareto metrics are unchanged; no slicer bridge,
cooling or material evidence is implied.

A new golden fixture, `FX-BRIDGE-ARCH` (`tests/fixtures/synthetic/bridge_arch.obj`,
original synthetic Π arch, 40 × 10 × 20 mm, 5600 mm³), has a 20 × 10 mm underside.
Tests cover the 200 mm² bridge within 25 mm and none within 15 mm, the ledge
cantilever, the arch turned 90°, invalid limits, a mismatched map, cancellation,
and the desktop overlay and span setting. A native screenshot from below showed
the purple underside and blue bed contact. Local validation passed 342 Rust tests
with cached fixtures, eight Python tests, Clippy with warnings denied, rustfmt,
the 800-line audit and whitespace checks.

## Forty-fourth slice: support landing check (Phase 5)

`dpo_optimize::support_landing` samples every overhang face that is not a bridge
candidate (1 mm spacing, widened to about 200,000 samples and at most 64 per
face) and drops a vertical column from each sample. A bounded XY grid (at most
256 × 256 cells and 8 million references) finds the first surface below; columns
that meet the part mark that face, and the rest reach the bed. The report gives
overhang area over the bed and over the part, marked faces, the tallest column
and the sample count. The desktop overhang worker runs it after bridge
classification, colours marked faces pink and reports the split. Screening
metrics are unchanged; tree supports, interface gaps, cleanup effort and slicer
results are not modelled.

A new golden fixture, `FX-SUPPORT-SHELF` (`tests/fixtures/synthetic/support_shelf.obj`,
original synthetic C-bracket, 30 × 10 × 20 mm, 3000 mm³), has a cantilevered slab
whose underside lies 150 mm² over the base and 100 mm² over the bed. Tests cover
that split and the 15 mm tallest column, marked faces limited to the base's upper
face, the ledge reaching only the bed, the arch needing no columns once bridged
(200 mm² over the bed when not), a turned shelf, mismatched maps, cancellation and
the desktop overlay and report. A native screenshot showed the pink landing face
under the slab. Local validation passed 346 Rust tests with cached fixtures, eight
Python tests, Clippy with warnings denied, rustfmt, the 800-line audit and
whitespace checks.

## Forty-fifth slice: support map in the CLI and orientation suggestions

`dpo support-map` runs the desktop overhang, bridge and support-landing engines on
a model file or project and prints text or a versioned JSON report
(`report_schema_version` 1, `evidence: "geometric_proxy"`, `slicer_metrics: null`).
Projects use their saved Model-stage orientation unless `--rotation` overrides it;
`--overhang-angle` and `--max-bridge` match the desktop settings. Free-angle
suggestions now also show a support-landing line for the current pose and every
suggestion (area over the bed and on the part, tallest column, bridge area) at the
overhang map's bridge span; ranking is unchanged, and results go stale when the
span changes.

Tests cover the shelf's bed/part split and its flipped pose (150 mm² resting on
the part, 10 mm tallest column), the arch bridged at 25 mm and needing columns at
15 mm, a saved flipped project used by default and overridden by `--rotation`,
refusal of `--units` for projects, invalid spans, angles and rotations with no
report, the ledge suggestion lines and staleness after a span change. Local
validation passed 351 Rust tests with cached fixtures, eight Python tests, Clippy
with warnings denied, rustfmt, the 800-line audit and whitespace checks.

## Forty-sixth slice: support-mark objective in the optimization stack

`stack::Method::FewestSupportMarks` (serialized `fewest_support_marks`, short label
*Marks*) places each screened axis-aligned candidate and runs the support-landing
check with columns from every overhang face (no bridge exclusion, so recipes need
no extra parameter). It selects the least overhang area resting on the part, with
the existing baseline-first tie rule; scoring honours stack cancellation and never
publishes partial results. Existing recipes and the other methods are unchanged;
the step report's proxy warning now names support marks. The desktop method
dropdowns (add and edit) list it.

Tests cover the shelf: 150 mm² of marks at its source pose, a selected candidate
matching an independent first-minimum reference with no marks, identical replay,
serde round trips, cancellation during scoring, and the desktop adding the step
and showing a mark-free preview. Local validation passed 354 Rust tests with
cached fixtures (three consecutive full runs), eight Python tests, Clippy with
warnings denied, rustfmt, the 800-line audit and whitespace checks. One earlier
full run stopped after 18 tests; it did not recur and its failure was not captured.

## Forty-seventh slice: structural load cases with rigid-body reactions (Phase 7)

`dpo_core::LoadCase` names fixed face sets and loads on others: hanging mass (kg,
weight along a source-frame gravity direction with standard gravity
9.80665 m/s²), total force (N) or pressure (kPa, along each face's inward
normal). Validation bounds names, counts (8 cases, 16 loads), magnitudes and
references, and rejects a face set used twice in one case; strict serde rejects
unknown fields. `dpo_mesh::loads::resultants` checks face sets against the
indexed source geometry, spreads each load over its faces and returns applied
forces, the total, the support area and centroid, and the reaction force and
moment (N·m) the fixed faces must supply for rigid-body equilibrium. The desktop
Structural Analysis panel defines cases with role dropdowns that keep per-kind
values, a gravity dropdown with a preserved custom direction, cached results and
a blue/orange face overlay. No stress, deflection, reaction distribution,
self-weight or safety factor is computed, and cases are not yet saved to projects.

Tests cover a 100 × 10 × 10 mm cantilever (tip mass weight and m·g·L moment, a
10 kPa top pressure giving 10 N at 50 mm, an axial tip force with no moment,
sideways gravity), stale face sets, missing references, invalid magnitudes,
duplicate names and serde strictness, plus desktop cases on the 20 mm cube with
dropdown roles, preserved mass values, reaction text, overlay values, incomplete
case errors, stage changes, unique names and removal. A native screenshot showed
the orange loaded face.

This slice also fixed an intermittent desktop test
(`file_menu_imports_references_into_the_references_tool`, about 1 in 6 runs): the
reference import completes after that frame's panels are drawn, so the test now
draws one more frame, and the app requests a redraw when an import finishes. The
desktop binary then passed 70 consecutive runs. Local validation passed 361 Rust tests with
cached fixtures in two consecutive full runs, eight Python tests, Clippy with
warnings denied, rustfmt, the 800-line audit and whitespace checks.

## Forty-eighth slice: add/cut bodies and 3MF export (user request)

`dpo_core::BodyFeature` describes a box, cylinder, sphere, hollow box or hollow
cylinder with an operation (add or subtract), a source-frame centre in mm and an
X→Y→Z rotation; strict serde and bounded sizes. `dpo_mesh::primitives` builds closed,
outward-wound bodies (chords about 1 mm, 24–96 segments). `dpo_mesh::boolean`
implements union and difference of closed solids: triangles meeting the other
solid are split along crossing segments and coplanar overlaps into convex pieces,
shared vertices are propagated across edges and seams to close T-junctions, and
pieces are classified by coplanar partners or oblique ray parity. Untouched
triangles keep their exact vertices; internal cavities are allowed. Results are
checked as closed, manifold and consistently wound; otherwise the body is moved by
at most 1e-5 of the combined size and retried, and the offset is reported.
`dpo_mesh::bodies::apply_bodies` applies ordered features per object (adds join
the first overlapping object or stand alone; cuts change every overlapping object)
within one million triangles. `dpo_io::write_3mf_new` writes the result in the
source unit.

The desktop Model stage gains **Bodies (+ add / − cut)** with shape and operation
dropdowns, per-shape values, a coloured preview, an editable list and **Apply
bodies** on the orientation worker: the base is now source → bodies → orientation.
Every body passes the region preflight for exterior geometry (whole bounds for an
add, the overlap with the model for a cut); **Add editable region for these
bodies** adds an undoable fully editable box for missing coverage only. Face
selection, face sets and load overlays pause while bodies are applied; the engine
copy of the project omits face sets for bodied geometry. Optimization history,
manual parameter plans and their restore/undo checks now bind to the base
geometry hash, which also fixes histories being discarded after a Model
orientation. Bodies are session-only for now.

Tests cover primitive volumes and placement; booleans with exact analytic volumes
for a drilled hole, flush pockets, cuts along cap diagonals, coplanar unions, a
boss resting on a face, a rotated cutter, a sphere at a corner, tube unions,
hollow-box cuts, disjoint and contained bodies, total cuts, open inputs and
cancellation; a seeded fuzz over cube, sphere and tube models with snapped
placements and rotations checking V(A ∪ B) = V(B) + V(A − B) (60 cases by default;
5000 local release cases all solved, 55 with a sub-micrometre nudge); multi-object
application; 3MF round trips in millimetres and inches; and desktop flows for
permission denial, apply, orientation after bodies, 3MF export in mm and inches,
coverage regions, removal, and history acceptance after orientation. A native
screenshot showed a 3MF cube with a drilled hole, a groove and a sphere preview.
Slicer compatibility of exported 3MF files was not checked here. Local validation
passed 376 Rust tests with cached fixtures in two consecutive full runs, eight
Python tests, Clippy with warnings denied, rustfmt, the 800-line audit and
whitespace checks.

## Forty-ninth slice: topology optimization and generative variants (Phase 7A)

Added at the user's request; the plan is [Phase 7A](TOPOLOGY_OPTIMIZATION_PLAN.md)
and the roadmap now links it. The new `dpo-topology` crate (our own algorithms;
`rayon` 1.12, MIT/Apache-2.0, for parallel loops, resolved from the local cache)
builds a voxel grid over the model's solid or its bounding box plus a margin,
classifies elements with keep-empty and keep-solid bodies, adds a solid skin
under every supported and loaded face, clamps nodes near fixed faces and spreads
loads per node by area share with each closest triangle's traction (independent
of triangulation). It solves linear elasticity with exact trilinear hexahedra and
a matrix-free, node-gather, Jacobi-preconditioned conjugate-gradient solver with
warm starts, and runs SIMP with a linear-hat density filter and bisected
optimality-criteria updates. Outputs are densities, compliance history, maximum
displacement and a closed voxel surface. Limits: 250,000 material elements, 400
cells per axis, 300 iterations, 16 keep regions; cancellation is polled in the
solver. `dpo_mesh::boolean::SolidQuery` now exposes point-in-solid tests.

The desktop adds **Topology optimization (generative design)** to Structural
Analysis: design space, targets, material, single or ±10 % generative variants,
keep regions (shared shape editor, now `shape_editor.rs`), live progress, variant
comparison, an orange result preview with **Hide model**, and 3MF export in the
source unit. Small solves run vector work sequentially; the plate test dropped
from 5.5 s to 0.9 s.

Tests cover element symmetry and rigid-body modes, an axial bar matching
P·L/(E·A) to 1e-6, a cantilever approaching Euler–Bernoulli with refinement,
SIMP volume targets, falling compliance, mirror symmetry, solid skins, a
keep-empty bolt hole, bounding-box margins, invalid settings and cancellation,
plus desktop generative variants (20/30/40 % with stiffness ordered by material),
result drawing, hiding the model and 3MF export, and the missing-load-case path.
A native screenshot showed an optimized 20 mm cube. Results are unverified
estimates; no strength or improvement is claimed. Local validation passed
383 Rust tests with cached fixtures in two consecutive full runs, eight Python
tests, Clippy with warnings denied (`--locked`), rustfmt, the 800-line audit and
whitespace checks.

## Fiftieth slice: topology surfaces and Model use (T6)

Continued from the existing body and topology implementation after reconciling
the [documentation and current backlog](DOCUMENTATION_AUDIT_2026-11-19.md).
`dpo-topology::extraction` reconstructs a density-0.5 surface with consistently
split tetrahedra, shared edge vertices and a zero-density exterior collar. It
enforces grid and 250,000-triangle budgets, closed/wound/nondegenerate geometry,
single-cycle vertex links and a maximum 20% volume difference from thresholded
voxels. Solid/void classes override densities. No dependency was added.

Structural Analysis now offers **Extract smooth surface** and **Use as Model
geometry**. Extraction updates the orange preview and 3MF export. Applying a
surface requires exterior-edit permission over the union of source, old and new
bounds. Workers are cancellable; stale project, face-set, settings or load-case
results cannot replace the current geometry. Body/region drafts and optimization
history must be resolved first. The generated source-frame base supports later
orientation, bodies and export while preserving imported bytes and annotations.
Source face tools pause until **Restore imported geometry** returns the original
base. Session-only geometry triggers the unsaved-work guard; project copies do
not yet save it.

Six extraction tests cover deterministic manifold surfaces, cavities, solid/void
overrides, malformed input, empty/large-volume-change rejection, cancellation,
point-touching vertex fans and the triangle budget. Three headless desktop tests
cover extraction, permissions, atomic stale/cancelled results, source retention,
3MF round trip, orientation/restoration, draft/history guards and small-window
layout with Section Analysis open. The workspace suite passed 391 tests with one
fixture test ignored, and 392 with cached fixtures included; eight Python tests
also passed. Clippy with warnings denied, rustfmt, file lengths and whitespace
checks passed.

Native smoke evidence: `runs/t6-density-surface-smoke.png` shows an extracted
synthetic sphere in the Structural Analysis viewport (controls are covered by
headless tests). The reproducible `dpo-topology` example `extract_surface` produced
9,216 triangles and 3,040.740 mm³, a −2.290% difference from thresholded voxels.
Artifacts stay in ignored `runs/`; this is synthetic geometry evidence only.

Limits: extraction may round support/keep boundaries and introduce directional
facets. Compliance/displacement still refer to the voxel solve; the surface is
not mechanically re-solved or physically validated. No slicer was launched.
The next task is persistence of bodies, load cases, topology settings and
generated bases in project copies, before the remaining T7/T8 work.

## Fifty-first slice: workspace persistence

Project copies now include a strict version-1 `workspace.json` sidecar without
changing schema 2 or rewriting old projects. It binds to preserved source bytes,
ordered source geometry and named face annotations. It stores applied bodies,
load cases/selection, topology settings/keep regions/margin/variant mode and the
optional generated source-frame Model base. Orientation remains in its existing
sidecar. Incomplete but well-formed load cases can be saved; solver readiness
continues to require valid supports and loads.

Opening checks bounded data, geometry hashes, closed/manifold generated geometry,
current project permissions and deterministic body replay before publishing the
new workspace. Sidecars never replace permission or annotation authority. Source
bytes remain exact; source geometry can still be restored after removing later
bodies/history. Malformed or denied opens preserve the active workspace. Saving
validates on a cancellable worker before reserving a new destination, publishes
the manifest last and marks only the captured snapshot saved. Bodies, analysis
inputs and generated-base changes participate in close/replacement warnings;
unapplied body/region drafts must be resolved before saving. Reopening hides the
new-body preview so it cannot look like an extra restored object.

Seven new IO tests cover bodies/load/settings round trips, exact generated
vertices, permission changes, stale bindings, versions, unknown fields, corrupt
geometry, replay hashes, cancellation, byte limits, symlinks, create-new behavior
and incomplete load cases. Five headless desktop tests cover full generated-base
→ body → orientation restoration, controls/dirty state, source restoration,
corrupt/denied opens, unapplied drafts, failed/cancelled saves and edits during a
save. Workspace checks passed 403 Rust tests with one fixture test ignored, and
404 with cached fixtures included; eight Python tests, Clippy with warnings
denied, rustfmt, file-size and whitespace checks also passed. The final preview
visibility adjustment passed the five targeted desktop tests.

Native smoke check reopened `runs/persistence-smoke.dpo` and rendered the generated
base, square cut and 30° Model orientation (`runs/persistence-reopen-final.png`).
The synthetic fixture is reproducible with the `dpo-io` example `workspace_copy`;
its 56-triangle geometry is not solver evidence. The first native attempt was
blocked by sandboxed macOS window services; the unrestricted rerun succeeded.

Limits: solver results/unapplied variants, stack checkpoints, printer worksheets,
display references and transient drafts are not stored. Existing separate
history/parameter exports remain available. Current source-only CLI commands and
older readers ignore the workspace sidecar; CLI workspace parity remains pending.
Crash-atomic saves and protection from concurrent local filesystem tampering are
unchanged limitations. No slicer, independent solver or physical test was run.
The next planned task is topology T7, beginning with density projection.

## Fifty-second slice: T7 density projection

Added an optional smooth tanh Heaviside projection after the density filter, with
chain-rule compliance and physical-volume derivatives. The FE solve, density
output and extraction use the projected field; passive solid/void cells stay fixed.
Sharpness starts at 1, doubles every 20 iterations or when a stage settles, and
stops at the requested target. Bounded volume restoration between stages rejects
unattainable targets. OC searches projected volume with a bounded multiplier loop;
convergence checks both design/physical changes and requires target sharpness.
Progress and results report the sharpness actually reached, and the final FE solve
uses the returned density state. A gray-density score quantifies intermediate
values without claiming printing or structural improvement.

The desktop adds a labeled mode dropdown with conditional sharpness/threshold
fields. Switching off retains custom values, workspace copies save them, and
old sidecars missing projection fields reopen with projection disabled. Changed
settings block stale surface application. Enabled saved projection expands the
Topology tool on its first opening. No dependency was added.

The filter was separated into a cohesive module, given cancellation checkpoints,
and bounded before stencil construction (conservative 32-million cell/stencil-box
work estimate). Excessive filter radius now fails with a correction message.
Projection/volume mapping lives in its own module; all maintained files remain
under 800 lines.

Seven new solver tests cover normalized endpoints, monotonicity, derivatives,
filter/projection volume and objective finite differences with passive cells,
compliance gradients against finite-difference FE solves, volume preservation,
symmetry and reduced grayness on a synthetic cantilever, short-run reporting,
cancellation, infeasible volumes, resource limits and legacy settings. Two new
headless desktop tests cover dropdown toggling, custom-value retention, save/open,
legacy sidecars, actual sharpness reporting and stale surface protection.

Validation passed 412 Rust tests with one fixture test ignored, and 413 with cached
fixtures included; eight Python tests, Clippy with warnings denied, rustfmt, the
800-line audit and whitespace checks passed. Native startup/reopening was inspected
in `runs/projection-settings-smoke.png`: the restored topology panel and viewport
rendered. Projection fields below the initial scroll position are covered by the
headless tests; native automation could not attach to the unbundled executable.
The native test workspace remains open for manual inspection.

T7 is only partially complete. Print-direction overhang constraints, multiple
weighted load cases, faster solver options and independent/physical validation
remain pending. Projection alone does not ensure minimum feature sizes or local
mesh convergence. See the [projection contract and references](TOPOLOGY_OPTIMIZATION_PLAN.md#t7-density-projection-first-step).

## Fifty-third slice: menus, stage bar and left tool rail (user request)

The desktop layout was reorganized because long, stacked panels were hard to use.
A compact menu bar now carries the logo, **File**, **View** (display mode, bounds,
fit/front/top, Section analysis, tool panel, go to stage) and **Help**. One stage
bar holds the numbered stages with ◀/▶, Section analysis, the original/optimized
toggle and an unsaved marker; the separate header and bottom navigation rows are
gone. Each stage's tools sit in a 60 px icon rail (`tool_rail.rs`), and the chosen
tool opens one resizable panel with a title, a **?** hover explanation and a hide
button; choices are remembered per stage and hidden by clicking the active tool.
Former collapsing sections (face selection, face sets, bodies, topology) are now
tools; Inspection's tool strip moved into the rail with the same labels. Sixty
long notes collapse to one muted, truncated line with the full text on hover;
redundant headings and intro paragraphs moved into tool help. The running task and
Cancel moved to the one-line status bar. Panel widths keep the 850 × 600 minimum
window usable with Section analysis open.

The headless test harness gained `tool(label)`, which clicks the real rail button
(switching stage first when needed). Existing interaction tests were updated to
open tools instead of collapsing headers; two new tests cover every stage's tools,
one panel at a time, hiding and reopening, remembered tools, ◀/▶ navigation and
the View/Help menus. Native screenshots checked the Structural, Optimization,
Inspection, Model → Bodies and Structural → Topology layouts. Local validation
passed 415 Rust tests with cached fixtures in two consecutive full runs, eight
Python tests, Clippy with warnings denied (`--locked`), rustfmt, the 800-line audit
and whitespace checks.

## Fifty-fourth slice: Fusion-style workspace layout (user request)

The top command ribbon replaces the left tool rail, with labeled stage tools and
an always-available Inspect group for Section Analysis and original/optimized
comparison. A collapsible left browser groups the document, source, bodies and
analysis inputs, and opens the associated tools. Settings occupy one resizable
right-hand panel; independent Section Analysis stays alongside it. Below 1100 px
with Section Analysis open, the browser becomes a popup. The menu bar adds quick
Open/Save and the document name. Canvas navigation moves below the model, above
the full-width history, whose source and steps use larger selectable tiles.
The Dhorix logo, stage order and existing geometry/history contracts remain.

**Add step…** now opens the History tool directly, even from another workspace.
Draft body previews show only while Bodies is open. Focused-canvas arrow keys
orbit without transferring focus to the new right-hand settings panel; Tab still
leaves the canvas. Section Analysis remains accessible with no active stage.

Three added headless tests verify layout positions, browser collapse/shortcuts,
unchanged source and permissions, direct History opening, compact 850 × 600
navigation with Section Analysis, and draft-preview visibility. Existing tests
cover every stage, independent section state, camera keyboard focus and history
editing. Local checks passed 418 Rust tests including cached fixtures, eight
Python tests, Clippy with warnings denied, rustfmt, the 800-line audit and
whitespace checks. Native screenshots were inspected for Model and Structural
Analysis with a live capped section: `runs/fusion-layout-final-model.png` and
`runs/fusion-layout-final-section.png` (ignored local artifacts). Small-window
interaction is covered headlessly; native screenshots use the default window.

Layout reference: Autodesk's [Fusion user interface overview](https://help.autodesk.com/cloudhelp/ENU/Fusion-360-API/files/UserInterface_UM.htm).
This is a layout change; it does not complete additional solver or roadmap gates.

## Fifty-fifth slice: T7 experimental print-direction voxel filter

Structural Analysis → Topology now offers **Print-direction filter → Voxel
support · 45°**, with a labeled six-direction source-axis dropdown. It defaults
off, retains the direction when toggled and persists in project copies. Missing
legacy settings reopen disabled. Changes participate in dirty tracking and stale
surface/Model-use checks; source bytes and geometry remain unchanged.

The solver composes density filtering, projection and an exact layerwise min/max
support cap. Each design voxel uses five neighbours in the previous layer; the
first grid layer is the virtual bed. Reverse-layer subgradients are included in
both objective and volume calculations. Zero-influence blueprint cells retain
their values. Physical-volume balancing rejects unreachable targets; the final
FE solve and returned geometry use the filtered field. Work/storage are bounded
by the existing grid limit and all build-filter passes support cancellation.

Keep-solid regions and load/support skins are never removed by this filter.
Results show separate unsupported design/kept counts at density 0.5, with a
warning for kept exceptions. The exact operators are nonsmooth and do not
guarantee convergence. This is a local voxel constraint, not a printability claim.
See [the algorithm, reference and limits](TOPOLOGY_OPTIMIZATION_PLAN.md#t7-print-direction-voxel-filter-experimental).

Seven added solver tests cover six axes, lateral/diagonal reach, floating cells,
passive preservation, symmetric tie derivatives, finite-difference volume,
objective and FE compliance derivatives, physical-volume targets with projection,
cancellation and legacy settings. Two added headless UI tests cover dropdown
retention, save/reopen, old sidecars, result audit display, unchanged source and
stale application rejection. Validation passed 426 Rust tests with one ignored,
and 427 with cached fixtures included; eight Python tests, Clippy with warnings
denied, rustfmt, the file-length audit and whitespace checks passed.

The native startup screenshot `runs/topology-overhang-startup.png` was inspected
(ignored local artifact). It verifies the Structural workspace and viewport;
the new controls are covered headlessly. Native automation cannot attach to the
unbundled executable, so those dropdowns were not visually exercised natively.
Multiple weighted load cases are next. The T7 extracted-surface overhang gate,
slicer evidence, independent solver checks and physical tests remain open.

## Fifty-sixth slice: T7 multiple weighted load cases (20 November 2026)

Topology's **Load combination** dropdown now offers Selected or Weighted load
cases. The weighted list adds existing named cases, edits positive relative weights
and removes entries. Switching modes retains the list. Settings persist in new
project copies; missing legacy data defaults to single-case behavior. Missing or
renamed references require explicit repair instead of silently changing a study.

The engine accepts up to eight independent cases. Each has separate supports,
forces and warm-start displacements. Their normalized weighted compliances and
strain energies drive the same shared SIMP density update; forces are not combined.
Every included case contributes mandatory solid load/support skins. The final
field is re-solved for all cases, with per-case compliance/displacement estimates,
combined compliance and the largest displacement reported. Included-case/weight
changes participate in stale-result protection; changing the selected Loads-tab
case alone does not invalidate a weighted study.

An eight-million aggregate case-DOF budget bounds retained force/displacement
storage before allocation. Node/triangle load-mapping pairs are separately capped
at eight million per applied load. Preparation, independent solves and sensitivity
accumulation check cancellation. Cases run sequentially on the background worker;
runtime still grows with the number of cases. No new dependency was added.

Five new engine tests cover opposite-load non-cancellation, weight-scale invariance,
independent supports, final-density results, finite-difference weighted compliance
gradients, mandatory-skin union, invalid inputs, cancellation and storage limits.
Three new headless desktop tests cover dropdown/list editing, retained values,
save/reopen and legacy defaults, secondary-case stale checks, source preservation,
missing-case failure retaining the last result, and minimum-size Section layout.
The CLI accepts `--panel topology` for direct tool startup.

Validation passed 434 Rust tests with one ignored and 435 with cached fixtures,
eight Python tests, Clippy with warnings denied, formatting, the 800-line audit
and whitespace checks. Native screenshot launches were interrupted before producing
an image; visual verification of these new controls remains pending. The ignored
`runs/weighted-loads-smoke.dpo` contains layout-only load drafts, not solver evidence.

The T7 extracted-surface overhang gate, faster solver work, independent solver
comparison and physical tests remain open. See [weighted-study contract and
reference](TOPOLOGY_OPTIMIZATION_PLAN.md#t7-multiple-weighted-load-cases).

## Fifty-seventh slice: Robot lab, MCP server and Blender round trip (2 December 2026)

At the user's request Dhorix now simulates robots itself (Phase 7B, see the
[Robot lab plan](ROBOT_LAB_PLAN.md)) and exposes its tools to Claude through an
MCP server ([guide](MCP_SERVER.md)).

- **`dpo-robot`:** versioned robot JSON (links, revolute joints, limits, ratings,
  optional link meshes); forward kinematics from a tilted root; contact by rounded
  leg tips or pad corners; minimum-norm reactions, signed stability margin and
  quasi-static joint torques; quasi-static rocking onto other feet or a reported
  fall; Cartesian-foot crawl/trot gaits with two-link IK, body sway, COM-centred
  stance and one common hip height; a seeded seven-parameter gait optimizer;
  eased keyframe motions with presets; servo sizing; single-joint PID with
  auto-tune that never worsens the starting gains. Built-in demo walker and
  Axoten Wave V1.
- **Parts (`dpo-io`):** robot parts folders (`robot.json`, one OBJ per link in its
  frame, a hash manifest, Blender import/export scripts). Import writes a new
  folder; parts unchanged in geometry (even when Blender rewrote the file) stay
  as they were, while changed parts set collision boxes (bounds), centres of mass
  (volume centroids) and optionally masses (volume × density). Symlinked parts,
  open meshes, wrong units (> 5 m parts) and tampered saved meshes are rejected.
  A fit script imports a GLB/glTF/OBJ/STL into a scratch scene, welds seams,
  decimates, closes cut loops and places mapped objects on links.
- **`dpo-mcp`:** own stdio JSON-RPC MCP server with 13 tools, one workspace folder,
  no overwrites, no code execution, read-only mode, CLI `call`/`tools` parity, and
  a project `.mcp.json` for Claude Code.
- **Desktop Robot lab:** ribbon toggle beside Section analysis; leaves the
  workflow stage unchanged and hides the print browser/tools while open; shaded
  egui-painter robot view with orbit/zoom, support polygon, contacts and centre
  of mass; Pose, Gait (simulate, background optimize with cancel), Motion,
  Motors, PID (plot) and Parts tabs; `--robot` and `--robot-play` start options.

**Evidence.** The user's Axoten Wave concept GLB (local, not in Git) was fitted
onto Axoten Wave V1 in headless Blender 4.5.4 (factory settings) in about 15 s:
seven closed parts of about 12,000 triangles whose bounds matched the built-in
boxes within 1 mm. Look-around, wave and arms-up motions are statically feasible;
kick rocks 2.6° onto the tail with a 2.3 mm margin; tail-wag box proxies overlap.
A Blender edit test (bevel modifier, 1.25× shin scale) round-tripped with only the
two edited parts changed. The demo crawl is feasible with three feet always down,
zero stance slip and a 6.4 mm margin. Native screenshots of both robots were
checked (front three-quarter view after fixing the camera basis).

**Validation.** 458 Rust tests passed with the cached fixtures included
(`--include-ignored`), including 13 robot engine, 4 parts, 4 MCP and 2 headless
Robot lab tests; eight Python tests, Clippy with warnings denied, formatting, the
800-line audit and whitespace checks passed.

**Limits.** Quasi-static only (no dynamics, friction or servo compliance);
bounding-box collisions; entered (unweighed) masses; synchronous MCP calls
without jobs; no URDF, sensors or hardware-in-the-loop. The MCP transport is our
own code rather than the specification's recommended `rmcp` SDK.

## Fifty-eighth slice: mesh collisions, motion fitting, edits, URDF and macOS app (2 December 2026)

- **Mesh collisions:** robots with imported meshes now refine every box overlap
  with triangle tests (per-link bounding-volume hierarchy, separating-axis
  triangle test including coplanar cases) in gaits, motions and the gait
  optimizer; reports name the geometry used.
- **Motion fitting:** the largest fraction of a motion's angles that stands,
  stays within ratings and limits and is collision-free (bisection), then the
  time scale its servos can follow (quasi-static, so only speeds depend on time).
- **Edits:** weighed masses, feet, joint limits and servo ratings by name, applied
  live in the desktop **Edit** tab and saved to new folders (also `dpo_robot_edit`).
- **URDF:** every parts folder now includes `robot.urdf` (metres, radians, box
  inertia about the mass centre, part OBJs scaled by 0.001).
- **Desktop:** custom keyframes from Pose sliders, **Fit motion**, motion JSON
  saving and the Edit tab. **MCP:** `dpo_robot_fit_motion` and `dpo_robot_edit`
  (15 tools).
- **macOS app:** `scripts/package_macos.py` builds **Dhorix Print Optimizer.app**
  (`com.dhorix.print-optimizer`, logo icon, desktop app plus `dpo-mcp` and `dpo`),
  signs it ad hoc and installs it to `/Applications` without replacing other apps.
  Installed and smoke-tested from the bundle (robot screenshot, MCP healthcheck,
  CLI version). The existing `Dhorix Prints.app` was left untouched.

**Findings on the meshed Axoten Wave:** the tail-wag box overlap was a false
alarm; raising the arms sideways meets the head and ear pods after about 21°
(fitting keeps 29% of wave_hello and 25% of arms_up); the kick fits at 55% for
a 5 mm stability margin. Pivots and masses are still estimates.

**Validation.** 465 Rust tests passed with the cached fixtures (two collision,
two motion/edit engine, one URDF, one MCP and one headless Robot lab test added);
11 Python tests (three for packaging), Clippy with warnings denied, formatting,
the 800-line audit and whitespace checks passed.

Continued in [implementation status part 3](IMPLEMENTATION_STATUS_Part_3.md).
