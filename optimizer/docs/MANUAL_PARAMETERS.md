# Manual parameter lists and trials

User-directed workflow, 2026-11-03: Dhorix prepares settings for manual entry into
**Bambu Studio** or **Creality Print**. It does not launch those apps, slice models,
generate G-code or claim measured improvements. External slicer automation requires
a new explicit user request. This replaces automatic slicing as the current Phase 3
delivery path; geometry redesign and verification gates remain pending.

## Use the desktop

1. Import the original model and review its source-frame permissions.
2. Open **Printer Parameters**. Use the **Printer** dropdown to choose
   **Bambu A1 mini** or **Creality Ender-3 V3 Plus**. The matching slicer is displayed
   underneath. Changing printers also sets the shared screening envelope and resets
   the worksheet nozzle/layer limits to that printer's example values.
3. Choose **PLA**, **PETG**, or **Custom material** in the **Material** dropdown.
   Custom selection reveals a labeled name field; its value is remembered while
   switching to standard materials and back. The material name is a transfer note; it does not infer temperatures or mechanical properties.
   Set the installed nozzle and declared layer-height limits when needed.
4. Expand **Baseline settings** and enter the settings you currently use in your
   slicer. Starting values are examples, not verified presets. Confirm **I entered
   my current slicer settings**; changing the form clears confirmation.
5. Optionally enter a lower infill percentage and/or coarser layer height under
   **Optional parameter trials**. Equal values omit that trial. Click **Generate
   parameter list**. A loaded original model is required; candidate previews and
   unapplied region drafts block generation.
6. Use the **Parameter trial** dropdown to choose the baseline or an allowed trial. In **Export**, use **Copy parameter
   list** or enter a new folder and **Export parameter list**. The folder contains
   `parameters.txt` for manual entry and `parameters.json` with the captured inputs,
   policies and selected trial. Existing destinations are never overwritten; failed
   writes may leave a partial new folder.
7. Enter those values in the matching slicer printer/nozzle/filament preset. Inspect
   the toolpath and compare baseline/trial statistics yourself before choosing.
   No printer is contacted or controlled by Dhorix.

## What is in a list

| Setting | Trial behavior |
|---|---|
| Layer height, mm | Baseline or explicitly entered coarser value |
| Wall loops / wall line count | Baseline value retained |
| Top / bottom shell layers | Baseline counts retained |
| Sparse infill density, % | Baseline or explicitly entered lower value |
| Sparse infill pattern | User-selected Grid or Gyroid; retained in trials |
| Enable support | User-selected baseline value; retained in trials |

The generated text shows selected values alongside the baseline, printer/slicer,
material, nozzle, source identity, geometry hash and a rectangular envelope check.
Source geometry is unchanged; the user selects orientation in the slicer. The
worksheet does not describe a selected orientation candidate or certify printability.
No ranked "best" trial, estimated savings, mass, time, cost or strength is invented.
The optional reported-results worksheet compares only values you transcribe.

Temperature, cooling, speed, flow, first-layer behavior, support style/placement,
line widths and other settings stay with the selected slicer preset. Use identical
remaining settings for comparison. Check top/bottom minimum-thickness overrides
and adaptive/variable layer settings: changing layer height also changes shell
thickness and finish. Lower infill may reduce stiffness or strength. Custom filament
entry does not qualify a material for either printer or validate its temperatures.

## Permissions and freshness

Whole-model trials require `LocalProcessSettings` permission over the complete
source bounding box. Slicer-only, exterior-frozen or editable regions may authorize
them; fully locked overlaps and uncovered space deny them. New projects are fully
locked, so they initially generate only the user's baseline. Use the existing
region editor to explicitly authorize process changes where appropriate. A clearance
lock or protected mounting region must not be silently bypassed to obtain trials.
Local modifier-region parameter lists are not implemented.

Generation creates at most four deterministic records: baseline, lower infill,
coarser layers, and combined. It leaves the source, policies and named selections
unchanged. Stale face-set bindings are rejected. Generation runs on the existing
worker; cancellation discards its result even if computation already completed.

Changes to source, applied policies, drafts or request parameters block copying and
export until regenerated. Model replacement clears the plan. Plan inputs and
results are not saved into schema-2 projects. Reopen their separate parameter
report to continue in another session. The exported
JSON carries the captured project and request, with null application-generated
slicer/structural results. User-reported estimates have a separate evidence field.
The optional constraint JSON loader remains available for orientation-envelope
review; it does not automatically change the separate manual worksheet.

