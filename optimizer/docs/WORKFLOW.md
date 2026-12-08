# Desktop workflow

User-directed layout decisions, 2026-11-03 and 2026-11-04 (Inspection added). Preserve this order when adding tools or changing the main layout:

**Model → Optimization → Inspection → Structural Analysis → Printer Parameters → Export**

| Stage | Purpose | Current implementation |
|---|---|---|
| 1. Model | Import the source, confirm units, inspect geometry and choose the starting pose | STL/OBJ/3MF import, .dpo project reopening, mesh diagnostics, manual orientation (±90°, exact angles, lay a face on the bed, square the footprint to X/Y) and permission-checked + add / − cut bodies (box, cylinder, sphere, hollow box, tube) with 3MF export in the source unit |
| 2. Optimization | Explore geometry/orientation candidates and choose one | Shape-preserving orientation screening, free-angle orientation suggestions (applied as the Model orientation), ordered orientation-objective stack, bottom timeline and overhang map with bridge candidates and support landing (geometric support proxy, before/after via Show original/optimized); local redesign pending |
| 3. Inspection | Review the displayed original or candidate before analysis | Sampled mirror-symmetry deviation about an X/Y/Z plane with face heatmap; display-only turntable on a black/white/custom table with spotlight and preset or custom PNG/JPEG backdrop |
| 4. Structural Analysis | Inspect structure and eventually evaluate loads/strength | Face/normal-patch/connected-shell selection and visible-face drag painting, bounding-box region permissions with undo/redo, topology diagnostics, and load cases on saved face sets (fixed supports, hanging mass, force or pressure) with rigid-body reaction totals, and topology optimization with generative variants (own voxel SIMP solver, unverified estimates); load-case saving, stress maps and validation pending |
| 5. Printer Parameters | Final printer/material/process tuning after geometry and analysis | Configurable manual parameter lists/trials for Bambu Studio and Creality Print; optional constraint JSON loading |
| 6. Export | Review and save final artifacts | Selected candidate OBJ/report, original OBJ copy, .dpo project Save As and manual parameter text/JSON; no G-code or importable slicer preset |

**Section Analysis is an independent tool, not a workflow stage.** Its unnumbered
**Section analysis** toolbar button opens a resizable right-hand panel alongside
any stage. Opening or closing it does not change the active stage. Back/Next and
stage choices keep it open, including when the workflow's own panel is collapsed.
The toolbar button or **Close section panel** closes it, disables clipping and
clears pending/results data while preserving axis, position, flip/fill settings
for reopening. With both panels open on a small window, collapse the active
workflow panel when more viewport space is needed.

The command ribbon starts with a labeled **Stage** dropdown (numbered stages, with
◀/▶ beside it and **Hide stage panel** to collapse the stage panel); there is no
separate stage row. The rest of the Fusion-style ribbon shows labeled tools; selecting one opens its settings on the right,
with one tool at a time and a remembered choice per stage. The left model browser
groups the document, bodies and analysis inputs, with shortcuts to their tools.
It can be collapsed and becomes a popup below 1100 px while Section Analysis is
open. View controls sit beneath the canvas, above the full-width history timeline.
The menu bar provides quick Open/Save and the current document name. Keep Dhorix
branding and workflow labels.

Clicking the active stage hides its tools and settings; Section Analysis and
original/optimized switching remain available in the ribbon. Clicking the active
tool hides its settings. Long explanations belong in each tool's **?** help or
one-line hover notes. All stages remain accessible for review and iteration.
Navigation is not a completion or validation indicator: visiting a panel does not
establish engineering validation (Section Analysis does update its visual preview
automatically), and unavailable features must stay visibly marked as pending.
Structural diagnostics must never be described as stress/strength results.

Export actions belong only in the final Export panel. Geometry export choices explicitly identify their geometry. Project Save As preserves source bytes and applied region permissions in a new .dpo directory. A selected candidate can only be exported while its captured screening settings match current settings; changing the envelope, search settings or applied region policies requires rerunning screening and selecting a candidate. Original-copy export remains available independently.

Machine constraints may be needed earlier to screen geometry, but final **printer parameter optimization stays after structural analysis and immediately before export; section inspection is available throughout**. The editable envelope is shared between stages 2 and 5. Stage 5 can load a versioned user-declared [printer constraint profile](PRINTER_PROFILES.md) and explicitly apply its envelope; this is not a verified printer preset. Loading alone does not change settings. Profiles are session-only and nozzle/layer values are informational. Future parameter tuning must use the planned versioned printer/material/process profiles and actual slicer results, not invented time/material estimates.

