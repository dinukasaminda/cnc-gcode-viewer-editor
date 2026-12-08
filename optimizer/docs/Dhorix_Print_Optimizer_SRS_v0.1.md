**DHORIX LABS**

# Dhorix Print Optimizer

*Software Requirements Specification*

Rust desktop application for geometry, lattice, support, slicer, AI-assisted and structural optimization

| **Field**        | **Value**                             |
|------------------|---------------------------------------|
| Document ID      | DPO-SRS-001                           |
| Version          | 0.1 — Proposed requirements           |
| Date             | 02 November 2026                      |
| Status           | Draft for product planning            |
| Initial hardware | Bambu Lab A1 Mini, 0.4 mm nozzle      |
| Platforms        | macOS (Apple Silicon), Windows, Linux |
| Integration      | Bambu Studio; OrcaSlicer CLI          |

**DESIGN PRINCIPLE**

Preserve what must not change. Modify only authorized regions, evaluate printability using a real slicer, and make strength-related claims only when supported by declared loads and validated analysis.

# Document overview

This specification consolidates the agreed product concept, including region-level editing permissions, externally frozen surfaces with internally adjustable infill, adaptive honeycomb and irregular lattice generation, automatic support-reducing feature creation, Bambu Studio project export, AI-assisted multi-objective optimization, and mechanical force/stress visualization.

> **Terminology:** The requested “sandi kala dandu” concept is interpreted as a connected-rod or pin-jointed truss structure. The product will support both a simplified truss-force map and a separate 3D finite-element analysis (FEA) stress/deformation map.

## Contents

- 1\. Product vision and scope

- 2\. User roles and primary workflows

- 3\. Functional requirements

- 4\. Region preservation model

- 5\. Geometry and print optimization algorithms

- 6\. Mechanical analysis and structural maps

- 7\. UI and interaction specification

- 8\. System architecture and data model

- 9\. Non-functional requirements

- 10\. Verification and acceptance criteria

- 11\. Delivery phases and risks

- 12\. Glossary and technical references

# 1. Product vision and scope

## 1.1 Purpose

Develop a local-first Rust desktop tool that accepts a printable model, identifies opportunities to reduce total filament, supports, printing time and cost, and produces multiple validated alternatives. Users control where outer surfaces may change, where only the interior may change, and where all modifications are forbidden. The system compares actual slicer statistics and, when the user supplies physical loads and restraints, structural simulation results.

## 1.2 Goals

- Safely redesign authorized mesh regions using print-aware patterns, cutouts, braces and locally varying thickness.

- Keep protected external geometry within user-defined tolerances while allowing internal print strategies to change when permitted.

- Generate realistic print metrics based on an identified printer/nozzle/filament/process configuration.

- Provide support and layer visualizations with material/time breakdowns for original and candidate parts.

- Offer stress, strain, displacement and truss-member load maps for users who explicitly define loading conditions.

- Export models and settings that can be opened and inspected in a supported version of Bambu Studio.

- Work offline for core functions, with AI optional and calculations reproducible without AI.

## 1.3 Non-goals for the initial release

- Building an entirely new G-code slicing engine.

- Guaranteeing print strength or safety without physical testing.

- Automatically inferring real-world service loads from an STL.

- Changing user-protected mating, mounting, optical or cosmetic surfaces.

- Controlling the printer over a proprietary network protocol in the first release.

- Supporting metal additive manufacturing, resin supports, or injection-molding constraints in v1.

## 1.4 Stakeholders and supported users

| **Role**               | **Needs**                                                                     |
|------------------------|-------------------------------------------------------------------------------|
| Maker / print operator | Lower cost and fewer failed prints with straightforward presets and previews. |
| CAD designer           | Precise geometric protection, edit history and mesh export.                   |
| Mechanical designer    | Loads, fixtures, deformation, stress and structural tradeoffs.                |
| Advanced engineer      | Reproducible optimization experiments, profiles and raw reports.              |
| Product administrator  | Compatibility tests, audit log and local asset management.                    |

# 2. User roles and primary workflows

## 2.1 Typical operation

1.  Import a Blender-exported STL, OBJ or 3MF; verify units, scale, watertightness, and discrete parts.

2.  Select individual faces or paint surface/volume regions. Assign permissions and preserve important features.

3.  Select a printer, nozzle, build plate, filament and validated baseline process profile.

4.  Choose goals (minimum total filament, minimum time, fewer supports, minimum cost, preserved stiffness) and minimum requirements.

5.  Optionally define force vectors, fixed faces, screws, pressure, thermal conditions and material strength data.

6.  Generate candidate geometries and/or region-specific slicer settings; analyze and slice the candidates.

