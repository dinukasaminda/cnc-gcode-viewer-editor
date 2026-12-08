# Native desktop viewer — Phase 1

The `dpo-desktop` binary is the first native desktop slice of the phased roadmap. It uses the same `dpo-io` import/export and `dpo-mesh` inspection APIs as the CLI. It preserves the input file and now exposes orientation screening through toolbar panels. Bounding-box region policy editing and .dpo project save/open are available. Named source face sets can be saved and recalled. Face-based permissions, local mesh redesign and structural stress analysis remain pending.

## Launch

```sh
cargo run --locked -p dpo-desktop -- --demo
cargo run --locked -p dpo-desktop -- tests/fixtures/synthetic/cube_20mm.obj --units mm
cargo run --locked -p dpo-desktop -- tests/fixtures/synthetic/cube_20mm.3mf
cargo run --locked -p dpo-desktop
```

Paste an STL/triangulated OBJ path or drag a file into the window, choose its input units, and click **Load model**. Units are never inferred from a filename. Dropping a file clears the previous units choice. An STL/OBJ path supplied on the command line without `--units` is shown for confirmation and is not loaded automatically. The bundled synthetic sample has known millimetre units. 3MF paths use embedded units and load automatically from the command line; in the window, click **Load model** after selecting a 3MF path. See [3MF support and rejection limits](3MF_IMPORT.md).

This prototype accepts paths/drop input rather than a native file-picker dialog. The app opens `.dpo` project directories using their recorded units; it does not open slicing results. Candidate previews and geometry-proxy comparisons are available in the Optimization panel.

## Layout: command ribbon, browser and tool panels

- **Menu bar:** logo, **File** (open, sample, save, exports, render), **View** (display
  mode, bounds, fit/front/top, Section analysis, tool panel, go to stage) and
  **Help** (workflow, mouse and keys), quick **Open… / Save…**, and document name.
- **Command ribbon (top):** a labeled **Stage** dropdown with ◀/▶, **Hide stage
  panel** and an **● Unsaved** marker (the separate stage row was removed), then the current stage's tools as icons with short labels;
  **Section analysis** and **Show original / Show optimized** stay available even
  when the stage is collapsed:

| Stage | Tools |
|---|---|
| 1 Model | Load · Orient · Bodies · Info |
| 2 Optimization | Screen · History · Suggest · Overhang |
| 3 Inspection | Symmetry · Turntable · Showroom · References · Render |
| 4 Structural analysis | Mesh · Select · Face sets · Loads · Topology · Regions |
| 5 Printer parameters | Parameters · Setup |
| 6 Export | Files · Project · Lists |

- **Model browser (left):** document/source, bodies, analysis inputs, optimization
  recipe and printer setup. Select a row to open its tool. **« / »** collapse or
  restore the browser; with Section Analysis open below 1100 px, **☰** opens it
  as a popup to preserve canvas space. View → Model browser also toggles it.
- **Tool panel (right):** the chosen tool's controls only, with a **?** that explains the
  tool on hover and **×** to hide it. Clicking the active tool also hides it; each
  stage remembers its tool. Long notes show as one muted line; hover for the full
  text.
- **Canvas navigation:** display modes, bounds and Fit/Front/Top below the model;
  the view cube remains in the upper-right corner. Focus the canvas to orbit with
  arrow keys; Tab still moves keyboard focus out of the canvas.
- **History:** source and ordered operation tiles across the bottom. **Add step…**
  opens Optimization → History. Previewing a tile preserves later steps.
- **Status bar:** the running task with **Cancel**, the last status and 🖱 (hover
  for mouse and key controls). The optimization history timeline stays above it.

## Toolbar and orientation workflow

The ribbon's **Stage** dropdown follows **Model → Optimization → Inspection → Structural Analysis → Printer Parameters → Export**, with ◀/▶ navigation. See [Inspection: symmetry and turntable](#inspection-symmetry-and-turntable) for stage 3. The unnumbered **Section analysis** tool opens its own right-hand panel alongside any stage. **Hide stage panel** in the dropdown closes the stage panel to expand the viewport. This order is a durable product requirement: see [workflow decisions and availability](WORKFLOW.md). Structural Analysis lists objects and mesh diagnostics; clicking an object inspects its first face. Its stress solver is explicitly pending. Navigation does not mark a stage as validated.

1. Load a model in **Model**, or click **Try sample** for the synthetic ledge.
2. Click **Optimization** (tool **Screen**) and enter the rectangular build envelope in millimetres.
3. Check **Allow whole-part rotation** to evaluate alternative orientations. Leaving it off evaluates only the original orientation placed on the bed.
4. Click **Run orientation screening**. Progress and **Cancel optimization** appear while the worker runs. The camera stays usable.
5. Select a fitting candidate to preview its actual transformed mesh. Results show estimated overhang area and build height, Pareto alternatives and rejection reasons. **Show original** restores the original display and keeps the selected candidate cached. **Show optimized** restores that candidate without recomputing it; camera, section controls and the export selection are preserved.
6. Review **Structural Analysis**. Open **Section analysis** at any stage as needed. The **Live section** control enables an immediate 3D cutaway. Select X/Y/Z and drag the relative position slider; **Flip cut side**, **Show section plane** and **Center section** control the preview. A 2D intersection plot refreshes automatically in the background. Only the display is clipped; stored/exported geometry remains whole. Cut edges are highlighted; **Fill cut surface** adds a hatched display cap for supported closed profiles. Approximate profile area, total boundary length and centroid update automatically for valid closed profiles; expand **2D intersection plot** to see the centroid marker. Coplanar or invalid profiles omit these measurements. Wall thickness and stress are not calculated. The intersection tolerance is 1e-7 mm.
7. Review **Printer Parameters**. The envelope is shared with orientation screening; changing settings requires a new screening run before candidate export. Slicer-backed tuning is visibly pending.
8. Open **Export → Files**, enter a **new export folder** and click **Export candidate + report**. The folder receives `candidate.obj` in mm and `report.json` containing the full search, selected artifact hash and source/project provenance. Existing folders/files are refused. A write failure can leave a partial new folder.

The desktop calls the same deterministic engine as the CLI. New raw imports start with a fully locked whole-model region. Reopened projects retain their saved policies, and screening captures the current applied project snapshot; separately authorizing whole-part rotation does not permit local edits. The original mesh remains unchanged, and export verifies source/candidate geometry hashes. The final Export panel offers both the clearly labelled original geometry copy and selected candidate bundle. Export actions no longer appear in Model or Optimization. Face inspection uses the geometry currently displayed.

Runs are isolated: options are captured at start, old results are marked as the last completed run, and successful source replacement clears results/previews. Failed loads/searches and cancelled searches retain previous data. Cancellation is cooperative before baseline inspection, between candidates and before publishing the final report; it cannot interrupt an individual inspection. Only one load/search/preview/export worker runs at a time. Preview and export wait for completion and have no cancellation control. Live sections use one separate worker, coalesce changed settings and cancel superseded intersections between batches of 1,024 triangles. Old results are discarded on geometry/plane changes, disabling live sections or closing the independent panel. The GPU cutaway updates immediately without waiting for the plot.

