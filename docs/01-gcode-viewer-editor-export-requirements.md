# G-code Viewer, Editor and Timelapse Export — Requirements Specification

**Document:** 1 of 2 | **Version:** 1.0 | **Target:** Existing standalone TypeScript frontend project  
**Companion:** `02-dhorix-timelapse-moonraker-capture-requirements.md`

## 1. Purpose and scope

Extend the existing frontend-only G-code project to import, inspect, visualize and modify a sliced print file for external-camera timelapses. The tool shall select completed layers, find a consistent head/bed parking location, inject validated parking movements and export a self-contained plain-text G-code file with machine-readable capture comments.

The exported G-code is the only required handoff to Dhorix Timelapse Studio. The studio does not need this editor's application state, database, or a separate JSON manifest. The operator prints the modified file and imports the same file into the studio.

Initial target: Creality Ender-3 V3 Plus with Klipper-compatible G-code, sliced by Creality Print, standard planar printing by layer. Other printer profiles and slicers may be added through adapters after validation.

### 1.1 Ownership and exclusions

| This frontend project owns | Dhorix Timelapse Studio owns |
|---|---|
| Printer profiles and offline machine geometry | Actual printer registration and Moonraker connection |
| G-code parsing, layer count and visual simulation | Import and interpretation of exported capture comments |
| Capture count, distribution and parking planning | Live position and print-job monitoring |
| Parking G-code generation and validation | Triggering the existing Android camera |
| Modified G-code export | Image storage, review and video rendering |

No backend, Python service, Moonraker connection, camera integration, file upload to printer or cloud service is required for this frontend feature. No modifications to printer firmware are required. Do not implement a slicer or convert STL/3MF models to G-code in this feature.

## 2. Architecture and technology

- Integrate into the current TypeScript application and preserve its existing framework, router, styling and build system. Do not assume React or replace an existing framework.
- Use Three.js (or reuse the existing 3D renderer) for interactive toolpath visualization; optionally provide a 2D canvas view.
- Use Web Workers for parsing, geometry analysis, capture planning and generation/validation of large files. Keep the main thread responsive.
- Use browser File/Blob APIs, `TextDecoder`, typed arrays and Web Crypto SHA-256. Preserve original bytes, including line endings, except for deliberate insertions. Stream/chunk input where practical.
- Use IndexedDB or the project's existing local persistence for printer profiles, analysis cache and draft settings. Do not require persistence of very large source files; allow reimport by hash.
- Add a deterministic geometry library or implement polygon and segment operations using tested TypeScript utilities. Avoid server-side geometry processing.
- Reuse the existing test framework; if none exists, use Vitest and Playwright.

Suggested modules: `gcode/parser`, `gcode/state`, `gcode/slicers`, `gcode/layers`, `gcode/geometry`, `viewer`, `printer-profiles`, `timelapse/planner`, `timelapse/parking`, `timelapse/generator`, `timelapse/validation`, `timelapse/contract`, `workers`.

## 3. Operator workflow

1. Import an original `.gcode` file.
2. Select the target printer profile and confirm its limits, origin, head clearance and supported commands.
3. Analyze and display the print, layers, metadata and occupied footprint.
4. Choose FPS and capture count, target duration or every-N-layer mode.
5. Find an automatic parking point or select a point manually.
6. Preview the selected layers and injected travel, refine settings and validate.
7. Export the modified `.gcode` with capture comments.
8. Transfer the modified file to the printer using the operator's normal workflow and import the identical file into Dhorix Timelapse Studio.

The original file remains unchanged. Editing a capture plan invalidates any previously generated output; regenerate and validate before export.

## 4. Functional requirements

### FR-01 — Import and metadata

Support ordinary UTF-8/ASCII text G-code with LF or CRLF. Detect and reject unsupported binary G-code, numbered/checksummed streams, incompatible integrity-protected formats and malformed files. Preserve source filename, file size, SHA-256, slicer/version, machine model, estimated print time and material usage when present. Show progress and allow cancellation.

Extract slicer metadata including printable area, printable height, layer count, layer height, first layer height, nozzle/extrusion widths, print sequence, existing timelapse settings and G-code flavor. Example metadata:

```gcode
; printable_area = 0x0,300x0,300x300,0x300
; printable_height = 330
```

These fields are optional and slicer-dependent. Metadata is advisory; verify against the selected profile. Do not infer unknown limits from the maximum printed coordinates.

### FR-02 — Printer profiles

Provide create, edit, duplicate, import/export JSON, select and delete operations. A profile includes:

- Stable profile ID, revision, manufacturer/model, firmware and G-code flavor.
- Printable polygon in machine coordinates; X/Y/Z travel minima/maxima separately; units (mm); origin, axis direction and coordinate convention.
- Kinematics (initially Cartesian/bed-slinger; supported CoreXY later), head/nozzle envelope, offsets, Z clearance, bed clips/wipers and other excluded areas.
- Maximum allowed travel and Z speeds, safe parking edge margin, preferred parking side, verified supported commands including `SAVE_GCODE_STATE`, `RESTORE_GCODE_STATE`, `M400`, `G4`, and optional `M118`.
- Source and verification status of profile values; ability to enter values obtained from Fluidd/Moonraker manually or import a profile JSON.

For the Ender-3 V3 Plus, nominal printable size is 300 × 300 × 330 mm; do not treat it as verified physical travel limits. The frontend does not connect to Moonraker. Require verified machine values and operator confirmation before executable export. The studio independently checks live limits.

### FR-03 — G-code parsing and state tracking

Parse comments and executable commands separately; track original line numbers and byte offsets. Understand G0/G1, G90/G91, M82/M83, G92, G28, G4, M400, M220/M221, firmware retraction where supported, state save/restore and coordinate offsets. Support G2/G3 only with validated arc geometry, otherwise block affected exports.

Maintain machine XYZ, active G-code XYZ, E, absolute/relative modes, extrusion/retraction state, feed rate, speed overrides, offsets, homing state and current printing phase. Distinguish positive deposited extrusion from unretraction, purge, wipe, travel, Z-hop, and startup/shutdown.

Known slicer startup/end macros may be preserved as opaque commands outside the injection region only if their relevant state effects are established. Unknown movement/offset-affecting commands in the relevant region shall prevent automatic injection. Do not claim a full firmware interpreter.

### FR-04 — Layer detection

Use slicer adapters and recognized layer markers (`;LAYER_CHANGE`, `;CHANGE_LAYER`, `;BEFORE_LAYER_CHANGE`, `;AFTER_LAYER_CHANGE`, `;LAYER:`, `;Z:`, `;HEIGHT:`) corroborated by extrusion data. Deduplicate markers representing the same layer. Support variable heights. Never count Z-hop as a new layer. Exclude startup purge and shutdown from printable layer count.

Record 1-based completed layer number, nominal layer Z, thickness, first/last extrusion, line/byte range, toolpaths, elapsed estimate, deposited geometry, and candidate insertion boundary with its actual XYZ/state. Nominal layer Z may differ from actual nozzle Z at insertion.

Detect unsupported sequential-object, non-planar, spiral/vase, multiple-tool/offset-changing workflows and ambiguous boundaries. Allow viewing when possible; disable automatic editing/export for unsupported cases. Validate the final capture boundary before shutdown, retract/park/disable/heater-off sequences as applicable.

### FR-05 — Capture count and duration

Determine eligible completed-layer boundaries, including a validated final layer. Count at most one photograph per eligible layer. Distinguish distinct layer events from guaranteed visually different photos.

Let `N` = eligible layers and `F` = output FPS. Maximum planned images = N; maximum video duration = N / F. For duration `T`, requested images = round(T × F), clamp to [1,N] if N > 0. For N=0 disable generation. Report when the requested duration exceeds the maximum; never pad or interpolate by default.

Support 24/25/30/50/60 FPS, all eligible layers, every Nth completed layer, target frame count, target duration, manual selection and optional height-based distribution. Default uniform distribution for K > 1 uses sorted eligible layers and indices `floor(i*(N-1)/(K-1)+0.5)` for i=0..K-1; for K=1 choose the last eligible layer. Keep first/final options explicit. Manual changes update count and duration. Recompute eligibility if parking/settings change.

