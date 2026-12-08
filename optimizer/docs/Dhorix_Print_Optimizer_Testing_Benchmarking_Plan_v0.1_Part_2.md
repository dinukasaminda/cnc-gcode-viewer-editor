# Dhorix Print Optimizer — adapters, automation, and reporting (sections 7–15)

Continuation of [Dhorix_Print_Optimizer_Testing_Benchmarking_Plan_v0.1](Dhorix_Print_Optimizer_Testing_Benchmarking_Plan_v0.1.md). Section numbering is preserved.

# 7. Printer and slicer plugin architecture: requirements and tests

## 7.1 Scope and behavior

A **plugin is a printer/slicer adapter**, not a license to execute arbitrary downloaded code. The Rust core remains independent of brand-specific parameter names. A safe first release can use built-in signed adapters and external *data-only* printer/filament/process profile packages. Later third-party executable plugins need a versioned ABI/IPC protocol, signature/trust controls, explicit enablement, bounded permissions and sandboxing where practical.

**Separation of concerns:**

```mermaid
flowchart TD
    A[DPO Rust Desktop UI] --> B[Optimization core and candidate runner]
    B --> C[Normalized PrintIntent settings]
    C --> D[Adapter registry + capability negotiation]
    D --> E[Bambu / Orca adapter]
    D --> F[Creality Print adapter]
    D --> G[Future slicer adapter]
    E --> H[Native printer/process/filament profiles]
    F --> I[Native printer/process/filament profiles]
    G --> J[Native printer/process/filament profiles]
    H --> K[Headless slice + statistics + preview]
    I --> K
    J --> K
    K --> L[Normalized metrics + warnings]
    L --> M[Rank / report / verified export]
```

Core optimizer APIs MUST NOT contain enum variants like `BambuOnlyTreeSupportSetting` inside domain logic. They should request `SupportStyle::Tree` or `SupportPolicy::Auto`, then negotiate adapters which can implement, approximate (with warning), or reject those semantics.

## 7.2 Normalized profile concepts

`PrinterSpec`: vendor, model, firmware family, printable area, forbidden zones, nozzle diameter, kinematics, heated bed, max volumetric flow if known, feature capabilities.  
`FilamentSpec`: material, vendor/batch, diameter, density, approved temps/cooling/flow data, price/kg, profile provenance.  
`ProcessIntent`: layer height, wall count, top/bottom, infill strategy, support policy/style, overhang parameters, bridge strategy, speed and cooling policy.  
`AdapterCapabilities`: supported option types, acceptable ranges, support-paint/modifier support, export types, stats availability and fields, preview/toolpath support.  
`SlicerJob`: input, target printer, material, process intent, overrides, output formats, timeout, memory limit.  
`SliceResult`: effective settings, warnings, metrics with units/provenance, toolpath references, export verification status.

### Proposed Rust interface (illustrative; design contract, not implementation)

```rust
pub trait SlicerAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn detect(&self) -> Result<SlicerVersion, AdapterError>;
    fn capabilities(&self) -> AdapterCapabilities;
    fn validate(&self, job: &SlicerJob) -> Result<ValidatedJob, AdapterError>;
    fn slice(&self, job: &ValidatedJob, cancel: &CancellationToken)
        -> Result<SliceResult, AdapterError>;
    fn export_project(&self, result: &SliceResult, format: ProjectFormat)
        -> Result<ExportArtifact, AdapterError>;
}
```

Async/job implementation may wrap the trait in tasks or use an async trait; choice must be consistent with cancellation and process isolation. Slicer-generated G-code requires explicit printer compatibility checks before any printing workflow.

## 7.3 Capability mapping and safe fallback

| Feature | Bambu/Orca initial | Creality Print plugin | Required fallback |
|---|---|---|---|
| Printer/nozzle/filament profiles | Supported with pinned profiles | Supported with native preset profiles | Block if no valid profile |
| Headless slicing | Orca CLI | Creality Print CLI (version dependent) | Mark unsupported if installed version lacks it |
| Model/support/time statistics | From verified Orca JSON | Parse native output or audited G-code where supported | `Unavailable`, not guessed |
| Toolpath/support preview | Verified toolpath data/export | Native preview or safe toolpath parser | Only show approximate heatmap labeled estimated |
| Slicer process presets | Orca effective settings | Creality-specific presets | Mapping warning / reject |
| Project 3MF export | Orca project and Bambu GUI roundtrip test | Native Creality project when supported | Export geometry only and instructions |
| Modifier/infill regions | If supported by actual target roundtrip | Only if native export supports it | Explain loss; avoid falsely claiming preserved infill |
| Orientation and supports optimization | Engine independent | Engine independent | Use common supported subset |

