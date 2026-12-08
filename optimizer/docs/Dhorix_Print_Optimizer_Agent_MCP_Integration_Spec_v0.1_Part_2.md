# Dhorix Print Optimizer — workflows, verification, and acceptance (sections 7–16)

Continuation of [Dhorix_Print_Optimizer_Agent_MCP_Integration_Spec_v0.1](Dhorix_Print_Optimizer_Agent_MCP_Integration_Spec_v0.1.md). Section numbering is preserved.

# 7. Agent workflows

## 7.1 Workflow A — Inspect and optimize an imported design

**User instruction example:** “Optimize this wall-mounted remote shelf for my A1 Mini. Freeze the mounting surface and screw holes; redesign only the side walls using graded honeycomb. Minimize material and supports and compare print times.”

1. Agent calls `dpo_get_capabilities` and `dpo_list_printer_profiles`.
2. Agent imports the approved source using `dpo_import_model`, then inspects it.
3. Agent calls `dpo_list_regions`; if side-wall boundaries are ambiguous, it requests a preview/confirmation instead of guessing.
4. Agent applies/requests the following region policies:
   - Backplate external surface: **frozen shell; internal changes allowed**.
   - Screw holes and mating dimensions: **fully locked**.
   - Side walls: **fully editable** within recorded limits.
   - Remote pockets/contact clearances: **frozen or fully locked** as needed.
5. Agent first obtains a **baseline slice** under an identified pinned preset.
6. Agent submits constrained candidates using graded honeycomb, ribs/gussets, printable chamfers, orientation and localized infill (when supported).
7. DPO rejects candidates violating geometric locks or slicer/structural constraints.
8. DPO slices the candidates, measures total filament/support/time, and ranks feasible designs.
9. Agent retrieves geometry-difference, support-preview and layer-summary artifacts.
10. Agent exports a new project in supported Bambu Studio format and runs a roundtrip smoke test.
11. Agent reports values **with source labels**, warnings and references to raw reports. Human chooses final design.

## 7.2 Workflow B — Run tests with Codex after a Rust code change

**User instruction example:** “I changed the honeycomb generator. Use DPO's MCP interface to run tests and show whether our wall hook benchmark regressed.”

1. Codex implements or reviews the source changes.
2. Calls `dpo_run_tests` for `lattice_unit`, `mesh_invariants`, `region_policy_contract`.
3. Calls `dpo_run_tests` for slicer contract/integration suites if relevant.
4. If all gates pass, calls `dpo_run_benchmark` on BM-01 hook with the pinned fixture/profile.
5. Polls `dpo_get_job` until completed and retrieves actual results.
6. Compares against committed baseline with pre-registered tolerances.
7. Produces a concise report: tests executed, failures with reproduction IDs, filament/support/time deltas, geometry lock results, and benchmark artifact paths.
8. If failed, proposes a source fix and **reruns** the affected suites. It must not simply change snapshots/thresholds to make tests pass without review.

## 7.3 Workflow C — Select Creality printer/slicer plugin

1. Call `dpo_list_printer_profiles` and `dpo_get_slicer_capabilities`.
2. Choose an installed Creality Print adapter and compatible printer/nozzle/material/process profile.
3. If profile or feature is missing, report unsupported capability and required installation. **Do not silently fall back** to Bambu settings.
4. Slice and optimize inside the same Creality profile for fair comparisons.
5. Export native/compatible settings only for features explicitly supported by the adapter and verify by reopening in the target slicer when available.
6. Preserve a machine-readable record of any feature approximations or dropped settings.

## 7.4 Workflow D — Structural optimization with an FEA map

1. Human specifies anchor faces, forces, constraints, material calibration/anisotropy and safety targets.
2. Agent requests truss/FEA analysis; server validates dimensions, solver capability and boundary conditions.
3. Solver returns displacement, stress/strain, possible weak regions and uncertainty flags.
4. Agent proposes denser lattice/extra ribs near load paths and material reduction elsewhere.
5. DPO runs FEA again on generated candidates and rejects those violating declared hard thresholds.
6. Agent compares **simulated** results and recommends physical load validation; it never calls simulation a certified safe load.

