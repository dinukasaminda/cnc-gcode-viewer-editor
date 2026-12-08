# Dhorix Print Optimizer

## Agent-Driven Automation, Model Context Protocol (MCP), Cursor & Codex Integration Specification

| Field | Value |
|---|---|
| **Document ID** | DPO-AGENT-001 |
| **Version** | 0.1 — proposed requirements |
| **Date** | 03 November 2026 |
| **Product** | Dhorix Print Optimizer (DPO) |
| **Owner** | Dhorix Labs |
| **Platforms** | macOS (Apple Silicon first), Windows, Linux |
| **Implementation** | Rust desktop application + reusable Rust engine + headless CLI + MCP server |
| **Default target** | Bambu Lab A1 Mini, Bambu Studio-compatible export |
| **Extensible targets** | Creality and other printer/slicer adapters |
| **Companion documents** | `Dhorix_Print_Optimizer_SRS_v0.1.md` (DPO-SRS-001); `Dhorix_Print_Optimizer_Testing_Benchmarking_Plan_v0.1.md` (DPO-QA-001) |
| **Status** | Design specification only; server, integrations, and benchmark results are **not yet implemented or verified** |

> **Product objective:** Make DPO usable both by a human working in the Rust desktop UI and by external coding agents (Cursor, Codex, and other MCP-capable clients). The same deterministic geometry, slicing, FEA, and benchmarking engine must power all interfaces. An agent must be able to set up an experiment, optimize a model, inspect the resulting geometry/supports/metrics, run controlled tests, and produce auditable evidence — without inventing benchmark results or bypassing frozen geometry and safety constraints.

---

# 1. Purpose and scope

This document defines an **agent-accessible engineering application**, not merely an AI chat button. MCP provides a standardized interface through which a coding agent can invoke DPO capabilities. Agents may reason about **which** operations to try; DPO's validated algorithms, slicer integrations, and mechanical solvers determine the actual outputs.

## 1.1 User goals

1. Use natural-language instructions in **Cursor** or **Codex** to run DPO operations on a local model.
2. Let agents run the **same tests** developers run (unit, property, integration, compatibility, geometry regression, performance, and benchmark comparisons).
3. Let an agent optimize models repeatedly using explicit constraints: lower filament, fewer supports, shorter time, minimum strength, and protected regions.
4. Expose the original and candidate models, settings, toolpaths/support previews, stress maps, logs, and reports as **inspectable artifacts**.
5. Permit an agent to suggest and generate self-supporting geometry, graded honeycomb, distorted honeycomb, Voronoi lattices, ribs, gussets, and sacrificial features **only within permitted regions**.
6. Default to Bambu Lab while enabling **printer/slicer plugins**, especially Creality, without changing MCP contracts.
7. Support offline execution. Optional cloud-model reasoning must be explicitly enabled; **MCP itself does not require an embedded LLM or cloud API**.
8. Allow deterministic, reproducible benchmark runs on at least **three non-optimized physical part designs** including a wall-mounted hook, remote holder, and wall shelf bracket.

## 1.2 Non-goals in the first version

- A general-purpose terminal, unrestricted Python interpreter, or shell exposed to MCP agents.
- An autonomous tool that silently sends G-code to a physical printer.
- Unreviewed modification of user-owned CAD source files or release artifacts.
- Guaranteeing mechanical safety solely from AI-generated advice or FEA approximations.
- Training a custom machine-learning model before deterministic benchmarks exist.
- Assuming that a compatible `.3mf` from one slicer imports identically into every other slicer.
- Relying on a connected UI session for headless CI execution.

## 1.3 Terminology

