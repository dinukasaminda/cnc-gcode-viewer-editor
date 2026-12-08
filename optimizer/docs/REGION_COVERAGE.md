# Region permission coverage

`dpo_regions::preflight` checks an operation's complete affected axis-aligned box
in source-model millimetres. Callers must include every swept or modified location;
a centroid or the bounds of only some changed vertices is insufficient. This is
permission preflight, not proof of preserved geometry or manufacturing safety.

All region records and the affected box are validated before permission is granted.
Every intersecting restriction applies, including contact at a face, edge or point:

| Mode | Exterior geometry | Interior geometry | Process settings |
|---|---|---|---|
| Fully editable | Allowed | Allowed | Allowed |
| Exterior frozen | Blocked | Allowed | Allowed |
| Fully locked | Blocked | Blocked | Blocked |
| Slicer only | Blocked | Blocked | Allowed |

Named protected features additionally block geometry changes throughout their box.
An editable box never overrides a restrictive overlap. If no restriction blocks
the operation, permitting boxes must cover its entire extent. Adjacent or
overlapping boxes may cover it together; any uncovered gap denies permission.
Boundary tolerances are not used to expand coverage or erase gaps.

Coverage uses finite, closed boxes and direct comparisons of validated f64 values.
It performs no coordinate rounding. A subtraction peels up to six residual slabs
from a box, retaining seams conservatively. Degenerate boxes represent planes,
lines or points rather than being treated as zero-volume permission shortcuts.

A single containing permitted box is an inexpensive proof after all restrictions
have been checked. Otherwise the union check sorts intersecting boxes by their
coordinates and removes duplicate boxes, giving input-order-independent results.
The limits are 1,024 intersecting input boxes before deduplication, 4,096 retained
residual boxes and 65,536 box-subtraction steps. Two residual buffers are reused;
a subtraction can temporarily append up to six slabs before the limit is checked.
Input validation remains linear in the supplied region collection. Reaching a
union limit returns a denial stating that coverage could not be established,
even if a more expensive check might prove coverage.

In Structural Analysis, **Applied policy preflight for selection** inspects the
entire selected source-face bounding box, including space between disconnected
faces. It uses applied policies, including while a draft exists. It does not
authorize edits, change saved face sets, or persist a new region. Candidate
previews cannot edit source permissions; return to the original model first.

This work does not implement exact face-based permissions, non-box unions,
protected-feature geometry, remeshing correspondence, or post-edit distance
validation. Bodies and topology Model replacement require exterior-edit preflight; topology
replacement checks the complete union of source, previous-base and new bounds.

## Selection clearance boxes

`clearance_bounds` takes a validated source-frame box and three finite,
nonnegative margins in millimetres. It expands both minimum and maximum on each
axis. Positive margins round the computed lower bound down and upper bound up by
one representable f64 step, so numerical rounding cannot reduce the requested
margin. Zero leaves that axis unchanged, including a zero-thickness plane. Invalid
input, overflow or expansion beyond the supported coordinate range returns a typed
validation error; protection is never silently clamped.

The desktop uses this helper to create a new **Fully locked** `clearance-N` region
from the current selection, including a recalled saved face set. All local geometry
and process-setting changes overlapping the box are denied, even inside otherwise
editable regions. The editor enforces its existing 128-region limit and bounded
undo/redo history. Failed creation leaves both project and history unchanged.

The operation stores only an ordinary spatial region. Source geometry and bytes,
named face annotations and the project schema remain unchanged. Saving/reopening
preserves the resulting box; the margin controls and source-selection association
are not persisted. Future remeshing and exact protected feature references require
separate validation. This tool establishes a box policy, not actual mesh edits,
clearance measurement, a physical fit guarantee or slicer modifiers.