## 7.5 Workflow E — Physical benchmark assistance, not autonomous printing

Agent can create a **print test plan**, specimen labels, calibration checklist, printable project, operator measurement form and benchmark manifest. A human performs printing, dimensional checks and load testing. Physical outcomes enter the project only through a validated, attributable measurement-import process; simulated and slicer data remain separate.

---

# 8. Benchmarking through MCP

Use the existing **DPO-QA-001** benchmark methodology; this document adds an **agent-driven execution layer** and does not replace it.

## 8.1 Required benchmark objects

| ID | Object | Required optimization | Protected constraints |
|---|---|---|---|
| **BM-01** | Wall-mounted hook | Investigate material-reducing rib/cutout geometry and print orientation; test strength-to-weight. | Screw positions, wall contact face, hook opening and load path. |
| **BM-02** | Remote holder / remote shelf | Graded/distorted honeycomb, localized infill, support-reducing shape edits. | Remote fit, pocket/contact surfaces, screw holes, mounting plane. |
| **BM-03** | Wall shelf bracket | Load-aware ribs/gussets and topology reduction with declared forces and FEA. | Shelf contact surfaces, wall mounting, required strength and deflection. |

Fixture URLs/selection and licensing checks remain in DPO-QA-001. Not every hook will have removable supports to save; if the baseline requires zero supports, that metric is not improvable. Physical-strength benchmarks require comparable material, print orientation and machine calibration.

## 8.2 Comparison arms (mandatory where applicable)

| Arm | Description |
|---|---|
| A | **Original** geometry + baseline process profile. |
| B | **Slicer-only** improvement on original mesh. |
| C | **Manual/external optimized** functionally equivalent design, if one exists. |
| D | **DPO geometry-only** changes + *same* baseline process profile. |
| E | **DPO full** geometry + legal process optimization. |

The same environment and pinned tools must be used within each comparison family. When C is unavailable or not equivalent, mark `N/A` with a reason. Compare D against A to isolate geometry effects; compare E against appropriate end-to-end baselines to assess combined system benefit. Keep Bambu and Creality trials separate.

## 8.3 Metrics and formulas

| Metric | Definition | Evidence |
|---|---|---|
| Total filament (g) | Slicer-extruded model + supports + brim/raft + sacrificial model features (when present). | Pinned slicer artifact. |
| Model filament (g) | Material attributed to printed model geometry, including any non-detached temporary features. | Pinned slicer artifact. |
| Support filament (g) | Material for generated slicer supports; **separate** from sacrificial geometry. | Pinned slicer artifact. |
| Estimated print time (s) | Slicer's predicted machine/toolpath time. | Pinned slicer artifact. |
| Actual print time (s) | Human-logged machine start/end (if physically printed). | Print log and operator evidence. |
| Build-volume fit | Axis-aligned dimensions/orientation and machine exclusion checks. | Printer adapter validation. |
| Frozen-shell deviation (mm) | Maximum measured deviation from protected reference surface. | Geometry validator artifact. |
| Strength/deflection | Simulated FEA metric or actual physical measurement, separately identified. | Solver manifest or test record. |
| Agent execution time | End-to-end wall clock for discovery -> jobs -> report; split tool overhead from actual solver/slicer time. | Tool trace. |
| Tool call overhead | p50/p95 latency of read-only tools and job submission/status calls. | MCP trace with platform/hardware. |
| Reproducibility | Same hashes/outputs within declared tolerance when rerun with pinned seed/profiles. | Reproduce-run diff report. |

```text
filament_saved_pct = 100 * (baseline_total_g - optimized_total_g) / baseline_total_g
print_time_saved_pct = 100 * (baseline_time_s - optimized_time_s) / baseline_time_s
support_saved_g = baseline_support_g - optimized_support_g
```

If a denominator is zero, the percentage is `N/A`, not infinity. Negative savings are regressions. Do not sum percentages across objects; report per-object data and clearly specified aggregate statistics.