**Official implementation references:**

- OrcaSlicer CLI export/statistics and action documentation: <https://github.com/OrcaSlicer/OrcaSlicer/wiki/cli_actions> and <https://github.com/OrcaSlicer/OrcaSlicer/wiki/cli_misc>.
- OrcaSlicer export statistics overview: <https://github.com/OrcaSlicer/OrcaSlicer_WIKI/blob/main/general_settings/import_export.md>.
- Creality Print official source README documents command-line slicing and external presets: <https://github.com/CrealityOfficial/CrealityPrint/blob/master/README.md>.
- OrcaSlicer Creality machine profile catalogue includes Ender-3 V3 KE and V3 Plus entries: <https://github.com/OrcaSlicer/OrcaSlicer/blob/main/resources/profiles/Creality.json>.

**Release policy:** Support matrix reflects verified pinned binary versions; if an adapter implementation is unverified, status is `Experimental`, not `Fully Supported`.

## 7.4 Plugin tests and failure cases

| ID | Contract/integration test | Pass requirement |
|---|---|---|
| `PLG-001` | Load valid signed or built-in adapter | Capabilities correctly surfaced |
| `PLG-002` | Wrong API version | Rejected, host remains stable |
| `PLG-003` | Malicious profile with extreme speeds/temps | Hard safety bounds enforced |
| `PLG-004` | Missing binary / wrong version | Clear action message, no silent alternative |
| `PLG-005` | Timeout / cancel slicing | Child process terminated and temporary artifacts cleaned |
| `PLG-006` | Input paths with spaces and Unicode | Correctly passed as arguments |
| `PLG-007` | Stats lacking support mass | Support metric shown unavailable, never zero unless confirmed |
| `PLG-008` | Incompatible process key | Report warning; block if required to preserve behavior |
| `PLG-009` | A1 Mini default selection | Correct machine/nozzle and canonical preset |
| `PLG-010` | Creality Ender profile load | Correct bed bounds, speed/temperature limits and materials |
| `PLG-011` | Creality Print CLI profile slice | Output/metadata in declared format, no unexpected fallback |
| `PLG-012` | 3MF exported and imported into target GUI | Supported settings survive or incompatibilities reported |
| `PLG-013` | Profile schema migration | Old profile migrates or fails explicitly |
| `PLG-014` | Separate profile installations | No overwriting another brand's settings |
| `PLG-015` | Untrusted third-party binary plugin | No silent execution; explicit consent/trust restriction |

---

# 8. Optimization algorithm benchmarks

## 8.1 Algorithm families to measure

| Algorithm | Primary goal | Test against |
|---|---|---|
| Orientation search | Reduce supports or time | Exhaustive coarse grid + local refinement |
| Shape-aware hollowing | Reduce consumable material | Fixed-skin shell designs at matched infill |
| Honeycomb / graded | Distribute printable wall struts | Uniform honeycomb and flat wall baseline |
| Distorted honeycomb | Follow geometry/loading | Regular cells at same usable volume |
| Voronoi | Organic cellular redesign | Uniform honeycomb with same minimum strut width |
| Topology/rib heuristic | Reduce compliance per material | Human gusset / solid bracket comparator |
| Removable support feature | Reduce sacrificial and slicer support burden | Native slicer auto-supports |
| Slicer parameter search | Reduce time/weight within quality policy | Default preset and standard manual tuning |
| Multiobjective optimizer | Best feasible Pareto front | Random search + grid search + deterministic greedy |
| Optional AI planner | Propose better candidates/search order | Same evaluation/slice budget with AI off |