**Model orientation** sets the starting pose for every later stage: the rotated
copy rests on the bed and is what Optimization screens and stacks, Inspection,
Section Analysis, overhang maps and printer fit use, and what geometry exports
write (the Export panel can still export the source pose). The source bytes,
region permissions and named face sets stay in source coordinates; region boxes
are drawn through the pose. Changing orientation clears screening results and
parameter lists and is blocked while the optimization history has steps. Project
copies store the pose in an optional `orientation.json` and reopening restores
it; pose changes count as unsaved project work, and
histories or parameter reports created from a pose reopen only with that pose.

Keep the original source immutable. Replacing the source or selecting a new displayed geometry clears obsolete section results. New successful screening clears the prior candidate selection. Failed/cancelled operations retain the last valid model/results.

This is the product workflow, not a reordering or waiver of the phased roadmap's engineering dependencies and acceptance gates. Implement each future capability in its corresponding stage, retain explicit availability labels, and update [implementation status](IMPLEMENTATION_STATUS.md) with evidence.

Region permissions are edited in stage 4 on the original source frame, with a shortcut from Optimization. Applied policy changes invalidate orientation results; unapplied drafts block screening, candidate export and project saving. Region editing is a preparation/review loop, so users may return to earlier stages. Unsaved policies/drafts require an explicit discard choice before model replacement or window closure. See [region editor usage and limits](DESKTOP_VIEWER.md#region-permissions-and-project-saveopen).

Stage 4 face sets are transient selection aids. **Add selection box** persists their enclosing box, including any extra geometry inside it; it does not create exact per-face permissions. Selection history and region-policy history stay independent.

The stage 4 Face brush offers Point and Area modes with a 0–32 logical-pixel radius. It samples visible triangles along the path and inside the area circle, grouping the completed stroke into one selection-history step. Pending samples finish in bounded batches after release; Escape, focus loss, viewport resizing or a context change cancels the unfinished stroke. Leaving the viewport breaks path continuity. Both modes select whole faces; final saved permissions remain conservative enclosing boxes.

Stage 4 **Saved face sets** stores named exact source selections for recall after
reopening a project. Save them to disk in stage 6 with **Save project copy**.
They are annotations, not permission overrides; geometry identity is checked on
save/open. Existing schema-1 projects load read-only and new copies use schema 2.

Independent live section controls clip only the viewport. **Show original** / **Show
optimized** preserves the camera, section fraction and selected export candidate.
The fraction is relative to each displayed model’s bounds; this is not a registered
geometry difference map. Source/exported meshes remain whole. A separate bounded
worker refreshes the plot and display fill, discarding superseded results.
**Fill cut surface** adds hatched caps for supported closed section profiles with
alternating solid/void nesting. Invalid or over-budget profiles remain unfilled.
Caps are display-only and never change saved/exported geometry. Valid closed
profiles also report approximate area, boundary length (including holes) and an
area-weighted centroid. Hiding the fill retains these measurements; switching
models updates them. Invalid/coplanar/over-budget profiles omit measurements.
Thickness calculations and solid-model repair remain pending.

While live clipping is active, viewport face picking and brush painting pause to
avoid selecting clipped-away surfaces. Opening it cancels unfinished brush work.
Turn off **Live section** to resume picking without closing the independent panel.
This is a display tool: exports still contain the whole original/candidate geometry.

The current user-directed Phase 3 path is [manual parameter transfer](MANUAL_PARAMETERS.md).
Do not launch external slicers without a new explicit user request. Stage 5 supports
A1 mini/Bambu Studio and Ender-3 V3 Plus/Creality Print with PLA, PETG and custom
filament names. Baseline settings require review; optional infill/layer trials honor
whole-model process permissions. Stage 5 also records user-reported slicer estimates and compares matching setups.
Stage 6 copies/exports current lists and recorded results. These remain unverified
trials and transcribed estimates, not measured optimization results.

## Inspection stage

Stage 3 reviews whichever geometry is displayed (original or optimized candidate /
history state) in that model's frame. **Check symmetry** reflects every vertex and
face centroid through the chosen X/Y/Z plane (bounding-box centre, surface centroid
or custom millimetre offset) on a cancellable background worker and reports the
sampled surface gap: maximum, 95th-percentile face, mean, RMS and area within the
user tolerance. Faces are coloured green → yellow (tolerance) → red (3×). Changing
the axis, plane or displayed geometry marks the result stale and hides the heatmap;
tolerance changes only reclassify. This is a geometric review aid, not certified
Hausdorff distance, deformation, or strength evidence.

The turntable rotates only the displayed model about X, Y or Z (vertical turntables
carry the model; X/Y tumble it above the table) with play/pause, 45° steps, speed
and direction. The showroom adds a black, white or custom-colour table, an
adjustable spotlight and a preset or custom PNG/JPEG backdrop (bounded, decoded off
the UI thread). Leaving the stage restores the unrotated view everywhere else and
keeps these settings; exports, projects and history never contain the rotation.
Section Analysis can stay open alongside Inspection.

Inspection's controls are grouped in a tool strip (Symmetry, Turntable, Showroom,
References, Render) so each tool opens its own panel instead of one long scroll. A
**File** menu provides open/import/save/export/render through an in-app browser in
every stage. Generated boxes/cylinders and a model highlight colour are display-only.

