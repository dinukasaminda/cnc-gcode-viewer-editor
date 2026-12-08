# Dhorix Print Optimizer

## Phase-by-Phase Development Roadmap — Summary

**Document ID:** DPO-ROADMAP-001  
**Version:** 0.1 (planning baseline)  
**Date:** 2026-11-03  
**Product:** Rust-native desktop application, shared headless engine, CLI, and MCP server  
**Default target:** Bambu Lab A1 Mini / Bambu Studio; extensible printer and slicer adapters including Creality  
**Status:** Planning baseline; initial implementation progress is recorded in §10. No completed release milestone or real-world benchmark is claimed.

---

## 1. Goal and scope

Build a desktop application that imports 3D models, lets users protect or selectively optimize regions, generates printable lightweight geometry, evaluates candidates through real slicers, previews supports and toolpaths, and exports optimized meshes plus compatible slicing settings. Later phases add force/load definitions, validated structural analysis, AI-assisted search, agent-driven MCP workflows, and additional printer plugins.

**Product rules that apply to every phase:**

1. **Preserve originals:** Never overwrite an imported model; keep reproducible source files and immutable test baselines.
2. **Respect explicit region policies:** *Fully editable*, *external surface frozen / internal changes allowed*, *completely locked*, and *slicer-only*. Preserve functional holes, mating surfaces, tolerances, and user-defined keep-out regions.
3. **Optimize printed results, not visual appearance alone:** Compare slicer-reported model filament, support filament, sacrificial features, total consumption, and estimated duration. A lighter mesh volume is not necessarily a lighter print.
4. **Mechanics are evidence-based:** Do not treat AI guesses or colorful FEA plots as proof of safety. Require stated load cases, material assumptions, numerical checks, and physical validation for load-bearing claims.
5. **Printer-specific settings are capabilities, not universal fields:** Keep a neutral setting model, then map/validate settings in each supported adapter. Unsupported features fail clearly; do not silently substitute.
6. **One engine, multiple clients:** Desktop UI, CLI, automated tests, and MCP all call the same versioned Rust services.

---

## 2. Recommended release milestones

| Release | Includes | Demonstrable result |
|---|---|---|
| **R0 — Engineering foundation** | Phases 0–2 | Import and inspect models; paint/preserve region policies; save a project |
| **R1 — Practical optimization MVP** | Phases 3–6 | Optimize a model, compare actual slicing estimates/supports, and export a usable Bambu project |
| **R2 — Structural intelligence** | Phase 7 | Define wall mounts, hanging/load surfaces, applied forces, and view qualified stress/deflection maps |
| **R3 — Automation and compatibility** | Phases 8–9 | Cursor/Codex access through MCP; selected Creality workflows via an adapter |
| **R4 — Advanced optimization + release** | Phases 10–11 | AI-guided design proposals, mature benchmarks, installers, and release qualification |

**Priority:** Deliver R1 before the advanced FEA/AI features. Phases 8 and 9 can partially proceed in parallel after stable APIs and printer contracts exist.

---

## 3. Phase-by-phase implementation plan

### Phase 0 — Rust foundation, contracts, and test infrastructure

**Build:** Cargo workspace; separate crates for core models, mesh, optimization, printer/slicer adapters, reporting, UI, CLI, and MCP; structured errors; immutable input/artifact storage; versioned project schema; test fixtures; continuous integration; logging; deterministic configuration and random seeds. Choose an initial geometry kernel after a proof of concept.

**Tests:** Unit and serialization tests, invalid-input tests, basic property-based tests, cross-platform build/smoke tests, deterministic artifact hashing, license checks for bundled dependencies.

**Exit gate:** CI builds and tests the workspace; the same fixture is handled consistently through the core API and CLI; originals are immutable.

### Phase 1 — Import, 3D rendering, and mesh diagnostics

**Build:** STL/OBJ and supported 3MF subset import; 3D viewport using `egui` + `wgpu`; orbit/pan/zoom; wireframe and solid views; units, bounding boxes, normals, watertightness, non-manifold/degenerate checks; export a verified geometry copy.

