# Implementation status — 04 November 2026

Slices from the thirty-fourth onward continue in [part 2](IMPLEMENTATION_STATUS_Part_2.md).

## First slice: foundation and non-destructive inspection

This starts the QA plan's M0 foundation and early M1 geometry work. **Neither full milestone is complete.** The SRS uses a different milestone grouping and includes the desktop viewport and 3MF in M0. Those have since been implemented as the later slices below, with qualification still pending.

| Requirement/test family | Current evidence | Remaining work |
|---|---|---|
| ST00-U01, U03 / NFR-012 | Required versioned manifest, validated source metadata, strict unknown-field/mode rejection; future versions rejected | Plugin contracts and migrations |
| ST00-U02 / IMP-005 | Directory-project save/reopen with unchanged source hashes and spatial region records | ZIP `.dpo` format, profiles, candidate/load history and crash-atomic updates |
| ST00-U05 / AC-14 | Length unit roundtrip and explicit mm/cm/m/in import | Typed force, stress, time and mass values with relevant subsystems |
| ST00-U06 / NFR-004 | New saves refuse all existing targets; source bytes preserved and checked | Candidate writer, undo/redo and fault injection |
| ST01-U01 / IMP-001 | Analytic cube imported as OBJ, ASCII STL and binary STL | 3MF, real benchmark sources and wider OBJ subsets |
| ST01-U02–U05 / IMP-003 | Topology/winding/component diagnostics and negative fixtures | Repairs, geometric self-intersections, non-manifold vertices, shell containment |
| ST01-U06–U07 / IMP-002 | Unit conversion, translated/scaled analytic volume tests and envelope boundary tests | Interactive unit confirmation, placement/rotation search and validated machine profiles |
| ST01-U08 / NFR-005 | Bounded files, vertices, triangles and object groups; truncated inputs and deterministic malformed corpus | Archive/XML protections, sustained fuzzing and subprocess isolation |
| ST02-U01, U04–U06, U09 / REG-002–005 | Library permission matrix, restrictive overlaps, named feature protection and AABB masks | UI selection, exact feature scopes, post-edit verification and geometry tolerance enforcement |
| EXP-003, EXP-005 (partial) | JSON inspection reports with source SHA-256 and geometry; absent slicing/structural metrics remain null | Generated mesh hashes, slice/solver provenance and comparison reports |
| NFR-001–002 (partial) | Native Rust CLI, offline runtime and three-OS CI definition | Actual hosted CI results, desktop application, installers and accessibility |

Test identifiers in source indicate related requirement coverage, not completion of every subcase in the corresponding QA document. ST00-U04 now has a bounded deterministic orientation search (see the second slice below); local geometry/settings optimization is still pending. No unused placeholder crates were added for later subsystems.

The agent/MCP integration specification was added during the first implementation pass. Its full import → slice → variants → compare MVP is not complete. The implemented import, inspection, project, permission and orientation-search APIs live in reusable libraries and do not depend on the CLI. `dpo-app` remains the CLI bootstrap and `dpo-desktop` now contains the native viewer; a shared application-service layer, CLI package rename, MCP tools and Cursor/Codex connection configurations remain pending.

## Second slice: deterministic orientation optimization

`dpo-optimize` and `dpo optimize` now implement project verification → baseline topology check → bounded orientation generation → placement/envelope/preservation checks → geometric Pareto front → new OBJ artifacts and JSON/Markdown comparison. The model's shape and original project remain unchanged. This is the first optimization step, not completion of the slicer-backed optimization milestone.

| Requirement/test family | Implemented evidence | Remaining work |
|---|---|---|
| ST00-U04 / OPT-001, OPT-007 / AC-12 | Seeded ordering, stable run/candidate IDs, 1–24 candidate budget, exact same-input report reruns | General strategies, job cancellation/deadlines and real slicer determinism |
| PRN-003 (orientation subset) | 24 proper axis-aligned rotations plus bed placement, gated by explicit rotation permission | Arbitrary orientations, approved process settings and validated profiles |
| ST01-U06 / GEO-008 (partial) | Every orientation preserves analytic volume/area/winding; maximum numeric edge-length error checked | Assembly/load/orientation restrictions and manufacturing validation |
| OPT-003–004 / AC-08 (proxy subset) | Reject envelope/numeric failures, exclude them from the front, retain tradeoffs/equalities, explicitly report no proxy improvement | Actual filament/time/cost objectives, minimum-feature and structural checks |
| ST00-U06 / EXP-001, EXP-003, EXP-005 (partial) | Non-overwriting OBJ export, unchanged sources/masks, candidate geometry/file hashes, reproducible comparison bundle | STL/3MF export, slice/solver provenance, full project candidate history |
| QA-004, QA-011 | Every result labels geometric proxies and keeps slicer/structural fields null | Actual matched slicing and physical benchmarks |

The original orientation is always first. All placements move the part's minimum X/Y/Z to zero. Whole-part rotation is separately authorized by `--allow-reorientation`; it does not modify regional permissions. A rigid print-frame transform accompanies each candidate; masks stay in the source/model frame. No local surface deviation is authorized by this workflow.

The two minimization objectives are bed-excluded downward-facet area past the selected angle threshold and build height. Bed-contact area is diagnostic. These cannot prove avoided supports, faster printing, adhesion, stability or retained FDM strength. Equivalent orientations are intentionally retained. Mesh self-intersection/nesting checks and real slicer validation remain pending, so a screened candidate is not certified printable.

The new synthetic ledge has 20 triangles, 6000 mm³ volume and 2600 mm² surface area. Its baseline proxy is 200 mm² overhang area / 40 mm height; side placements reach 0 mm² / 10 mm without changing volume or area. Cube searches correctly report no proxy improvement. These are geometry regression results, not slicer or physical benchmarks.

## Third slice: Phase 1 native import and 3D viewer

Following the phased roadmap, `dpo-desktop` now provides an egui/wgpu native window with depth-tested solid, edge, wireframe and normal-colour views; orthographic orbit/pan/zoom and fit/front/top controls; bounding box/axis overlays; and nearest-face inspection showing original area, normal and object identity. It reuses existing STL/OBJ import, mesh diagnostics and non-overwriting OBJ export. Units are explicit, source bytes are not edited, and GPU normalization is confined to a display copy.

Loading, inspection and display-buffer preparation run in a single background worker. Cancellation is checked between stages and again when accepting results, retaining the previous model on failures or cancellation. Export also runs off the UI thread. The initial display limit is 250,000 triangles; performance qualification and full desktop accessibility/interaction automation are still pending.

Local evidence includes camera/picking/fit/unit/source-preservation/cancellation tests and native macOS GPU screenshots. CI now configures Linux display dependencies and an Xvfb/software-Vulkan screenshot smoke test, in addition to all-platform compilation and unit tests. Hosted CI results are not claimed. See [desktop usage, verification and limits](DESKTOP_VIEWER.md).