7.  Review geometric diff, support toolpaths, print metrics, constraints and simulation maps; choose from Pareto-optimal candidates.

8.  Export optimized 3MF and model with a comparison report; verify by reopening in Bambu Studio.

## 2.2 Example: remote-control shelf

Use case RSH-01: a remote shelf with two wall-mount screw locations, upright pockets and lightweight side walls. Mounting-hole size and position are completely locked. The outer back-contact plane is frozen but internal infill may vary. Side panels are fully editable and may become graded honeycomb or other lattice patterns. The software may add ribs and chamfers without crossing protected zones. All alternatives must fit the selected A1 Mini build area. For structural evaluation, the user specifies shelf loading and support restraints; without them the tool reports printability only, not strength approval.

# 3. Functional requirements

## 3.1 Project, import and mesh quality

| **ID / priority** | **Requirement and verification intent**                                                                                                 |
|-------------------|-----------------------------------------------------------------------------------------------------------------------------------------|
| IMP-001 · P0      | Import STL and OBJ meshes; import geometry from standard 3MF; preserve object names and multiple bodies where the format provides them. |
| IMP-002 · P0      | Prompt for ambiguous units; display dimensional bounds and detect printer-bed overflow.                                                 |
| IMP-003 · P0      | Detect non-manifold edges, inverted normals, open boundaries, zero-area triangles and disconnected components.                          |
| IMP-004 · P0      | Offer reversible repair operations; never silently change dimension-critical surfaces.                                                  |
| IMP-005 · P1      | Persist optimization projects with immutable input assets, profile versions, masks, load cases and candidate history.                   |
| IMP-006 · P1      | Allow side-by-side model comparison, geometry diffs, and undo/redo without overwriting source data.                                     |

## 3.2 Region selection and protection

| **ID / priority** | **Requirement and verification intent**                                                                                          |
|-------------------|----------------------------------------------------------------------------------------------------------------------------------|
| REG-001 · P0      | Select faces/regions by click, brush, lasso, connected-face, angle-based and box selection; display selection overlays.          |
| REG-002 · P0      | Assign four permissions: Fully Editable; Exterior Frozen / Interior Editable; Fully Locked; Slicer-Only.                         |
| REG-003 · P0      | Separate exterior-shell permissions from allowed internal infill/modifier volume changes.                                        |
| REG-004 · P0      | Mark holes, screw bosses, mating planes, clearance zones and mechanical interfaces as protected features.                        |
| REG-005 · P0      | Respect hard priority: fully locked \> protected features \> frozen exterior \> editable. Reject conflicting operations.         |
| REG-006 · P0      | Measure maximum deviation on every frozen boundary against an adjustable tolerance (default proposal: \<=0.05 mm).               |
| REG-007 · P1      | Paint volumetric masks and allow depth-limited regions, mirrored regions and named groups.                                       |
| REG-008 · P1      | Persist region constraints through remeshing using spatial masks and feature references, not triangle indices alone.             |
| REG-009 · P1      | Support zone-specific print settings via compatible modifier meshes/objects or an explicit fallback when portability is limited. |
| REG-010 · P1      | Preview which original surfaces will remain unchanged before starting any optimization.                                          |

## 3.3 Mesh redesign and pattern synthesis

| **ID / priority** | **Requirement and verification intent**                                                                                                    |
|-------------------|--------------------------------------------------------------------------------------------------------------------------------------------|
| GEO-001 · P0      | Generate printable regular honeycomb, graded honeycomb, distorted/warped honeycomb, triangular and Voronoi patterns in authorized areas.   |
| GEO-002 · P0      | Allow control of cell size, orientation, strut thickness, border margin, minimum wall, gradient and distortion field.                      |
| GEO-003 · P0      | Adapt pattern density to loading, distance from protected features, bend regions and printing constraints when corresponding inputs exist. |
| GEO-004 · P0      | Ensure all generated parts are closed, connected as intended, manufacturable and free of invalid self-intersections.                       |
| GEO-005 · P1      | Offer curved-surface conformal lattice mapping and internal 3D TPMS/gyroid lattices as advanced options.                                   |
| GEO-006 · P0      | Add permitted gussets, ribs, fillets, 45-degree chamfers, teardrop openings, short-bridge features and local thickening.                   |
| GEO-007 · P1      | Generate removable sacrificial tabs or braces; distinguish such model features from slicer-generated support.                              |
| GEO-008 · P1      | Permit split-and-join alternatives and orientation changes only where functional dimensions and assembly constraints allow.                |
| GEO-009 · P0      | Compare added material against removed material and avoided supports after slicing; do not assume honeycomb is lighter.                    |
| GEO-010 · P0      | Reject candidates that violate protected geometry, min-feature rules, printer bounds or baseline structural constraints.                   |

