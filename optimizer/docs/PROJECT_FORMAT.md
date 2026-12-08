# Directory project format and saved face sets

The current `.dpo` format is a directory containing `project.json` and `source.bin`.
`source.bin` preserves the exact imported bytes. Names in the manifest are labels,
never paths to resolve. Opening checks the recorded source SHA-256 and byte length
before importing the geometry. Input units are part of the source record.

## Schema 2

New saves use numeric `schema_version: 2`. Required project fields are
`schema_version`, `name`, `source`, `regions`, and `face_sets`. Region contracts and
their permission semantics are unchanged. Unknown fields and unsupported versions
are rejected. Search/inspection reports have independent version numbers.

`face_sets` is an array of named selections. Each entry contains:

| Field | Contract |
|---|---|
| `name` | Unique within the project, trimmed, nonempty, at most 128 UTF-8 bytes, no control characters |
| `geometry_sha256` | Lowercase SHA-256 of ordered indexed millimetre geometry |
| `triangle_count` | Number of triangles in that indexed source geometry |
| `faces` | Nonempty, strictly increasing array of zero-based source triangle IDs |

A project may contain at most 16 named sets and 250,000 total stored face
references across those sets. Overlap between differently named sets is allowed
and counts separately toward the reference budget. Duplicate names, duplicate or
unsorted IDs, out-of-range IDs, stale hashes and count mismatches are rejected.
The existing four-MiB manifest size limit also applies.

The geometry hash uses the existing `dpo-indexed-geometry-v1` byte format: ordered
vertex/triangle counts, ordered f64 millimetre coordinates with negative zero
normalized, and ordered triangle vertex indices. Integer fields are little-endian
u64. Source labels and object names are excluded. The implementation now lives in
`dpo-mesh`; the optimizer re-exports it for API compatibility.

Saving named sets validates them against a fresh bounded import of the preserved
source bytes **before creating any output**. Opening performs the same geometry
binding check. Reordering triangles, changing coordinates or changing how a future
importer indexes a mesh cannot silently redirect a saved selection. There is no
automatic correspondence mapping for remeshing or repaired geometry.

Named sets are selection annotations, **not permissions**. They do not freeze,
unlock, or authorize changes to faces or volumes. Region restrictions still come
from `regions`. In the desktop, recalling a set replaces the transient selection;
the user may then explicitly create a conservative enclosing permission box.

## Opening schema-1 projects

The shared IO loader recognizes the original strict schema-1 shape, validates its
source and region data, and upgrades it in memory to schema 2 with an empty
`face_sets` array. Schema-1 input with additional schema-2 fields is rejected,
rather than silently accepting a hybrid format. Other unknown fields still fail.

Opening never rewrites the old directory. **Save project copy** writes schema 2
to a new directory. Older application versions that support only schema 1 cannot
open that new copy; the original schema-1 directory remains usable. Code callers
should use `load_project` / `load_project_source` for migration rather than trying
to deserialize a legacy manifest directly as the current `Project` type.

## Saved orientation (optional)

A project copy saved while a Model-stage orientation is active also contains
`orientation.json`; `project.json`, its schema and every report hash are unchanged,
so readers that do not know the file open the project as imported.

```json
{
  "format": "dhorix-orientation",
  "version": 1,
  "source_sha256": "<the manifest's source SHA-256>",
  "rotation_deg": [90.0, 0.0, 30.0]
}
```

`rotation_deg` holds degrees about the source X, then Y, then Z axes; the part then
rests on its lowest point (minimum X/Y/Z at zero). Saving validates the angles
(finite, at most 3,600°) before creating any output and writes the file before the
manifest. Opening reads at most 4 KiB, rejects symlinks, unknown fields, other
formats or versions, out-of-range angles and a `source_sha256` that differs from
the manifest, rather than ignoring them. A missing file means the pose as imported.
Regions and named face sets stay in source coordinates either way.

## Desktop workflow

1. In **Structural Analysis**, make a face, surface, shell, point-brush or area-brush selection.
2. Expand **Saved face sets**, enter a unique name and click **Store face set**.
3. In **Export**, choose a new `.dpo` folder and click **Save project copy**.
4. Open that project from **Model**. In Structural Analysis, use **Recall name**
   to restore the exact source face IDs; reopening does not activate a set automatically.

Recall participates in transient **Undo selection** history. Store and remove have
separate **Undo saved face set** / **Redo saved face set** controls. Each stored-set
history stack is capped at 32 snapshots / eight MiB of serialized data. History,
the active transient selection, camera state and brush settings are not persisted.
Stored sets are preserved when an orientation result clears the transient mask.