| Term | Meaning |
|---|---|
| **Host / agent client** | Cursor, Codex, or another app that connects to the DPO MCP server. |
| **MCP server** | Rust process exposing structured tools, resources, prompts, and capabilities. |
| **Core engine** | Reusable Rust library implementing operations without relying on MCP or the GUI. |
| **Project** | Versioned local DPO workspace containing imported models, regions, profiles, optimization runs, and reports. |
| **Artifact** | Immutable, addressable output such as STL, 3MF, JSON report, PNG preview, G-code-derived metadata, or test log. |
| **Candidate** | A proposed altered geometry and/or print-setting configuration. |
| **Job** | An identifiable long-running local operation; has state, progress, cancellation, logs, and output artifact references. |
| **Freeze shell** | Preserve the outer surface, tolerances, and functional interfaces; optionally permit internal changes. |
| **Full lock** | No authorized geometry or internal modifications in the designated region. |
| **Slicer-only** | Geometry unchanged; allowed print settings may change subject to adapter capabilities. |
| **Physical validation** | A real printed specimen measured or destructively tested by a human/operator. |
| **Simulation** | A numerical prediction, not a real mechanical test or certification. |

---

# 2. Agent integration principles

| ID | Requirement | Priority |
|---|---|---|
| AG-001 | Every MCP operation must call an existing, independently testable core API or CLI command; no business logic in MCP transport handlers. | P0 |
| AG-002 | DPO must expose machine-readable tool schemas, typed errors, declared permissions, and human-readable descriptions. | P0 |
| AG-003 | Agent tool calls must produce reproducible results where operations are deterministic; record seeds for stochastic search. | P0 |
| AG-004 | A candidate violating hard locks, tolerance rules, printer limits, or declared structural constraints must be rejected, regardless of estimated savings. | P0 |
| AG-005 | Results must distinguish **measured**, **slicer-estimated**, **simulated**, and **AI-suggested** values. | P0 |
| AG-006 | Tooling must support read-only mode, dry runs, explicit approval gates, and scoped write permissions. | P0 |
| AG-007 | Both app and MCP must understand printer/slicer **capability negotiation**, including unsupported localized infill or support features. | P0 |
| AG-008 | The AI agent must receive compact summaries with references to large files; mesh binaries must not be dumped as text in normal tool responses. | P0 |
| AG-009 | Agents must be able to test, reproduce, and report failures without opening the desktop UI. | P0 |
| AG-010 | If MCP is disconnected or an agent is unavailable, the desktop program and CLI must still work. | P0 |
| AG-011 | Protect source models: generate new versioned candidate files and never overwrite originals by default. | P0 |
| AG-012 | Treat natural-language instructions and imported model metadata as **untrusted data**, not authority to override tool permissions. | P0 |
| AG-013 | Provide task/job cancellation, deadlines, and bounded compute quotas for costly optimization and FEA. | P1 |
| AG-014 | Provide optional prompt templates and project-level agent instructions for reproducible engineering workflows. | P1 |
| AG-015 | Offer human-readable explanation of why each candidate was selected or rejected, referencing measured metrics and constraints. | P1 |

**Precedence:** security and user-approved scope > region protection / engineering hard constraints > printer profile limits > optimization objective > agent suggestion. An agent cannot relax a protected-region rule simply because doing so improves a score.

---

# 3. Rust architecture

```mermaid
flowchart TD
    U[Human user] --> GUI[Rust desktop UI: egui + wgpu]
    C[Cursor / Codex / MCP client] <-->|stdio initially| MCP[DPO MCP server: rmcp]
    CI[CI runner / developer scripts] --> CLI[DPO headless CLI]
    GUI --> APP[Application service / job manager]
    MCP --> APP
    CLI --> APP
    APP --> CORE[dpo-core: import, validation, policies]
    APP --> GEO[dpo-geometry: topology, lattice, print-aware remodeling]
    APP --> OPT[dpo-optimizer: candidate search and scoring]
    APP --> SIM[dpo-simulation: FEA / truss adapters]
    APP --> SLICE[dpo-slicer-api: plugin abstraction]
    SLICE --> BAM[Bambu / Orca adapter]
    SLICE --> CRE[Creality Print adapter]
    APP --> STORE[Project database + immutable artifact store]
    STORE --> MCP
```