## 3.4 Printer, process and support analysis

| **ID / priority** | **Requirement and verification intent**                                                                                                 |
|-------------------|-----------------------------------------------------------------------------------------------------------------------------------------|
| PRN-001 · P0      | Support printer, nozzle, bed, material and process profiles; start with Bambu Lab A1 Mini 0.4 mm.                                       |
| PRN-002 · P0      | Run OrcaSlicer in controlled headless processes and capture slicer version, effective settings and statistics.                          |
| PRN-003 · P0      | Optimize orientation, wall loops, infill density/pattern, top/bottom layers, layer height and support controls within validated limits. |
| PRN-004 · P0      | Show model filament, support filament, total filament, estimated time and monetary cost for each candidate.                             |
| PRN-005 · P0      | Show layer-by-layer toolpath/support visualization, categorized when paths are labeled by the selected slicer.                          |
| PRN-006 · P1      | Show support contact regions, bridges and overhang heatmaps; disclose when derived from estimates versus sliced paths.                  |
| PRN-007 · P0      | Provide preview for externally frozen surface with internal infill optimization using a printer-compatible modifier strategy.           |
| PRN-008 · P0      | Do not automatically alter temperature or material limits outside approved printer/filament settings.                                   |
| PRN-009 · P1      | Store per-region modifier settings with clear warnings when import/export compatibility is not supported.                               |

## 3.5 Structural analysis, truss maps and thermal effects

| **ID / priority** | **Requirement and verification intent**                                                                                                |
|-------------------|----------------------------------------------------------------------------------------------------------------------------------------|
| FEA-001 · P1      | Require explicit fixed supports, contacts or screw restraints and at least one quantified load case before computing strength results. |
| FEA-002 · P1      | Support forces (N), moments (N·mm), gravity, pressure (MPa) and distributed loads with visible application direction.                  |
| FEA-003 · P1      | Perform static linear-elastic 3D FEA for selected material, print orientation and declared mechanical parameters.                      |
| FEA-004 · P1      | Display von Mises/equivalent stress, maximum/minimum principal stress, strain and displacement maps with legends and units.            |
| FEA-005 · P1      | Highlight areas of tensile and compressive principal stress and maximum deflection.                                                    |
| FEA-006 · P1      | Optionally derive a simplified strut/node skeleton for bar/truss-like geometry, showing member axial force (N) and joint reactions.    |
| FEA-007 · P1      | Warn when the truss approximation is invalid for plates, rigid joints, bending-dominated members or solid geometry.                    |
| FEA-008 · P1      | Support comparative stiffness/compliance and user-defined maximum deflection and allowable stress constraints.                         |
| FEA-009 · P2      | Support thermal expansion/displacement for assigned coefficient of thermal expansion and temperature change.                           |
| FEA-010 · P1      | Maintain source material property, solver, mesh density, load case, coordinate system and assumptions alongside each result.           |
| FEA-011 · P1      | Show warning if material data are unverified or simplified isotropic values are used for anisotropic FDM parts.                        |

## 3.6 AI assistance and multi-objective optimization

| **ID / priority** | **Requirement and verification intent**                                                                                                                  |
|-------------------|----------------------------------------------------------------------------------------------------------------------------------------------------------|
| OPT-001 · P0      | Generate alternatives with reproducible deterministic heuristics and bounded search budgets.                                                             |
| OPT-002 · P0      | Support objectives for total filament, support filament, print time, cost, deformation and strength margin (latter only with valid FEA).                 |
| OPT-003 · P0      | Treat locked geometry, minimum wall, envelope, basic manufacturability and user-required strength as hard constraints.                                   |
| OPT-004 · P0      | Return several non-dominated solutions on a Pareto front, not a single unexplained weighted result.                                                      |
| OPT-005 · P1      | Offer AI design suggestions in plain language with stated assumptions, confidence qualifiers and explicit approval before changes.                       |
| OPT-006 · P1      | Use AI only to propose candidate operations, understand natural-language goals or explain solver outputs, never fabricate stresses or slicer statistics. |
| OPT-007 · P1      | Track optimization random seeds, strategy history and candidate settings for rerun/reproduction.                                                         |
| OPT-008 · P1      | Offer local-only AI operation; require an explicit opt-in before uploading any models or data to remote services.                                        |
| OPT-009 · P1      | Support Bayesian or evolutionary search after a deterministic baseline is established; cap evaluation time and candidate count.                          |

## 3.7 Reporting and exports