Example: 1,200 eligible layers at 30 FPS yields 40 seconds maximum; choosing 10 seconds selects 300 layers, about every four layers. No duplication is required.

Estimate extra print time as sum of travel, Z movement, optional retraction, dwell and synchronization overhead; label as approximate. Display original and modified estimates when available.

### FR-06 — Small parking spot search

A small free spot is sufficient, provided the entire relevant movement and head envelope are safe. Do not require a large empty rectangle. Build occupied regions from extrusion polylines buffered by extrusion width, including models, supports, skirts/brims/rafts and purge structures; do not mistake travel paths for deposited material.

Use the full print footprint for stable XY selection, and cumulative printed geometry up to each selected layer for path checks. Intersect verified travel limits with printable polygon, subtract edge margins, excluded zones and appropriate head/obstacle clearance. Search candidate points using a 2–5 mm grid plus refinement near narrow valid regions. Candidate tests precede scoring.

Score by distance from occupied geometry, camera line of sight (advisory unless calibrated), travel overhead, preferred side and consistent Y. For a bed-slinger, keep Y fixed for all captures to prevent object shifting in the camera frame. The head may extend beyond the printable polygon if its verified mechanical envelope permits it; do not equate nozzle bounds with the whole housing.

Provide automatic selection and manual draggable/numeric X/Y selection. Show the footprint, available space, obstacles and head envelope. If a single safe point is unavailable, allow choosing fewer feasible captures or a new configuration; never silently use a different Y or invalid coordinate.

For every selected layer, validate the outbound and return routes, actual insertion Z + lift, nozzle/head/gantry clearances, excluded regions and mechanical limits. Raise Z before XY, return XY at raised Z, then lower Z. Optional waypoints are permitted only when fully validated. Treat incomplete physical geometry as a limitation requiring operator confirmation; block unresolved critical movement risks. Do not promise full collision prevention.

### FR-07 — Layer and movement viewer

Provide 3D bed and model view, top/front/side/perspective views, orbit/pan/zoom, fit/reset, axis labels, layer slider, direct layer input, previous/next and next/previous capture buttons. Support single layer and cumulative layers, selected layer highlighting, optional 2D view, and toolpath filters.

Separate extrusion, travel, retraction, Z lift, parking travel, capture dwell point, return and invalid paths with colors/legend. Show original, modified and overlay views. Selecting a segment reveals command/line, XYZ, feed, movement type and capture ID if present. Use playback/step controls to visualize movement order and simulated head position; do not send printer commands. Timeline may use approximate duration, not a firmware-accurate acceleration model.

### FR-08 — G-code generation

Inject only at validated completed-layer boundaries, before the next layer's extrusion and at a known state. Include final layer only if a safe pre-shutdown boundary exists. Ensure native timelapse parking and prime tower behavior are not conflicting; instruct operator to reslice with native timelapse off if necessary. Never blindly remove slicer macros.

For Klipper, use a tested command adapter to drain queued movements, save state, optionally retract, lift Z, park at validated XY, drain moves, settle, mark capture, dwell, return at lifted Z, restore original Z and extrusion state, then resume. Convert machine coordinates into active G-code coordinates. Restore feed, XYZ/E modes, offsets and E semantics. Use unique state names or safely scoped reserved names; avoid collisions with original macros. Retraction disabled by default; enable only through tested state-preserving strategy.

Operator settings include edge margin, clearance/lift, travel speeds, settling delay, stationary capture window and optional event emission. Suggested supervised-test starting values: 1 mm lift, 100 mm/s XY, 10 mm/s Z, 300 ms settle, 2,000 ms dwell. Actual values require printer-specific validation and camera latency measurement.

The following is an illustrative no-offset, no-extra-retraction block. Do not copy as a universal recipe. In this example the insertion Z is 5.0 mm, the parked machine Z is 6.0 mm, and the actual completed-layer nominal Z is 5.0 mm.