**Render six views** previews front/back/left/right/top/bottom views and saves
them together under a name prefix; Showroom/Render **Lighting** offers spotlight,
soft spread light or no extra light.

**Render image** saves the current view as a supersampled PNG with checkboxes for
the model, each reference model, the table, edges and analysis overlays, over the
backdrop, a transparent background or a solid colour. A view cube in the
viewport's top-right corner (all stages) snaps to faces, edges and corners.

**Reference models** add decorative context (books on a shelf, a TV beside a remote
holder). Import GLB/glTF (materials and PNG/JPEG base-colour textures kept; metres
+Y-up converted to mm +Z-up) or STL/OBJ/3MF, then place them by numbers, nudges,
viewport drag (Shift lifts), **Drop onto model** or **Duplicate**. They are
display-only and session-only: never exported, saved in projects, analysed,
optimized or symmetry-checked, and shown only in Inspection.

## Control selection and clarity

Use labeled dropdowns for configuration choices such as printer, material, infill
pattern and parameter trial. Keep the current selection visible and reveal custom
fields only when needed; retain custom input when switching choices. Preserve
direct toolbar access for workflow stages and frequently used viewport tools,
checkboxes for on/off settings and numeric controls for quantities. Dismissing a
menu must not change settings. Confirmations and stale-result checks still apply
after a selection changes. Keep controls usable with Section Analysis at the
minimum supported window size.

## Optimization history

Keep a bottom timeline available across all stages. The user can append repeated
methods, inspect intermediate states and remove a selected operation. Rebuild
descendants after removal and retain the previous complete state on failure or
cancellation. Source geometry stays immutable. An earlier preview does not truncate
future operations; new steps append at the end. The current stack offers three
orientation objectives, not shape-changing methods. See [history controls,
export and limits](OPTIMIZATION_HISTORY.md).

Saved `stack.json` histories can be reviewed and restored in Optimization with the
matching original model/project loaded. Review must not modify current work;
restore explicitly applies recorded screening settings and protects unexported
history from replacement. Import never replaces source permissions or annotations.

Selecting a history item enables **Edit selected step**, **Move earlier** and
**Move later**. Draft method/search edits require explicit apply or discard; edits
and moves commit only after full replay succeeds. Retain the edited/moved step's
selection and show its prefix without truncating the final recipe. Unapplied edits
participate in close/replace warnings. Shared printer limits remain controlled by
the existing rebuild action, not silently rewritten during per-step edits.

**Undo stack** / **Redo stack** recover up to 32 successful recipe changes during
this session, including edits, moves and history restoration. They replay in the
background and recover the selected state and screening settings. Source geometry
and project policies must match and remain unchanged. Checkpoints are not exported;
see [undo scope](OPTIMIZATION_HISTORY.md#undo-and-redo-stack-changes).

In **Printer Parameters → Reopen parameter report**, review an exported
`parameters.json` against the matching original source/project before replacing
worksheet inputs and recorded estimates. Recompute trials and comparisons; retain
unverified evidence labels. Restoration leaves the optimization stack and shared
screening envelope unchanged. See [report reopening](MANUAL_PARAMETERS.md#reopen-a-parameter-report).

**Topology → Use as Model geometry** sends an extracted result back to Model after
whole-extent region permission checks. Later stages use that generated base;
source bytes and annotations remain immutable. Source-face tools pause until
**Restore imported geometry**. Project copies persist generated bases, applied bodies,
load cases and topology inputs with bounded replay; solver results remain session-only.