| **ID / priority** | **Requirement and verification intent**                                                                                                 |
|-------------------|-----------------------------------------------------------------------------------------------------------------------------------------|
| EXP-001 · P0      | Export optimized STL or 3MF geometry, plus preserved original and an editable native project.                                           |
| EXP-002 · P0      | Export Bambu Studio-compatible projects and compatible process presets; roundtrip open/re-slice required before claiming compatibility. |
| EXP-003 · P0      | Create an HTML/PDF-readable optimization report and machine-readable JSON with metrics, constraints and warnings.                       |
| EXP-004 · P1      | Export support/toolpath preview as a user-viewable visualization and optional mesh only if faithfully reconstructed.                    |
| EXP-005 · P0      | Include provenance: source hash, generated geometry hash, slicer version, printer/filament presets and solver version.                  |
| EXP-006 · P1      | Offer per-candidate comparison and explain in human language why the candidate was ranked and what geometries changed.                  |

# 4. Region preservation model

Optimization permissions apply to a region selected as surface triangles, bounded volume or named mechanical features. Frozen exterior protects its visible and functional boundary, whereas internal infill settings refer to the print plan. These concepts must not be conflated.

| **Mode**            | **May alter outer boundary?**      | **May alter inside?**                          | **Typical example**                                      |
|---------------------|------------------------------------|------------------------------------------------|----------------------------------------------------------|
| A — Fully editable  | Yes, subject to global constraints | Yes                                            | Decorative side panel converted to honeycomb             |
| B — Exterior frozen | No (within tolerance)              | Yes: infill, internal cavities/ribs as allowed | Backplate with exact wall-contact plane                  |
| C — Fully locked    | No                                 | No                                             | Screw interface, mating connector or load-bearing insert |
| D — Slicer-only     | No                                 | Only supported print-process changes           | Smooth cosmetic wall with local infill settings          |

## 4.1 Region selection UX

- Selection modes: face pick, continuous brush, planar/angle selection, connected component, box/lasso, grow/shrink, invert and select similar.

- Viewport overlay must distinguish permissions and show overlaps and protected boundaries before optimization.

- User may add a surface offset/clearance region around screw holes, mating faces and tolerance-sensitive edges.

- A “freeze shape / optimize interior” action must retain the object outer surface but permit compatible local infill modifiers.

- Topology-changing Boolean cuts must not cross or expose a frozen exterior region; all generated interior tunnels need clearance from outer walls.

- A per-region override table must expose why a candidate violates a rule and which operation caused it.

> **Interoperability:** Region-specific infill may require slicer modifier geometry and process settings, which are not portable across all 3MF consumers. An STL by itself cannot encode these instructions; the software shall mark unsupported roundtrips as incompatible rather than silently drop settings.

# 5. Geometry and print optimization algorithms

## 5.1 Candidate generation techniques

| **Technique**          | **Algorithmic approach**                                                              | **Constraint / measurable impact**                                   |
|------------------------|---------------------------------------------------------------------------------------|----------------------------------------------------------------------|
| Pattern mapping        | 2D parameterization or local tangent projection, clipped and thickened into 3D struts | Watertight output, nozzle-compatible widths and connected load paths |
| Graded honeycomb       | Distance/stress-weighted cell scale and wall thickness fields                         | Dense near loads, larger cells in low-demand regions                 |
| Distorted honeycomb    | Smooth displacement and orientation fields applied to seed nodes                      | Limit aspect ratio, collisions and thin struts                       |
| Topology optimization  | Optional density/SIMP formulation with prescribed solid and void masks                | Retain solid near protected features; minimum length scale           |
| Support avoidance      | Sample orientations and geometry edits against overhang/support criteria              | Count support filament from real slices                              |
| Surface preserving     | Shell distance field or voxel-preserving region constraints                           | Frozen exterior error within tolerance                               |
| Multi-objective search | Seeded heuristic sampling, evolutionary methods or Bayesian optimization              | Keep feasible Pareto candidates; track provenance                    |

## 5.2 Evaluation and ranking rules

For every candidate, record: (a) geometry validity; (b) constraint violations; (c) slicer profile and measured print statistics; (d) structural results if the load case and solver are valid; and (e) optimizer time. Infeasible candidates are excluded from recommended results but retained in a diagnostics tab. Compare real sliced filament rather than CAD volume alone.

Default hard constraints include zero frozen-surface violations, protected-feature invariance, nonnegative clearances, minimum printable dimensions, build envelope, valid meshes and any explicitly set mechanical limits. Soft objectives are total filament mass, support material mass, estimated print time, material cost, support-removal effort and optional compliance (stiffness).

Selection should expose “lowest filament”, “fastest”, “fewest supports” and “balanced”, alongside a Pareto chart. Normalized weights may suggest a default but must never conceal failure of hard constraints.