This is **orientation optimization using geometry estimates**. No slicer-backed filament/time/cost result, structural strength result, local cutout/lattice redesign or printer certification is provided. A cube can honestly report no improvement; a too-small envelope reports no fitting orientation. The full warning set remains available under **Screening limitations**. Run settings can be changed for the next search without relabelling old results.

```sh
cargo run --locked -p dpo-desktop -- --demo --panel optimize
```

Open the section tool with any startup stage using, for example:

```sh
cargo run --offline --locked -p dpo-desktop -- --demo --panel optimize --section
```

The existing `--panel section` command remains supported and opens Model plus
the independent section panel. At the 850 × 600 minimum window size, collapse the
active workflow panel or resize the side panels for more viewport space.

### Live section comparison

Choose a fitting candidate in Optimization, then open the independent Section analysis tool. Use
**Show original** / **Show optimized** in the workspace toolbar to compare it.
The camera and normalized section fraction stay fixed. Each model is centered in
its viewport frame; the plane fraction is relative to that model's bounds and axes
follow its displayed orientation. This is an orientation comparison, not a
registered material-removal difference map. No candidate is invented when screening
has not produced a selection. Changed screening settings disable restoring a cached
candidate until screening is current; a new source or successful search clears it.

Section Analysis stays open when you change workflow stages. Use its toolbar
button or **Close section panel** to close it; the active stage stays unchanged.
Axis, position and display settings are retained for reopening. Clipping applies
only while this independent panel is open and Live section is enabled.
Orbit, pan and zoom remain available. Viewport face picking and brush painting pause while clipping is active so
removed surfaces cannot be selected through the uncut picking index. Opening live
sections cancels unfinished brush work; turn off Live section to resume picking
while keeping its controls open.
The outlined plane is a through-model guide. The 2D plot is an equal-scale display
of unjoined triangle intersections; dense plots sample at most 4,096 segments,
while the GPU cutaway uses the full displayed mesh. Plot bounds are computed on the
worker. **Fill cut surface** (enabled by default) adds depth-tested, two-sided
hatched caps from the completed section result. Turning it off or flipping the cut
side reuses the same result. Moving the plane or switching models clears obsolete
fills until the latest worker completes, while clipping remains live.

Cap construction uses an even/odd interior rule: concave boundaries and separate
islands are filled, nested contours alternate solid/void, and holes remain open.
This is a visual convention, not a validated shell-nesting or material-union
classification. Profiles snap to a 1e-7 mm grid for connectivity checks. Open,
branching, duplicate, collapsed, touching/crossing or overlapping boundaries are
not filled. Coplanar-face cuts also omit fill; move the plane slightly inward.
The panel explains unavailable fills and retains the ordinary clipped model/plot.

The worker accepts at most 1,024 profile segments, 32,768 fill triangles and two
million edge-validation/slab traversal steps. Cancellation is checked in bounded
batches. Coordinates outside the fill precision range are refused. These limits
bound work and memory; they do not guarantee a frame-time budget. No dependencies
were added. Caps are separate display vertices: they are never exported, saved as
source geometry or used for permission/strength calculations.

### Approximate section measurements

For a supported closed profile, the panel reports filled area in mm², total
boundary length in mm, and the area-weighted centroid along the named plane axes.
Boundary length includes outer, hole and island contours once each. Nested holes
subtract area and moment through the same even/odd fill used by the preview.
The **2D intersection plot** is collapsed initially; expand it for the outline and
white centroid cross. A centroid can lie in a hole or between disconnected islands.

Measurements use f64 millimetre triangles and snapped profile edges on the worker,
before viewport normalization or f32 conversion. Moments are computed relative
to a local origin to reduce cancellation at large coordinate offsets. They share
the existing profile validation and work limits. Invalid, empty, coplanar or
over-budget profiles never report guessed zero measurements; the panel gives a
reason where applicable. Cancellation and model/plane changes discard all stale
results together. Hiding the fill, flipping the cut side, orbiting or zooming does
not change the measurements. Original/Optimized switches update them for the
currently displayed geometry and relative section plane.

These are approximate geometric profile measurements, subject to the 1e-7 mm
connectivity grid and the even/odd nesting convention. They are not a validated
solid-union/material classification or a manufacturing tolerance guarantee. Wall
thickness, moments of inertia, stress and strength remain unavailable. Measurements
are transient desktop results and are not saved in projects or candidate reports.

## Manual slicer parameter lists

Open **Printer Parameters**, choose Bambu A1 mini or Creality Ender-3 V3 Plus from **Printer**, and select PLA, PETG or **Custom material** from **Material**. The matching slicer is shown below the printer. Custom materials reveal a name field and retain their name when switching back from PLA/PETG. Enter your actual baseline layer height, wall count, top/bottom layers, infill and support choice, then confirm and generate the list. Optional lower-infill/coarser-layer trials require whole-model process permission; locked regions leave only the baseline. Select a list using **Parameter trial** and copy/export it from **Export**. Values are unverified and source geometry is unchanged; Dhorix does not launch either slicer. Expand **Reported slicer results** to record each trial’s filament/time estimates with version, setup and source reference; matching setups show signed differences from baseline. Export includes these explicitly unverified records and warns before losing unsaved results. Use **Reopen parameter report** to review and restore a previously exported worksheet and records against the matching source/project. See [complete manual workflow, permissions and limits](MANUAL_PARAMETERS.md).

## Printer constraint profiles

In **Printer Parameters → Optional constraint JSON profile**, enter a Dhorix JSON path and click **Load printer profile**. Review its revision, rectangular envelope, nozzle diameter and layer range. **Use profile envelope** explicitly updates the shared screening dimensions; loading alone does not. A changed envelope blocks old candidate exports until screening is rerun. Manual edits remain possible, with a match/difference label; unloading leaves the current envelope as manual values.

Profile provenance includes exact input SHA-256 and byte count. Failed/cancelled loads retain the previous snapshot. Profiles are session-only, not stored in projects/reports; the report still records the actual screened envelope. Nozzle/layer values are informational, and manufacturer validation, material/process profiles and slicer-backed optimization remain pending. See [format, limits and synthetic example](PRINTER_PROFILES.md).

## Region permissions and project save/open