## 8.4 Agent-driven benchmark report schema

Each `dpo_run_benchmark` must create `benchmark-result.json` with:

- IDs and immutable source/model hashes; original model author/license and source page where applicable.
- Fixture revision and full environment manifest.
- Arm A–E metric table including `status: completed | not_applicable | failed | skipped`.
- Hard-constraint pass/fail for every arm.
- Test/simulation/physical evidence type, reference IDs and provenance.
- Candidate Pareto status, selected objective weights and random seed.
- 3D model diffs, support screenshots/layer overlays and raw slicer outputs.
- Statistical summaries and uncertainty/replicate count when relevant.
- Regression gate status: `pass`, `fail`, `inconclusive` with reasons.

**No synthetic numbers may be labeled as benchmark results.** A fixture without input files, slicer executable, solver, or proper authorization must fail/skip with an explicit reason.

---

# 9. Test-driven delivery plan for the agent interface

## Phase M0 — API contract and fixture foundation

**Build:** core service DTOs, project revisioning, artifact IDs, test registry, synthetic mesh fixtures, baseline CLI.

**Tests:** typed-schema generation, semantic-version compatibility, JSON roundtrip, zero/invalid input, path and size limits, data provenance, frozen-region fixture invariants.

**Pass gate:** CLI and direct Rust service API produce equivalent outputs for synthetic fixtures. Changes to schemas require documented migration/version bump.

## Phase M1 — Local MCP read-only foundation

**Build:** `rmcp` stdio server; capabilities, list projects, model inspection, profile discovery, log/artifact metadata resources.

**Tests:** MCP handshake, tool discovery, resource access, stdin/stdout protocol integrity, malformed JSON, simultaneous clients, unauthorized resource IDs, no stdout contamination, Cursor/Codex smoke tests.

**Pass gate:** both agents can call `dpo_get_capabilities` and inspect a known fixture without opening the desktop UI; read-only mode cannot mutate projects.

## Phase M2 — Safe edits, optimization and slicing

**Build:** project import, revision-checked region policy changes, candidate generation, optimization jobs, slicer plugins, previews, export.

**Tests:** protected-region property tests, random meshes, geometry non-regression, invalid transforms, cancellation, repeatability, Bambu 3MF roundtrip, unsupported Creality feature errors.

**Pass gate:** agent creates candidate while frozen geometry remains within tolerance; output is slicer-validated; hard constraints can never be bypassed.

## Phase M3 — Agent test orchestration and benchmarks

**Build:** test suite discovery/run, job polling, benchmark execution, result retrieval, repro manifests, metrics diffs.

**Tests:** test-runner allowlist, filters, timeout, exit-code propagation, absent fixture, fake-success detection, A–E comparison reproducibility, benchmark archive verification, malicious report/path inputs.

**Pass gate:** Codex and Cursor independently run tests and BM-01/BM-02/BM-03 with pinned profiles, and report genuine run states and source artifacts (actual results may show regressions).

## Phase M4 — Structural and advanced agent flows

**Build:** FEA/truss integration, AI recommendations with citations to run evidence, load-aware lattice search, optional remote HTTP MCP.

**Tests:** solver golden cases, FEA vs reference solutions, load/fixture validation, anisotropy warnings, security tests, remote authentication, networking disabled by default, prompt-injection adversarial tests.

**Pass gate:** tool reports solver uncertainty honestly, enforces policies, and emits traceable stress maps. Physical load testing remains a separate human-operated process.

## Phase M5 — Production quality and plugin ecosystem

**Build:** platform installers, per-user workspace isolation, adapter SDK/schema, Creality plugin maturity, signed releases, supportability.

**Tests:** cross-platform CI, release artifact smoke tests, plugin sandbox tests, auth/capability negotiation, degradation behavior when slicers are missing, observability and log redaction.

**Pass gate:** release candidate satisfies DPO-QA-001 criteria and the compatibility matrix; no critical security issues or unresolved hard-constraint violations.

---

# 10. Detailed MCP testing matrix

