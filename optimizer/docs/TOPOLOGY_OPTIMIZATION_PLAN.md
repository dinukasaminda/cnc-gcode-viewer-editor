# Topology optimization and generative design — plan (Phase 7A)

Added 19 November 2026 at the user's request. The original roadmap listed
topology optimization only as advanced Phase 10 work and excluded it from the
MVP. This phase brings a bounded, honest version forward. It builds on Phase 7's
load definitions and keeps every result labelled as an unverified linear-elastic
estimate until the Phase 7 solver and physical-test gates are met.

## What the user gets

1. **Construct the problem** in **4 Structural analysis → Topology**:
   - *Design space*: the model's solid, or its bounding box plus a margin (true
     generative design from a block).
   - *Supports and loads*: a load case (fixed face sets; hanging mass, force or
     pressure on other face sets).
   - *Keep solid*: a skin under every support and loaded face, plus optional keep-solid bodies
     (boxes, cylinders, spheres, tubes).
   - *Keep empty*: keep-out bodies such as bolt access, cable paths or mating
     parts; region permissions continue to apply to the final geometry.
   - *Material*: Young's modulus and Poisson's ratio (a user-entered baseline,
     not measured FDM data).
   - *Targets*: material fraction, voxel size, minimum member size, iterations.
2. **Optimize** on a cancellable background worker, with progress and history.
3. **Generate variants** (generative design): sweeps of material fraction (and
   later load cases, member size and print direction) with a compliance-versus-
   mass comparison; choose one to inspect.
4. **Use the result**: view it beside the model, export it (3MF/OBJ in the source
   frame and unit), or bring it back as Model-stage geometry.

## Algorithms (our own implementations)

Implemented from the published methods, not copied from reference code:

| Step | Method | Reference |
|---|---|---|
| Discretization | Regular voxel grid, trilinear 8-node hexahedra, 2×2×2 Gauss quadrature | Standard FE (e.g. Hughes, *The Finite Element Method*) |
| Solve | Matrix-free, node-gather operator; Jacobi-preconditioned conjugate gradients with warm starts | Saad, *Iterative Methods for Sparse Linear Systems* |
| Material model | SIMP: E = Emin + ρᵖ(E0 − Emin) | Bendsøe & Sigmund, *Topology Optimization* (2003) |
| Regularization | Density filter (linear hat, radius = minimum member size) | Bruns & Tortorelli (2001); Bourdin (2001) |
| Update | Optimality criteria with bisection on the volume multiplier and move limit | Sigmund, "A 99 line topology optimization code" (2001) |
| 3D structure | Same scheme in 3D | Liu & Tovar, "An efficient 3D topology optimization code" (2014); Andreassen et al. "88 lines" (2011) |
| Surface | Voxel boundary plus bounded density-0.5 marching tetrahedra with shared-edge vertices and a padded exterior | [VTK Book, linear-cell contouring](https://book.vtk.org/en/latest/VTKBook/06Chapter6.html) |

Optional smooth Heaviside projection and an experimental layerwise voxel support
filter and multiple weighted load cases are implemented (see T7 below). Next:
overhang qualification on extracted surfaces, faster solves, and stress-aware
objectives later.

## Open-source libraries

- **Adopted:** `rayon` 1.12 (MIT/Apache-2.0) for parallel element and node loops.
  It was already in the local Cargo cache, so offline `--locked` builds still work.
- **Candidates, pending approval and network access:** `faer` (MIT, sparse
  Cholesky for exact solves and validation), `fast-surface-nets` or `isosurface`
  (MIT/Apache, smooth extraction), `nalgebra` (Apache-2.0). Each needs a pinned
  version, a licence check and a lockfile update before use.
- **Reference implementations for cross-checks only:** ToPy (MIT, Python),
  top88/top3d (educational MATLAB). Results may be compared; code is not copied.

## Slices and gates

| Slice | Delivers | Tests / gate |
|---|---|---|
| T1 | Constraint and construct model (design space, keep solid/empty, load case, material, parameters) with validation | Invalid inputs rejected; voxel classification of analytic shapes |
| T2 | Voxel FE solver | Axial bar within 2 % of P·L/(E·A); cantilever converges toward Euler–Bernoulli |
| T3 | SIMP + filter + OC loop, cancellable | Exact volume fraction; monotone-ish compliance; symmetric loads give symmetric layouts; passive elements respected |
| T4 | Desktop Topology tool, result view and export | Headless UI flow; native screenshot |
| T5 | Generative variants (fraction sweep) with comparison | Variants ordered by mass; each meets its fraction |
| T6 | Smooth surface extraction and Model-stage import | Closed, manifold output; volume close to the voxel result |
| T7 | Projection, overhang (print direction) and multiple load cases | Self-supporting check against the overhang classifier |
| T8 | Validation against an independent solver and printed parts | Comparison report; no strength claim before this gate |

## Status (2026-11-19)

- **T1–T3 implemented** in `dpo-topology`: problem validation, voxel classification
  with keep regions and support/load skins, own H8 element and matrix-free
  Jacobi-PCG solver, SIMP with density filter and OC updates, voxel surface.
- **T4/T6 implemented with limits**: view/export variants, extract a smoother
  density surface, and use it as a permission-checked Model base. See below.
- **T5 first step**: a three-fraction generative sweep with a compliance list.
- **T7 partially implemented**: optional smooth Heaviside density projection,
  continuation, physical-volume constraint, experimental source-direction voxel
  support filtering, independent weighted load cases and saved controls.
  Kept-solid exceptions are reported.
- Pending: extracted-surface overhang qualification,
  multigrid or sparse direct solves, CLI, and
  validation against an independent solver and printed parts.

## Honesty rules

- Results are a linear-elastic, small-strain, isotropic voxel model: no FDM
  anisotropy, layer adhesion, contact, buckling, fatigue or creep.
- Report compliance and displacement as *solver estimates*, never as strength,
  a safety factor or a certified result.
- Optimized shapes must still pass region permissions, slicer checks and physical
  tests before any improvement is claimed.

## T6 surface and Model workflow

1. Optimize a load case and select a variant. **Extract smooth surface** runs on
   a cancellable worker; failure retains the previous result.
2. Review the extracted volume and its signed difference from thresholded voxels.
   The orange preview and **Export result 3MF…** use the extracted surface.
3. **Use as Model geometry** installs it as a generated base while preserving the
   imported source bytes, mesh, policies and named face annotations. The complete
   union of old/source/new bounds must pass exterior-geometry permission checks;
   uncovered space, locked overlaps and protected features deny the operation.
   Apply/revert region drafts and clear body drafts/applied bodies and optimization
   history first. Stale source, settings, face sets or load cases cannot apply.
4. Model orientation and subsequent bodies operate on this generated base. All
   later stages use it. Source face tools remain paused because the remeshed face
   indices no longer describe the imported annotations. **Restore imported geometry**
   in Model returns to the source after removing any later bodies/history.
5. Save a project copy to retain the generated base, applied bodies, load cases and
   topology settings alongside the original source/annotations. Reopening validates
   bindings and permissions and replays bodies before accepting the workspace.
   Solver results and unapplied variants are not saved. See [project format](PROJECT_FORMAT.md).

The extractor uses a consistent six-tetrahedron subdivision of each padded cell,
linear edge interpolation and shared edge identities. Unlike ambiguous independent
cube cases, neighbouring tetrahedra agree on their shared faces. No reference code
or new library is used. This method can produce diagonal-dependent facets and more
triangles; it is smoother than voxel steps, not a CAD-quality surface.

Bounds: up to the existing grid budget and 250,000 output triangles. Invalid density
arrays, empty output, degenerate/open/inconsistently wound surfaces and non-manifold
vertex fans are rejected. Volume must stay within 20% of the density ≥0.5 voxel
volume; otherwise refine the grid. A padded zero-density collar closes surfaces at
the domain boundary. Densities within 1e-6 of 0.5 are biased away from the threshold,
with exact ties classified solid. Solid/void voxel classes override density values.

Reconstruction can round support skins and keep-region boundaries. Classification
of voxel centres is not exact preservation of analytic region surfaces. The volume
check is geometric only; compliance/displacement still describe the original voxel
solve. No minimum-feature, post-extraction FEA, slicer or physical validation is
implied. All geometric changes require whole-extent editable coverage on Model use.

## T7 density projection (first step)

In **Structural Analysis → Topology → Density projection**, choose **Off (density
filter only)** or **Smooth Heaviside**. Off is the default, including when reopening
older workspace sidecars. Enabling projection reveals **Target sharpness β** (1–16)
and **Threshold η** (0.1–0.9). Values are retained when switching off and saved with
topology settings. Changing either makes previous results stale for Model use.

The implementation composes the linear density filter with the normalized tanh
projection described in the [Scikit-Topt formulation](https://scikit-topt.readthedocs.io/en/latest/formulation.html#heaviside-projection).
Both compliance and volume derivatives include the projection derivative and the
transpose filter. FE stiffness, returned densities, voxel/smooth surfaces and
reported material use the same physical densities. Kept-solid and void cells stay
exactly 1 and 0. The constrained fraction covers free design cells, excluding
mandatory solid skins; it is not total printed material or filament consumption.

Sharpness starts at 1 and doubles toward the target every 20 iterations or when a
stage settles. A bounded uniform clamped shift restores the projected volume at
initialization and between stages; unattainable targets caused by passive-cell
filter influence fail explicitly. The OC multiplier search is bounded and uses
projected volume. Convergence requires the target sharpness and small changes in
both design and physical densities. The final FE solve uses the returned state.
Short runs can stop below target; results show actual/target β and actual projected
material. A gray-density score (mean 4ρ(1−ρ), design cells only) runs from 0 for
binary densities to 1 for all density 0.5. It measures intermediate density only.

Filter construction and passes are cancellable and bounded by a conservative
32-million grid-cell × stencil-box work estimate. Oversized filters fail before
allocation; reduce filter radius or use coarser voxels. This is a resource guard,
not a demonstrated runtime guarantee. Projection adds no dependency.

This is a single-threshold method, not erosion/intermediate/dilation robust design.
Projection alone does not guarantee exact minimum features or local mesh convergence;
see [Wang, Lazarov and Sigmund (2011)](https://orbit.dtu.dk/en/publications/on-projection-methods-convergence-and-robust-formulations-in-topo/).
Independent solver comparison and physical validation remain pending.
No printability, savings or strength claim
follows from a lower gray-density score.

## T7 print-direction voxel filter (experimental)

In **Structural Analysis → Topology**, set **Print-direction filter** to
**Voxel support · 45°**, then choose **Build direction (source)**: ±X, ±Y or ±Z.
Off is the default, including older workspace files without `overhang` settings.
The selected direction survives switching off and project-copy save/reopen.
Changing either setting makes previous results stale for Model use.

Directions refer to the original source mesh, not the displayed Model orientation.
The first voxel layer on the chosen side of the design grid is the virtual bed;
this does not place the exported part on a physical printer bed. After density
filtering and projection, each design cell is capped by the greatest physical
density among five cells in the preceding layer: directly below and its four
axial neighbours. Diagonal lateral jumps are excluded. This limits centre-to-centre
support paths to 45° from the build axis; it is not a continuous-surface angle rule.

The layerwise minimum/maximum model follows equations 1–2 of
[Langelaar (2017)](https://doi.org/10.1007/s00158-016-1522-2), independently implemented.
This version uses exact min/max with symmetric subgradients at ties, rather than
the paper's smooth approximations. The nonsmooth update can stall or oscillate;
convergence is not guaranteed. No reference implementation or dependency was added.
Reverse-layer sensitivities feed both compliance and physical-volume derivatives
before the projection derivative and transpose density filter. Initialization and
projection continuation rebalance physical volume; unreachable targets fail.
Blueprint cells with zero objective and volume influence retain their prior value.
The final FE solve and returned geometry use the same filtered density field.

Keep-solid regions and support/load skins remain exactly solid; void remains empty.
Kept-solid cells can violate the support rule and can support material above them.
Results separately count unsupported **design** and **kept** voxels at density ≥0.5.
Kept exceptions produce a support-review warning. A zero design count does not
mean the whole result is self-supporting. Counts are local, not global connectivity
or mechanical load-path validation. The constrained fraction covers design cells
only; it excludes mandatory solid material and is not filament consumption.

Construction, forward/reverse sweeps and final audit are cancellable. Storage and
each pass are O(5N) within the existing 250,000-element grid limit. Tests cover all
six directions, lateral and diagonal reach, floating material, immutable exceptions,
finite-difference volume/objective/compliance derivatives, tie symmetry, target
volume with projection, cancellation, legacy settings and desktop persistence.

The T7 self-supporting acceptance gate remains open: voxel stair steps and smooth
extraction can change mesh overhang classification. Extracted-surface checks,
bridging, thin features, bed adhesion, FDM anisotropy, actual slicer support and
physical validation remain separate work. No support-free printing or savings
claim follows from enabling this filter.

## T7 multiple weighted load cases

In **Structural Analysis → Topology → Load combination**, choose **Weighted load
cases**, add existing named cases from the dropdown, and edit their relative
weights. Up to eight unique cases are supported, with finite weights from 0.001
to 1000. Remove a case to exclude it. Switching back to **Selected load case**
retains the weighted list for later use; the default single-case behavior remains.

Each case has its own fixed nodes, forces and warm-start displacement vector.
The common grid keeps solid skins beneath every included support and load face.
Supports are never merged between cases, and opposing forces in separate cases
do not cancel. The objective is `Σ(wᵢ Cᵢ) / Σwᵢ`, using each case's compliance
`Cᵢ = Fᵢᵀuᵢ`; the same normalized weights combine strain energies for the SIMP
gradient. This independently implements the multi-case compliance formulation
described in the [Top3d tutorial](https://www.top3d.app/tutorials/multiple-load-cases-top3d).

Weights express relative importance, not force scaling, occurrence probabilities,
worst-case guarantees or strength margins. Because compliance depends on force
magnitude, a larger load can dominate even at equal weights. The final density
field is solved again for every case; results show normalized weights, individual
compliance/displacement estimates, combined compliance and the largest displacement
across cases. These are separate scenarios, not simultaneous loading.

Cases are solved sequentially on the background worker. Existing grid/iteration
limits apply, plus an eight-million total case-DOF storage limit checked before
force/displacement allocation. Face-to-node mapping is capped at eight million
pairs per applied load. Preparation, each case solve and sensitivity accumulation
support cancellation. Runtime grows with the number of cases; the storage bound
is not a runtime guarantee.

Project copies store mode, named references and raw weights. Missing legacy data
defaults to Selected with an empty list. Saved weighted drafts may be empty but
cannot run. Missing/renamed references, duplicates and invalid weights fail
validation, including when the list is inactive; remove stale entries and choose
their replacements explicitly. No load definitions are replaced by a study.
Changing any included case, weight or mode invalidates old results for Model use;
changing the selected Loads-tab case alone does not change a weighted study.

Tests check non-cancelling opposite loads, weight-scale invariance, independent
supports, final-state estimates, finite-difference weighted compliance gradients,
unioned solid skins, input/resource bounds, cancellation, desktop persistence,
legacy reopening, secondary-case stale checks and minimum-window list editing.
Independent solver comparison, stress limits and physical validation remain open.