Stored-set edits mark the project dirty and participate in replacement/close
protection. They invalidate old orientation reports because the input project hash
has changed, while the orientation geometry, permissions and proxy metrics remain
unaffected. Tools for storing, recalling and removing source sets are unavailable
during background jobs, unfinished brush strokes and candidate previews.

## Remaining limits

Saving refuses existing destinations. Source bytes are written and synced before
the manifest; a failed write can leave an incomplete new directory for inspection.
Crash-atomic replacement, ZIP packaging, face-based permission enforcement,
remeshing correspondence and post-edit frozen-boundary validation are not implemented.
This format is not a secure container against concurrent local filesystem tampering.

## Saved workspace (optional, version 1)

Desktop **Save project copy** also writes `workspace.json`, with format
`dhorix-workspace`, version 1. The project schema stays at 2; schema-1 projects
still open without modification. Missing sidecars mean an imported-source base.
Older readers and current source-only CLI commands ignore this sidecar and show
imported geometry (plus orientation where supported); desktop reopening restores
it. CLI workspace parity remains pending.

The sidecar records:

- Source-byte SHA-256, ordered source-geometry SHA-256, and a SHA-256 of the
  serialized project face-set list, binding load references to matching annotations.
- Applied ordered bodies; load cases and selected case; topology settings,
  keep-solid/empty regions, retained bounding-box margin and single/three-variant choice.
- Optional generated base: indexed vertices in millimetres, triangles and ordered
  geometry SHA-256. This is the source-frame extraction output before bodies/pose.
- Expected geometry SHA-256 after replaying bodies, before orientation.

Region permissions and named face sets come only from `project.json`; the sidecar
cannot replace them. Reopening rechecks generated surfaces (closed, wound,
nondegenerate and vertex-manifold), current exterior-edit permission over the
source/generated bounds, and each body's affected extent. It replays bodies and
requires the recorded frame hash before building the oriented display. Changed
source ordering, face bindings, malformed settings or denied permissions fail the
whole open operation, leaving the active workspace intact.

Bounds: 64 MiB sidecar, 250,000 generated/final triangles, 750,000 generated
vertices, 16 bodies, eight load cases and 16 topology keep regions. Existing field
limits still apply. Unknown fields/versions, symlinks and non-regular files fail.
Incomplete load cases can be saved when their names, references and values are
valid; solving still requires supports and loads. Solver histories, estimates,
variant meshes not applied as the Model base, stack/history, printer worksheets,
camera and transient input drafts are not included.

Apply or revert body/region drafts before saving. Geometry replay and validation
run on cancellable workers. Saving validates before creating output, writes and
syncs source/sidecars, and publishes the manifest last; destinations are never
overwritten. Cancellation/failure may leave an incomplete new directory during
writing. A completed save marks only its captured snapshot saved: later edits
remain dirty. Restored generated geometry remains an unverified geometric result,
not a restored structural validation.

Topology settings now include an optional `projection` object with `method`
(`off` or `smooth_heaviside`), `sharpness` and `threshold`. Missing objects in
older sidecars default to off with retained values 8 and 0.5. Present objects are
strictly validated even when off; missing members, unknown fields and invalid
values are rejected. No project or workspace version changes are required for
this backward-readable addition; older strict readers may reject newly saved
sidecars. Opening an older project never rewrites it.

The optional `overhang` object stores `method` (`off` or `voxel45`) and `direction`
(`positive_x`, `negative_x`, `positive_y`, `negative_y`, `positive_z`, `negative_z`).
Absent objects default to off / +Z; present objects require both fields and reject
unknown fields or enum values. The direction is kept when off. This addition has
the same backward-read compatibility and save-to-new-copy rules as projection.
Support audits and solver results remain session-only.

Workspace state optionally stores `topology_loads`: `mode` (`selected` or
`weighted`) and `weights`, an ordered list of `{case_name, weight}` records.
Missing data defaults to Selected and an empty list. Present records reject
unknown fields, invalid modes, duplicate/missing/ambiguous case references,
more than eight entries and weights outside 0.001–1000 (including nonfinite values).
References must resolve against `load_cases` even when the weighted list is inactive.
An empty weighted draft is savable but cannot run. Case definitions remain in
`load_cases`; the selection never replaces them. Raw weights are persisted;
normalization occurs only for solving. Older strict readers may reject this new
field. Opening older projects does not rewrite them; save changes to a new copy.