| Test ID | Scenario | Expected result | Automation |
|---|---|---|---|
| AT-001 | Cursor connects over stdio | Server initializes; advertised tools readable. | Cross-client smoke |
| AT-002 | Codex connects over stdio | Server initializes; tools/resources work. | Cross-client smoke |
| AT-003 | Binary emits a log message | stderr receives log; stdout remains protocol-only. | Integration |
| AT-004 | Unsupported tool version | Structured capability or version error. | Contract |
| AT-005 | Invalid STL / malformed 3MF | Safe failure; no crash or filesystem escape. | Fuzz |
| AT-006 | Import path outside workspace | Explicit `UNAUTHORIZED_PATH`. | Security |
| AT-007 | Agent proposes changing frozen screw face | Rejected; original unchanged. | Policy regression |
| AT-008 | Frozen shell with internal infill enabled | External shell passes deviation test; internal strategies only change if adapter supports them. | Geometry/slicer contract |
| AT-009 | Full lock vs overlapping editable region | Full lock wins deterministically. | Property-based |
| AT-010 | Region edit with stale revision | `REVISION_CONFLICT` and no mutation. | Concurrent edit |
| AT-011 | Agent attempts unsupported Creality preset field | Error or declared approximation, never silent unvalidated export. | Plugin contract |
| AT-012 | Model already slices without supports | No fictitious support savings; zero stays zero. | Benchmark regression |
| AT-013 | Slicer crashes mid-job | Job fails, logs retained, temp files handled safely. | Integration |
| AT-014 | Long optimizer exceeds budget | Cancel/timeout, no unbounded resource usage. | Reliability |
| AT-015 | Agent cancels active job | Cooperative cancellation; consistent partial artifact state. | Integration |
| AT-016 | Retrying same idempotent request | No unintended duplicate project or overwritten model. | Contract |
| AT-017 | MCP client disconnects | Job remains recoverable or ends according to declared policy. | Recovery |
| AT-018 | Untrusted model name contains instructions | Treated only as data; no permission change or shell execution. | Security |
| AT-019 | Test suite filter matches no tests | Explicit `no_tests_executed`; no misleading pass. | Runner regression |
| AT-020 | Agent reports physical print not performed | Physical field remains absent/`not_performed`. | Provenance |
| AT-021 | Benchmark source/license missing | Skip/fail and report missing provenance. | Benchmark contract |
| AT-022 | Optimized model saves filament but violates load constraint | Reject candidate as infeasible. | Engineering regression |
| AT-023 | Report download references other project | Access rejected. | Authorization |
| AT-024 | Optional HTTP server starts unauthenticated on public interface | Refuse startup / fail security gate. | Security |
| AT-025 | GUI and MCP modify same project simultaneously | Revision/transaction logic prevents lost writes. | Concurrency |
| AT-026 | Export then reimport Bambu 3MF | Geometry/presets verified within supported field contract. | E2E |
| AT-027 | Two pinned reruns differ outside tolerance | Reproducibility test fails with diff artifact. | CI |
| AT-028 | Agent selectively omits failed benchmark arm | Report marks arm failed/skipped; never silently excluded. | Integrity |
| AT-029 | Support visualization differs from slicer generation | Preview/metadata validator flags mismatch. | Visualization regression |
| AT-030 | Test command injection in filter/suite ID | Sanitized/rejected; no arbitrary subprocess spawned. | Security |

**CI minimum:** PRs run Rust unit/contract/policy tests and read-only MCP tests; nightly runs fuzz + integration + three-object slicing benchmarks; release candidates run full cross-client smoke and applicable physical validation gates. Cadence may be adjusted to infrastructure cost, but no test category is dropped silently.

---

# 11. Security, authority and safety requirements

**Threat model:** the agent, prompts, imported models/archives, third-party mesh metadata, logs, and MCP responses can contain attacker-controlled text or unexpected data. Read permission does not grant permission to execute external code or overwrite original models.