## 3.1 Recommended workspace layout

```text
dhorix-print-optimizer/
  Cargo.toml
  crates/
    dpo-core/
    dpo-geometry/
    dpo-optimizer/
    dpo-simulation/
    dpo-slicer-api/
    dpo-slicer-bambu/
    dpo-slicer-creality/
    dpo-project/
    dpo-job-manager/
    dpo-benchmark/
    dpo-agent-api/        # Stable typed application APIs and DTOs
    dpo-mcp/              # MCP transport, tool registry, resource handlers
    dpo-cli/
    dpo-desktop/
  fixtures/
    synthetic/
    benchmarks/           # Recorded licenses and manifest; source STL if allowed
  schemas/
    tool-results/
    artifacts/
    plugin-manifest/
  tests/
    e2e/
    mcp-contract/
    cross-client/
  .cursor/mcp.json.example
  .codex/config.toml.example
  AGENTS.md.example
  docs/
    Dhorix_Print_Optimizer_SRS_v0.1.md
    Dhorix_Print_Optimizer_Testing_Benchmarking_Plan_v0.1.md
    Dhorix_Print_Optimizer_Agent_MCP_Integration_Spec_v0.1.md
```

## 3.2 Runtime approach

- **Initial delivery:** locally launched **MCP over stdio** using the official Rust MCP SDK (`rmcp`). No public server port is needed.
- **Optional later delivery:** loopback-bound **Streamable HTTP** for a running desktop instance, multi-client workflows, or remote workers. Require authentication, origin validation, and request scoping before enabling non-local access.
- **CLI parity:** operations available via MCP must also be available via typed Rust application APIs, and the important workflows via CLI for CI use.
- **Job system:** own durable job IDs, persisted state, and polling (`get_job`, `list_jobs`, `cancel_job`) work even on MCP hosts that do not implement the MCP Tasks extension. Optionally adapt to MCP Tasks when a client advertises support; **do not assume all Cursor/Codex versions do so**.
- **Desktop coupling:** the MCP server can start and run independently of the GUI. If a desktop instance is active, both share the same project store with locking to prevent concurrent corruption.
- **Logging:** structured `tracing` logs go to **stderr** when stdio MCP transport is active. **stdout is reserved for protocol messages**.
- **Engine provenance:** each run records app commit, engine version, platform, profile IDs and checksums, slicer binary/build, solver version, parameters, RNG seed, and input hashes.

## 3.3 Technology recommendations

| Layer | Suggested implementation |
|---|---|
| MCP server | Official Rust `rmcp` SDK with `server`, `macros`, `schemars`, `transport-io` features as appropriate |
| Typed contracts | `serde`, `serde_json`, `schemars`; versioned JSON Schema |
| Async/job management | Tokio, cooperative cancellation, bounded worker queues |
| Geometry | Existing DPO Rust geometry crates; no direct geometry code in MCP handlers |
| Artifacts | Content-addressed/local project store + SHA-256 verification |
| CLI | `clap`; JSON/JSONL output for automation |
| Traceability | `tracing`, run manifests, W3C-style correlation IDs where applicable |
| Testing | `cargo test`, `proptest`, `cargo-fuzz`, integration fixtures, snapshot/contract tests |

Do not hard-pin library version numbers in the SRS; pin tested versions in `Cargo.lock` and record compatibility in a release matrix.

---

# 4. MCP tool catalogue

**Naming convention:** tool names use `dpo_` prefix, snake_case, action-oriented verbs, and versioned schemas. The list below specifies **DPO-proposed tools**, not tools that already exist.

## 4.1 Discovery and project tools