**Tests:** Import/export golden files, malformed mesh fuzzing, very large mesh limits, unit conversion, rendering screenshots, viewport selection accuracy, mesh roundtrip checks.

**Exit gate:** The wall hook, remote holder, and shelf bracket fixtures open correctly, render predictably, and are never modified by inspection.

### Phase 2 — Selection, freezes, protected regions, and project persistence

**Build:** Face/area painting, brush and connected-face selection, region labels and undo/redo; protection rules; preserved external surfaces with adjustable internal infill; fully locked regions; slicer-only regions; protected bolt holes, mounting faces, and clearance volumes; project save/load.

**Tests:** Constraint invariance for geometry transformations, exact/within-tolerance surface distance checks, overlapping policy precedence, region mapping after remeshing, project migrations, UI selection regression.

**Exit gate:** A test project changes an editable panel while frozen mounting geometry and fully locked regions remain within the documented tolerances. Infill-only policy survives save/reopen.

### Phase 3 — Printer profiles, slicer bridge, and baseline measurements

**Current user-directed delivery (2026-11-03):** prepare configurable manual parameter
lists for A1 mini/Bambu Studio and Ender-3 V3 Plus/Creality Print, including PLA,
PETG and custom materials. Do not launch external slicers without a new explicit
request. Unverified parameter trials and user-run slicer comparisons precede any
claims of optimization benefit. The desktop now records user-reported slicer
estimates and compares matching version/setup records; these are not verified
benchmark measurements. The original automation/measurement gates below
remain future work, not permission to execute those apps. See [manual workflow](MANUAL_PARAMETERS.md).


**Build:** Versioned `PrinterAdapter` / `SlicerAdapter` capability interfaces; Bambu Lab A1 Mini as the default profile; initially integrate a compatible headless slicer (for example OrcaSlicer) to generate toolpaths, support previews, material breakdown and time estimates; capture exact effective machine/material/process profiles and software versions.

**Tests:** Adapter contract tests, missing binary/profile handling, slicer timeouts/cancellation, parser goldens, pinned baseline repeatability, incompatible-setting detection, profile units and limits, support preview/toolpath alignment.

**Exit gate:** All three benchmark originals are sliced reproducibly with recorded settings. Support mass/time estimates are traceable to slicer outputs, not geometry-only guesses.

### Phase 4 — Lightweight geometry and adaptive pattern engine

**Build:** Honeycomb, graded honeycomb, distorted/drifted honeycomb, Voronoi, triangular frameworks and candidate internal lattices; localized shell thickness, bounded cutouts, printable struts, protective margins around holes; geometry repairs and validation.

**Tests:** Unit tests for cell construction, property-based watertightness/self-intersection checks, minimum-strut validation, pattern reproducibility, frozen-surface invariants, printability and regression tests.

**Exit gate:** Produce at least three valid variants of a remote-holder panel; all honor protection policies; every candidate can be sliced or is rejected with an explainable reason.

### Phase 5 — Support-aware redesign and orientation optimization

**Build:** Search print orientations; identify overhangs/bridges; add chamfers, ribs, gussets, teardrop openings, short printable bridges, or removable sacrificial features; minimize unsupported regions while accounting for additional geometry and cleanup.

**Tests:** Bridge/overhang classifiers against golden fixtures, added-volume accounting, support contact checks, candidate slicer validation, failure reproduction, dimensional fit checks.

**Exit gate:** On a wall-mounted hook and one support-heavy fixture, show before/after support visualization and actual slicer metrics. Do not declare improvement when generated features increase overall cost.

### Phase 6 — Candidate ranking, comparison viewer, and Bambu export (MVP gate)

**Build:** Multi-objective candidate ranking (filament, support waste, print time, dimensional constraints); side-by-side and transparent original/optimized 3D views; geometry difference overlay; support and sliced-layer views; Pareto alternatives; machine-readable and human-readable reports; optimized STL and Bambu-compatible 3MF/preset export.