1. **Workspace allowlist:** only designated project and artifact directories; canonicalize paths, reject symlink escape and `..` traversal; place imported data in sandboxed per-project storage.
2. **Least privilege:** read-only by default; separate scopes for import, region edits, optimization, tests, exports and physical-printer control (disabled initially).
3. **Explicit approvals:** require human confirmation for changing region policies, overwriting an existing artifact, enabling remote MCP, extensive compute budgets, or any future printer actuation. A host UI approval is helpful but not sufficient; DPO enforces it itself.
4. **No arbitrary code execution:** never expose `exec`, `shell`, `eval`, arbitrary subprocess/command input, unbounded plugin paths, or arbitrary G-code send via MCP.
5. **Safe plugins:** signed/trusted adapter manifest where practical, declared binary location/version, parameter allowlists, checksum verification, restricted file/workspace paths. External slicers run with resource/time constraints where possible.
6. **Confidentiality:** local-first default; external AI providers and model uploads require separate opt-in with data-disclosure summary; redact proprietary paths/secrets in logs/reports.
7. **Artifact integrity:** append-only/versioned output and SHA-256 checksums; protect original source models; import/export operations atomic where feasible.
8. **Resource limits:** per-run max input size, triangle count, wall clock, RAM, disk, CPU concurrency and candidate count; reject excessive 3MF decompression and ZIP bombs.
9. **Concurrent clients:** project revision/locks, ownership-scoped jobs and artifact access, cancellation rights and audit trail.
10. **Network controls:** use stdio first; optional HTTP binds to loopback by default, authenticates requests, validates origins/CSRF-related assumptions, and never publicly exposes a raw file server.
11. **Protocol security:** validate tool inputs against schema and output against declared response types; no raw prompt injection from imported model metadata gets privileged treatment.
12. **Engineering safety:** physical print/load strength remains unknown until checked; the server cannot assert a certified load or safe installation based only on inferred properties.

## 11.1 Tool risk tiers

| Tier | Examples | Default behavior |
|---|---|---|
| R0 — Read | inspect model, list profiles, status/reports | Allowed within authorized project. |
| R1 — Bounded compute | slice preview, analyze printability | Allowed within quotas; confirm if cost exceeds policy. |
| R2 — New artifacts | candidate generation, optimization, export new files | Require project write permission, versioned outputs, explicit resource budgets. |
| R3 — Policy changes / destructive | alter protection rules, overwrite/delete, change printer target unexpectedly | Human approval + audit; prefer dry run. |
| R4 — Physical or network action | send a print job, connect remote server, install executable plugin | Disabled by default; future separately authorized feature. |

---

# 12. Reliability, observability and performance

| ID | Requirement | Verification |
|---|---|---|
| NFR-AG-001 | Stdio server must never write non-protocol text to stdout. | Protocol integration test. |
| NFR-AG-002 | Read-only tools should return compact metadata without loading entire meshes into agent context. | Response-size snapshot limits. |
| NFR-AG-003 | All long-running jobs have progress, status, cancellation, deadlines and recoverable reports. | Recovery tests. |
| NFR-AG-004 | Tool requests/results have stable request ID, job ID and project revision; sensitive fields redacted. | Observability contract. |
| NFR-AG-005 | A failed slicer/solver is isolated and must not crash the desktop app or corrupt source models. | Fault injection. |
| NFR-AG-006 | Same manifest + profile + random seed yields the same deterministic result within declared tolerances. | Reproduction test. |
| NFR-AG-007 | Agent operation can be fully audited without exposing local confidential model contents to an external service. | Offline/network-disabled E2E test. |
| NFR-AG-008 | No server dependency on Cursor or Codex; other compliant MCP clients can use the tools. | Generic MCP client contract test. |

**Performance measurements** (targets to be set after profiling, not claimed results): tool-discovery latency; model inspection time by triangle count; candidate-generation throughput; individual slicer runtime; FEA runtime; job queue delay; per-client memory overhead; benchmark throughput; artifact transfer size; p50/p95 tool latency.

---

# 13. AI reasoning layer vs engineering algorithms