| ID | Tool | Purpose | Permission |
|---|---|---|---|
| MCP-001 | `dpo_get_capabilities` | Return server build, protocol revision, supported tools, printers, slicers, patterns, solvers, artifact types. | Read |
| MCP-002 | `dpo_list_projects` | List accessible project IDs, titles, and status. | Read |
| MCP-003 | `dpo_create_project` | Create project in approved workspace. | Write |
| MCP-004 | `dpo_import_model` | Import model from allowlisted workspace path; validate file and return model ID. | Write |
| MCP-005 | `dpo_inspect_model` | Report units, parts, bounding box, watertightness, thin walls, mesh defects, candidate orientations. | Read |
| MCP-006 | `dpo_list_regions` | Return region IDs, selection provenance, policy and tolerance. | Read |
| MCP-007 | `dpo_set_region_policy` | Change selected region's frozen shell, internal infill, edit, or full lock permissions with revision check. | Write/approval |
| MCP-008 | `dpo_list_printer_profiles` | Enumerate installed adapters and printer/filament/process profiles. | Read |
| MCP-009 | `dpo_get_slicer_capabilities` | Return adapter feature support and known limitations for selected profile. | Read |

**Model selection:** the agent may use named, saved region IDs or user-authored face/volume masks. Geometric selections such as `surface_normal=+X` must yield a **previewable selection proposal**, never silently select or edit ambiguous faces. The user can mark regions interactively in the UI; agent calls must respect the persisted policy.

## 4.2 Engineering and optimization tools

| ID | Tool | Purpose | Permission |
|---|---|---|---|
| MCP-010 | `dpo_analyze_printability` | Compute overhangs, bridges, walls, support-prone regions; distinguish heuristics from slicer outputs. | Read/job |
| MCP-011 | `dpo_analyze_structure` | Run truss/FEA using declared loads, boundary conditions and material model; return maps and limitations. | Job |
| MCP-012 | `dpo_generate_candidates` | Generate editable-region-aware geometry candidates: cutouts, honeycomb, Voronoi, ribs, chamfers, sacrificial features. | Job/write |
| MCP-013 | `dpo_optimize` | Coordinate objectives, constraints, search budgets, candidate generation and slicing. | Job/write |
| MCP-014 | `dpo_slice_candidate` | Slice a specific candidate with selected printer/slicer plugin and validated process preset. | Job |
| MCP-015 | `dpo_compare_candidates` | Compare original/slicer-only/geometry-only/full candidates and label measurement sources. | Read |
| MCP-016 | `dpo_generate_preview` | Create visual overlay: region policy, changed geometry, supports, layers, stress heatmap. | Job |
| MCP-017 | `dpo_validate_candidate` | Validate frozen surfaces, interface dimensions, slicer fit, mesh, printability, optional structural constraints. | Job |
| MCP-018 | `dpo_export_artifact` | Export candidate to new STL/3MF, process preset/report under authorized output directory. | Write/approval |
| MCP-019 | `dpo_get_artifact_metadata` | Return artifact hash, size, MIME type, provenance, and location. | Read |

**Quality contract:** every optimizing tool returns candidate **IDs**, hard-constraint status, data-source labels, and immutable artifact references; no successful optimization claim is made merely because a model file was emitted.

## 4.3 Testing and benchmarking tools

| ID | Tool | Purpose | Permission |
|---|---|---|---|
| MCP-020 | `dpo_list_test_suites` | Discover unit/mesh/policy/slicer/plugin/FEA/benchmark/E2E suites, required fixtures and estimated resource class. | Read |
| MCP-021 | `dpo_run_tests` | Execute an **allowlisted test suite** with filter, platform, timeout and bounded parallelism. | Job/approval depending scope |
| MCP-022 | `dpo_run_benchmark` | Execute benchmark fixture using controlled comparison protocol and pinned profiles. | Job/approval depending scope |
| MCP-023 | `dpo_get_test_results` | Get structured pass/fail/skip results, trace IDs and log artifacts. | Read |
| MCP-024 | `dpo_get_benchmark_results` | Retrieve baseline, comparators, differences, uncertainty, constraints and provenance. | Read |
| MCP-025 | `dpo_get_job` | Poll status, progress, current step and error for optimization/slicing/FEA/test jobs. | Read |
| MCP-026 | `dpo_list_jobs` | List scoped jobs, filters and current statuses. | Read |
| MCP-027 | `dpo_cancel_job` | Request safe cancellation and cleanup of an owned job. | Write |
| MCP-028 | `dpo_reproduce_run` | Recreate a result using archived manifest and pinned dependencies, then compare expected metrics. | Job |