**Tests:** Ranking math and Pareto correctness, deterministic seeds, no-policy-bypass tests, exported file validation, **open and re-slice in actual Bambu Studio**, UI end-to-end workflows, measured benchmark protocol on three objects.

**Exit gate / R1:** Import → protect regions → optimize → inspect results → compare slice metrics → export → open in Bambu Studio succeeds on all required benchmark classes. The report includes negative results when there is no improvement.

### Phase 7 — Mounting, load definition, FEA, and mechanical constraints

**Build:** 3D face/area selection for wall attachment, screw/bolt contact, unsupported/hanging regions, load-bearing surfaces, applied mass/force/pressure/torque, gravity direction, load cases and combinations; stress, principal tension/compression, strain, displacement, and reaction-force maps; optional simple truss analysis and thermal expansion later. Introduce FDM print-direction-dependent material profiles and safety-factor targets.

**Tests:** Boundary-condition validation, dimensional/unit tests (kg-to-newtons, pressure and torque), analytical beam/truss/solid solver cases, mesh convergence, reference-solver comparison, physical load and deflection tests of wall hooks/brackets; solver uncertainty/warnings.

**Exit gate / R2:** A wall hook can be fixed at realistic mounting regions, loaded at the hook tip, visualized with stress/deflection maps, and checked against physical tests. No unsupported safety certification claims.

### Phase 7A — Topology optimization and generative design (added 2026-11-19)

**Build:** Constraint and construct tools (design space from the model or a block, keep-solid and keep-empty bodies, supports and loads from load cases, material baseline, targets); own voxel finite-element solver; SIMP topology optimization with density filtering and optimality-criteria updates; generative variants by material fraction (later member size, load cases, print direction); smooth surface extraction and export. Details, algorithms and libraries: [topology optimization plan](TOPOLOGY_OPTIMIZATION_PLAN.md).

**Tests:** Analytic bar and cantilever solver checks, volume-fraction and passive-region invariants, symmetry, cancellation, UI flows, independent-solver comparison, printed-part tests before claims.

**Exit gate:** A wall hook's design space is optimized under its load case, exported, sliced and physically compared with the original. Results stay labelled as unverified estimates until then.

### Phase 8 — Headless automation, MCP, Cursor, and Codex

**Build:** Rust CLI parity; local MCP server using `rmcp` over stdio; project/model inspection; region policy editing; optimization and slicing jobs; previews and artifact retrieval; discovery and execution of **allowlisted** tests and benchmark suites; job status/cancellation; reproducibility manifests. Expose read-only inspection early if convenient.

**Tests:** MCP schema and protocol tests, Cursor/Codex smoke workflows, API/CLI/MCP output parity, permission checks, path traversal and untrusted-model tests, bounded resource usage, cancellation/timeouts, truthful test result propagation.

**Exit gate / R3 (agents):** Cursor or Codex can operate a benchmark from a known fixture, inspect real reports and images, run registered Rust tests, and cannot bypass protected regions or execute arbitrary shell commands through MCP.

### Phase 9 — Multi-printer / multi-slicer plugin ecosystem

**Build:** First-party versioned plugin interface and capability negotiation; a Creality Print adapter where its tested CLI/export workflow supports the selected machine; optional OrcaSlicer profiles for supported Creality machines as a **separate adapter route**; importable machine/material/process profiles; per-printer constraints, parameter mapping, validations and incompatibility warnings. Keep Bambu as default.

**Tests:** Contract conformance for each adapter, Bambu and Creality project/preset roundtrip in their target slicers, per-printer bed/temperature/speed limits, unsupported settings, plugin version compatibility, cross-printer benchmark reproducibility.

**Exit gate / R3 (printers):** The same project can choose a supported Creality configuration, receive printer-valid settings, and produce a traceable slice report. No claim of equivalence when slicers implement a setting differently.

### Phase 10 — AI assistance and advanced optimization

**Build:** Deterministic search first (orientation sweeps, heuristics, evolutionary/multi-objective algorithms). Add optional AI suggestions for region strategies, lattice selection, candidate interpretation and load-case setup. Advanced roadmap: strength-aware graded lattices, topology optimization, solver-in-the-loop search, thermal load cases. AI proposes actions; geometry and constraint engines approve/reject them.

