# Printer constraint profiles — schema 1

This is the first Phase 3 profile contract: user-declared rectangular build-envelope,
single-nozzle and layer-height constraints. It is **not** an OrcaSlicer/Bambu Studio
preset, a validated manufacturer profile, a process optimizer or a machine-control
interface. No slicer is executed and no temperature, speed, material or G-code
settings are accepted. Manufacturer presets and adapter qualification remain pending.

The [synthetic example](examples/printer-constraints.json) is original project test
data, not a profile for a real printer. Copy it to a local file and enter constraints
from your own machine/profile documentation before using its envelope for screening.

```json
{
  "schema_version": 1,
  "name": "My rectangular printer constraints",
  "revision": "local-1",
  "build_envelope_mm": [160.0, 170.0, 180.0],
  "nozzle_diameter_mm": 0.4,
  "layer_height_range_mm": [0.1, 0.3]
}
```

All fields are required. Unknown/duplicate fields, unsupported versions, invalid
JSON and incompatible dimensions are rejected. Units are millimetres, explicit
in the field names; there is no automatic unit conversion or inheritance.

| Field | Supported input contract |
|---|---|
| `schema_version` | Integer `1`; independent of project schema 2 |
| `name`, `revision` | Trimmed, nonempty text; at most 128 UTF-8 bytes; no controls |
| `build_envelope_mm` | Three finite X/Y/Z extents, each 1–10,000 mm inclusive |
| `nozzle_diameter_mm` | Finite value from 0.05 through 5 mm |
| `layer_height_range_mm` | Two finite positive values, minimum ≤ maximum ≤ nozzle diameter |

These are application input limits, **not manufacturer safe operating limits**.
Passing validation checks consistency only. The rectangular envelope excludes
bed-shape polygons, offsets, keep-out zones, brims, purge towers and multiple-part
packing. Nozzle/layer values are displayed for review and do not affect current
orientation scoring or export.

## Desktop use

1. Open **Printer Parameters** from the numbered toolbar, then expand **Optional constraint JSON profile**.
2. Enter the JSON path and click **Load printer profile**. Loading runs in the
   existing single job worker and leaves the current envelope untouched.
3. Review the profile name/revision, envelope, nozzle and layer range. Expand
   **Profile provenance** for the exact input SHA-256 and byte count.
4. Click **Use profile envelope** to copy its dimensions into orientation screening.
   An existing candidate becomes stale if these differ from its captured settings;
   rerun screening and select a candidate before exporting it.
5. You may edit the envelope manually. The panel states whether it matches the
   loaded profile. **Unload printer profile** keeps the current dimensions as
   manual values, without silently restoring an earlier envelope.

Profiles can be reviewed before importing a model and alongside Section Analysis.
Profile loading/applying/unloading is disabled while another job is pending.
Failed or cancelled loads retain the previous profile and envelope. Cancellation
rejects the result at UI acceptance, including a result already sent by the worker;
the bounded file read itself is not forcibly interrupted.

The exact input bytes, parsed data and SHA-256 form an immutable in-memory snapshot.
Editing the original file does not change that snapshot: reload explicitly.
The hash identifies bytes, not manufacturer authenticity; formatting changes alter
the hash even when parsed constraints are equivalent. Regular-file reads and
in-memory parsing are limited to 64 KiB, with unknown fields denied and no external
resources or executable directives resolved.

Profile state lasts for the application session and is not embedded in `.dpo`
projects or candidate reports. Those reports still capture the actual screening
envelope. Source geometry/bytes, region permissions, saved face annotations and
schema-1/schema-2 project read compatibility remain unchanged.

## CLI and shared APIs

```sh
cargo run --offline --locked -p dpo-app -- inspect-printer-profile \
  docs/examples/printer-constraints.json --json
```

The JSON report contains the profile, exact source hash and length,
`manufacturer_verified: false` and `slicer_metrics: null`. Invalid inputs exit
with a contextual error. No input file is rewritten or program launched.

`dpo_core::PrinterProfile::validate` defines the contract;
`dpo_io::load_printer_profile` and `parse_printer_profile` return a validated
`LoadedPrinterProfile` with read-only access to data and provenance. Desktop and
CLI use these same APIs. Material/process profiles, adapter capability negotiation,
controlled slicing, effective-settings capture and matched statistics remain the
next Phase 3 work before material/time ranking can be enabled.

The active [manual parameter workflow](MANUAL_PARAMETERS.md) is separate from this
optional constraint loader. It prepares human-readable lists for manual entry and
does not execute an external slicer. JSON constraint loading affects only the
shared orientation envelope when explicitly applied, not manual worksheet values.