## Record and compare your slicer estimates

After generating a list, select its baseline or trial in **Printer Parameters**
and expand **Reported slicer results**. Enter:

- The exact slicer version and a shared comparison setup ID describing the same
  orientation, printer/filament preset and unchanged settings across trials.
- A reference to your saved slicer project, G-code or screenshot. This is a note;
  Dhorix does not open, hash or validate that file.
- Total filament in grams, estimated time in hours/minutes/seconds, and optional
  support filament in grams. Support must not exceed total filament.

Confirm **I used this model, trial and comparison setup**, then click **Record
slicer result**. Draft edits do not change the recorded result until recorded again.
Repeat for the baseline and trials. Version/setup mismatches block comparison.
Signed changes are trial minus baseline: negative values mean lower *reported*
filament/time. A zero baseline has no percentage; missing support is unavailable,
not zero. No automatic ranking or strength validation is provided.

**Copy parameter list** and **Export parameter list** include all recorded results,
references and comparisons. JSON uses `reported_slicer_results`, evidence type
`user_reported_slicer_estimates`, and `verified_by_application: false`. The plan's
`slicer_metrics` remains null. Text explicitly labels the estimates as unverified.
These estimates are not physical measurements or reproducible benchmark evidence.

Records stay tied to the exact plan. Identical regeneration retains them. Changed
inputs block export/comparison and regeneration while records exist: restore the
old inputs and export, or use **Clear recorded slicer results** to discard them.
**Remove recorded result** removes only the selected trial's record. Closing or
replacing the model warns about unexported records. Successful parameter export
marks them saved; copying to clipboard or saving a project does not. Use the separate parameter report to reopen records in another session.

## Reopen a parameter report

1. Load the original model or matching saved `.dpo` project. Saved region permissions
   and named face selections must match the exported report exactly. Show the
   original model and apply/revert region drafts.
2. Open **Printer Parameters → Reopen parameter report**, enter the exported
   `parameters.json` path, then click **Review parameter report**.
3. Review the printer, slicer, material, nozzle, selected trial and result count.
   Expand **Review imported parameters and estimates** for the full selected list,
   observations, comparisons and captured file identity.
4. Select **Replace current parameter worksheet**, then **Restore parameter report**.
   This replaces worksheet inputs, trials, records and result drafts. Changes to
   current worksheet inputs, selection, records or drafts require confirmation again.
   Review alone leaves current work unchanged.
5. Continue editing or recording results, then export to a new folder. Restored
   records initially count as saved; subsequent recorded changes count as unexported.

Loading is bounded to an 8 MiB regular JSON file and runs off the UI thread.
The engine regenerates the plan from the loaded source and stored request, checking
all trials, permission denials, envelope fit and recorded comparison calculations.
Only supported schema-1 parameter exports with 1–4 observation slots are accepted.
Unknown fields, invalid observations and mismatched derived values are rejected.
Failed, cancelled or stale reviews retain the current worksheet. Replacing the model
clears the pending review. Review uses a captured file snapshot; it never rewrites it.

Restoration does not change source geometry, project policies, the optimization
stack or its shared screening envelope. The restored worksheet has its own recorded
printer dimensions. Referenced slicer projects, G-code and screenshots are not opened
or verified. Matching calculations do not authenticate observations or establish
physical performance: records remain **user-reported slicer estimates**, with
`verified_by_application: false`. No slicer launches and no printer is contacted.

## Sources and qualification

The printer dropdown uses nominal 180 × 180 × 180 mm (A1 mini) and 300 × 300 × 330 mm
(Ender-3 V3 Plus) dimensions and an initial 0.4 mm nozzle, based on the
[Bambu A1 mini guide](https://cdn1.bambulab.com/documentation/quick-start-f507128172bdf/Quick%20start%20guide%20-%20A1%20mini-EN.pdf)
and [Creality specifications](https://www.creality.com/products/creality-ender-3-v3-plus).
The initial 0.1–0.3 mm worksheet layer range and baseline process values are editable
examples, not imported manufacturer presets. Verify them for your actual setup.

Parameter labels follow common process concepts documented in
[Creality's parameter guide](https://www.creality.com/help/help-setting-guide-for-slicing-parameters)
and the locally installed Bambu preset schema. Exact labels and available controls
vary by version; the text/JSON output is **not** an importable slicer preset.
No Bambu/Creality re-slicing or physical-print qualification is claimed.