**Tests:** AI-off vs AI-on ablations, fixed-seed optimization regressions, prompt-injection and unsafe-action tests, evidence-linked explanations, solver/slicer verification, time-budget and failure-behavior tests.

**Exit gate:** AI-supported candidates beat or complement deterministic candidates on defined metrics without fabricating measurements or bypassing constraints. Otherwise the deterministic system remains the default.

### Phase 11 — Physical benchmark campaign, reliability, and release

**Build:** Repeatable test harness and reference fixtures; physical prints and controlled loading; benchmark dashboards; installers and updates; user documentation; model/profile compatibility registry; security and performance hardening.

**Tests:** Full unit/integration/property/fuzz/regression/E2E/physical matrix; cross-platform install smoke tests; large-model memory and cancellation tests; power loss/recovery, reproducibility checks, license review and security audit.

**Exit gate / R4:** Publish measured baseline-versus-optimized reports, caveats and failures for the mandatory fixtures; ship only the feature set that passed its compatibility, geometry preservation and safety validation gates.

---

## 4. Cross-cutting test requirements at every phase

- **Unit tests:** Geometry math, project state transitions, units, profiles, candidate scoring, load conversion, security checks.
- **Property-based and fuzz tests:** Malformed meshes, random pattern geometries, invariants of protected regions, unusual settings and project files.
- **Integration tests:** Import → transform → validate → slice → export, adapter contracts, numerical solver, MCP parity.
- **Visual regression tests:** Mesh view, support overlay, difference maps, stress maps and layer toolpaths; compare stable rasterized fixtures where suitable.
- **End-to-end tests:** Real UI workflows, CLI jobs, actual Bambu Studio/Creality Print roundtrips, Cursor/Codex MCP operations.
- **Physical engineering tests:** Real printed fit, dimensional accuracy, stiffness, deflection, failure load and print reliability; report uncertainty and sample sizes.
- **Performance benchmarks:** Optimization runtime, peak RAM, generated mesh complexity, rendering FPS, slicer turnaround and job cancellation latency.

**Continuous integration rule:** Each pull request runs fast tests and representative fixtures; nightly jobs run broader geometry fuzz/regression and slicer integration; tagged releases require complete benchmark artifacts and approved physical-validation evidence for structural claims.

---

## 5. Mandatory benchmark objects and comparison protocol

| ID | Object | Main objective | Functional constraint |
|---|---|---|---|
| **BM-01** | Wall-mounted hook | Minimize mass and support while retaining load capacity | Wall-contact and screw regions, hook engagement, service load |
| **BM-02** | Wall remote-control holder | Pattern walls and reduce filament/time | Remote clearance, mounting dimensions, required shelf geometry |
| **BM-03** | Wall-mounted shelf bracket | Test high-load structures and graded reinforcement | Mounting geometry, shelf interface, stiffness and load limits |

**Required comparison groups:**

| Group | Geometry | Print settings | What it isolates |
|---|---|---|---|
| A | Original downloaded or supplied design | Fixed baseline | Baseline |
| B | Original unchanged | Best allowed slicer tuning | Slicer-only benefit |
| C | Published or manually optimized functionally equivalent reference | Fixed baseline | Existing optimized design comparison |
| D | DPO geometry-optimized | Fixed baseline | Geometry algorithm contribution |
| E | DPO geometry-optimized | DPO-selected settings | Full system contribution |

Add optional ablations for **without lattice patterns**, **without support-reducing added geometry**, and **without AI**. Capture source/license and input hash for each model; do not imply that unrelated optimized models are identical controls.

**Metrics:** model/support/sacrificial filament (g), total filament (g), estimated and actual print time, material cost, print success rate, support removal effort, functional dimensions, peak stress (with stated solver assumptions), physical deflection, failure load, strength-to-mass ratio, optimization runtime, and peak memory.

