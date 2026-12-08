# Optimization stack and bottom timeline

The desktop keeps an ordered optimization recipe in **Optimization history** at
the bottom of the workspace. The timeline stays available across all five workflow
stages and alongside the independent Section Analysis panel.

## Add and inspect steps

1. Open **Optimization**, or click **Add step…** on the timeline.
2. Set the envelope, rotation permission and optional search settings. These are
   captured separately for each added step. Without whole-part rotation permission,
   the engine only checks baseline placement on the bed.
3. Choose a **Method / objective** and click **Add optimization step**. The worker
   replays the recipe from the immutable source and commits only a complete result.
4. Click a numbered timeline item to view the result through that step. Click
   **0 · Source** or **Show original** to return to the source. **Show optimized**
   restores the last displayed optimized state. Live sections follow that state.
5. Add further steps as needed. Adding always appends to the complete recipe,
   including while an earlier state is displayed; it does not discard later steps.
6. Select a timeline item and click **Remove selected step**. The selected operation
   is removed, and all remaining operations are replayed from source in order.
   A failed/cancelled rebuild retains the previous recipe, report and preview.

The current methods share the existing axis-aligned orientation screening engine:

| Method | Objective | Meaning |
|---|---|---|
| Lowest build height | Minimize geometric height | Does not estimate printing time |
| Least overhang area | Minimize down-facing area proxy | Does not estimate support filament |
| Largest bed contact | Maximize coplanar contact area | Does not certify adhesion or stability |
| Fewest support marks on part | Minimize overhang area whose vertical support columns rest on the part (all overhang faces, bridge candidates included) | Does not model tree supports, interface gaps, removal effort or slicer supports |

Each operation evaluates up to 24 orientations of the preceding state. Relative
placements are recorded so the final result can be replayed. Equal scores retain
the first candidate, with baseline first; repeating a method can therefore leave
placement unchanged. A later objective may undo an earlier improvement. The UI
shows geometric metrics for the selected step and flags unchanged placement.
There is no claim of cumulative savings, strength, better print quality or slicer
validation. Hollowing, lattices, topology optimization, remeshing and other
shape-changing algorithms are **not implemented** or exposed as working methods.

The existing **Run orientation screening** flow remains available for manually
examining individual source-orientation candidates. Selecting one of those is a
separate preview, not an implicit stack operation. The manual printer-parameter
worksheet also remains source-bound; it does not silently describe a stack state.

## Edit and reorder existing steps

Select a timeline item and choose **Edit selected step**. The dialog edits a draft
of that step's method, candidate budget (1–24), overhang angle and search seed.
**Apply step changes** rebuilds the entire recipe, including dependent steps, on a
worker. The committed history and preview change only after full success. The
edited step stays selected and its intermediate state is shown; export still saves
the final state. **Discard step edit** leaves history unchanged.

Failed or cancelled edits retain the draft for correction/retry. A changed source,
project or history prevents applying an outdated draft. Closing/replacing a model
warns about unapplied edits, even if the committed history was already exported.
Unapplied edits are not saved by project or stack export. Recorded printer envelopes
and rotation permission are read-only in the step dialog; use **Rebuild stack for
current settings** to change those shared constraints.

**Move earlier** and **Move later** swap the selected operation with its neighbor,
then replay the complete recipe. The moved step stays selected at its new position
and its parameters are preserved. Moving beyond the first/last position is disabled.
If a reordered recipe no longer fits, the previous order and preview remain intact.
Histories with differing recorded printer constraints must be rebuilt for current
settings before a move that would change the final step's envelope/permission.
Later objectives can undo earlier gains, so inspect the rebuilt sequence.

## Undo and redo stack changes

Use **Undo stack** and **Redo stack** on the bottom timeline to recover up to 32
successful changes in this session: additions, removals, edits, moves, constraint
rebuilds and restored histories. Navigation restores the recipe, selected step
(or source view), and screening settings. The source geometry and project policies
are never reverted by these buttons. Close the step editor before navigating.

Each navigation replays in the background and commits only after success. Failed,
cancelled or stale jobs leave the current stack and checkpoints intact. Source and
project identity must still match the checkpoint; apply/revert region drafts first.
A successful new recipe change clears redo. Previewing a timeline item, exporting,
reviewing a saved file or rebuilding an identical recipe does not clear redo.

Checkpoints store report metadata, not old meshes or scenes. They are session-only:
stack export saves the current recipe, not its undo journal. Replacing the model
clears the journal. Returning to the last exported/restored recipe marks it saved;
other nonempty recipes remain unexported. These controls are independent of region
and face-selection undo/redo.

## Freshness and preservation