1. Open **Structural Analysis** (or **Edit region permissions** from Optimization). Edit on the original model; use **Return to original for regions** if a candidate is displayed.
2. Select the initial `original-model` region, or add a whole-model / selected-face box. Every new box starts **Fully locked**. Click a viewport face before using **Add selected-face box**; this copies its axis-aligned bounds, including zero thickness on planar axes.
3. Set a unique region name and one of the four permission modes. Expand **Bounds, tolerance and protected features** to edit minimum/maximum coordinates in mm, stored boundary tolerance and optional feature names. Click **Apply region**. **Revert draft** discards unapplied form changes. The orange outline shows the draft box through the model, not a depth-tested solid or an exact selected surface.
4. Use **Undo region edit** / **Redo region edit** for applied additions, changes and removals. A new applied edit clears redo. Editing supports up to 128 regions, names up to 256 UTF-8 bytes, and 32 protected feature names per region. Each history stack retains at most 32 snapshots / 8 MiB of serialized region data. Larger existing manifests can still open/save unchanged, but edits must meet the desktop limits. History is not persisted.
5. Expand **Applied policy preflight for this box** to see whether the box's complete extent permits exterior, interior or process-setting changes. All overlapping restrictions apply, and uncovered space is denied. An editable box does not override the initial whole-model lock; change that policy explicitly if needed. Named protected features currently protect the entire box against geometry edits. Tolerance is stored for future boundary validation, not used to weaken preflight.
   With a face selection, expand **Applied policy preflight for selection** to check its entire bounding box against the applied policies. Adjacent boxes can jointly authorize that extent; gaps, locked overlaps and protected features still block it. This is conservative box coverage, not an exact face mask. See [coverage limits](REGION_COVERAGE.md).
6. Applying, removing or undoing/redoing a policy clears obsolete orientation results. Rerun screening to capture the current project policies. An unapplied draft blocks search, candidate export and project saving.
7. In **Export → Save project as**, enter a new folder ending in `.dpo` and click **Save project copy**. The original source bytes and applied region policies and named face sets are saved in schema 2; candidate results, camera state, printer/search settings and undo history are not included. Existing destinations are refused, and failed writes can leave a partial new directory. This is Save As, not overwrite-in-place.
8. Paste or drop that `.dpo` folder into **Model**, then click **Load model**. Alternatively launch `cargo run --locked -p dpo-desktop -- path/to/project.dpo`. The source hash, length, manifest and parser limits are checked before replacement. Supplied CLI units must agree with saved units. Reopening needs no original external file because its bytes are preserved in the project.

For a keep-out margin around selected faces, open **Selection clearance** in Region permissions. Set the X/Y/Z margins in millimetres (0–1,000 per axis, initially 1), review the expanded size, then click **Add locked clearance box**. Each margin extends both sides of the source selection's bounding box. The new `clearance-N` region is fully locked, selected for the orange outline, and participates in region undo/redo, unsaved-change prompts and project saving. Apply or revert an existing draft first; creation is disabled during jobs, brush strokes and candidate previews.