**Benchmark acceptance:** Every result is supported by source artifacts and pinned printer/material/process/software versions. Any performance gain must preserve stated functionality and applicable load constraints. A model that fails a hard constraint is *not* an accepted optimization, even if it prints faster.

**Physical study baseline:** Start with at least 3 specimens per candidate/load case for exploratory testing; increase sample sizes for release claims and report dispersion/limitations. Never report simulated results as actual print outcomes.

---

## 6. MVP definition and explicit exclusions

### R1 MVP must do

1. Import and show original 3D mesh.
2. Set editable, external-frozen/internal-editable, fully locked and slicer-only regions.
3. Generate printable honeycomb/graded and selected lightweight variants.
4. Evaluate rotations, supports, toolpaths, estimated build time, and filament use through a real slicer.
5. Compare original and optimized meshes side-by-side and through a geometry-difference overlay.
6. Preserve functional geometry and provide clear errors for infeasible candidates.
7. Export STL, reports, and verified Bambu-compatible 3MF/settings.
8. Run unit/integration/E2E tests and report A/B/D/E on the three required objects; C when available or manually created.

### Not prerequisites for R1

- AI cloud integration, advanced FEA, thermal expansion, validated topology-optimization results (Phase 7A delivers unverified estimates only), validated mechanical safety prediction, full Creality support, complete agent automation, or a custom slicer.

These remain planned features in later releases; the underlying APIs should allow them without major redesign.

---

## 7. Architecture and dependencies at a glance

```mermaid
flowchart LR
    UI[Desktop UI / 3D Viewer] --> CORE[Shared Rust Engine]
    CLI[CLI] --> CORE
    MCP[Cursor / Codex via MCP] --> CORE
    CORE --> MESH[Mesh + Region Policy]
    CORE --> OPT[Geometry + Search]
    CORE --> SIM[FEA / Load Solver]
    CORE --> ADAPTER[Printer / Slicer Adapter API]
    ADAPTER --> BAMBU[Bambu / Orca path - default]
    ADAPTER --> CREALITY[Creality path - optional plugin]
    CORE --> ART[3MF / STL / Reports / Previews]
```

**Ordering dependencies:** Phase 0 before all modules; Phase 1 before surface selection; Phase 2 before any automatic geometry change; Phase 3 before trustworthy material/time ranking; Phases 4–5 before the complete optimizer; Phase 6 before R1; Phase 7 before claims of strength-aware material removal; the shared engine and CLI precede agent MCP; stable adapter contracts precede Creality compatibility claims.

---

## 8. Original foundation sequence (historical)

The current sequence is in [status and next steps](STATUS_AND_NEXT_STEPS.md).
These original foundation actions are not the current backlog; slicer execution
still requires a new explicit request.

1. Freeze the Rust workspace layout and versioned project/region-policy schemas.
2. Select one licensed fixture each for BM-01, BM-02, and BM-03, recording original source links and hashes.
3. Build a minimal import + 3D viewer + region selection proof of concept.
4. Establish a pinned headless slicer baseline for the A1 Mini before implementing optimization scoring.
5. Write acceptance tests for frozen-surface preservation **before** adding lattice or support-reduction algorithms.

---

## 9. Related specification documents

- `Dhorix_Print_Optimizer_SRS_v0.1.md` — product and engineering requirements.
- `Dhorix_Print_Optimizer_Testing_Benchmarking_Plan_v0.1.md` — detailed test cases, fixture protocols and report schemas.
- `Dhorix_Print_Optimizer_Agent_MCP_Integration_Spec_v0.1.md` — Cursor/Codex MCP contracts and security model.

This roadmap consolidates those documents with the subsequently requested load-definition, wall mounting, hanging-surface, and applied-force functionality. **All milestones are proposed; none is marked implemented without measured evidence.**

## 10. Implementation progress — 19 November 2026

See [status and next steps](STATUS_AND_NEXT_STEPS.md) for the current one-page summary.