| Responsibility | Agent / optional AI | DPO deterministic engine / solver |
|---|---|---|
| Understand goal, propose constraints | Yes | Validate constraints |
| Select region names | May propose | Verify actual geometry/face mask and required confirmation |
| Suggest honeycomb vs ribs | Yes | Generate mesh and check hard constraints |
| Predict filament and build time | Must not invent | Run supported slicer and parse real outputs |
| Compute tension, compression, stress and strain | May interpret | Validated truss/FEA solver with declared boundary conditions |
| Decide Pareto trade-offs | May explain preferences | Calculate objective metrics and feasible candidate ranking |
| Test implementation | May initiate and interpret | Execute recorded actual test suites and benchmark harness |
| Report physical test success | May summarize evidence | Require operator-imported measured results |

**Future AI features:** experimental strategy selection, iterative Bayesian optimization, surrogate-model ranking for expensive simulations, and natural-language explanations of candidate trade-offs. Any model-based prediction must declare uncertainty, model version, training-data provenance where relevant, and remain subordinate to actual slicing/FEA/validation gates.

---

# 14. Acceptance criteria

A release may claim **agent-driven MCP support** only when all applicable criteria pass:

1. **AC-MCP-01:** Cursor and Codex can discover and invoke the DPO server over local stdio using documented configurations.
2. **AC-MCP-02:** Core operations work in a headless process with the desktop closed.
3. **AC-MCP-03:** Tool contracts and schemas are versioned; errors are typed and actionable.
4. **AC-MCP-04:** A client can import a synthetic model, inspect regions, request a bounded optimization, poll, and retrieve model/report artifacts.
5. **AC-MCP-05:** Frozen shell and fully locked regions retain defined invariants through all agent-initiated transformations.
6. **AC-MCP-06:** Slicer metrics are retrieved from actual adapter runs, never fabricated or inferred from geometric volume alone.
7. **AC-MCP-07:** A report distinguishes estimated/simulated/physically measured values and logs missing evidence.
8. **AC-MCP-08:** Codex (or another MCP client) can trigger registered unit/integration suites, receive failures, and reproduce an issue.
9. **AC-MCP-09:** The benchmark runner supports BM-01, BM-02 and BM-03, with A–E comparisons where available and comparable.
10. **AC-MCP-10:** Bambu A1 Mini is the default; selecting an installed Creality adapter uses Creality-specific capabilities, profiles and exports.
11. **AC-MCP-11:** All test and optimization jobs respect quotas, cancellation and workspace permissions.
12. **AC-MCP-12:** An agent cannot invoke arbitrary host shell commands, traverse unauthorized paths, alter a full lock without approval, or overwrite an original by default.
13. **AC-MCP-13:** The program provides usable reports even if no AI provider is configured, no network is available, or no desktop UI is running.
14. **AC-MCP-14:** CI tests the MCP protocol, tool contracts and benchmark automation; test failures block a release under DPO-QA-001 gates.
15. **AC-MCP-15:** Configuration and tool versions validated against pinned Cursor, Codex, Rust MCP SDK and slicer versions are documented in a compatibility manifest.

---

# 15. Recommended implementation order and decisions

## 15.1 First implementation slice (vertical MVP)

Implement this end-to-end path before attempting dozens of tools:

```text
Import STL -> Inspect -> Read protected regions -> Baseline slice
  -> Generate 2–3 allowed variants -> Slice -> Validate -> Compare
  -> Export new model + report -> Run corresponding regression tests
```

Expose the path through direct Rust APIs, `dpo-cli`, and **the same MCP server**, with only a small initial tool set: capabilities, import, inspect, region discovery, optimize, get job, get report, run tests.

## 15.2 Product decisions to maintain

- **Rust native**, local-first, modular; MCP is a first-class integration, not a separate codebase.
- **Bambu Lab** is the default profile, not the only supported manufacturer.
- **Creality** arrives via a slicer/printer plugin capability interface rather than special cases in the optimizer.
- **Geometry protected regions** and **interior-only modifications** remain strict hard constraints.
- **No unsupported claims:** FEA is simulation; a slicer time is an estimate; agent text is not a measurement.
- **Testing and benchmarking are product features**, not only internal development work.