**Compare under identical evaluation budgets.** For stochastic algorithms, run multiple seeds (proposed initial minimum 10 search seeds for algorithm benchmarks) and report best, median, variability, feasibility fraction, and hypervolume or another justified Pareto metric. Do not compare one lucky AI run against a weak deterministic baseline.

## 8.2 Additional metrics for pattern optimization

- Effective wall strut width (min/mean), unsupported cell-edge spans and angle distribution.
- Skin/outline deviation from protected boundary and mounting features.
- Number of isolated structural islands and nonmanifold defects.
- Feature count, triangle count, file size and mesh processing time.
- Ratio of perimeter toolpath length to total extrusion; too many small cells can increase print time.
- Local stiffness indicator from analysis, where valid.
- Percentage of initially legal candidates and percentage that become print-valid after repair.
- Sensitivity to nozzle diameter, wall thickness, print direction and material.

## 8.3 Do-not-cheat validation

- No artificially rescaling the model to shrink size.
- No removing functional walls, screw bosses, catches or mounting interfaces.
- No treating sacrificial model features as free material.
- No disabling supports on a candidate where the resulting printed part fails the required quality/fit checks.
- No comparing different infill profiles while describing an improvement as geometry-only.
- No treating volume-matched but functionally different published designs as true benchmarks.
- No using physical results from one printer as proof for all printer profiles.
- No reporting a one-run best case as a typical result.

---

# 9. Reliability, security and regression

## 9.1 Error and malicious-input testing

At minimum test: malformed ASCII/binary STL; extreme coordinate values; NaN/Infinity vertex data; empty meshes; zero normals; overlapping solids; ZIP bombs; XML entity expansion attempts; 3MF path traversal; zero/negative thickness; invalid printer preset; excessive mesh density; unbounded cell count; infinite candidate loop; oversized generated toolpath; unavailable external slicer; child process hangs; subprocess crash; GPU context loss; interrupted project save; incompatible native project.

Expected outcomes: fail safely, show diagnostic, retain source/project, cancel child tasks, avoid corrupting project state or executing untrusted payloads. Maintain fuzz corpus from every discovered crash.

## 9.2 Golden fixture strategy

Store for every fixture:

```text
tests/fixtures/
  synthetic/
    cube_20mm.stl
    overhang_30_45_60deg.3mf
    screw_boss_and_mask.dpo
  real_world/
    bm01_wall_hook/
      source.sha256
      source_license.md
      source_url.txt
      constraints.json
    bm02_remote_holder/
    bm03_shelf_bracket/
  golden/
    geometry_invariants.json
    slicer_stats_orca_VERSION.json
    slicer_stats_creality_VERSION.json
    screenshots/
```

Do not commit prohibited third-party STL bytes to a public repository. Store a fetch script plus hashes and licensed private fixture cache when redistribution is not permitted.

**Golden result policy:** Never compare floating-point mesh vertices byte-for-byte after deliberate algorithm changes; compare meaningful invariants, bounded surface error, stable hashes for untouched sources, and metrics with explicit numeric tolerances. Do not auto-approve large golden diffs without review.

## 9.3 NFR targets (proposed, not measured)

| Quality attribute | Initial target / gate | How to test |
|---|---|---|
| Frozen surface adherence | No deviation beyond configured tolerance (proposal default 0.05 mm on mesh) | Surface distance sampling + protected feature metrics |
| Functional mounting features | 100% hard-constraint pass | Hole axes, diameters, contacts, clearance tests |
| Baseline source integrity | SHA-256 unchanged | Save/reopen and export tests |
| Desktop UI responsiveness | Typical interactions target under 100 ms for regular fixtures | Event latency sampling |
| Standard mesh validation | Target under 5 s for 50k triangles on recorded reference machine | `criterion` + wall-clock, report distribution |
| Cancellable processing | Cancel stops active job and its child slicer | Integration fault tests |
| Stats provenance | All claims cite actual slice/FEA/physical source | Audit report schema |
| Slicer reproducibility | Same pinned inputs/settings produce equivalent metrics | Repeated deterministic runs |
| Optimization value | At least one feasible, statistically defensible improvement per supported benchmark class OR explain no improvement | Benchmark §4–§6 |
| Runtime memory budget | Defined by machine tier and fixture size before release | Peak RSS benchmark |
| Reliability | No known P0/critical issues; critical fuzz corpus green | CI and release verification |