## 5.3 AI model responsibilities

- Interpret user instructions such as “keep bolt holes fixed, make the left wall organic, reduce supports”.

- Propose a shortlist of valid parameterized operations, with a human-readable rationale and preview.

- Use deterministic CAD/FEA/slicer programs to actually generate, solve and score the candidates.

- Learn from previous accepted candidates, print-failure feedback and measured performance where the user opts in.

- Never make authoritative safety, stress or print-time claims from a language model alone.

# 6. Mechanical analysis and structural maps

## 6.1 Two separate mechanical representations

| **Mode**               | **Best suited to**                                                              | **Computed and displayed**                                                               |
|------------------------|---------------------------------------------------------------------------------|------------------------------------------------------------------------------------------|
| Truss / bar model      | Connected slender members where axial force and idealized joints are reasonable | Nodes, struts, joint reactions, axial tension/compression, member stress and deflection  |
| Solid 3D FEA           | Shelves, brackets, screw bosses, walls, ribs and complex lattices               | Principal/equivalent stresses, strain, displacement, concentration and deformation scale |
| Thermal FEA (advanced) | Parts exposed to a user-defined temperature difference                          | Thermal strain / expansion and thermal stress with boundary conditions                   |

## 6.2 Required input panel

- Material: PLA/PETG/etc., producer/profile, temperature, nominal elastic moduli, Poisson ratio, yield/failure allowables and directional FDM properties when available.

- Constraints: fixed faces/holes, pinned supports, contact zones, wall mounting assumptions, axis constraints and load supports.

- Forces: vectors in newtons, moments in N·mm, pressures in MPa, gravity and distributed load patches.

- Optional thermal: material thermal-expansion coefficient (1/K), reference temperature and temperature change.

- Quality: FE element size, solver tolerance, load cases and mesh-convergence status.

- Warnings: incomplete load cases, unknown material parameters, unmeshed parts, unrealistic point restraints and unvalidated strength data.

## 6.3 Mechanical visualizations

- Equivalent (von Mises) stress heatmap with min/max values and consistent units.

- Maximum and minimum principal stress fields, highlighting tensile versus compressive regions.

- Displacement magnitude heatmap, deformed-shape overlay with explicit visualization scale and absolute maximum displacement.

- Strain map and user-selected probes or section cuts; reaction-force summaries at fixed regions.

- Truss-node and strut overlay with per-member axial force sign and magnitude.

- Difference view between original and optimized variants using the same load case and color scale.

- For supported print-anisotropy models, show strength-margin estimates and directional uncertainty warnings.

## 6.4 Engineering interpretation boundaries

> **Critical:** A 3D-printed shelf is not generally a pin-jointed truss. Axial bar analysis is a simplified visualization and may miss bending, torsion, shear, local failure or layer adhesion. For structural performance assessment use solid FEA with calibrated FDM material data and physical testing for important parts.

A finite element solver can compute nominal stress and displacement only after boundary conditions, mesh, material properties and forces are specified. A heatmap must carry a “demonstration only” label when fabricated sample loads or generic material constants are used. Safety factors should use independently verified allowable properties; otherwise show stress/displacement without pass/fail certification.

## 6.5 Solver implementation approach

Use Gmsh for simulation mesh generation and an externally validated FEA solver such as CalculiX for initial static analysis. Rust manages input generation, job lifecycle, cancellation, result parsing and visualization. The Rust fenris crate is a research option rather than the default production solver because its documentation explicitly warns against production usage. Review dependency redistribution and licensing separately.

# 7. UI and interaction specification

## 7.1 Desktop workspace

| **Area**                        | **Contents**                                                              |
|---------------------------------|---------------------------------------------------------------------------|
| Top toolbar                     | Import, save, undo, compare, run optimization, export                     |
| Left: structure and region tree | Objects, faces, protected features, editable regions, masks, permissions  |
| Center: GPU viewport            | Original / optimized geometry, supports, section planes, heatmaps, layers |
| Right: context inspector        | Pattern parameters, slicer profile, loads, optimization goals, warnings   |
| Bottom: job and results panel   | Progress, candidates, constraints, preview statistics, experiment history |

## 7.2 Visualization modes

- Model view: orbit, zoom, orthographic camera, section cuts, face/region picking and measurement.

- Edit-permission view: selectable overlays for unlocked, frozen and locked regions.

- Printability view: overhangs, bridge spans, wall thicknesses and candidate orientation.

- Slicer view: layer slider, extrusion-path categories, supports, travel lines and print time per layer where available.

- FEA view: stresses, displacements, truss axial forces, fixed constraints and applied forces with legends.