---

# 16. Reference sources and verification notes

The following are official reference documentation as checked on **03 November 2026**. They explain available protocol capabilities, not a claim that DPO's planned MCP integration has already been built.

1. [Model Context Protocol official Rust SDK (rmcp)](https://github.com/modelcontextprotocol/rust-sdk) — Rust server/client, stdio and Streamable HTTP transports.
2. [MCP Rust SDK API](https://docs.rs/rmcp/latest/rmcp/) — tool macros and transport feature flags.
3. [Cursor MCP documentation](https://cursor.com/docs/mcp) — local/project MCP configuration and supported transports.
4. [OpenAI/ChatGPT and Codex MCP connection documentation](https://learn.chatgpt.com/docs/extend/mcp) — Codex CLI and `config.toml` usage, supported transports and capabilities.
5. [OpenAI Developer Docs MCP quickstart](https://developers.openai.com/learn/docs-mcp) — published Codex and Cursor configuration examples.
6. [MCP Tasks Extension](https://tasks.extensions.modelcontextprotocol.io/) — optional client/server long-running task compatibility.
7. [DPO-SRS-001](./Dhorix_Print_Optimizer_SRS_v0.1.md) — baseline product and geometry preservation requirements.
8. [DPO-QA-001](./Dhorix_Print_Optimizer_Testing_Benchmarking_Plan_v0.1.md) — detailed baseline test suites, fixture URLs/licensing checks, benchmark procedures and release gates.

**Implementation reminder:** Newer MCP revisions and clients may support task extensions, apps, or other protocol features. Base requirements on common tool/resource/prompts support first, negotiate optional capabilities at runtime, and continuously test against the actual released Cursor/Codex versions.

---

## Appendix A. Suggested CLI parity commands

The CLI syntax below is a proposal for implementation, not a presently usable command line.

```bash
dpo inspect --project prj_remote_shelf --model mdl_original --json
dpo regions list --project prj_remote_shelf --json
dpo optimize --manifest ./runs/shelf.json --json
dpo jobs get job_0083 --json
dpo validate --candidate cnd_17 --json
dpo benchmark run --fixture BM-01-wall-hook --profile bambu-a1-mini-0.4 --json
dpo tests list --json
dpo tests run --suite region_policy_contract --json
dpo reproduce --manifest ./runs/run-manifest.json --json
```

CLI and MCP must share input schemas and response normalization. Keep interactive GUI prompts disabled in non-interactive modes; return a structured `APPROVAL_REQUIRED` error or a proposed dry-run plan instead.

## Appendix B. Example prompts for agent users

**Optimization:**

> Inspect the remote shelf STL in the DPO project. Do not change screw holes, wall-contact faces or pocket clearances. Optimize only approved side-wall regions using graded honeycomb and print-friendly ribs. Use the A1 Mini default. Slice the original and all feasible candidates, show filament/support/time deltas and failed constraints, then export the best printable candidates.

**Code validation with Codex:**

> Review the changes to the Rust lattice algorithm. Through DPO MCP, run all registered lattice and region-policy tests, then run the BM-01 wall hook benchmark and compare with the pinned baseline. Include exact failures and artifact IDs. If anything fails, suggest a fix; do not adjust thresholds without justification.

**Creality compatibility:**

> List installed Creality printer and slicer adapters. Choose the requested machine profile and report which variable-infill, support and process parameters are supported. Optimize the wall shelf bracket using that profile, export only validated compatible settings, and identify anything requiring manual slicer configuration.

**FEA-aware redesign:**

> Using my explicitly defined anchor faces, load vector and calibrated PETG properties, generate a stress/deformation map for the hook. Propose lattice/cutout options away from high-stress areas, run FEA and slicer comparisons, and reject any candidate that fails the declared deflection or strength constraint. Mark all strength results as simulation until physical testing is recorded.

---

*End of DPO-AGENT-001 v0.1.*