Optimization percentage targets (e.g., 10% or 20% lower total filament) may be set as **stretch goals**, but cannot substitute for hard printability and structural criteria. If one benchmark cannot safely improve, reporting that honestly is acceptable, provided algorithm behavior and explanation meet product requirements.

---

# 10. CI/CD, required checks, and staged release gates

## 10.1 Proposed repository layout

```text
dhorix-print-optimizer/
  Cargo.toml
  crates/
    dpo-app/
    dpo-core/
    dpo-io/
    dpo-mesh/
    dpo-regions/
    dpo-lattice/
    dpo-optimize/
    dpo-slicer/
    dpo-fea/
    dpo-report/
    dpo-ai/
    dpo-plugin-sdk/
    dpo-bench/
  plugins/
    slicer-orca/
    slicer-bambu-roundtrip/
    slicer-creality-print/
  tests/
    fixtures/
    e2e/
    physical/
  benchmarks/
    manifests/
    results/
    scripts/
  docs/
    Dhorix_Print_Optimizer_SRS_v0.1.md
    Dhorix_Print_Optimizer_Testing_Benchmarking_Plan_v0.1.md
  .github/workflows/
    ci.yml
    nightly-bench.yml
    release.yml
```

## 10.2 Pipeline schedule

| Frequency | Required checks | Notes |
|---|---|---|
| Local pre-commit | fmt, lint, fast unit tests | No external slicer required |
| Every PR | all unit/property quick, contract, mock slice, fixture import, schema migration | No network required |
| Merge to main | pinned real slicer integration, targeted geometry golden and report tests | CI host must have licensed/configured binaries |
| Nightly | heavy fuzz, larger mesh corpus, search optimizer benchmark, statistics trend | Performance regression notifications |
| Weekly/manual | desktop GUI E2E, 3MF GUI roundtrip and Creality plugin qualification | Environment dependent |
| Each milestone | selected real-world print and functional checks | No claim of physical validation without actual print |
| Release candidate | full cross-platform test matrix, security, licensing, 3-object benchmark reports | Signing and artifact checks |

**Suggested quality gates:**

- Unit coverage targeted to >=85% **of core logic**, not of generated GUI glue; track branch coverage for permissions, adapters and validators. Coverage is diagnostic, not sufficient by itself.
- `dpo-regions` hard-boundary branches: 100% tested scenarios (including overlapping locks and failed Boolean edits).
- No failed known-good fixtures or silent loss of settings.
- Every released plugin passes its capability-contract and actual slicer roundtrip tests.
- All three mandatory benchmark objects have a completed **sliced** comparison, plus documented physical validation status; when physical tests are not complete, label them explicitly as pending and do not issue strength-performance claims.
- No P0 bugs, security vulnerabilities with unacceptable exploitability, or invalid engineering safety claims.

## 10.3 Pull request checklist

- [ ] Requirement and test IDs linked to change.
- [ ] New behavior has unit and negative tests.
- [ ] Protected regions and function interfaces checked where geometry changes.
- [ ] Changed adapter includes compatible/incompatible profile tests.
- [ ] Relevant slicer statistics regenerated and reviewed.
- [ ] Physical benchmark needed? If yes, ticket and evidence linked.
- [ ] No source STL or user model overwritten.
- [ ] Licensing and notices for any imported assets/dependencies reviewed.
- [ ] Performance/memory impact known or explicitly deferred with rationale.

---

# 11. Results, data schemas and reproducibility

## 11.1 Run manifest schema (illustrative)