- Diff view: geometry removed/added and model vs support material comparisons.

## 7.3 Transparency and warnings

Each metric must disclose whether it is measured from a slicer, simulated from an FEA model, algorithmically estimated, manually entered, or AI-suggested. Unsupported file features, failed FEA solves and missing slicer output must not be presented as successful analysis.

# 8. System architecture and data model

```mermaid
flowchart TD
    A[Import STL / OBJ / 3MF] --> B[Inspect mesh and define protected regions]
    B --> C[Select printer, material, goals and constraints]
    C --> D[Generate geometry and process candidates]
    D --> E[Validate locked surfaces and printability]
    E --> F[Slice candidates and measure material, supports and time]
    E --> G[FEA / truss evaluation when loads are supplied]
    F --> H[Compare feasible candidates and Pareto ranking]
    G --> H
    H --> I[Preview model, supports and stress maps]
    I --> J[Export STL / 3MF / profiles / report]
```

## 8.1 Recommended technology

| **Module**         | **Proposed implementation**                                                                   |
|--------------------|-----------------------------------------------------------------------------------------------|
| Desktop UI         | Rust + egui/eframe; GPU viewport using wgpu                                                   |
| Geometry kernel    | Rust mesh/field modules; nalgebra; robust manifold/Boolean library after benchmarks           |
| Parallel optimizer | rayon workers; seeded heuristics, evolutionary search and optional Bayesian optimizer         |
| Slicer worker      | OrcaSlicer CLI (isolated process) with version-aware profile adapters                         |
| 3MF adapter        | 3MF ZIP/XML model and Bambu/Orca configuration readers/writers                                |
| FEA worker         | Gmsh external mesher + validated solver (e.g., CalculiX); output parser                       |
| AI connector       | Optional local inference or explicitly approved remote provider; validated structured actions |
| Persistence        | Native .dpo project bundle (ZIP with JSON metadata and unchanged source assets)               |
| Diagnostics        | tracing/logging, crash records local by default, reproducibility manifest                     |

## 8.2 Rust workspace and component boundaries

Suggested workspace crates: dpo-app (GUI), dpo-core (domain model), dpo-mesh (geometry), dpo-regions (mask semantics), dpo-lattice (pattern fields), dpo-optimize (candidate search), dpo-slicer (CLI adapters), dpo-fea (analysis adapter), dpo-io (STL/OBJ/3MF/project), dpo-report (exports) and dpo-ai (optional advice). External executable services are accessed through controlled process invocation, not merged into UI state.

## 8.3 Core entities

| **Entity**     | **Essential fields**                                                          |
|----------------|-------------------------------------------------------------------------------|
| Project        | id, source hashes, units, assets, target profiles, user preferences           |
| RegionMask     | id, geometry scope, mode, preserved-boundary tolerance, protected features    |
| PrintProfile   | printer model, nozzle, material, process settings, validation provenance      |
| LoadCase       | support geometry, forces/moments/pressure, gravity, temperatures              |
| Candidate      | parent, operations, seed, mesh, region outcomes, feasibility diagnostics      |
| SliceResult    | slicer/version, effective preset, model/support g, time s, toolpath reference |
| FEAResult      | solver/version, mesh, stress/strain/displacement fields, assumptions          |
| Recommendation | objective metrics, Pareto rank, explanation, export state                     |

# 9. Non-functional requirements

## 9.1 Quality attributes

| **ID / priority** | **Requirement and verification intent**                                                                                                       |
|-------------------|-----------------------------------------------------------------------------------------------------------------------------------------------|
| NFR-001 · P0      | Native desktop builds for macOS ARM64 first; Windows x64 and Linux x64 follow with automated build and smoke tests.                           |
| NFR-002 · P0      | Core geometry, slicing and report generation operate offline after local dependencies and profiles are installed.                             |
| NFR-003 · P0      | Long-running slicing/meshing/FEA/optimization tasks run asynchronously with progress, timeout and cancellation.                               |
| NFR-004 · P0      | All input meshes are retained unmodified; every destructive change generates a new version and can be undone.                                 |
| NFR-005 · P0      | Untrusted models, ZIP/3MF entries and subprocess outputs must be size-limited, sandboxed where practical and validated.                       |
| NFR-006 · P0      | Candidate ranking reproducible given equal input hashes, profile versions, algorithms and random seed.                                        |
| NFR-007 · P1      | Expose memory/process budgets; prohibit unbounded mesh resolution, candidate counts or solver processes.                                      |
| NFR-008 · P1      | Avoid non-consensual cloud uploads; AI is disabled or local by default, with data scope shown on opt-in.                                      |
| NFR-009 · P1      | High-contrast color scales, units on all legends, keyboard alternatives for region controls and adjustable UI scale.                          |
| NFR-010 · P1      | Diagnostic logs include stage, elapsed time, versions, input hash, errors and failed constraints without including model contents by default. |
| NFR-011 · P1      | User selects profiles and is warned before settings outside safe manufacturer ranges are applied.                                             |
| NFR-012 · P1      | Project and result schemas are versioned and migration-tested; unknown settings never silently overwrite valid ones.                          |