**Phase 1 is not complete:** broader fuzzing, large-model tests and desktop/platform qualification remain. The three mandatory bodies now have local import/render/roundtrip evidence (fifth slice below). Face inspection is groundwork for Phase 2; it does not assign or persist region permissions.

## Fourth slice: bounded Core 3MF geometry import

The shared importer, CLI and native viewer now accept a documented [Core 3MF geometry subset](3MF_IMPORT.md). Package relationships/content types select a single model; embedded units, mesh resources, component instances and build transforms produce an indexed millimetre mesh. Reflections preserve winding. Source packages survive project save/reopen unchanged, and reopened embedded units must match the manifest.

ZIP byte/entry budgets, canonical paths, CRC/local-header checks, XML node/depth/DTD restrictions and separate resource/instance-expansion budgets reject malformed or excessive inputs. Unsupported extensions, cross-file model references, material/property data and process settings fail explicitly. This advances IMP-001, ST01-U01/U06/U08 and the Phase 1 supported-3MF-subset task; it does not claim arbitrary slicer-project compatibility or complete archive fuzzing.

The original cube has a deterministic 3MF fixture and checked provenance/hash. Tests cover all six embedded units, transforms/reflections, multiple instances, unsupported constructs, package/XML abuse, exact project roundtrips, desktop loading and the CLI inspect/import/open/optimize flow. Local validation passed 63 workspace tests, Clippy with warnings denied, formatting, and a native macOS 3MF screenshot. CI includes 3MF CLI inspection and a native 3MF screenshot configuration; hosted results are not claimed.

## Fifth slice: exact real-model fixtures and local qualification harness

BM-01/BM-02/BM-03 originals are now cached locally with SHA-256/byte-length pins, creator/source-page attribution, observed licence links and measured geometry summaries. The user's remote-holder/bracket downloads match those exact hashes. Both the cache and `sample-files` are excluded from Git; third-party model bytes and renders are not bundled.

An opt-in Rust integration test verifies import diagnostics, OBJ export/reimport, project reopening and untouched sources for all three. A reproducible Python harness performs one warmup plus five measured CLI invocations and captures each native display mode. The local run passed all three sources and captured 12 screenshots; the three solid+edges views were visually reviewed. The bracket's 193.4 mm dimension correctly fails the 180 mm envelope check without modifying the model. See [provenance, raw-result locations, timing limitations and remaining gates](PHASE1_BENCHMARKS.md).

## Sixth slice: desktop input regression coverage and display boundary

Nine headless interaction tests now dispatch real egui events through the same UI frame as the native application. They cover selection, orbit/pan/zoom, focus-safe keyboard controls, view modes, explicit/embedded units, asynchronous load failures, cancellation, and non-overwriting/source-preserving export. No input behavior was replaced with a separate test implementation; the native adapter delegates to the shared frame.