```json
{
  "schema_version": "0.1",
  "benchmark_id": "BM-01",
  "run_id": "BM-01_A_001",
  "variant": "original_fixed",
  "source": {
    "url": "https://www.printables.com/model/936229-wall-hook",
    "sha256": "REPLACE_AFTER_DOWNLOADING",
    "license_snapshot": "RECORD_LICENSE_FILE"
  },
  "dpo": {"git_commit": "RECORD_COMMIT", "seed": 42},
  "environment": {"os": "RECORD_OS", "cpu": "RECORD_CPU", "ram_gb": null},
  "printer": {"vendor": "Bambu Lab", "model": "A1 Mini", "nozzle_mm": 0.4},
  "material": {"type": "PLA", "brand": "RECORD", "batch": "RECORD", "price_lkr_per_kg": null},
  "slicer": {
    "name": "OrcaSlicer",
    "version": "RECORD_VERSION",
    "binary_sha256": "RECORD_HASH",
    "machine_preset_sha256": "RECORD_HASH",
    "filament_preset_sha256": "RECORD_HASH",
    "process_preset_sha256": "RECORD_HASH"
  },
  "constraints_sha256": "RECORD_HASH",
  "measurements": {
    "model_g": null,
    "slicer_support_g": null,
    "sacrificial_model_g": null,
    "total_extruded_g": null,
    "estimated_seconds": null,
    "actual_seconds": null,
    "peak_deflection_mm": null,
    "failure_load_n": null
  },
  "artifact_paths": [],
  "validation_status": "not_run"
}
```

Missing values must remain `null`, not fabricated zeros. Run IDs, timestamps, version hashes, raw source slices/exports, and human annotations must be immutable or append-only once results are published.

## 11.2 Automated benchmark runner steps

```mermaid
flowchart TD
    A[Load benchmark manifest and licensed source] --> B[Verify source SHA-256 and constraints]
    B --> C[Validate baseline mesh and printer fit]
    C --> D[Generate A B C D E candidates]
    D --> E[Apply region/interface hard checks]
    E -->|Fail| X[Reject + reason]
    E -->|Pass| F[Slice with pinned adapter]
    F --> G[Parse stats, effective settings and provenance]
    G --> H[Run available FEA checks]
    H --> I[Rank feasible candidates + compute comparisons]
    I --> J[Archive STL/3MF, preview, manifest and CSV]
    J --> K[Queue physical print/fit/load tests]
    K --> L[Finalize results and confidence assessment]
```

The benchmark runner must be executable without the GUI using a command conceptually like:

```bash
# Illustrative command interface proposed for implementation, not an existing CLI.
dpo-bench run --manifest benchmarks/manifests/bm01.yaml \
  --printer bambu-a1-mini-04 --slicer orca --seed 42 \
  --out benchmarks/results/bm01-run-001
```

The CLI should return nonzero on invalid baseline/constraints/adapters. Optimizer failures for individual candidates should not corrupt other results; report both overall test status and per-candidate rejection reasons.

## 11.3 Required benchmark artifacts

- `source.sha256`, archived license/provenance details, unmodified input file in permitted local store.
- `constraints.json` (regional modes, mount features, loads and structural criteria).
- `baseline_model.stl`, `manual_reference.stl` when available, `dpo_geometry.stl`, `dpo_full.3mf` when verified.
- Effective printer/filament/process settings and their hashes for each variant.
- Slicer raw JSON/statistics, layer/toolpath preview artifacts, screenshot proof of target GUI import.
- Physical print photos, weighing records, test rig notes, raw load/displacement measurements, failure-mode images where taken.
- `comparison.csv`, `comparison.md`, `report.html` (optional), `manifest.json`, and test execution log.
- Known limitations, uncertainty, and explicit `not measured` fields.

## 11.4 Example result interpretation

A benchmark can be a **success** for the software even when the winning choice is the unmodified original, as long as it correctly determined that constraints make material removal unattractive. Conversely, a visually impressive honeycomb is **not** a success if it increases grams, slows the print, fails mounting fit, or violates frozen surfaces.

Use a Pareto chart to compare total filament vs estimated print time; optionally plot failure load or compliance as a third dimension. Report support grams separately instead of folding supports into model mass without disclosure. Across printers, report per-printer within-profile deltas before aggregating results.

---

# 12. Requirement-to-test traceability

Companion SRS requirement identifiers are retained here; the detailed tests above should be linked in test source and issue tracker.