## 9.2 Initial performance targets (to be benchmarked)

Candidate targets, not established benchmarks: interactive camera movement on mesh previews up to ~250k triangles on the reference Apple Silicon system; region brush feedback under 100 ms for a typical model; quick mesh checks under 5 s for a 50k-triangle part. Slicer and FE solve durations depend strongly on model complexity and hardware and shall use progress and cancellable jobs rather than fixed completion promises.

## 9.3 Privacy and licensing

The original and optimized 3D models remain local unless the user explicitly selects a remote AI service. Provide a full third-party notice and license review for external solver, geometry kernel and slicer distribution. Ensure packaged slicer profiles retain correct attribution. No external printer control in v1.

# 10. Verification and acceptance criteria

## 10.1 Release acceptance cases

| **Test**                         | **Pass condition**                                                                                                      |
|----------------------------------|-------------------------------------------------------------------------------------------------------------------------|
| AC-01 Region freeze              | A protected backplate exterior deviates by no more than the configured tolerance after a redesign.                      |
| AC-02 Protected holes            | Screw diameter, center points and clearance zones remain unchanged after all authorized operations.                     |
| AC-03 Interior-only optimization | External frozen geometry remains identical while compatible internal infill differs in the exported slicer project.     |
| AC-04 Mode precedence            | Fully locked region prevents all local transformations even when a neighboring region is fully editable.                |
| AC-05 Honeycomb generator        | Generated honeycomb is watertight, connected and meets minimum printable strut settings.                                |
| AC-06 Support reduction          | A claimed support reduction equals the difference in support filament from matched real slicing runs.                   |
| AC-07 Time estimate              | Displayed print-time estimate matches the cited slicer statistics for the same candidate/profile.                       |
| AC-08 Candidate comparison       | Pareto ranking excludes all hard-constraint violations and correctly marks dominated candidates.                        |
| AC-09 Bambu roundtrip            | Exported project opens in supported Bambu Studio; user-selected effective settings are preserved or explicitly flagged. |
| AC-10 FEA validation             | Solver outputs on reference cantilever/truss benchmarks fall within a predetermined numerical tolerance.                |
| AC-11 AI correctness             | AI cannot override geometric constraints or write synthetic simulation values into result fields.                       |
| AC-12 Reproducibility            | Equal input/project hashes, versions and seed yield equivalent metrics and geometry within tolerance.                   |
| AC-13 Corrupt input              | Malformed files fail safely without modifying an existing project.                                                      |
| AC-14 Units                      | Force, stress, displacement and thermal legends contain units; no mechanical pass/fail without inputs.                  |

## 10.2 Mechanical validation plan

- Verify truss solver with a simple pin-jointed triangular frame of known member forces and reactions.

- Verify 3D linear-elastic solver with reference axial bar and cantilever beam solutions; run mesh-convergence checks.

- Compare original and optimized shelf under exactly identical loads and constraints.

- Calibrate printed part properties with material/nozzle/orientation-specific coupons; use conservative variability ranges.

- Physically print and test representative bracket/shelf specimens before advertising mechanical reliability.

## 10.3 Slicer and geometry regression

- Maintain an automated corpus of printable/unprintable STL and 3MF files, frozen masks, screw holes and region intersections.

- Run deterministic baseline/optimized slicing with the same printer/filament settings; record all statistics in snapshot tests.

- Test Bambu Studio and OrcaSlicer import against designated supported versions; update adapters when formats change.

- Compare print outcome predictions against a practical print trial log of actual time, material and support-removal effort.

# 11. Delivery phases and risks

## 11.1 Proposed phased releases

| **Release**                  | **Deliverables**                                                                 | **Exit criterion**                                                    |
|------------------------------|----------------------------------------------------------------------------------|-----------------------------------------------------------------------|
| M0 — Foundation              | Rust desktop import, 3D viewport, mesh checks, source preservation               | Load and inspect representative STL/OBJ/3MF without destructive edits |
| M1 — Region control          | Four protection modes, paint/selection, constraint checks, project save          | Frozen/locked zone tests pass                                         |
| M2 — Print optimization      | Orientation, controlled infill/process variants, Orca slicing and reports        | Reproducible print metrics and support preview                        |
| M3 — Geometry redesign       | Honeycomb/graded/Voronoi, ribs, chamfers and print-aware candidate search        | All generated meshes valid and ranked by real slicer metrics          |
| M4 — Compatibility           | Bambu Studio project export and preset roundtrip tests                           | Export opens and retains supported settings                           |
| M5 — Structural intelligence | FEA, truss map, static loading, strength-aware optimization                      | Solver validation cases and warnings pass                             |
| M6 — AI + advanced           | Optional AI recommendations, load-aware lattices, topology optimization, thermal | User-guided AI operations cannot bypass constraints                   |