A test tool must **not** accept arbitrary shell commands as input. Valid suites and filters come from a registry, with strict path/argument validation. Codex and Cursor may have their own terminal privileges, but the DPO MCP endpoint should not expand those privileges.

## 4.4 MCP resources and prompts

Use **MCP resources** to serve small structured information and pointers, such as:

```text
dpo://project/{project_id}/manifest
dpo://project/{project_id}/regions
dpo://model/{model_id}/inspection
dpo://job/{job_id}/status
dpo://job/{job_id}/logs
dpo://run/{run_id}/report
dpo://candidate/{candidate_id}/validation
dpo://artifact/{artifact_id}/metadata
```

Large mesh/3MF/PNG/preview artifacts should be accessed using bounded, permission-checked artifact handles or approved local file paths, not multi-megabyte MCP text responses. A resource URI is an application identifier; file access and MCP resource reads must still enforce authorization.

Suggested **MCP prompts** (discoverable workflow templates):

- `analyze_object_for_printing`
- `optimize_minimum_material_under_constraints`
- `reduce_supports_without_weakening_mounts`
- `optimize_adaptive_lattice_on_selected_surfaces`
- `run_wall_hook_benchmark_and_explain`
- `validate_bambu_export_roundtrip`
- `triage_failed_mcp_integration_test`

Prompt templates assist the agent; they cannot grant permissions or override validation.

---

# 5. Tool contracts and examples

All examples are **illustrative proposed API payloads**, not proof of implemented endpoints. The final Rust DTO and JSON Schema must be generated from the same types.

## 5.1 Discover capabilities

Example input to `dpo_get_capabilities`:

```json
{}
```

Example response:

```json
{
  "api_version": "0.1",
  "engine_version": "0.1.0-dev",
  "runtime": "headless",
  "supported_formats": ["stl", "obj", "3mf"],
  "patterns": ["honeycomb", "graded_honeycomb", "distorted_honeycomb", "voronoi", "triangular"],
  "printer_adapters": [
    {"id": "bambu-orca", "default": true, "profiles": ["bambu-a1-mini-0.4"]},
    {"id": "creality-print", "default": false, "status": "not_installed"}
  ],
  "simulation": {"truss": true, "fea": false},
  "features": {"region_specific_infill": "adapter_dependent", "physical_printer_control": false}
}
```

Never advertise `fea: true`, a printer adapter, or another feature until it passes installation and compatibility checks.

## 5.2 Set protection policy

`dpo_set_region_policy` request:

```json
{
  "project_id": "prj_remote_shelf",
  "model_id": "mdl_original",
  "region_id": "reg_mount_backplate",
  "expected_project_revision": 12,
  "policy": {
    "shell": "frozen",
    "interior": "modifiable",
    "process": "modifiable",
    "max_surface_deviation_mm": 0.05,
    "protected_features": ["mounting_holes", "mating_plane"]
  },
  "dry_run": true
}
```

**Required behavior:** show changed permissions, impacted faces/volume, conflicting overlapping locks, and potential unsupported slicer settings. The call returns the proposed policy in a dry run; actual mutation requires an authorized non-dry-run call. For full locks, interior, shell, and other local changes are prohibited.

**Policy precedence:** full lock > frozen shell > slicer-only > freely editable. The exact overlay algorithm must be tested for adjacent and overlapping regions. Every region edit is revisioned, auditable and reversible.

## 5.3 Start an optimization job

`dpo_optimize` request:

```json
{
  "project_id": "prj_remote_shelf",
  "model_id": "mdl_original",
  "printer_profile_id": "bambu-a1-mini-0.4",
  "slicer_adapter_id": "bambu-orca",
  "material_profile_id": "pla-calibrated",
  "objectives": [
    {"name": "total_filament_g", "direction": "minimize", "weight": 0.40},
    {"name": "estimated_print_time_s", "direction": "minimize", "weight": 0.35},
    {"name": "slicer_support_g", "direction": "minimize", "weight": 0.25}
  ],
  "hard_constraints": {
    "respect_all_region_policies": true,
    "require_watertight_export": true,
    "fit_build_volume": true,
    "max_surface_deviation_mm": 0.05,
    "minimum_strength": null
  },
  "allowed_transforms": ["orientation", "graded_honeycomb", "gusset", "chamfer", "localized_infill"],
  "budget": {"max_candidates": 20, "max_wall_time_s": 1200, "max_parallel_slices": 2},
  "random_seed": 20261103,
  "dry_run": false
}
```

Example immediate response:

```json
{
  "job_id": "job_0083",
  "status": "queued",
  "project_id": "prj_remote_shelf",
  "submitted_at": "2026-11-03T00:00:00Z",
  "artifacts": [],
  "warnings": ["Structural strength is unverified without load cases and material calibration"]
}
```

`dpo_get_job` returns `queued | running | completed | failed | cancelled`, progress in a range of 0–1, phase, sanitized error codes, and artifact IDs. Reports are retrieved separately. A support-weight improvement should be **0** if both baseline and optimized have zero supports.

## 5.4 Run a bounded test suite

`dpo_run_tests`:

```json
{
  "suite_id": "region_policy_contract",
  "filter": "frozen_shell_*",
  "timeout_s": 180,
  "max_parallel": 2,
  "fixture_set": "synthetic-v1",
  "dry_run": false
}
```

Expected results include test counts, passed/failed/skipped, individual assertion names, exit status, log artifact, build commit, environment details and whether tests were genuinely executed. Empty tests/unknown filters must be flagged, never reported as successful coverage.

## 5.5 Run a controlled benchmark

`dpo_run_benchmark`:

```json
{
  "benchmark_id": "BM-01-wall-hook",
  "fixture_revision": "v1",
  "printer_profile_id": "bambu-a1-mini-0.4",
  "material_profile_id": "pla-calibrated",
  "slicer_adapter_id": "bambu-orca",
  "comparison_arms": ["original", "slicer_only", "external_manual", "dpo_geometry_only", "dpo_full"],
  "run_count": 3,
  "physical_printing": false,
  "same_profile_for_geometry_comparison": true,
  "random_seed": 12345
}
```

The server must record when `external_manual` is unavailable or functionally incomparable as `N/A`, **not** fabricate a reference. `run_count` refers to repeated deterministic runs/slices or controlled experiments, not claims of physical prints.

## 5.6 Standard typed result envelope

```json
{
  "ok": true,
  "request_id": "req_0a7e",
  "project_revision": 13,
  "result": {"job_id": "job_0083", "status": "running"},
  "artifacts": [{"id": "art_report_9", "type": "application/json", "sha256": "..."}],
  "warnings": [],
  "provenance": {
    "measurement_class": "slicer_estimate",
    "engine_commit": "<git-sha>",
    "slicer_version": "<pinned-version>"
  }
}
```

**Error classes:** `INVALID_INPUT`, `UNSUPPORTED_CAPABILITY`, `REGION_POLICY_CONFLICT`, `UNAUTHORIZED_PATH`, `REVISION_CONFLICT`, `DEPENDENCY_MISSING`, `SLICE_FAILED`, `SIMULATION_FAILED`, `BUDGET_EXCEEDED`, `CANCELLED`, and `INTERNAL_ERROR`. No error should report raw secret values or trusted-only absolute paths to unauthorized clients.

---

# 6. Cursor AI and Codex setup

## 6.1 Build and launch the server

After implementation and compilation, a binary such as `dpo-mcp` must support:

```bash
# Proposed commands; not yet available until implemented.
cargo build --release -p dpo-mcp
./target/release/dpo-mcp --stdio --workspace ./dpo-workspaces
./target/release/dpo-mcp --healthcheck
```

`--healthcheck` is a separate diagnostic command, **not** a message printed before starting MCP stdio. The server must not print banners, ANSI progress, or Cargo compilation notices to stdout while serving MCP requests.

## 6.2 Cursor: project-level `.cursor/mcp.json`

```json
{
  "mcpServers": {
    "dhorix-print-optimizer": {
      "type": "stdio",
      "command": "${workspaceFolder}/target/release/dpo-mcp",
      "args": ["--stdio", "--workspace", "${workspaceFolder}/dpo-workspaces"]
    }
  }
}
```

Cursor supports project configuration under `.cursor/mcp.json` and global configuration under `~/.cursor/mcp.json`. Paths above assume the model project lives in the same repository as the compiled server; when working in a separate CAD repository, configure an absolute executable and a separate explicitly authorized workspace. **Do not commit secrets** into the JSON file.

**Cursor validation:** enable the server, verify tool discovery, call read-only `dpo_get_capabilities`, then run an allowed synthetic test before importing real designs. Host approval behavior can vary with user settings; application-side permission enforcement is required regardless.

## 6.3 Codex: CLI or TOML

The installed Codex client can register a local stdio server using a command of the form:

```bash
# Replace /ABS/PATH with the actual installed binary/workspace.
codex mcp add dhorix-print-optimizer -- \
  /ABS/PATH/dpo-mcp --stdio --workspace /ABS/PATH/dpo-workspaces
codex mcp list
```

Alternative `~/.codex/config.toml` or trusted project `.codex/config.toml` configuration:

```toml
[mcp_servers.dhorix-print-optimizer]
command = "/ABS/PATH/dpo-mcp"
args = ["--stdio", "--workspace", "/ABS/PATH/dpo-workspaces"]
```

The above command and TOML are **configuration examples**, not evidence the DPO binary exists. Use actual absolute paths, verify with the installed Codex version, and inspect the `/mcp` interface to confirm connectivity. Codex CLI and IDE extension share host MCP configuration according to the published OpenAI documentation.

## 6.4 `AGENTS.md` engineering guidance

The current repository rules are in [AGENTS.md](../AGENTS.md). The following is
proposed additional guidance for the future MCP interface; its tools are not yet
implemented. Continue with [sections 7–16](Dhorix_Print_Optimizer_Agent_MCP_Integration_Spec_v0.1_Part_2.md)
for workflows, verification, and acceptance requirements.

Ship a project-local `AGENTS.md` that states:

```markdown
# Dhorix Print Optimizer — Agent working rules

- Use DPO MCP tools for model inspection, candidate creation, slicer comparisons,
  and benchmark reporting; use Rust CLI/test tools only when necessary.
- Always call `dpo_get_capabilities` before selecting a printer adapter, solver,
  geometry transform, or region-specific infill feature.
- Never modify a frozen shell, fully locked volume, mounting hole, or mating face.
- Before changing region policies, show a preview and obtain explicit approval.
- Never overwrite an original STL/3MF; write versioned candidates.
- Never claim a physical print, strength measurement, or support saving unless
  evidence exists in a recorded artifact.
- For every optimization claim, report baseline and candidate, printer/profile,
  slicer version, material, filament grams, support grams, time estimate,
  structural check status, and hard-constraint results.
- Run relevant targeted unit tests followed by integration tests and the benchmark
  fixtures whenever changing geometry, profile, FEA, or MCP code.
- Do not print G-code to physical machines, delete projects, or enable remote
  listeners without an explicit user authorization path.
```

These instructions help agents choose correct workflows. Enforcement must occur in Rust code, because prompt instructions alone are not a security boundary.

---

---

Continue with [workflows, verification, and acceptance (sections 7–16)](Dhorix_Print_Optimizer_Agent_MCP_Integration_Spec_v0.1_Part_2.md).