| SRS group | Required test families | Example IDs |
|---|---|---|
| `IMP-001…006` | Parser, repair, format roundtrip, project persistence | `ST01-U01…08`, `ST00-U01…06` |
| `REG-001…010` | Brush/mask, locks, exterior freeze, interior-only infill | `ST02-U01…10`, `ST08-U01,08` |
| `GEO-001…010` | Honeycomb/Voronoi, self-support additions, valid meshes | `ST03-U01…11`, `ST04-U01…09` |
| `PRN-001…009` | Profile selection, slicer statistics, toolpath, export | `ST05-U01…12`, `PLG-001…015` |
| `FEA-001…011` | Analytic references, independent solver, physical validation | `ST07-U01…12`, BM-01/03 |
| `AI / optimization` | Hard constraints, deterministic ranking, AI ablations | `ST06-U01…11`, F/G/H variants |
| `NFR-001…012` | CI matrix, fuzz, privacy, cancellation, benchmark performance | `ST00`, §9, §10 |
| `AC-01…14` | Original acceptance cases | Case-specific integration + release checklist |

**Additional QA requirements introduced by this document:**

| ID | Requirement |
|---|---|
| `QA-001` | Every core feature shall have positive and negative unit tests and a documented integration path. |
| `QA-002` | Every geometry optimization benchmark shall include original fixed-settings and DPO geometry fixed-settings arms. |
| `QA-003` | Every required public benchmark shall have a traceable source URL, license, checksum and functional fixture. |
| `QA-004` | Every claimed support/time/material improvement shall cite normalized measured slicer or physical source data. |
| `QA-005` | At least three distinct real-world classes — wall hook, remote holder, shelf bracket — shall be benchmarked before first stable release. |
| `QA-006` | Human/external comparator equivalence shall be verified before paired ranking, otherwise marked not comparable. |
| `QA-007` | Printer vendors/slicers shall be integrated via a versioned adapter/capability layer; default remains A1 Mini/Bambu workflow. |
| `QA-008` | Native Creality Print adapter and Creality machine profiles shall be separately contract-tested before claiming support. |
| `QA-009` | AI proposals shall undergo the same geometry and structural validation as deterministic candidates. |
| `QA-010` | Structural improvement claims require declared constraints and validated solver or physical evidence as appropriate. |
| `QA-011` | Slicer estimates and physical measurements shall never be conflated. |
| `QA-012` | Regression tests must preserve every previously reported protected-region or geometry safety defect. |
| `QA-013` | A printer/profile incompatibility shall be reported explicitly, never silently substituted. |
| `QA-014` | Every benchmark shall preserve the original unmodified model and all effective settings for audit. |

---

# 13. Milestone plan and exit criteria

| Milestone | Deliverable | Must-pass tests | Benchmark readiness |
|---|---|---|---|
| **M0: Foundation** | Rust workspace, CI, fixture manifests and data model | Stage 0, smoke imports | Sources and licenses recorded |
| **M1: Geometry core** | Import, repair, region selection and preservation | Stages 1–2 + fuzz | All BM sources imported and constraints specified |
| **M2: Pattern engine** | Honeycomb, graded, warped, Voronoi, triangle patterns | Stage 3 + watertightness/property tests | BM-02 geometry-only comparison |
| **M3: Print-aware geometry** | Orientation, ribs, chamfers, bridges, sacrificial supports | Stage 4 + slicer-backed support validation | BM-01 and BM-04 support/material trials |
| **M4: Bambu integration** | Orca headless stats + Bambu Studio roundtrip/export | Stage 5 Bambu contracts | A/B/D/E slicer comparisons on all 3 required items |
| **M5: Mechanical optimization** | FEA/force maps, truss and hard load constraints | Stage 7 analytical + physical checks | BM-01 and BM-03 mechanical results |
| **M6: Plugin architecture** | Versioned adapter registry + Creality Print adapter | PLG suite, Creality GUI roundtrip | Repeat 3 sliced benchmarks on selected Creality printer |
| **M7: Optimization/AI** | Pareto search, ablations and optional AI proposals | Stage 6 + candidate-budget benchmarks | C/manual benchmark and F/G/H ablation reports |
| **M8: Release** | Desktop installers, verified outputs and reports | Full CI/security/reliability/physical criteria | Auditable baseline vs optimized report suite |

M4 establishes a valuable standalone product even if FEA and AI remain optional. M5/M6 can run in parallel once the common profile and geometry contracts are stable. A feature is not considered supported on a given slicer merely because the normalized parameter name exists.

---