```gcode
; DHORIX_TL_BEGIN id=c000025
M400
SAVE_GCODE_STATE NAME=DHORIX_TL_ORIGINAL
G91
G1 Z1 F600
G90
SAVE_GCODE_STATE NAME=DHORIX_TL_LIFTED
G1 X285 Y150 F6000
M400
G4 P300
M400
; DHORIX_TL_CAPTURE {"id":"c000025","layer":25,"layer_z":5.0,"x":285,"y":150,"z":6.0,"settle_ms":300,"hold_ms":2000}
; Optional M118 event goes here only if enabled and verified
G4 P2000
M400
RESTORE_GCODE_STATE NAME=DHORIX_TL_LIFTED MOVE=1 MOVE_SPEED=80
RESTORE_GCODE_STATE NAME=DHORIX_TL_ORIGINAL MOVE=1 MOVE_SPEED=10
M400
; DHORIX_TL_END id=c000025
```

`G4 P` is in milliseconds and `MOVE_SPEED` in mm/s for this adapter. The second restore lowers the head only because the first restore returned to the original lifted XY. Confirm this invariant in simulation. Optional `M118 DHORIX_TL_EVENT <plan_id> <capture_id>` is inserted after the capture comment and before dwell only when supported. The comment remains mandatory in either mode.

### FR-09 — Validation and export

Reparse the generated output and check original executable command order, original toolpaths, state equivalence at block exit, bounds, routes, known commands, capture counts, unique IDs, marker placement, dwell/metadata consistency and total layer mapping. Validate the capture comment's machine XYZ against the simulated parked position, not the nominal layer Z. Reject duplicate injection (existing `DHORIX_TL_` markers), mismatched printer profile, ambiguous states and unsupported movement macros. Do not silently clamp coordinates or modify original print paths.

Export only after blocking errors are cleared and warnings acknowledged. Download a new `.gcode` file such as `part-dhorix-timelapse.gcode`. Optional JSON validation report/manifest may be offered but is not required by the studio. Provide source and generated SHA-256, selected printer/profile revision, frame count and a summary of changes. Generated hash is calculated on final bytes externally; never embed a self-referential output hash.

## 5. Shared file contract — Dhorix TL v1 (normative)

Both projects must implement this format identically. No separate manifest is required.

### 5.1 Header

Exactly one full-line UTF-8/ASCII-compatible semicolon comment, preferably at the start before executable commands:

```gcode
; DHORIX_TL_HEADER {"v":1,"plan_id":"p-8a91","profile_id":"ender-v3-plus","profile_rev":1,"firmware":"klipper","units":"mm","coord":"machine","total_layers":1200,"capture_count":300,"fps":30,"trigger":"position"}
```

Required fields: `v` integer 1; `plan_id` unique opaque ASCII token; `profile_id` nonempty string; `profile_rev` nonnegative integer; `firmware` `klipper` in v1; `units` `mm`; `coord` `machine`; `total_layers` and `capture_count` positive integers with count ≤ total; `fps` positive supported integer; `trigger` either `position` or `event_position`. Use a new plan ID when regenerating. An optional `source_sha256` may identify original file, not the modified file.

### 5.2 Capture blocks

For each selected layer, write exactly one begin marker, capture comment and end marker, in physical file execution order. IDs are unique within the plan, ASCII tokens `[A-Za-z0-9_-]{1,64}`; use the same ID in all three markers. Capture IDs do not need to be numeric. Layer values strictly increase and are 1-based completed print layers.

```gcode
; DHORIX_TL_BEGIN id=c000025
; ... validated parking commands ...
; DHORIX_TL_CAPTURE {"id":"c000025","layer":25,"layer_z":5.0,"x":285,"y":150,"z":6.0,"settle_ms":300,"hold_ms":2000}
; ... optional event, dwell, return and state restoration ...
; DHORIX_TL_END id=c000025
```

Capture JSON requires `id`, `layer`, `layer_z`, `x`, `y`, `z`, `settle_ms`, `hold_ms`. XYZ are finite machine-coordinate millimeters comparable to verified `motion_report.live_position` (not relative commands or slicer offsets). `layer_z` is the nominal printed-layer height in mm; `z` is the actual parked nozzle Z. `settle_ms` is nonnegative integer; `hold_ms` is a positive integer. In v1 all captures share XY; Z may vary. No nesting or repeated capture IDs/layers. Optional extra JSON keys may be ignored for v1, but unknown versions must be rejected. Use strict JSON (no NaN, duplicate keys or trailing commas).