A generated 250,000-triangle plane exercises the actual display ceiling, finite display data, camera fit/picking and rejection at 250,001 triangles. Local validation passed 75 tests including the private-cache fixture test, Clippy and formatting, plus a fresh native macOS screenshot. See [desktop qualification scope](DESKTOP_VIEWER.md#automated-interaction-qualification). This advances Phase 1 interaction and large-model boundary checks; OS/GPU input automation, accessibility, instrumented memory/frame-time/cancellation performance, fuzzing and hosted platform evidence remain open.

## Seventh slice: toolbar panels and desktop orientation optimization

Following the user's request to make optimization visible in the desktop, Model/Structure/Optimize toolbar buttons now open and close tool panels. The Optimize panel reuses `dpo-optimize` with editable envelope/search settings, explicit whole-part rotation permission, a background worker, progress/cancellation, candidate metric/rejection lists, transformed-mesh previews, return-to-original and selected-candidate OBJ/report export. Structure provides object/mesh inspection, not FEA or region editing.

The engine now supports a cooperative progress/cancellation callback while its existing CLI `search` API and deterministic report output remain unchanged. Failed/cancelled searches keep prior results; source replacement clears stale results. Exports verify source/candidate geometry hashes and refuse existing destinations. The desktop creates a fully locked in-memory project snapshot and preserves the original imported mesh.

Local evidence: 84 workspace tests including the optional real-model test, Clippy with warnings denied, formatting, full headless UI search/preview/export tests, and a native Optimize-panel screenshot. No full Phase 2/3/6 gate is claimed: editable regional structure, local geometry redesign, actual slicing and strength analysis remain pending. See [desktop workflow](DESKTOP_VIEWER.md#toolbar-and-orientation-workflow).

## Eighth slice: ordered workflow and section preview

The user requested a beginning-to-end layout, with printer parameter optimization near the end and export last. The desktop now follows Model → Optimization → Structural Analysis → Section Analysis → Printer Parameters → Export, using numbered toolbar stages and Back/Next navigation. Both export actions moved to stage 6. This durable layout requirement is recorded in [WORKFLOW.md](WORKFLOW.md); it does not waive roadmap gates.

Section Analysis computes read-only X/Y/Z triangle-plane intersections on a background worker and plots them at equal scale with position, extents and explicit coplanar/contour limitations. It follows the displayed original or candidate and invalidates stale results. Structural Analysis retains object/topology inspection with an explicit pending stress-solver label. Printer Parameters shares the build envelope with orientation screening and clearly marks actual printer/material/process optimization as pending. Candidate export is blocked after settings change until screening is rerun and a candidate selected.

Local validation passed all 89 workspace tests including the opt-in real-source test, Clippy with warnings denied, formatting and diff checks. A native macOS Section-panel screenshot verified the ordered toolbar and stage navigation (`runs/workflow-section-layout.png`, ignored local artifact). The headless tests exercise actual section-button input and results; the native screenshot verifies the panel before analysis.

## Ninth slice: bounding-box region editor and desktop project persistence

The Structural Analysis panel now edits source-frame bounding-box policies, seeded from the whole model or a picked face's bounds. It exposes the four existing modes, unique region labels, coordinates, stored boundary tolerance and conservative protected-feature names, plus bounded undo/redo and a through-model draft outline. Preflight shows the actual shared permission engine's decisions; overlap never weakens restrictions. This is not precise face painting or mesh mutation.

The desktop keeps the immutable imported bytes, opens existing schema-1 .dpo folders and saves a new project copy from Export. Shared IO APIs support snapshot saving with source hash/length checks and reopening verified bytes without rereading the source. The original CLI APIs and schema stay compatible. Applied policies feed the real orientation project snapshot; edits invalidate old results, and unapplied drafts block screening/saving/candidate export. Unsaved-change handling protects edits during replacement and window close. Failed loads/saves retain data.

Tests cover actual UI policy editing, undo/redo, face-box creation, saving/reopening a slicer-only policy with identical source bytes, immutable source geometry, overwrite refusal, current-policy search provenance, unsaved replacement/close handling, source-file deletion after import, tampered project rejection and conflicting units. Precise surface selection, mesh edits and frozen-boundary acceptance remain open Phase 2 gates. See [usage and limits](DESKTOP_VIEWER.md#region-permissions-and-project-saveopen).

Local validation: all 97 workspace tests passed, including the opt-in real-model check; Clippy with warnings denied, formatting and diff checks passed. A native macOS screenshot verified the region controls and draft outline (`runs/region-project-layout-final.png`, ignored local artifact). The final panel grouping also passed the 40 desktop tests and Clippy. These checks do not close the full Phase 2 acceptance gate.

## Tenth slice: transient face, surface-patch and connected-shell selection

Structural Analysis now provides Single face / Surface patch / Connected shell tools, replace/add/remove operations, Shift/Alt modifier clicks, selected-face count/area and independent selection undo/redo. An import-worker adjacency index only joins nondegenerate faces across manifold edges within the same object. Surface patches compare normals to the seed, avoiding cumulative angular drift. The GPU surface shader highlights a bounded selected-face mask without rebuilding mesh geometry.

Add selection box turns a transient face set into a conservative fully locked source-frame region. Box policies continue through the existing save/open path and restriction precedence; exact face IDs are intentionally not persisted in schema 1. Source/candidate changes reset transient selections, and pending jobs prevent group mutations. Drag remains orbit rather than brush painting.

Tests cover analytic cube areas/extents, topology barriers, seed-relative angle limits, add/remove/history, actual UI selection and modifier clicks, drag separation, source-preserving box save/reopen and result invalidation. The generated 250,000-triangle boundary test now builds topology and selects the complete connected plane. Exact surface masks, painting, remeshing correspondence and post-edit validation remain open Phase 2 work. See [selection behavior](DESKTOP_VIEWER.md#face-selection-tools).

Local evidence: all 105 workspace tests (including the opt-in real-source test), Clippy with warnings denied, formatting and diff checks passed. The final selection-highlight routing adjustment also passed the 48 desktop tests and Clippy. A native macOS GPU shader/layout smoke screenshot (`runs/face-selection-layout.png`, ignored) rendered successfully with no active face set; selected-mask behavior is covered by CPU/UI tests, not per-pixel GPU assertions.

## Eleventh slice: visible-face brush strokes

Face brush extends the original-model selection tools with left-drag painting of the nearest visible triangle under each pointer sample. Replace/Add/Remove and Shift/Alt overrides are captured at stroke start; each complete stroke creates one undo entry. Escape, focus loss or unavailable brush context restores the original snapshot, including redo history. Empty strokes leave selection unchanged. Right-drag orbits and middle-drag pans in brush mode; the other tools keep their existing camera gestures.

The brush shares the immutable source, selected-face GPU mask and conservative Add selection box pipeline. It is a sampled point brush, with no disk radius, swept-path interpolation, hidden-face painting or persistent exact surface mask. Region/selection mutations and camera movement are disabled during an unfinished stroke. Tests dispatch actual pointer/key/focus events to verify visible-front selection, camera separation, one-step undo, cancel, outside release, fast press/release, outside-start rejection and source preservation.

Local validation: all 109 workspace tests, including the opt-in real-model check, passed; Clippy with warnings denied, formatting and diff checks passed. The brush interaction evidence uses the real egui event path with controlled pointer/key/focus input; OS-level brush automation and instrumented brush performance remain unqualified.

## Twelfth slice: Rust conventions and bounded file sizes

The root [AGENTS.md](../AGENTS.md) records the requested Google Rust style guidance,
Rust engineering practices, six-stage workflow, source-preservation constraints,
and an 800-physical-line limit for maintained text files. Cargo's generated lockfile
is exempt; binary assets and ignored local artifacts are outside the text check.

Desktop viewport input/rendering and model inspection now have dedicated modules.
The shared headless input harness and viewer, workflow, region, and selection test
suites are separated by responsibility. Panel dependencies use explicit imports.
The two oversized planning specifications continue in linked second parts with
their section numbering and contents preserved. This is an organization and
verification change; it does not add solver, slicer, or geometry capabilities.

`scripts/check_file_lengths.py` checks both tracked and non-ignored untracked text
files. CI runs it and its temporary-repository tests alongside the Rust checks.

Local validation: all 109 Rust tests (including the opt-in real-source test), five
file-policy tests, the repository size audit, Clippy with warnings denied, rustfmt,
and whitespace checks passed. Hosted CI has not been run for this change.

## Thirteenth slice: indexed picking and large-model work measurements

Viewport inspection and brush samples now traverse an immutable median-split
bounding-volume hierarchy instead of testing every triangle. It is constructed
on the existing scene-preparation worker, preserving source ordering, face IDs,
nearest two-sided hits, and deterministic ties. Scene preparation observes load
cancellation between batches and tree nodes and only publishes complete results.

New differential tests compare indexed and linear picking across varied triangle
clouds, shared boundaries, duplicate and degenerate faces, parallel/invalid rays,
camera projections, and the full 250,000-triangle grid. On the grid's 64-ray sample,
the indexed path tested at most 24 triangles per ray, with matching face IDs;
off-model rays performed no triangle tests. Worst-case overlapping bounds may
still require testing every triangle. This closes a focused picking-work check,
not the full Phase 1 performance or cancellation-latency gate.

All 116 Rust tests, five file-policy tests, Clippy, rustfmt, the file-length audit,
and whitespace checks passed locally. The native macOS scene was rendered and
visually checked in `runs/picking-index-smoke.png`. See [picking measurement details
and reproducible commands](DESKTOP_VIEWER.md#indexed-face-picking).

## Fourteenth slice: interpolated brush paths with bounded work

The stage 3 point brush now samples each pointer-event segment at intervals of at
most four logical pixels, including multiple bends delivered in a single frame.
The spatial index chooses only the nearest visible triangle at each sample. Hit
faces are deduplicated and applied as one batch per frame, keeping Replace/Add/
Remove semantics consistent across deferred work and recording one undo entry
only when the complete stroke finishes.

Processing stops after 32 picks or a cooperative four-millisecond query budget;
remaining samples request another frame. This does not preempt an individual
query or the selection-summary update and does not guarantee frame latency.
Release marks the path for completion; Escape, focus loss, viewport resizing and
context changes restore the previous snapshot even while samples are pending.
Outside excursions break continuity. Exceeding 4,096 queued samples cancels and
reports an error rather than accepting a truncated path. Camera controls remain
frozen until completion/cancellation, preserving the projection used by the queue.

Generated front/hidden grids exercise intermediate coverage, same-frame bends,
occlusion, modifier capture, outside/re-entry, one-step undo/redo, cancellation,
camera freezing and overflow rollback through real egui events. Pure sampling and
selection-batch tests cover spacing, bounds and atomic validation. The brush still
has no area radius and can miss sub-spacing features; exact masks are not persisted.

Local validation: all 127 Rust tests, including the real-source fixture test,
five file-policy tests, Clippy with warnings denied, rustfmt, the 800-line audit
and whitespace checks passed. The native Structural Analysis workspace rendered
successfully and was visually checked in `runs/interpolated-brush-smoke.png`.
Brush interaction evidence comes from egui event tests, not OS-level input
automation or a sustained frame-rate qualification.

## Fifteenth slice: adjustable sampled area brush

Structural Analysis → Face selection tools → Face brush now exposes Point/Area
presets and a 0–32 logical-pixel radius slider. Area starts at radius 16 and the
viewport cursor shows the configured radius. Each interpolated path position
produces a center ray plus four-pixel grid samples inside its disk. Repeated grid
sites are skipped for the duration of the stroke; source geometry and the camera
remain fixed. Only nearest visible faces are selected, and existing Replace/Add/
Remove, one-step undo, cancellation and conservative box conversion still apply.

Disk sites are generated lazily. A frame processes at most 32 ray queries and 512
sample attempts under the existing cooperative four-millisecond budget. Pending
path centers remain capped at 4,096; visited disk sites are capped at 65,536 per
stroke. Exceeding a limit rolls the whole stroke back. These bounds do not promise
a fixed frame time, because individual queries and selection-summary updates are
not preemptible. Radius changes are disabled until completion or cancellation.

Tests cover the presets, cursor radius, adjacent visible cells, both sides of a
drag path, occlusion, removal/undo, empty clicks, cancellation and locked controls.
Sampler tests check minimum/maximum radii, clipping, duplicate suppression and
coverage limits. This is sampled whole-face selection: small faces may fall
between samples and large selected triangles can extend beyond the brush circle.
Precise area clipping and persistent face masks remain future work.

Local validation: all 135 Rust tests (including real-source fixtures), five
file-policy tests, Clippy with warnings denied, rustfmt, the 800-line audit and
whitespace checks passed. The native Structural Analysis workspace rendered and
was visually checked in `runs/area-brush-smoke.png`. Active area selection and
cursor geometry are verified by headless egui tests; no OS-level brush automation
or sustained frame-rate qualification is claimed.

## Sixteenth slice: persistent named source face sets

Structural Analysis → Saved face sets now stores the current exact selection under
an explicit name. Recall restores its source triangle IDs and supports transient
selection undo. Store/remove have separate undo/redo history, invalidate outdated
orientation reports, and participate in unsaved-project replacement/close prompts.
Export → Save project copy persists the sets alongside region policies and the
original source bytes. Reopening leaves the active selection empty until recalled.

Schema 2 binds each set to the ordered indexed source geometry hash and triangle
count. Load/save reject stale bindings, malformed IDs and duplicate names. Limits
are 16 sets, 250,000 total references and the existing four-MiB manifest cap.
History is bounded to 32 snapshots / eight MiB per stack. Existing schema-1 projects
migrate only in memory; the old directory is untouched and saving creates a new
schema-2 copy. See [project format and compatibility](PROJECT_FORMAT.md).

These are selection annotations: region permissions and optimizer geometry/proxy
metrics remain unchanged. Face-based permission enforcement, remeshing
correspondence and post-edit validation remain pending. Source selection controls
are disabled during jobs, unfinished brush strokes and candidate previews.

Regression coverage includes geometry hash compatibility, stale/reordered sources,
strict schema migration, save/reopen/recall through desktop controls, history,
dirty-state protection and optimizer provenance invalidation.

Local validation: all 148 Rust tests (including real-source fixtures), five
file-policy tests, Clippy with warnings denied, rustfmt, the 800-line audit and
whitespace checks passed. The native Structural Analysis workspace rendered and
was visually checked in `runs/saved-face-sets-smoke.png`. Store/save/reopen/recall
interaction coverage uses headless egui events; no OS-level input automation or
sustained frame-rate qualification is claimed.

## Seventeenth slice: live section cutaway and model comparison

Section Analysis now clips displayed triangles on the GPU as the X/Y/Z plane and
relative position change. Flip-side, plane visibility, center and Live section
controls operate without an Analyze button. Cut edges are highlighted. The source,
project and export geometry remain whole; the preview does not generate solid caps.
An automatically refreshed 2D intersection plot uses one separate worker with
coalesced requests, cancellation checkpoints and stale-result rejection. Plot
bounds are prepared on the worker and dense 2D plots sample at most 4,096 segments.

Show original retains the selected candidate and its prepared scene. Show optimized
restores that scene without a new preview job. Camera and section controls stay
fixed, and the selected candidate remains available for export. Comparison uses
each centered model's relative bounds and displayed axes; it is not a registered
material-removal map. Changed settings block stale candidate restoration; source
replacement or a new successful search clears the cached candidate. Face picking
is disabled in Section Analysis to avoid selecting surfaces hidden by the cut.

Tests cover actual live controls, source immutability, background refresh,
original/candidate round trips, camera preservation, stale settings and replacement,
GPU plane/MM intersection agreement and completed-worker races. Section area,
wall thickness, solid caps and stress remain unimplemented.

Local validation: all 153 Rust tests (including real-source fixtures), five
file-policy tests, Clippy with warnings denied, rustfmt, the 800-line audit and
whitespace checks passed. The native GPU cutaway and section panel rendered on
macOS and were visually checked in `runs/live-section-preview.png`. Interaction
evidence uses headless egui events; no sustained frame-rate qualification is claimed.

## Eighteenth slice: bounded hatched section fills

Section Analysis now offers **Fill cut surface**, enabled by default. Closed
section profiles produce separate depth-tested, two-sided GPU cap triangles with
a hatch pattern. The same cap works for either cut side. Turning fill off retains
the computed section; moving the plane or changing displayed models clears stale
caps until the current worker result arrives. Source bytes, project permissions,
original geometry and candidate exports remain unchanged.

The worker snaps connectivity to a 1e-7 mm grid, requires closed degree-two
boundaries and rejects duplicates, collapsed edges, crossings, ambiguous touches
and overlaps. A bounded slab decomposition fills concavity and disconnected
islands with even/odd nesting so holes stay open. This is a display convention,
not a validated solid nesting/union kernel. Coplanar cuts and invalid or over-budget
profiles retain the unfilled cutaway with a reason shown in the panel. Limits are
1,024 segments, 32,768 cap triangles and two million validation/traversal steps;
cancellation is checked in bounded batches. No new dependency was introduced.

Tests cover concavity, holes/nested islands, disconnected regions, invalid
profiles, work/size limits, cancellation, all-axis cube planes and end-to-end
hollow-model intersections. UI tests exercise fill toggling, flipping and candidate
comparison without changing geometry. Solid repair, section measurements and
stress calculations remain separate pending work.

Local validation: all 159 Rust tests (including real-source fixtures), five
file-policy tests, Clippy with warnings denied, rustfmt, the 800-line audit and
whitespace checks passed. Native macOS renders were visually checked in
`runs/section-fill-smoke.png` and `runs/section-hole-fill-smoke.png`, including
preservation of a synthetic hollow model's bore. UI interaction evidence uses
headless egui events; no sustained frame-rate or general solid-kernel qualification
is claimed.

## Nineteenth slice: approximate section profile measurements

Section Analysis now reports approximate filled area (mm²), total boundary length
(mm) and the area-weighted centroid in the displayed mesh's plane axes. Metrics
are calculated from validated snapped profiles on the section worker in f64 mm,
before GPU normalization. Boundary length includes outer, hole and island contours
once each; area and centroid follow the same even/odd interior as the display fill.
Moments use a local origin to reduce numerical cancellation at large offsets.

Measurements remain available when Fill cut surface is off or the cut side flips.
Changing the plane or displayed model replaces all results together; invalid,
empty, coplanar or over-budget profiles do not report stale or guessed-zero values.
The 2D intersection plot is collapsible and shows a centroid cross when expanded.
A centroid may lie in a hole or between islands. The geometry and project remain
unchanged, and metrics are not persisted or added to optimizer/candidate reports.

Tests cover analytic cube and hollow-tube values, concavity, offset holes,
disconnected islands, scaled/translated triangles, degenerate input, cancellation,
fill/axis/model controls and invalid-profile clearing. These approximate geometric
measurements do not qualify solid nesting, manufacturing tolerance, wall thickness,
stress or printed strength.

Local validation: all 163 Rust tests (including real-source fixtures), five
file-policy tests, Clippy with warnings denied, rustfmt, the 800-line audit and
whitespace checks passed. The native section panel and measurement readouts were
visually checked in `runs/section-measurements-smoke.png`. Centroid-plot expansion
and control interactions use headless egui tests; no manufacturing accuracy or
sustained frame-rate qualification is claimed.

## Twentieth slice: independent Section Analysis panel

Per the updated user workflow, numbered stages are now Model → Optimization →
Structural Analysis → Printer Parameters → Export. The unnumbered Section analysis
button opens a resizable right-hand panel alongside any stage. Back/Next, stage
selection and collapsing the workflow panel preserve the section tool. Closing it
restores the uncut viewport and clears pending/results data without changing the
active stage; section control settings remain available on reopening. The agent
rules, workflow guide and roadmap now record this revised requirement.

Live cutaways, filled profiles, measurements and Original/Optimized comparison
continue to use the displayed mesh. Viewport picking and brush painting pause
while clipping is active; opening live sections cancels an unfinished brush, and
turning off Live section restores picking without closing its controls. Exports
still use whole geometry. Background work and stale-result rejection are retained.

CLI startup supports `--section` with any workflow `--panel`; legacy
`--panel section` opens Model plus the independent tool. Interaction tests cover
all five stages, independent open/close, retained settings, small-window layouts,
empty-model behavior, whole-source export and brush cancellation/resumption.

Local validation: all 168 Rust tests (including real-source fixtures), five
file-policy tests, Clippy with warnings denied, rustfmt, the 800-line audit and
whitespace checks passed. Native rendering of Optimization alongside the section
tool was visually checked in `runs/independent-section-panel-smoke.png`. Other
stage combinations and minimum-window interactions have headless egui coverage;
this does not qualify other operating systems or sustained rendering performance.

## Twenty-first slice: bounded region union coverage and selection preflight

Shared region preflight now accepts an operation whose complete source-frame
bounding box is covered by multiple permitted boxes. Restrictions are evaluated
first: locked overlaps, exterior freezes, slicer-only policies and protected
features keep their existing precedence, including boundary-only contact.
Coverage uses closed box subtraction without epsilon or tolerance expansion;
planes, lines and points retain their explicit dimensions. Canonical ordering,
1,024 input boxes, 4,096 residual fragments and 65,536 subtraction steps bound the
union check. Budget exhaustion denies permission with a distinct reason.

Structural Analysis now provides **Applied policy preflight for selection**.
It checks the selected source faces' complete bounding box against applied
policies, not a draft, and does not create or change permissions. The existing
box preflight shares the same presentation. Source bytes, geometry, project
schemas, named face annotations and independent Section Analysis are unchanged.

Tests cover adjacent/overlapping/tiled boxes, tiny gaps, lower-dimensional bounds,
restrictive policies and protected features, invalid input, work/fragment limits,
order independence and 256 deterministic arrangements against an independent
cell/boundary oracle. A headless UI test verifies union permission, gap denial,
unapplied draft isolation and source preservation. See [contracts and limits](REGION_COVERAGE.md).
This advances box-coverage qualification in Phase 2; exact face permissions,
remeshing correspondence and post-edit frozen-boundary verification remain pending.

Local validation: all 176 Rust tests (including real-source fixtures), five
file-policy tests, Clippy with warnings denied, rustfmt, the 800-line audit and
whitespace checks passed. The native Structural Analysis workspace was visually
checked in `runs/region-union-smoke.png`; the expanded selection permission
readout is covered by headless egui interactions. No OS-level selection automation
or sustained performance qualification is claimed.

## Twenty-second slice: selection clearance regions

Structural Analysis → Region permissions → **Selection clearance** now creates a
fully locked spatial box around the current source-face selection. X/Y/Z margins
are entered in millimetres, extend both sides of each axis, and show the resulting
box size before creation. New `clearance-N` boxes use the existing region editor,
orange outline, bounded undo/redo, dirty-state protection and project save/open.
Creating a clearance invalidates outdated orientation reports. An active section
panel stays open; creation uses the retained source selection and source frame.

The shared `dpo_regions::clearance_bounds` helper validates inputs and resulting
coordinates. Positive margins round outward; zero preserves the corresponding
bounds exactly. Invalid/negative/non-finite margins and oversized expansions fail
without clamping. Drafts, jobs, unfinished strokes and candidate previews block
creation through the normal editing guards; the editor also checks draft state
and the existing 128-region limit before committing a new box.

The saved region is independent of subsequent selections and remains locked for
both geometry and local process operations. It does not attach permissions to
named face annotations, recognize holes, offset exact surfaces or prove physical
clearances. Source bytes, geometry and schema-1/schema-2 compatibility are retained.
Only the resulting box policy is saved; transient margin values are not project
parameters. See [clearance contracts](REGION_COVERAGE.md#selection-clearance-boxes).

Tests cover planar/point bounds, per-axis and sub-ULP margins, invalid coordinates,
atomic failures, region limits, undo/redo, project roundtrip, source preservation,
UI guards, screening invalidation and Section Analysis at minimum window size.

Local validation: all 184 Rust tests (including real-source fixtures), five
file-policy tests, Clippy with warnings denied, rustfmt, the 800-line audit and
whitespace checks passed. The native Structural Analysis workspace and new
clearance entry were visually checked in `runs/selection-clearance-smoke.png`.
Expanded controls and creation/persistence use headless egui interaction tests;
no OS-level selection automation or physical clearance qualification is claimed.

## Twenty-third slice: versioned printer constraint profiles

Phase 3 groundwork now defines a strict schema-1 `PrinterProfile`, independent of
project schema 2. Required name/revision, rectangular envelope, single nozzle and
layer-height range have explicit millimetre units and consistency limits. Shared
IO validates bounded regular-file/byte inputs, rejects unknown fields/versions and
retains immutable exact bytes with SHA-256 provenance. The included example is
original synthetic test data, not a supported manufacturer preset.

Printer Parameters now loads profiles on the existing job worker, shows values and
provenance, and offers **Use profile envelope**. Loading alone does not apply it.
Changed envelope settings use the existing stale-candidate export guard; manual
overrides are labeled. Unloading retains manual dimensions, and failed/cancelled
loads retain the previous profile. Controls work before model import and alongside
Section Analysis. Nozzle/layer values are informational; only the envelope enters
orientation screening. Profile state is session-only, not saved in projects or
candidate reports; reports still capture the actual screened envelope.

The CLI `inspect-printer-profile` command uses the same validation/IO contracts and
reports input identity, explicitly false manufacturer verification and null slicer
metrics. Tests cover malformed/unknown/missing/duplicate fields, versions, bounds,
byte limits, source snapshots, CLI identity, UI application, stale export blocking,
failed/cancelled loads, source preservation and small-window independent panels.
See [printer profile format and limits](PRINTER_PROFILES.md).

This advances the initial profile contract only. Qualified Bambu presets,
material/process profiles, adapter capabilities and controlled OrcaSlicer execution
remain pending, along with real material/time metrics. No phase exit gate closes.

Local validation: all 192 Rust tests (including real-source fixtures), five
file-policy tests, Clippy with warnings denied, rustfmt, the 800-line audit and
whitespace checks passed. The native printer panel and load controls were visually
checked in `runs/printer-profile-smoke.png`; loaded-profile values and application
flows have headless egui coverage. No manufacturer compatibility, actual slicing
or OS-level profile-input automation is claimed.

## Twenty-fourth slice: manual parameter transfer and bounded process trials

Following the user's instruction not to run Bambu Studio or Creality Print, the
active Phase 3 route now prepares manual parameter lists. Printer Parameters has
A1 mini/Bambu Studio and Ender-3 V3 Plus/Creality Print target buttons, PLA/PETG and
custom filament names, configurable nozzle/layer limits and baseline process
fields. Target selection also updates the shared orientation envelope. Example
baseline values require explicit review/confirmation before generation.

The shared engine generates baseline, lower-infill, coarser-layer and combined
records only when distinct and permitted. It validates the request and source
face bindings, checks whole-model process permissions, and keeps geometry, wall
counts, top/bottom counts, infill pattern and support choice unchanged between
trials. Locked overlaps or uncovered space leave only the baseline. No estimates,
ranking, stress results or geometry redesign are claimed. Full source bounds and
identity are recorded; this is not an orientation-candidate transfer sheet.

Generation runs off the UI thread with cancelled-result rejection. Source/request/
policy changes block stale copy/export. Export provides clipboard text and a new
folder containing parameters.txt and parameters.json, with baseline comparisons,
source/policy provenance and null slicer/structural metrics. Existing destinations
are refused. Lists are session-only, not project-schema changes. The prior optional
printer-constraint JSON loader remains in a collapsible section.

Tests cover deterministic proposals, permission denial, unchanged source/settings,
invalid inputs, stale face sets, custom materials, copy/export/non-overwrite,
stale-plan guards, cancellation and minimum-window use alongside Section Analysis.
See [manual workflow and qualification limits](MANUAL_PARAMETERS.md).

An initial installed-Bambu CLI availability investigation preceded the user's
manual-only instruction; no successful slicing result was obtained or integrated.
There is no production external-process invocation in this slice. Future automatic
slicing requires a new explicit request; manual entry and user-run verification
are the current delivery path.

Local validation: all 200 Rust tests (including real-source fixtures), five
file-policy tests, Clippy with warnings denied, rustfmt, the 800-line audit and
whitespace checks passed. The Dhorix manual parameter panel was visually checked
in `runs/manual-parameters-smoke.png`; generation, clipboard and exports use
headless egui interaction tests. No external slicer or physical qualification is
claimed by this feature.

## Twenty-fifth slice: user-reported slicer estimates and comparisons

The manual parameter workflow now records baseline/trial total filament, duration,
optional support filament, slicer version, comparison setup ID and a user-provided
source reference. A confirmation binds each record to its model/trial/setup.
Signed material/time differences require matching versions and setup IDs; zero
baselines have no percentage, and missing support stays unavailable. Values are
explicitly user-reported estimates, not application-verified slicing or physical
measurements. No external slicer is invoked and no best trial is selected.

Records remain attached to the exact generated plan. Stale settings/source/policies
block reuse and require restoring the original inputs or explicitly clearing
records. Identical regeneration preserves them. Closing/replacing a model warns
about unexported records. Parameter text/JSON exports include all observations and
comparisons, with explicit evidence classification; project saves do not persist
these records. Report import and verified benchmark repeatability remain pending.
See [recording workflow and limits](MANUAL_PARAMETERS.md#record-and-compare-your-slicer-estimates).

Local validation passed 208 Rust tests including the opt-in real-source fixture
suite (207 passed plus one ignored in the standard run), five Python file-policy
tests, Clippy with warnings denied, rustfmt, the 800-line audit and whitespace
checks. New tests cover arithmetic/tradeoffs, missing/zero data, provenance limits,
setup mismatches, recording confirmation, export evidence, stale-plan protection,
identical regeneration, unsaved-close warnings and minimum-size coexistence with
Section Analysis. The native Printer Parameters entry layout was visually checked
in `runs/reported-slicer-results-smoke.png`; populated result controls were exercised
through headless egui tests, not native OS automation. No external slicer or physical
print qualification was run.

## Twenty-sixth slice: compact configuration dropdowns

Printer Parameters now uses labeled dropdowns for printer, material, infill pattern
and parameter trial. The printer shows its associated slicer; choosing a different
printer still updates the screening envelope and worksheet nozzle/layer defaults.
Material offers PLA, PETG and Custom material. Custom names have a dedicated field
and survive switching to a standard material and back. Opening/dismissing a menu
does not reset values. Changes still invalidate confirmation and stale reports.
Workflow navigation, viewport actions, numeric fields and on/off controls retain
their direct interaction. Updated guidance records this UX convention for future work.

Validation passed 210 Rust tests including real-model fixtures (209 plus one
ignored in the standard run), five Python tests, Clippy with warnings denied,
rustfmt, file-length and whitespace checks. Headless UI tests cover choosing the
printer/material/infill/trial, retaining custom names, invalidating confirmed
plans, dismissing menus without changes and use beside Section Analysis at
850 × 600. The native entry layout was visually reviewed in
`runs/dropdown-printer-smoke.png`; open-menu behavior was checked headlessly.
No external slicer was launched.

## Twenty-seventh slice: ordered optimization stack and bottom history

The Optimization panel now appends orientation objectives (lowest height, least
geometric overhang, largest bed contact) to a bounded 16-step recipe. Each step
consumes the preceding state. A bottom timeline previews prefixes without
truncation and removes operations with replay of remaining descendants. Failed,
cancelled or stale workers retain the previous complete history. Source geometry,
source-frame policies and named selections remain unchanged. Shape-changing
methods remain pending; later objectives may undo earlier gains.

The history stays available across workflow stages and beside Section Analysis.
Original/optimized toggles support history states. Export saves the final stack
geometry and complete recipe/report to a new folder after replay verification,
even if a prefix is displayed. Unexported history changes participate in close/
replace warnings. History is session-only: project schema changes, history reopen,
step parameter editing and reordering are not part of this slice. See
[controls, freshness and evidence limits](OPTIMIZATION_HISTORY.md).

Local checks passed 218 Rust tests including cached real-model fixtures (217 plus
one ignored in the standard run), five Python tests, Clippy with warnings denied,
rustfmt, the 800-line audit and whitespace checks. Engine tests cover sequential
replay, known objective values, preservation of source annotations and volume,
repeatability, deletion, repetition, rotation permission, cancellation, limits and
failed steps. Three headless UI tests cover append/prefix/remove/export behavior,
unsaved-change guards, stale/cancelled jobs and 850 × 600 use beside Section
Analysis. Existing interaction tests also pass with the bottom panel; scroll input
now targets the panel relative to window height. The native empty-history layout
was visually reviewed in `runs/optimization-history-smoke.png`; populated timeline
behavior was checked headlessly. No external slicer or physical validation ran.

## Twenty-eighth slice: reopen verified optimization histories

Exported `stack.json` histories can now be reviewed and restored against the
matching original model/project. Bounded regular-file loading and replay run off
the UI thread with cancellation and stale-result rejection. The engine checks
schema/algorithm versions, exact source/project identity, every recorded step and
final geometry. Imported placements are never executed directly: recorded methods
are rerun and their results compared. Source policies and annotations are retained.

The review leaves current work untouched and shows the captured file identity,
methods, envelope and rotation permission. Explicit restore applies the recorded
last-step settings and timeline; unexported history requires replacement consent
bound to the current recipe. Restored steps remain editable through append/remove
and mark saved until changed. Separate stack export remains required; schema-1/2
project formats are unchanged. Artifact OBJ files are not read or verified.

A fractional-value regression exposed JSON parse precision drift. The existing
serde_json dependency now enables `float_roundtrip`, preserving numeric identities
through saved history. No dependency version or external slicer was changed.
See [reopening instructions and limitations](OPTIMIZATION_HISTORY.md#reopen-saved-history).

Local checks passed 226 Rust tests including cached real-model fixtures (225 plus
one ignored in the standard run), five Python tests, Clippy with warnings denied,
rustfmt, the 800-line audit and whitespace checks. New engine tests exercise
round-trip restoration, fractional precision, version/source/policy mismatch,
modified recipe/placement/metrics, limits and cancellation. Desktop tests cover a
new-session restore, unchanged source/files, subsequent edits, review-before-apply,
replacement consent invalidation, failed/cancelled/stale review jobs, regular-file
limits and 850 × 600 operation beside Section Analysis. Native entry layout was
visually checked in `runs/history-restore-smoke.png`; populated review and restore
behavior was exercised headlessly. No external slicer or physical validation ran.

## Twenty-ninth slice: edit and reorder optimization steps

Timeline items now support a draft editor for method, candidate budget, overhang
angle and search seed, plus adjacent Move earlier/Move later actions. Both changes
rebuild the full recipe before committing. Failed or cancelled edits preserve the
old history and retain the draft for retry; stale drafts cannot apply. Unapplied
changes participate in close/replace warnings. Printer envelope and rotation
permission stay under the shared rebuild controls.

A successful edit/move retains the affected step's selection and previews that
prefix while keeping the complete final report for export. Prefix geometry is
reconstructed from the successfully replayed, hash-checked placements without
rerunning the search. Reordered steps retain their parameters; an incompatible
final printer constraint or a nonfitting replay leaves the original order intact.
Edited exports remain compatible with the verified history-reopen workflow.
See [editing/reordering workflow](OPTIMIZATION_HISTORY.md#edit-and-reorder-existing-steps).

Local validation passed 230 Rust tests including cached real-model fixtures
(229 plus one ignored in the standard run), five Python tests, Clippy with warnings
denied, rustfmt, the 800-line audit and whitespace checks. New headless interaction
tests cover method/search edits, descendant replay, selected-prefix hashes,
export/reopen compatibility, unchanged source/annotations, move boundaries and
selection, failed edit retry, failed reorder rollback, close warnings, cancellation,
stale drafts and 850 × 600 coexistence with Section Analysis. The native timeline
controls were visually checked in `runs/stack-edit-smoke.png`; populated editing
dialogs were exercised headlessly. No external slicer or physical qualification ran.

## Thirtieth slice: undo and redo optimization stack changes

The bottom timeline now exposes Undo stack and Redo stack for up to 32 successful
recipe changes in the current session. Add/remove, edit/reorder, constraint rebuild
and saved-history restore share the same checkpoint mechanism. Navigation replays
from immutable source geometry on a cancellable worker, restores the selected
intermediate state or source view, and restores screening settings after success.
Checkpoints retain bounded report metadata rather than old meshes or GPU scenes.

Failed, cancelled and stale navigation leaves both the live recipe and checkpoint
queues intact. Source/project identity and applied region drafts guard navigation;
stack undo never restores project policies. An open step editor blocks navigation.
New successful recipe changes clear redo; identical rebuilds, previews, review and
export do not. Returning to the latest exported/restored recipe marks it saved.
Model replacement clears the journal, and exported history does not persist it.
See [undo/redo scope](OPTIMIZATION_HISTORY.md#undo-and-redo-stack-changes).

Local validation passed 237 Rust tests including cached real-model fixtures
(236 plus one ignored in the standard run), five Python tests, Clippy with warnings
denied, rustfmt, the 800-line audit and whitespace checks. Seven new headless tests
cover recipe/selection recovery, source view, saved status, draft and project guards,
failed/cancelled/stale replay, redo branching, saved-history screening settings and
the 32-change bound. Minimum-size tests retain Section Analysis and usable viewport
space. Native empty-history controls were visually checked in
`runs/stack-undo-smoke.png`; populated navigation was exercised headlessly.
No external slicer or physical qualification ran.

## Thirty-first slice: reopen manual parameter reports

Printer Parameters now reviews exported `parameters.json` files against the loaded
original source and exact project. A bounded background loader regenerates the plan,
checks permission-derived trials and fit, validates observation fields, and recomputes
comparisons. Unsupported schemas, verified-evidence claims, changed derived values
and mismatched sources are rejected. Cancellation and stale-result guards preserve
the current worksheet. Referenced slicer files are never opened.

Review displays the target, selected settings, observations and file identity before
explicit worksheet replacement. Confirmation is bound to current inputs, selection,
records and drafts. Restore recovers the selected trial and editable result drafts,
marks imported records saved, and preserves source geometry, policies, the stack
and its shared screening envelope. Exports continue to require a new destination.
See [report reopen workflow](MANUAL_PARAMETERS.md#reopen-a-parameter-report).

Nine new core/headless tests cover fractional round trips, strict evidence and
integrity checks, source/project matching, cancellation, file bounds, replacement
consent invalidation, custom material restoration and editing/re-export. The populated
workflow is exercised at 850 × 600 with Section Analysis and a retained stack.
Progress and cancellation controls now wrap to preserve viewport space at that size.
Local validation passed 246 Rust tests including cached real-model fixtures
(245 plus one ignored in the standard run), five Python tests, Clippy with warnings
denied, rustfmt, the 800-line audit and whitespace checks. The native printer panel
and report entry point were visually checked beside Section Analysis in
`runs/manual-restore-smoke.png`; populated review/restore was exercised headlessly.
No external slicer or physical qualification ran.

## Thirty-second slice: Inspection stage with symmetry check and turntable

At the user's request the workflow gains **3 Inspection** between Optimization and
Structural Analysis (now Model → Optimization → Inspection → Structural Analysis →
Printer Parameters → Export). Section Analysis, the history timeline and roadmap
phase gates are unchanged.

`dpo_mesh::symmetry` reflects every referenced vertex and face centroid through an
X/Y/Z plane and measures the distance to the unmodified surface with a median-split
BVH, reporting max/p95/mean/RMS, per-face deviation and area within tolerance, with
typed errors, a 1,000,000-triangle bound and cancellation. The desktop runs it on a
background worker, binds results to the exact displayed mesh and plane settings,
and colours faces by deviation. The display-only turntable rotates about X/Y/Z with
speed/direction/step controls, on a black/white/custom table under a world-space
spotlight with a preset or bounded custom PNG/JPEG backdrop. Picking and overlays
follow the rotation; other stages render unrotated.

New tests cover closest-point regions, BVH-vs-linear distance, symmetric/offset/
asymmetric meshes, cancellation and invalid input, rotation/composition, layout
clearance, animation timing, finish/backdrop selection, image bounds, posed
picking, table spin, and headless UI checks for stale results, stage retention,
minimum size and reload clearing. Local validation passed 267 Rust tests including
cached real-model fixtures (266 plus one ignored in the standard run), Clippy with
warnings denied, rustfmt, the 800-line audit and whitespace checks. Native
screenshots at 0° and 40° (`runs/inspection-showroom*.png`) and the plain Model
view confirmed the shader, the table turning with the model and unchanged default
rendering; per-pixel heatmap colours were not asserted. Symmetry is a sampled geometric review aid, not certified Hausdorff,
deformation, or strength evidence.

## Thirty-third slice: display-only reference models

Inspection now places decorative reference models (for example books on a rack or
a TV beside a remote holder) in the displayed model's millimetre frame. A bounded
in-house glTF 2.0 reader (no new dependencies) handles GLB and .gltf with sidecar
or data-URI buffers, node matrices/TRS, triangle primitives, base-colour factors
and PNG/JPEG textures, converting metres +Y-up to mm +Z-up; STL/OBJ/3MF reuse the
existing importer. Required extensions, sparse accessors and paths outside the
asset folder are refused. Placement supports numbers, nudges, viewport drag,
click selection, **Drop onto model** (sampled downward casts) and duplicates that
share geometry. References follow the turntable, enlarge the showroom table and
fit, and render per material with dynamic-offset transforms. They are display- and
session-only and never reach exports, projects, analysis or optimization.

Tests cover GLB/sidecar/data-URI parsing, axis/unit/transform conversion, mirrored
winding, texture decoding, malformed/limit cases, placement inverses, bounds,
picking, dropping, budgets and headless import/drag/click/drop/export isolation.
Local validation passed 281 Rust tests with cached fixtures, Clippy with warnings
denied, rustfmt, the 800-line audit and whitespace checks. A native screenshot (`runs/inspection-reference-book.png`) showed a textured GLB
book on the table. Persistence and richer PBR maps remain future work.

## Implementation decisions

- Millimetres are the internal geometry unit; input units are always user-supplied for STL/OBJ.
- Inspection never repairs. It preserves original file bytes independently of the indexed in-memory representation.
- New projects begin fully locked. Local-edit permission preflight fails closed for uncovered space and intersects all restrictions. Explicit whole-part placement authorization affects only the print coordinate frame.
- Orientation, explicit body operations and topology reconstruction are separate paths; each keeps immutable source data and applies its own geometry/permission gates. Slicer-backed qualification remains pending.
- Projects use a strict schema-2 directory format with read-only schema-1 migration. Named face sets bind to ordered source geometry; face-based permission enforcement and ZIP packaging remain separate work.
- Mesh topology checks are a first diagnostic pass. Self-intersection and surface-distance kernels must be selected and validated before geometry optimization can be called feasible.
- All runtime behavior is local. No AI connector, slicer, manufacturer printer preset or third-party model is bundled. User-declared printer constraint JSON is supported.

## Validation

The first slice is checked locally on macOS Apple Silicon using Rust 1.94.0. Formatting, Clippy with warnings denied, workspace tests and a command-line cube smoke test are the local gates. GitHub CI (`.github/workflows/ci.yml`) runs only the repository file-length and script tests since 2026-11-04; Rust checks run locally, so Linux/Windows builds are unverified.

Synthetic tests use the original 20 mm cube, L-shaped overhang ledge and generated STL/invalid variants, with checked fixture hashes/invariants. The orientation tests cover all 24 transforms, positive/negative fit cases, no-improvement behavior, reproducibility, source/mask preservation, non-overwriting export and reimported candidate geometry/hashes. BM-01 (hook), BM-02 (remote holder), and BM-03 (bracket) now have exact local source hashes, observed license records and import/render/roundtrip evidence. Original/converted files remain in ignored local folders. Slicing and physical benchmarks remain **not run**; see [Phase 1 verification](PHASE1_BENCHMARKS.md).

## Next implementation sequence

The current summary of what works and what comes next is
[status and next steps](STATUS_AND_NEXT_STEPS.md) (updated 2026-11-20); slices 34–56
are recorded in [part 2](IMPLEMENTATION_STATUS_Part_2.md). Preserve the
[six-stage workflow and independent section tool](WORKFLOW.md); unavailable
solver/slicer evidence stays explicitly pending.

T6, workspace persistence, T7 projection, weighted load cases and experimental voxel support filtering are implemented; preserve their validation gates.

1. Remaining topology T7: surface overhang qualification and faster solves.
2. Phase 7 stress/displacement maps with independent validation.
3. CLI parity (`dpo bodies`, `dpo topology`) before read-only MCP.
4. Phase 5 redesign features, then qualified slicer profiles/adapter and sliced
   benchmark evidence; Phase 1 platform/fuzz and Phase 2 face-based permissions.

Real benchmark assets, approved geometry/solver dependencies, slicer versions and manufacturing/load assumptions remain open decisions. They are not prerequisites for the implemented inspection slice.

Shared application-service/result contracts and read-only MCP remain later work over the same engine APIs; desktop/CLI feature parity should be established before exposing mutations through MCP.