The source mesh, source bytes, regions and named selections are unchanged. Steps
operate in print coordinates. Named face indices retain their order through rigid
transforms; only a temporary validation copy of their geometry binding is updated
for each intermediate frame. The report retains the exact original project.

Project/policy/annotation changes, unapplied region drafts, changes to the shared
printer envelope or changes to rotation permission mark history stale. Adding,
previewing and exporting stale states is blocked. Apply/revert drafts, then use
**Rebuild stack for current settings**: this updates each step's envelope and
rotation permission while preserving its objective, seed, candidate budget and
angle. Removing a step also rebuilds using the current envelope and permission.
Changing the seed, budget, angle or method for the next step does not rewrite
previous steps. A failed rebuild (for example no fitting orientation) preserves
history for inspection after restoring settings; it never commits a partial recipe.

History supports at most 16 steps and 250,000 source triangles. Replay uses one
intermediate mesh and bounded reports instead of retaining every scene. Candidate
loops cooperate with cancellation; completed-but-cancelled or stale job results
are discarded. Prefix previews do not modify the committed history.

## Save and export

**Export → Optimization stack export → Export stack + history** writes a new
folder containing `stack.obj` in millimetres and `stack.json` with the complete
recipe, relative placements, source provenance, per-step geometric metrics,
algorithm version and output hash. Export always uses the final committed state,
even while an earlier state or the source is displayed. It replays the recipe and
checks the recorded identity/output before writing. Existing folders are rejected;
failed writes can leave a partial new folder.

Saving a schema-2 project does not include history; use the separate stack export.
The exported `stack.json` can be reopened as described below, then edited or
reordered using the timeline controls. Closing/replacing
a model warns about unexported history changes. A successful stack export marks
that recipe saved. Neither ordinary candidate export nor project/manual-parameter
export marks the stack saved. Source replacement clears history after the existing
unsaved-change decision. Schema-1/2 project behavior remains unchanged.

## Reopen saved history

1. Load the matching original model or saved `.dpo` project. If the original recipe
   used edited permissions or named face sets, reopen that exact saved project;
   importing only its source mesh will not restore those annotations.
2. Open **Optimization → Reopen saved history**, enter the exported `stack.json`
   path, and click **Review saved history**.
3. Dhorix reads an immutable snapshot of that file and replays all steps against
   the loaded source in a cancellable background job. It checks the schema and
   algorithm versions, source geometry, complete project, recipe identity, every
   intermediate hash, selected placement/metrics and final geometry hash.
4. Review the step count, methods, recorded envelope and rotation permission.
   **Restore reviewed history** replaces the current stack and applies the last
   step's screening settings. Until then, history, geometry and settings are
   unchanged. If there are unexported history changes, check **Replace my
   unexported history** first. Changing the current recipe invalidates that choice.
5. The restored timeline behaves like a new stack: preview states, append methods,
   edit, reorder or remove steps and export a new copy. A restored history initially counts as saved;
   later changes count as unexported. Opening/reviewing does not rewrite any files.

The JSON must be a regular file no larger than 8 MiB and contain 1–16 steps using
supported schema/algorithm versions. Unknown recipe fields and invalid options are
rejected. JSON numbers use exact float round-tripping so fractional settings do
not drift across sessions. Different application versions may share compatible
algorithms; display warnings and results are freshly generated during replay.
Failed, cancelled or stale review jobs keep the current history. Model/project
changes after review block restoration until the matching state is restored or
reviewed again. Loading another model clears the review snapshot.

This restores a recipe, not a bundled project or authentication proof. The JSON's
artifact path is never opened; `stack.obj` is not needed for replay and its file
bytes are not verified. You must supply the original model/project separately.
Source geometry, permissions and named selections are never imported from the
report or overwritten. Replay verification does not establish print savings,
material properties or structural strength. No slicer runs.

## Validation scope

Core tests cover known cuboid objectives, chained frame hashes/placements,
annotation preservation, repeatability, removal/replay, unchanged repetitions,
rotation permission, invalid source bindings, bounded steps, cancellation and
nonfitting steps. Headless UI tests exercise timeline selection, append semantics,
removal, original/optimized toggles, Section Analysis coexistence at 850 × 600,
source preservation, final-state export, overwrite rejection, unsaved replacement
warnings and failed/cancelled/stale jobs. Step-edit tests also cover draft protection,
retry after failure, descendant replay, retained selection, adjacent move limits
and exporting/reopening the edited final recipe. Undo tests cover selection and
source-view recovery, saved status, replay failures/cancellation/staleness, project
guards, redo branching, restoring screening settings and the 32-change limit. Native screenshot scope is recorded in
[implementation status](IMPLEMENTATION_STATUS.md). No external slicer runs.