`DHORIX_TL_CAPTURE` is placed after arrival and settling barriers, immediately before optional event and stationary dwell. The actual dwell starts after this marker/event and ends before return movement. Comments are ignored by the printer: they are offline metadata, not real-time messages. If `trigger=event_position`, every block shall contain `M118 DHORIX_TL_EVENT <plan_id> <capture_id>` at that location and the chosen firmware must support it; if `position`, omit it. Never depend on receiving comments via Moonraker.

The studio computes the final exported file SHA-256 and records each marker's actual byte offset when importing. Neither line numbers nor byte offsets are embedded as trusted runtime triggers. All comments and uploaded files are untrusted input; parse, validate and never execute comment content.

## 6. UI requirements

- Import/analysis panel: file identity, profile selection, metadata warnings and progress.
- Summary cards: printable layers, eligible layers, maximum frames/duration, selected frames/duration, model dimensions and extra print time.
- Viewer: 3D/2D, layer timeline, movement filters, selectable capture points, original/modified comparison and playback.
- Planner: FPS, target duration, target frames, interval, distribution and manual selection.
- Parking panel: automatic search, candidate marker, numeric editing, clearance/obstacle controls and invalid-path details.
- Export panel: validation issues, generated count, preview block, filename/hash and download button. No printer controls.

## 7. Quality, performance and security

- Offline operation after application assets load; no external service required.
- Keep UI responsive during parsing and generation; cancel worker jobs safely. Initial benchmark targets: 50 MB in ≤15 seconds on the development Mac, cached layer selection ≤200 ms. Measure rather than claim achieved.
- Use compact indexed/typed-array geometry, render layers on demand and release unused GPU resources. Never simplify validation geometry to match reduced visual detail.
- Escape comments and filenames in UI, reject oversized/malformed inputs under configurable limits and avoid evaluating G-code as JavaScript. Use no network access for source file contents.
- Version and test the parser, planner and comment contract independently; keep fixture files that the companion Python project also consumes.

## 8. Tests and acceptance criteria

Unit tests: modes and offsets, extrusion/retraction, arcs, Z-hop, marker deduplication, variable layers, final boundary, state equivalence, frame distribution (0/1/N cases), small free-space detection, full-bed failure, translated bed origin, Z max, route clearance, comment round-trip, duplicate injection and unsupported firmware.

Browser tests: import → select profile → analyze → configure reduced frames → preview individual layers and parking → validate → download. Test cancellation, large files, manual invalid positions, metadata conflict and no eligible layers.

Shared fixtures: valid position-only file; valid event+position file; malformed header; wrong count; duplicate IDs; nonmonotonic layers; mismatched marker/command XYZ; mismatched dwell; missing return; existing Dhorix blocks; LF/CRLF; unknown contract version. Include expected capture records and generated-file hash for cross-project tests.

Physical validation: supervised non-extruding checks then small test print on Ender-3 V3 Plus, with native timelapse disabled, after confirming printer-specific commands and clearance. Test every layer and reduced layers. A successful software validation does not guarantee physical collision safety.

Acceptance: the standalone frontend imports and visualizes supported files, counts layers, calculates max and reduced timelapse lengths, identifies a feasible consistent parking spot, displays each modified route, exports only validated modified G-code with intact original commands and embeds all information required by the studio in comments. No backend or camera dependency is introduced.

## 9. Implementation order

1. Parser, printer profiles and layer metadata.
2. Original toolpath viewer and playback.
3. Capture count/distribution and small-spot solver.
4. Safe motion generation, validation and modified viewer.
5. Contract writer, export and cross-project fixtures.
6. Browser benchmarks and supervised physical tests.

## 10. Technical references

- Klipper G-code commands: https://www.klipper3d.org/G-Codes.html
- Klipper state-preservation guidance: https://www.klipper3d.org/Command_Templates.html

The contract, module boundaries and UI details are proposed implementation decisions. They are not an existing standard or verified features of the current frontend project. No source repository or actual sliced G-code was inspected for this specification.