| Part | Current state | Next required work |
|---|---|---|
| Phase 0 foundation | Rust workspace, versioned project/source records, CI definition, synthetic fixtures and deterministic configuration implemented | Hosted CI evidence, geometry-kernel proof of concept and release dependency review |
| Phase 1 import/viewer | STL/OBJ and bounded Core 3MF subset import, native egui/wgpu viewport, orbit/pan/zoom, solid/wireframe/normal views, diagnostics, face inspection and OBJ copy export implemented and locally checked | BM-01/02/03 exact-source import/render/roundtrip checks completed locally; headless interaction and 250k-triangle boundary tests pass; OS/platform, sustained fuzz and instrumented performance qualification remains |
| Phase 2 region control | Face/patch/shell selection, interpolated point and adjustable sampled area brushes with bounded work and cancellation, bounding-box policy editing and selection clearance boxes, bounded undo/redo, schema-2 named face sets and .dpo save/open, bounded union-of-boxes preflight and selection coverage inspection | Face-based permission enforcement, broader coverage qualification, precise protected features and frozen-boundary acceptance |
| Phases 3–6 optimization MVP | Orientation/proxy-Pareto screening, ordered orientation-objective history, user-declared printer constraints and manual parameter lists/trials and user-reported estimate comparisons exist | Qualified machine/material/process presets, slicer adapter contracts and measurements, region-preserving redesign, comparisons and Bambu roundtrip |
| Phase 5 support-aware search | Overhang map, bridge candidates, vertical support landing, free-angle orientation suggestions, footprint squaring, support-mark stack objective, `dpo support-map`; add/cut primitive bodies with own mesh booleans and 3MF export | Chamfer/rib/gusset/teardrop features, added-volume accounting, slicer metrics for the exit gate |
| Phase 7 loads | Load cases on named face sets (fixed, mass, force, pressure) with rigid-body reactions and project persistence | Stress/displacement maps, independent solver and physical tests |
| Phase 7A topology / generative | Own voxel SIMP solver with keep regions, design space options, generative fraction variants, preview, smoother density extraction, permission-checked Model use, workspace persistence, optional density projection, experimental source-direction voxel support filtering, independent weighted load cases and 3MF export ([plan](TOPOLOGY_OPTIMIZATION_PLAN.md)) | Extracted-surface overhang qualification, faster solves, validation |

The current implementation sequence is in [status and next steps](STATUS_AND_NEXT_STEPS.md): T6, workspace persistence, T7 density projection, weighted load cases and experimental voxel support filtering are implemented; extracted-surface overhang qualification and faster solves are next. Native viewer, bounded 3MF import, source-frame permission editing, named face sets, body booleans and topology variants are implemented with explicit limits. [Local fixture evidence](PHASE1_BENCHMARKS.md) does not close platform, sustained fuzzing or performance qualification. Face-based permissions, exact frozen-boundary validation and slicer-backed optimization remain open. See [implementation evidence](IMPLEMENTATION_STATUS.md) and [desktop usage](DESKTOP_VIEWER.md). This table does not close any phase's full exit gate.

### Desktop workflow decision — 2026-11-03

Large-model picking now uses a background-built spatial index. Differential tests
preserve exact face IDs, and the 250,000-triangle grid has instrumented query-work
checks. Scene preparation has cancellation checkpoints. See [indexed picking
evidence](DESKTOP_VIEWER.md#indexed-face-picking); full Phase 1 memory, latency,
platform, and sustained-load qualification remains open.

The user-facing toolbar order is **Model → Optimization → Inspection → Structural Analysis → Printer Parameters → Export**. Section Analysis is a separate toolbar panel available alongside every stage, per the updated user-directed workflow. The Inspection stage (user request, 2026-11-04) adds sampled mirror-symmetry deviation and a display-only turntable showroom; it is a geometric review aid within the Phase 1/2 inspection scope, not a structural or deformation solver, and it does not reorder phase gates. Final printer-parameter tuning belongs after model analysis, with export last. Preserve [this workflow](WORKFLOW.md) for future tools. Engineering phase dependencies remain unchanged; pending solvers and slicer-backed optimization must be labelled honestly.