A clearance is an independent spatial snapshot. Changing or clearing the face selection does not move it, and saved face sets remain annotations. Use the regular region fields to rename or edit the resulting box. Only its resulting bounds and policy are persisted, not the margin-tool values or a link to the selection. Zero margins retain that axis exactly; positive margins round outward, and out-of-range results are rejected without clamping. A box includes extra space between disconnected faces; it is not an exact surface offset, automatic hole recognition or a verified mating tolerance. See [clearance contracts](REGION_COVERAGE.md#selection-clearance-boxes).

Replacing a model or closing the window with unapplied/since-last-save region changes offers **Keep working** or **Discard changes and continue**. Failed/cancelled replacement retains the previous edited project. Saving marks applied policies clean only after the worker succeeds. Project reads/writes use the existing shared IO services and single-worker coordination.

This is the first Phase 2 policy editor, not a mesh editing or structural solver implementation. Point and sampled area brushes select transient face sets. Face-based permission enforcement, precise hole/mount references, remeshing correspondence and post-edit frozen-surface validation remain pending. Region data does not change orientation geometry or invent strength/slicer results.

## Face selection tools

In **Structural Analysis**, expand **Face selection tools**. Work on the original model; candidate previews remain inspection-only.

- **Single face** selects the nearest triangle clicked in the viewport.
- **Surface patch** grows across shared edges while every face normal stays within the chosen angle of the seed normal. It is a normal-angle patch, not a coplanarity or curvature guarantee; small angular steps cannot accumulate around a curved surface.
- **Connected shell** grows through manifold shared edges within one object group. Open/non-manifold edges, degenerate faces, separate objects and vertex-only contacts stop growth. Separate vertex indices are not welded to infer connectivity.
- **Replace / Add / Remove** controls how each click combines with the current face set. Shift-click adds and Alt-click removes without changing that setting. Drag still orbits for these click tools. Choose **Face brush** for drag painting.
- **Select from inspected face** uses the current picked triangle as the seed (including the first face inspected by clicking an object row). **Clear face set**, **Undo selection** and **Redo selection** act on the transient set independently of region-policy history.
- Selected faces are highlighted orange in the Structural Analysis viewport, using the same depth-tested surface pipeline. Outside source selection mode, orange indicates the single inspected face. Clearing the face set removes its source-selection highlight. The panel reports selected triangle count and surface area; this is not cross-sectional area or a strength metric.

**Face brush** offers **Point** and **Area** modes. Point uses a single ray at each interpolated path position. Area starts with a 16-pixel radius; **Brush radius (px)** adjusts it from 0 (point mode) to 32 egui logical screen pixels. The circle shows the actual area radius; point mode uses a five-pixel pointer marker. Zoom in to cover a smaller physical region with the same screen radius. These are transient tool settings, not saved project parameters.

Both modes follow every pointer-event segment with path positions at most four logical pixels apart, retaining bends within a frame. Area mode adds a viewport-anchored four-pixel grid inside the circle at each position and skips grid sites already visited during the stroke. Samples outside the viewport are excluded. Every ray selects only its nearest visible triangle. Left-drag paints, right-drag and middle-drag orbit, and Shift+middle-drag pans. The brush is available only for the original model in Structural Analysis.

The selected Replace/Add/Remove operation (or Shift=Add / Alt=Remove override) is captured when the stroke starts. Replace leaves the prior set untouched until the first hit, then replaces it and adds subsequent hits in that stroke. A stroke that hits nothing changes nothing. After release, pending samples finish before the stroke commits as **one undo step**, including release outside the viewport. The status bar shows when a stroke is finishing. Escape, focus loss, viewport resizing or leaving the available brush context cancels the unfinished stroke and restores its initial selection without clearing redo. Camera buttons, gestures and region/selection edits are held until the stroke finishes. New strokes must wait for the previous stroke to finish. Presses begun outside the viewport do not become brush strokes when dragged inside. Leaving the viewport or losing the pointer breaks path continuity; re-entry starts at the new position without drawing a connecting segment across the model.

Both modes select **whole faces**: a large selected triangle may extend beyond the circle, while faces narrower than the sample spacing may be missed. Area mode approximates a swept disk with samples; it does not clip triangles, guarantee exact area coverage or weld vertices. Picking uses the spatial index described below. Work is capped at 32 ray queries and 512 sample attempts per frame, with a cooperative four-millisecond budget checked between attempts. One query and the batched selection-summary update cannot be preempted, so this is not a frame-latency guarantee. Disk samples are generated lazily rather than expanding the entire path at once. Up to 4,096 pending path centers and 65,536 visited disk grid sites are retained; exceeding either bound cancels the entire stroke with an error instead of silently dropping coverage. Hit faces are applied once per frame. Once committed, brush selection uses the same box conversion and history limits as the other tools.

Headless brush regression tests use a generated grid with an occluded copy to check intermediate coverage, same-frame bends and fast press/release, no hidden-face painting, outside/re-entry gaps, modifier capture across batches, one-step history, atomic invalid batches, camera freezing, cancellation and overflow rollback. Run `cargo test --offline --locked -p dpo-desktop brush` to exercise them.

Area-specific tests also verify the Point/Area UI controls, radius cursor geometry,
neighboring visible-face coverage, painting both sides of a path, removal, undo,
empty clicks and locking the radius until pending work completes. Sampler tests
cover minimum/maximum radii, viewport clipping, duplicate suppression and limits.

**Add selection box** in Region permissions creates a new fully locked region enclosing all selected faces. Extra geometry and empty space within that axis-aligned box are part of the policy scope. Save the applied box using Export → Save project copy. Transient selection alone does not change permissions or mark the project edited; explicitly storing a named face set does mark it edited.

### Saved face sets

Expand **Saved face sets**, enter a unique name and click **Store face set** to
retain the current exact source triangle IDs in the project. Persist the result
using **Export → Save project copy**. After reopening, use **Recall name** to
replace the transient selection; recall is undoable with **Undo selection**.
**Remove name**, **Undo saved face set** and **Redo saved face set** manage the
stored collection independently. Store/remove changes trigger unsaved-project
protection and invalidate orientation reports tied to the previous project hash.

Schema 2 permits 16 named sets and 250,000 total face references. Each set is bound
to the indexed source geometry hash and triangle count; save/open rejects stale
or invalid IDs instead of guessing a mapping. Existing schema-1 projects load
without modifying their files. Only a new saved copy uses schema 2. Named sets do
not authorize edits or override region restrictions. Tools are disabled during
jobs, strokes and candidate previews. History and tool settings are not saved.
See [project format, limits and compatibility](PROJECT_FORMAT.md).

Selections clear after successful source replacement, successful orientation screening, candidate preview or return to original. Failed/cancelled work retains them. Group selection is disabled while a background job runs, but ordinary camera/face inspection remains usable. Each selection history stack is limited to 32 entries / 8 MiB of masks. Topology is constructed on the import worker; the renderer allocates a bounded 250,000-face flag buffer and updates it only when the mask changes. This is functional boundedness, not a measured frame-time guarantee.

## View and inspect

| Action | Control |
|---|---|
| Orbit | Left-drag or middle-drag in the viewport (Blender-style) |
| Pan | Right-drag or Shift+middle-drag; Shift+wheel pans up/down, sideways scrolling pans sideways |
| Zoom | Scroll over the viewport |
| Fit | **Fit / F** button, or F when not editing a text field |
| Front / top | Toolbar buttons |
| Inspect a face | Click a surface; the nearest intersecting triangle is highlighted |
| Keyboard camera | Click the viewport, then use arrows to orbit and + / − to zoom |
| Display mode | Solid, Solid + edges, Wireframe, or Normals |
| Bounding box | Bounds checkbox |

The camera is orthographic and Z is up. GPU rendering uses a depth buffer, flat shading, and a normalized f32 display copy. Inspection and export retain the original f64 millimetre coordinates. Normal colours map signed X/Y/Z components to RGB; they are geometric normals, not structural stresses. Wireframe shows triangle edges, including edges visible through discarded face interiors; picking still selects the nearest surface. Bounds and the axis indicator are display aids.

The sidebar displays dimensions, area, oriented-shell volume when available, component count, topology defects, source hash, and limitations. Selecting a face displays its object, triangle number, area and unit normal. Face inspection itself is read-only. In Structural Analysis, **Add selected-face box** seeds a spatial permission box from the original triangle bounds; it is not an exact triangle mask.

**Export OBJ in mm** in stage 6 writes a new geometry copy using the existing source-preserving exporter. It refuses existing files. The camera orientation is not baked into the export. Export errors leave the loaded model intact; a failed disk write can leave a partial new output file.

## Responsiveness and limits

- Imports, mesh diagnostics and display-buffer preparation run on one background worker, keeping the last successful model visible.
- Loading errors and cancelled results do not replace the current model or selection.
- **Cancel load** is cooperative between import, inspection and buffer-preparation stages; it does not interrupt a parser midway. New work waits until the current worker completes, preventing accumulation of abandoned workers.
- Export runs on a background worker. Export cancellation is not implemented.
- The viewer caps input at 250,000 triangles and uses the import library's 64 MiB / one-million-vertex / 10,000-object limits. Larger models can still use the CLI within its own limits.
- Mesh buffers are uploaded once per model. Camera movement updates uniforms. Picking checks triangles linearly on a click; a spatial index and interactive performance benchmarks remain future work.
- GPU precision is suitable for visual inspection, not dimension-critical editing. Self-intersection, shell nesting and non-manifold vertex checks are still absent from the shared diagnostic engine.

## Verification and screenshots

```sh
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all -- --check
cargo run --locked -p dpo-desktop -- --demo --screenshot target/viewer-solid.png
cargo run --locked -p dpo-desktop -- --demo --view wireframe --screenshot target/viewer-wireframe.png
cargo run --locked -p dpo-desktop -- --demo --view normals --screenshot target/viewer-normals.png
```

Screenshot destinations must be new and their parent directories must exist. Screenshot mode captures the actual native viewport after loading and exits; it reports loading/capture failures or early closure as errors. On Linux a display server and working graphics backend are required. CI configures an Xvfb/software-Vulkan screenshot smoke test alongside the three-platform build/test matrix; those hosted jobs must run before claiming platform qualification.

Unit tests cover camera limits and projection fit, nearest-face picking, display/source separation, explicit-unit conversion, input errors, and cancellation (including a completion/cancellation race). Native screenshot checks validate rendering and layout on the local macOS machine. The three mandatory original STL bodies now have local import/roundtrip checks and reviewed solid+edges renders; see [Phase 1 benchmark evidence](PHASE1_BENCHMARKS.md). Headless egui interaction coverage is described below; OS-level mouse/keyboard automation, accessibility and cross-platform qualification remain incomplete.

## Automated interaction qualification

The native `eframe::App` adapter and headless tests call the same `Viewer::ui` frame. Nine event-driven tests feed actual egui pointer, wheel, keyboard and file-drop events through that UI, locating controls from rendered text and the viewport paint rectangle. They exercise:

- Nearest front-face selection on a known cube and clearing selection by clicking empty space.
- Left/middle-drag orbit, right-drag pan, and keeping drags from becoming selection clicks.
- Scroll zoom in the viewport without changing zoom when scrolling the sidebar.
- Arrow/plus/F camera keys with viewport focus, and no camera changes while editing a path.
- Solid/edges/wireframe/normals, bounds toggle, front/top views and fit controls.
- Dropped OBJ clearing the old unit choice, blocking load until confirmation, then converting centimetres correctly; dropped 3MF loading with embedded units.
- A failed asynchronous load retaining the current model and selection.
- Cancel-load dispatch, rejecting a second load while work is pending, camera responsiveness during pending work, and discarding a result completed after cancellation.
- Export preserving original geometry despite camera movements, and refusing to overwrite an existing file.

The tests use real worker import/export operations and temporary files. Additional toolbar/optimizer tests cover opening/closing panels, permission-gated search, real candidate preview/export, no-fit rejection, result invalidation after loading a new source, cancellation and retention of previous results on errors. Cancellation uses a controlled completion channel to make its race deterministic. They run in the ordinary workspace CI test command without a window server or third-party models. They do not automate the operating system, execute GPU callbacks, test assistive technology, or measure viewport frame time.

A generated 500 × 250 grid also exercises exactly **250,000 triangles / 125,751 indexed vertices**: inspection, display-buffer construction, finite GPU coordinates, fit/picking and rejection of one extra triangle. Its open-surface volume remains unavailable. This checks the functional display boundary, not peak memory, frame rate, cancellation latency or long-duration stability.

### Indexed face picking

Clicks and face-brush samples now use a median-split bounding-volume hierarchy
built with the display scene on the background worker. Source face IDs, two-sided
nearest-hit behavior, and lowest-face-ID tie breaking are preserved. The index
does not reorder the source mesh or change the geometry sent to the GPU. Cancel
load is checked between preparation batches and tree nodes; a partial scene is
never published. Candidate previews build their own index for their displayed mesh.

Differential tests compare against the previous linear traversal using 1,200
deterministic varied rays, duplicate/degenerate faces, shared edges, planar bounds,
parallel rays, and camera view/zoom/pan combinations. A 64-ray sample on the display
limit grid matched every reference face while testing at most **24 triangles and
39 bounds per ray**, versus 250,000 triangle tests for each linear query. A ray
outside the model rejects after one bounds test and no triangle tests. These are
fixture-specific work counts; heavily overlapping triangle bounds can still
require a linear amount of work.

The instrumented grid test also prints query timings with `--nocapture`. One local
macOS debug run measured about 0.58 ms for the 64 indexed queries and 8,767 ms for
the same linear queries. This is a diagnostic comparison with debug code and
test instrumentation, not a release-build latency guarantee or a frame-rate result.

```sh
cargo test --offline --locked -p dpo-desktop pick_index
cargo test --offline --locked -p dpo-desktop full_display_budget -- --nocapture
```

Local validation for this change passed 116 Rust tests (including the real-source
test), five file-policy tests, Clippy, rustfmt, the 800-line audit, and whitespace
checks. A native macOS screenshot was captured and visually checked at
`runs/picking-index-smoke.png` (ignored). Peak memory, release timing distributions,
cancellation latency, and sustained OS-level brush/frame-rate checks remain open.

```sh
cargo test --locked -p dpo-desktop interaction_tests
cargo test --locked -p dpo-desktop full_display_budget
```

Local validation on 2026-11-03 passed 75 workspace tests including the opt-in real-source test, Clippy with warnings denied, and formatting. A fresh native macOS demo screenshot after the shared-frame refactor confirmed the window still renders (`runs/viewer-interaction-qualification.png`, ignored local artifact). Hosted platform jobs, OS-level input/accessibility checks, sustained fuzzing and instrumented large-model performance remain release qualification work.

## Model orientation

In **1 Model → Orientation**, use **X/Y/Z −90° / +90°** (turns about the world
axes), type exact **Angles (°)** and click **Apply angles** (applied X, then Y,
then Z), or click a face in the viewport and use **Lay selected face on bed**.
**Square to X/Y axes** turns the current pose about the vertical axis so its
smallest footprint rectangle lines up with X and Y (height and overhang unchanged).
**Reset orientation** returns to the pose as imported. The rotated copy is built on
a background worker, rests on the bed (minimum X/Y/Z at zero) and is labelled
"Oriented model". Screening reports record the pose in a warning line, and their
baseline candidate is the chosen pose. Rotation is refused while the optimization
history has steps or another task runs; clearing the history unlocks it.
**Save project copy** stores the pose and reopening the `.dpo` restores it; an
unsaved pose change triggers the usual replace/close warning.

## Model bodies (+ add / − cut)

In **1 Model → Bodies (+ add / − cut)**, choose **Operation** (**+ Add body** or
**− Cut body**) and **Shape**: box, cylinder, sphere, hollow box (square tube) or
hollow cylinder (tube); hollow shapes are open along their local Z. Sizes,
**Centre** and **Rotate** (X, then Y, then Z, about the centre) are millimetres and
degrees in the source file's frame, so the original geometry keeps its scale;
each shape keeps its own values when switching shapes. **Centre on model** and
**Sit on top** place the centre quickly. A green (add) or red (cut) preview shows
the body being edited; **Hide preview** turns it off. **Add to list** queues the
body (up to 16; **Edit** loads one back, **Update #N** saves it, **Remove** drops
it) and **Apply bodies** applies the list in order on a background worker.

An added body joins the first object whose bounds it overlaps, or becomes its own
object when it touches none; a cut is subtracted from every object it overlaps.
Untouched objects keep their exact vertices. Results must be closed, manifold and
consistently wound; if an exact contact cannot be resolved, the body is moved by
at most 1e-5 of the combined size (about 1 µm on 100 mm) and the panel reports
the distance. Bodies change exterior geometry, so every body must pass the region
permission preflight: an added body's whole bounds, a cut only where it meets the
model. Imports start fully locked; change the region in **4 Structural analysis →
Region permissions**, or use **Add editable region for these bodies** for missing
coverage (overlapping locked regions still apply).

Applied bodies become the Model geometry before orientation, so Optimization,
Inspection, Section analysis, renders and exports start from the result (labelled
"Model with bodies"). Bodies cannot change while the optimization history has
steps. Face selections, saved face sets and load overlays refer to the original
triangles and pause while bodies are applied. **Export 3MF…** (or **File → Export
model with bodies (3MF)…**) writes a new 3MF in the source frame and the source
file's unit (orientation not applied); untouched vertices of millimetre files keep
their exact values. Applied bodies are saved in project copies and replayed under
the saved permissions on reopening. Apply or revert body drafts before saving. Booleans are geometric only: no strength, print-time or material claim.

## File menu

**File** (top-left) opens an in-app browser for **Open model or project…**
(STL/OBJ/3MF/.dpo; STL/OBJ ask for units; ⌘/Ctrl+O), **Open sample model**,
**Import reference model…**, **Choose backdrop image…**, **Save project copy…**
(⌘/Ctrl+S), **Export original geometry (OBJ)…**, **Export selected candidate…**,
**Render image…** and **Quit** (which still asks about unsaved changes). The browser
lists one folder at a time (folders first, hidden files skipped, at most 5,000
entries) with Home/Desktop/Documents/Downloads shortcuts and an editable path;
`.dpo` projects are chosen like files. Save names gain their extension and existing
names are refused before anything runs. The text-path fields in the panels remain.

## View cube

A navigation cube sits in the viewport's top-right corner in every stage. Click a
face (Front = −Y, Right = +X, Top = +Z …), an edge or a corner to look from that
direction; the view refits like **Front**/**Top**. Drag the cube to orbit. Cube
clicks never pick faces or move reference models. It follows the camera only, so
turntable rotation does not turn it.

## Render image

In **Inspection → Render image**, choose what to include: **Optimized model**,
each visible reference model, **Showroom table**, **Mesh edges** and **Analysis
colours, bounds and selection** (off by default for clean renders). Pick a
background (showroom backdrop, transparent PNG alpha, or a solid colour), a size
(viewport, Full HD, QHD, 4K, 2048² or custom up to 8192 px) and quality
(1×, 2×2 or 3×3 supersampling), type an **Image name** (no extension) and click **Save rendered image…** to pick the folder; the image is saved as `<name>.png`. The Render tool opens in **Rendered preview**, showing the viewport exactly as the image will render (included content and background, no edges or outlines unless chosen); **Work view** restores the usual overlays.

**Lighting** (Showroom and Render tools share it): **Spotlight** (overhead cone,
beam and floor pool), **Soft spread light** (broad key, fill and sky light with
no cone; preset backdrops drop the beam and pool) or **No extra light** (plain
camera-facing shading). **Light intensity** applies to the first two.

**Render six views** renders front (−Y), back (+Y), left (−X), right (+X), top
and bottom views square to the model frame — any turntable angle is ignored and
the table is hidden for the bottom view — with the same content, lighting, size,
quality and background. Review them in the gallery (click to enlarge), then
**Save all views…** picks a folder and **Name prefix** and writes
`<prefix>_front.png` … `<prefix>_bottom.png`. All six names are checked first;
if any exists nothing is written. `--render-views PREFIX` renders and saves the
six views and exits (for automation).
Only the model on a transparent background is: include the model only, untick
the table and choose Transparent.

The current camera, section cutaway, turntable angle and lighting are rendered
offscreen with the viewport's pipelines, averaged in linear light and composited
on a worker; existing files are never replaced. Supersampling drops automatically
to stay within GPU texture limits and a 64-megapixel render budget. Plane
outlines, the view cube and other 2D overlays are not drawn. For automation,
`--render-image PATH` renders the loaded view (Full HD, High) and exits, e.g.
`dpo-desktop --demo --panel inspect --reference book.glb --render-image out.png`.

## Structural load cases

In **4 Structural analysis**, store face sets first (for example a wall plate and
a hook tip), then under **Load cases** type a name and click **New load case**.
Each saved face set has a role dropdown: **Not used**, **Fixed support**, **Hanging
mass (kg)**, **Force (N)** or **Pressure (kPa)**; the value typed for each load
kind is kept when switching kinds. **Gravity** offers ±X/±Y/±Z in the source frame
or a custom direction (kept when switching back and forth). A case needs at least
one fixed set and 1–16 loads; a face set takes one role per case.

The panel lists each load's force and area, the total applied force, and the
force and moment (N·m, about the fixed faces' area centroid) the supports must
provide. Mass and force spread over a set by area; pressure pushes along each
face's normal. Fixed faces are blue and loaded faces orange on the model while
the panel is open. These are exact rigid-body totals in the source frame: how
they spread over the supports, stresses, deflection, safety factors and the
part's own weight are not computed. Cases last for the session; project saving
is pending.

## Topology optimization (generative design)

In **4 Structural analysis → Topology optimization (generative design)**, choose
a load case above (its fixed face sets are the supports; its mass, force or
pressure loads act on the other face sets), then set:

- **Design space**: *Inside the model*, or *Bounding box + margin* to grow a new
  shape from a block (the margin is kept when switching).
- **Keep** (% material of the free design voxels), **Voxel** size, **Min member**
  (density filter radius), **Iterations**, **Material E** and **Poisson**. The
  3500 MPa / 0.35 default is a typical PLA datasheet value, not measured data.
- **Variants**: *Single result* or *Generative: target ±10 % material*.
- **Keep regions**: bodies that must stay solid (bosses) or empty (bolt access,
  mating parts), using the same shape editor as Model → Bodies. Faces in the load
  case always keep a solid skin.

**Optimize** runs our own SIMP optimizer (voxel hexahedra, matrix-free conjugate
gradients, density filter, optimality criteria) on a cancellable worker with live
iteration, compliance and material readouts. Each variant lists material %,
compliance (N·mm, lower is stiffer), maximum displacement, kept volume and
iterations; choose one to show it in orange, optionally with **Hide model**.
**Export result 3MF…** writes the voxel surface (density ≥ 0.5) in the source frame
and unit. Results warn when the inputs change. The source and project are never
changed. These are linear-elastic, isotropic voxel estimates without FDM
anisotropy, strength, safety factors or validation; slice and test before relying
on a result. See the [topology optimization plan](TOPOLOGY_OPTIMIZATION_PLAN.md).

## Free-angle orientation suggestions

In **Optimization**, with **Allow whole-part rotation** ticked, **Suggest
orientations** tries laying each of the 24 largest flat-face groups on the bed plus
an even 96-direction sweep of tilted poses (deduplicated within 3°), on a
cancellable background job. Each pose rests on its lowest point and is scored with
the screening overhang proxy, height and bed contact at the screening angle; the
envelope check uses each suggestion's smallest footprint rectangle (it is turned
about Z to square it), as placed and turned 90°. The panel shows the
current pose and up to eight suggestions (fitting Pareto poses first) tagged *flat
face down* or *tilted*. **Use #N** applies one as the Model-stage orientation, so
screening, history and later stages start from it; this is locked while the
optimization history has steps. Each pose (and the current one) also shows its
support-landing line: overhang area whose vertical columns reach the bed or rest
on the part, the tallest column and bridge-candidate area, at the overhang map's
**Max bridge span**. Ranking is unchanged. Results go stale when the model, pose,
envelope, angle or bridge span changes. These are geometric proxies, not slicer
supports or print times.

## Overhang map

In **Optimization**, check **Show overhang map on the displayed geometry**. Faces
steeper than the screening overhang angle (Search settings) are coloured orange
to red by steepness; faces resting on the lowest point are blue. The panel shows
overhang area, its share of the surface, face count and bed contact; with a
selected candidate it also shows the screened original → candidate overhang.
Toggle **Show original / Show optimized** to compare maps. The original is mapped
resting on its lowest point. This uses the same classifier as screening.

Near-flat downward faces (within 10° of facing straight down) that are supported
at both ends are coloured purple as **bridge candidates**. An edge counts as
supported when an adjacent face outside the region continues downward from it;
the span is the shortest pillar-to-pillar distance over horizontal directions in
15° steps. Set **Max bridge span** (1–200 mm, default 20) to match your slicer's
bridging; longer gaps stay orange overhangs. The panel reports bridge area,
region count, longest span and the remaining overhang.

Remaining overhangs are sampled (1 mm spacing, coarser on very large parts) and a
vertical support column is dropped from each sample. Faces of the part that
columns would rest on are coloured pink (**support rests on part**): supports
there leave contact marks and may be hard to remove. The panel reports overhang
area over the bed and over the part, marked faces and the tallest column.
Screening's overhang proxy is unchanged. This is a geometric proxy only: straight
vertical columns, no tree supports, interface gaps, existing supports, cooling,
material or slicer results.

## Inspection: symmetry and turntable

Open **3 Inspection** (or launch with `--panel inspect`). A tool strip — **Symmetry**,
**Turntable**, **Showroom**, **References**, **Render** — shows one tool's controls at
a time. Controls apply to the displayed original or candidate/history state.
**Showroom → Highlight model colour** recolours the model in Inspection and renders
(picking a colour turns it on). The symmetry heatmap and mirror plane appear only in the
Symmetry tool, so they never hide the highlight elsewhere. **References → Add a shape** adds a box (W×D×H) or
cylinder (Ø×H) in mm beside the model; its size stays editable without moving it,
and it supports the same placement, drop, duplicate, colour and render options.

1. Choose **Mirror axis** (plane normal) and **Mirror plane position**: bounding-box
   centre, area-weighted surface centroid, or **Custom offset (mm)** in the
   displayed frame. **Show mirror plane** outlines it in the viewport.
2. Set **Tolerance** and click **Check symmetry**. The check runs in the background
   (cancellable) and reports maximum, 95th-percentile face, mean and RMS deviation
   plus area within tolerance. **Highlight worst face** selects that face.
3. **Colour faces by deviation** shows green within tolerance, yellow at it and red
   from 3×. Axis/plane/geometry changes mark the result stale and hide the colours.
4. Pick a **Rotation axis**, then **Play turntable** / **Pause**, **Step 45°**,
   **Reset angle**, **Speed (°/s)** and **Reverse direction**. Z spins the model with
   the table; X/Y tumble it above the table to inspect every side.
5. **Table, spotlight and backdrop** toggles the showroom: table finish (gloss
   black, matte white or custom colour), **Spotlight** intensity and backdrop
   (four procedural studios or **Custom image…** from a PNG/JPEG path, ≤ 32 MiB,
   ≤ 8192 px per side, downscaled to 2048 px for display).

6. **Reference models** (decorative props): enter a GLB, glTF, STL, OBJ or 3MF
   path (STL/OBJ need units) and click **Import reference model**. It appears
   beside the model on its base. Select it in the list or by clicking it; set
   position/rotation (mm/°) and scale, nudge ±X/Y/Z, **Turn 90°**, **Drop onto
   model** (rests on the first surface below its bottom, else the base),
   **Duplicate** (shares geometry) or **Remove**. Drag a reference in the viewport
   to slide it on its base plane; Shift+drag lifts it; dragging elsewhere orbits.
   glTF files keep materials/textures (toggle **Use file materials and textures**
   for a flat colour). Launch with `--reference PATH` for visual QA.

Reference limits: 16 models, 250,000 triangles combined, 64 materials and 16
textures per glTF (downscaled to 1024 px), 128 MiB per glTF asset including
sidecar files (which must sit beside the .gltf). Draco/meshopt/sparse/other
required extensions, KTX2/WebP textures, second UV sets, alpha, normal/roughness
maps, animation and skinning are not read; FBX, .blend and OBJ .mtl are
unsupported, so export GLB from Blender. References are session-only.

Limits: deviation is sampled at vertices and face centroids against the original
surface through a bounded BVH (≤ 1,000,000 triangles in the library; the viewer
limit is 250,000), so it is not a certified Hausdorff distance. The turntable,
table, light and backdrop are display-only and never alter source bytes, candidates,
projects or exports. Picking follows the rotated display. GPU colours/lighting were
smoke-checked natively; per-pixel heatmap output has no automated assertion.

## Dependencies and remaining Phase 1 work

The desktop crate pins eframe/egui-wgpu 0.33.3, with wgpu rendering and a 32-bit depth buffer. These are isolated from the headless CLI dependency graph. API references: [eframe NativeOptions 0.33.3](https://docs.rs/eframe/0.33.3/eframe/struct.NativeOptions.html) and [egui-wgpu callbacks](https://docs.rs/egui-wgpu/0.33.3/egui_wgpu/trait.CallbackTrait.html). The selected eframe release declares MIT OR Apache-2.0 licensing; a full transitive redistribution review remains a release gate.

Bounded 3MF subset import is implemented. BM-01/BM-02/BM-03 now pass local import/render/roundtrip checks. Phase 1 remains open for broader fuzz/large-model performance coverage and full native desktop/platform qualification. Phase 2 now has transient click/drag face selection, bounding-box policies, undo/redo and project save/open; face-based permission enforcement and post-edit validation remain open. No slicer-backed or strength claims are made by this viewer.

The toolbar/optimization slice passed 84 workspace tests locally (including the opt-in real-source test), Clippy and formatting. The native Optimize panel layout was checked in `runs/workspace-optimize.png`. Headless interaction tests exercise the full search → candidate preview → export → show-original workflow.

Workflow regression checks cover all six stages plus the independent section panel, the stage dropdown order, Back/Next and wrapped toolbar controls at the minimum 850 × 600 window size, original/candidate section analysis and invalidation, and refusal to export a candidate after settings change. Section kernel tests check all-axis cube intersections, expected extents/perimeter, coplanar boundary handling and invalid input. No structural or slicer result is inferred from these checks.

## App branding

The repository-root `logo.png` is embedded at compile time as the native application icon and the header logo. The header preserves its aspect ratio and transparency. The pinned eframe runtime applies the icon to the macOS Dock as well as supported native window/taskbar surfaces. Replacing the source PNG requires rebuilding; the executable does not depend on a runtime image path.

## Optimization history timeline

Open **Optimization**, choose a **Method / objective**, and click **Add optimization
step**. Three geometric orientation objectives can be combined or repeated. The
bottom timeline previews each intermediate state and supports **Remove selected
step** with descendant replay. **0 · Source** returns to the original. Appending
while viewing an earlier step retains later steps and adds at the end. Live Section
Analysis follows the displayed state. Export the final recipe/geometry in stage 6;
project copies do not save history. Use **Reopen saved history** in Optimization
to review and restore an exported `stack.json` against the matching original
model/project. Restoring applies recorded screening settings; unexported current
history requires an explicit replacement choice. See [complete history workflow](OPTIMIZATION_HISTORY.md).

Select a numbered history item to use **Edit selected step**, **Move earlier** or
**Move later**. The editor stages method/search changes until **Apply step changes**
successfully rebuilds the full history. Failed/cancelled edits retain their draft.
**Discard step edit** leaves the original recipe intact. Editing or moving retains
the affected step's preview; stack export still writes the final state.

## Topology surface extraction and Model use

In **4 Structural analysis → Topology**, choose a variant and click **Extract smooth
surface**. Review its geometric volume change, then **Use as Model geometry**.
A background job requires editable coverage over all affected source-frame bounds;
locked overlaps and protected features remain enforced. All later stages start from
the resulting base. Model offers **Restore imported geometry**; source face tools
resume after restoration. Save a project copy to retain generated geometry and settings.
See [T6 workflow and validation limits](TOPOLOGY_OPTIMIZATION_PLAN.md#t6-surface-and-model-workflow).

## Save and resume the workspace

**Export → Save project copy** (also File → Save project copy) now retains applied
bodies, the generated Model base, load cases and selected case, topology settings,
keep regions, retained design-space margin and variant mode, plus orientation.
Apply/revert body and region drafts first. Incomplete load cases may be saved;
invalid/stale references must be corrected. Solver results and unapplied topology
variants are not persisted, and stack/parameter reports still use separate exports.

Reopening verifies source and face bindings, current project permissions and body
replay before replacing the active model. Failures leave the current model intact.
Edits made while a save runs remain unsaved. **Restore imported geometry** remains
available for reopened generated bases after removing later bodies/history.
See [workspace format and limits](PROJECT_FORMAT.md#saved-workspace-optional-version-1).

## Topology density projection

**Structural Analysis → Topology → Density projection → Smooth Heaviside** reveals
sharpness and threshold controls. This sharpens intermediate densities during the
solve; solid/empty keep regions remain fixed. The material constraint uses projected
physical densities. Results show reached/target sharpness, actual design-material
fraction and a gray-density score (0 = binary, 1 = all density 0.5). Short runs may
not reach target sharpness; allow more iterations to finish gradual sharpening.

Switching to **Off (density filter only)** retains custom values. Project copies
save the mode and fields; older projects open with projection off. Enabled
projection shows its fields when the Topology tool is opened. Changing settings makes
old results stale for Model use. This does not enforce print-direction constraints,
exact feature sizes or strength. See [algorithm and limits](TOPOLOGY_OPTIMIZATION_PLAN.md#t7-density-projection-first-step).

## Topology print-direction filter

Open **Structural Analysis → Topology → Print-direction filter** and select
**Voxel support · 45°** to reveal the six-axis **Build direction (source)** dropdown.
It uses original source coordinates, independent of Model orientation; the first
grid layer is the virtual bed. The optimizer caps design density using material
in the previous layer. Results show actual physical material and unsupported
design/kept voxel counts. Kept-solid regions and support/load skins are preserved
even when unsupported, with a support-review warning.

The filter defaults off. Direction choices persist when disabled and are saved in
project copies; old sidecars open with it off. Changing settings invalidates old
results for Model use. This is an experimental voxel rule, not a guarantee that
the extracted surface prints without supports. See [algorithm, tests and limits](TOPOLOGY_OPTIMIZATION_PLAN.md#t7-print-direction-voxel-filter-experimental).

## Multiple weighted topology load cases

Create the load cases in **Structural Analysis → Loads**, then open **Topology**.
Under **Load combination**, choose **Weighted load cases**, use **Add load case…**
and set a positive relative **Weight** for each included case. **Remove case**
excludes it. Switching to **Selected load case** keeps the weighted list for later.
Up to eight cases are supported; weights are normalized, so 1:3 means 25%:75%.

Each case is solved separately with its own forces and supports. The result lists
each case's compliance/displacement estimates; combined compliance is the weighted
mean and maximum displacement is the largest across the cases. Weights do not
scale forces or create a simultaneous load combination. Results remain unverified
isotropic voxel estimates, not strength or safety factors.

Project copies save named case choices and weights. A renamed/deleted referenced
case must be removed from the weighted list and added again explicitly. Changing
an included case or weight makes old results stale for Model use. More cases cost
more solve time; reduce cases or use coarser voxels if the storage guard is reached.
See [algorithm and validation limits](TOPOLOGY_OPTIMIZATION_PLAN.md#t7-multiple-weighted-load-cases).

To launch directly into this tool, use `--panel topology` (with `--section` if desired):

```sh
cargo run --offline --locked -p dpo-desktop -- --demo --panel topology
```

## Robot lab

**Robot lab** in the ribbon (beside Section analysis) opens a separate robot
workspace without changing the workflow stage. While it is open, the canvas shows
the robot and the print model's browser and tool panel step aside; closing it
brings them back. Navigation follows Blender: left- or middle-drag orbits;
Shift+left/middle-drag or right-drag pans; the wheel zooms, Shift+wheel pans
up/down and sideways scrolling pans sideways; pinch zooms; **Home** over the
view resets it. `--robot-view=yaw,pitch,zoom` sets the camera at start-up (use
`=` so negative values are accepted).

- **Project:** the lab renders only the opened project. It starts with the default
  project `Documents/Dhorix/dhorix_skeleton.dhx` (created on first use; **Default**
  reopens it); **Open folder** opens another `.dhx` project or robot folder. A project's
  world (`dx.World`) is drawn around the robot, which stands at its spawn point on the
  ground under its feet; **World** hides it. Placement only: motions run on level ground.
- **Gravity:** **lift** raises the robot; **Drop** simulates 3 s of it falling in its
  pose; **Play with gravity** plays the current gait or motion with gravity. The canvas
  reports landing time, impact speed, peak load and how it ended (rested, tipped over,
  fell off the world). Simplified rigid-body simulation with the joints held rigid.
- **Pose:** a slider per joint within its limits; live stability margin, rocking
  tilt and holding torques.
- **Gait** (four-legged robots): crawl or trot parameters, **Simulate gait** and
  seeded **Optimize gait** (cancellable).
- **Motion:** keyframe presets matching the robot's joint names, or a custom
  motion built from Pose-tab keyframes (saved as JSON to a new file). **Fit
  motion** keeps the largest safe fraction of the angles and slows playback to
  the servos' rated speeds.
- **Edit:** link masses (g) and feet, joint limits and servo ratings; changes
  apply at once and **Save robot as new folder** writes them with a URDF. Under
  **Joint pivots**, move a joint's pivot or axis (its part stays in place),
  **Check joints** (does each part stay seated across its range, what does it
  hit) and **Snap pivots to contact rings** (meshed robots).
- **Motors:** servo sizing for the simulated gait or motion.
- **PID:** step response and auto-tuned gains for one joint, with a plot.
- **Parts:** export a parts folder with Blender scripts, and import edited parts
  into a new folder (masses kept, or from volume × effective density).

The **Files** tab (beside **Robot**) lists the Python files `project.py` ran, in
order (recently edited ● and failing ✗), and every component and part with the
`file:line` that defines it; see the [.dhx guide](dhx/index.html). Robots with imported meshes check collisions with their meshes. The canvas
draws link meshes (or boxes), the support polygon (green when stable),
contact points and the centre of mass with its ground projection. Results are
quasi-static simulations; see the [Robot lab plan](ROBOT_LAB_PLAN.md) for the
model and its limits. `--robot default|FOLDER` opens the lab at startup and
`--robot-play gait|PRESET` starts a playback (a screenshot shows 40% of the way
through it); `--robot-pose "joint=deg,…"` sets the Pose sliders. A pose that
would fall over is reported on the canvas and shown upright.