# 14. Open technical decisions to resolve before coding

1. Define exact per-region **internal optimization semantics**: whether changes are slicer modifiers only, internal mesh cavities, or both; and how they persist across Bambu/Creality roundtrip.
2. Select and pin the mesh Boolean kernel, exact surface-distance checking library, and failure-recovery strategy.
3. Determine the first supported native 3MF import/export subset and map nonportable modifier/paint data explicitly.
4. Choose plugin packaging model: first-party compiled Rust adapters plus data-only user profiles initially, later sandboxed process plugins.
5. Select validated material characterization tests for print-direction-dependent PLA/PETG; do not borrow arbitrary strength values without provenance.
6. Specify benchmark wall anchor/mount fixture and service-load assumptions before attempting load optimization.
7. Choose numeric acceptance tolerances for solver analytical checks, 3D geometry, and physical manufacturing separately.
8. Decide whether Creality plugin first supports **Creality Print CLI directly** or begins with OrcaSlicer's Creality profiles as an explicitly different adapter route (both may be supported later).
9. Ensure 3MF project roundtrip in **actual Bambu Studio** and **actual Creality Print** is part of compatibility claims, not just ZIP/XML validation.
10. Obtain redistribution and licensing approvals for packaged slicer binaries, printer presets, reference models and geometry libraries.

---

# 15. Technical and fixture references

## Slicing and printer profiles

- OrcaSlicer CLI actions: <https://github.com/OrcaSlicer/OrcaSlicer/wiki/cli_actions>
- OrcaSlicer CLI options/statistics: <https://github.com/OrcaSlicer/OrcaSlicer/wiki/cli_misc>
- OrcaSlicer import/export and statistics: <https://github.com/OrcaSlicer/OrcaSlicer_WIKI/blob/main/general_settings/import_export.md>
- Creality Print repository/readme with CLI slicing: <https://github.com/CrealityOfficial/CrealityPrint/blob/master/README.md>
- OrcaSlicer Creality printer profiles: <https://github.com/OrcaSlicer/OrcaSlicer/blob/main/resources/profiles/Creality.json>

## Real-world benchmark sources

- [BM-01 Wall hook](https://www.printables.com/model/936229-wall-hook) — license snapshot needed before reuse.
- [BM-02 Remote Holder (Table,Wall)](https://www.printables.com/model/506706-remote-holder-tablewall/files) — license snapshot needed before reuse.
- [BM-03 Shelf Bracket](https://www.printables.com/model/49042-shelf-bracket) — license snapshot needed before reuse.
- [BM-04 Samsung Shelf Fridge Bracket](https://www.printables.com/model/632980-samsung-shelf-fridge-bracket) — optional support-intensive model.
- [Honeycomb Shelf Support Bracket](https://www.printables.com/model/135861-shelf-support-bracket-honeycomb-hexagon) — external pattern reference, not automatically an equivalent pair.
- [Voronoi Remote Holder](https://www.printables.com/model/315080-wall-mounted-voronoi-remote-holder-single-and-trip) — external pattern reference, not automatically an equivalent pair.
- [Topology Optimized Filament Shelf Bracket](https://www.printables.com/model/357106-topology-optimized-filament-shelf-bracket) — topology pattern reference, not automatically an equivalent pair.

---

## Document completion checklist

- [x] Individual development-stage tests defined.
- [x] Unit, property, contract, integration, E2E, fuzz, and physical checks defined.
- [x] At least three located real-world 3D benchmark models identified.
- [x] Original, slicer-only, human/external, geometry-only, and DPO-full arms separated.
- [x] Baseline/optimized comparisons require printability and structural controls.
- [x] Default Bambu A1 Mini flow preserved.
- [x] Creality printer and Creality Print plugin qualification added.
- [x] Pattern, support geometry, AI, and FEA benchmark methods added.
- [x] CI, reports, result schema, acceptance gates, and risks addressed.
- [ ] Download licensed benchmark assets and record SHA-256 values.
- [ ] Execute slicing experiments; populate baseline and candidate statistics.
- [ ] Print specimen replicates and collect physical measurements.
- [ ] Confirm approved release threshold values after initial calibration runs.

**End of document — DPO-QA-001 v0.1**