## 11.2 Key risks and mitigations

| **Risk**                                  | **Mitigation**                                                                         |
|-------------------------------------------|----------------------------------------------------------------------------------------|
| Pattern increases print time/material     | Always compare sliced results; do not optimize based on geometric volume alone.        |
| Protected areas changed by remeshing      | Use geometric masks and signed-distance boundary checks after every stage.             |
| Incorrect regional infill in Bambu Studio | Require import/re-slice roundtrip and explicit compatibility warnings.                 |
| FEA inaccurate for FDM anisotropy         | Calibrate directional material profiles; require physical testing for important parts. |
| Simplified truss misleading for solids    | Treat as design intuition only; prefer solid FEA for real loads.                       |
| Mesh/solver work consumes memory or hangs | Bound job sizes, isolate subprocesses and add cancellation/recovery.                   |
| AI proposes infeasible geometry           | Restrict AI to declarative proposed actions; validation engine remains authoritative.  |
| Third-party licensing incompatible        | Review terms before bundling slicer/solver/kernel; permit user-managed binaries.       |

# 12. Glossary and technical references

## 12.1 Glossary

| **Term**                      | **Meaning**                                                                                                                   |
|-------------------------------|-------------------------------------------------------------------------------------------------------------------------------|
| Truss / pin-jointed frame     | Idealized structure of straight members joined at nodes; under assumptions members mainly carry axial tension or compression. |
| Finite Element Analysis (FEA) | Numerical technique for solving deformation, stress and strain under specified materials and loads.                           |
| Tension / compression         | Pulling axial force vs pushing axial force; principal stresses can describe tension/compression in solid parts.               |
| Strain / elongation           | Relative deformation; differs from thermal expansion caused by temperature changes.                                           |
| Von Mises stress              | Equivalent stress scalar used for ductile material assessment; not a complete FDM failure criterion.                          |
| SIMP                          | Solid Isotropic Material with Penalization: density-based topology optimization method.                                       |
| Pareto front                  | Candidate designs that cannot improve one objective without worsening another.                                                |
| Frozen exterior               | Visible/mechanical outer surface preserved; internal structure may change if allowed.                                         |
| Slicer modifier               | Spatial region with different print-process settings, subject to slicer format support.                                       |
| Sacrificial feature           | Intentionally printed removable structure added to the model to make printing possible.                                       |

## 12.2 Reference implementations and scientific basis

- **OrcaSlicer CLI actions:** https://github.com/OrcaSlicer/OrcaSlicer/wiki/cli_actions

- **OrcaSlicer CLI statistics:** https://github.com/OrcaSlicer/OrcaSlicer/wiki/cli_misc

- **OrcaSlicer export / statistics:** https://github.com/OrcaSlicer/OrcaSlicer_WIKI/blob/main/general_settings/import_export.md

- **Bambu Studio command-line usage:** https://github.com/bambulab/BambuStudio/wiki/Command-Line-Usage

- **eframe / egui Rust GUI framework:** https://docs.rs/eframe/latest/eframe/

- **Gmsh mesh generation manual:** https://gmsh.info/doc/texinfo/

- **fenris Rust FEA limitations:** https://docs.rs/fenris/latest/fenris/

- **Topology optimization and length scale:** https://www.sciencedirect.com/science/article/pii/S0045782515001693

- **FFF orthotropic mechanical behaviour:** https://www.sciencedirect.com/science/article/pii/S0020740322000327

- **FDM infill/orientation and stiffness:** https://link.springer.com/article/10.1007/s00170-021-07940-4

## 12.3 Open product decisions

- Whether an explicit “fully editable” region may alter the global object bounding envelope or only its local panel.

- Exact external-shell deviation tolerance policy for STL meshes with coarse or inconsistent resolution.

- Which Bambu Studio versions and manufacturer profiles will be maintained as tested compatibility targets.

- Which FEA solver and material property datasets are legally redistributable and validated on macOS, Windows and Linux.

- Whether AI must run entirely locally by default or whether additional opt-in remote providers are offered.

- Which material and load calibration protocol will support reporting conservative mechanical margins.
