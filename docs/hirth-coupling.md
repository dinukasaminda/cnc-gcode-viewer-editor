# Hirth Coupling Generator — Software Requirements & Geometry Specification

**Version:** 1.0 · **Target:** Existing web application · **Units:** mm, degrees (UI), radians (internal)

## 1. Purpose

Add a feature named **Hirth Coupling Generator** that lets users configure a printable, adjustable face-serrated joint for mounting arms. The user enters dimensions and tooth count; the application calculates all derived dimensions, creates the actual 3D solid mesh, and displays one or two coupling halves in an interactive Three.js viewport. The joint must be adjustable by loosening a central bolt, separating the teeth, rotating to a new indexed angle and tightening again.

This specification defines a simplified constant-depth radial face spline (Hirth-style coupling) for FDM printing, not a precision industrial Hirth coupling. It is a geometric design tool, not a certified strength calculator. The first implementation is a standalone joint disc; integration of an arbitrary mounting arm body is outside MVP scope.

## 2. Functional requirements

| ID | Requirement |
|---|---|
| FR-01 | Add a feature page to the existing app, suggested route `/tools/hirth-coupling`. Follow existing navigation, styling, authentication and localization patterns. |
| FR-02 | Provide editable dimensions, tooth count, print clearances and recommended presets. |
| FR-03 | Recalculate all dimensions immediately when valid input changes; retain full floating-point precision internally. |
| FR-04 | Generate a watertight 3D coupling with a through bore, recessed hub and radial serrations. Do not substitute textures or overlapping decorative teeth for real geometry. |
| FR-05 | Provide single-part, assembled, exploded and adjustment preview modes. |
| FR-06 | Display dimensions, angular resolution, tooth cross section and Fusion 360 construction values. |
| FR-07 | Support orbit, pan, zoom, reset, top/front/isometric views and optional wireframe. |
| FR-08 | Export configuration JSON and dimension report; provide binary STL export of an individual part in mm. |
| FR-09 | Validate geometry and display manufacturing warnings without falsely claiming load capacity. |
| FR-10 | Reset to defaults, load presets and optionally persist configuration using existing app storage. |
| FR-11 | Operate locally in the browser; no backend request is required for calculation or geometry generation. |

## 3. UI design

Desktop: three regions — parameter controls, central interactive Three.js viewport, calculated results. On narrow screens, stack controls, viewport and results. Use existing application theme and accessible form controls.

### 3.1 Inputs

| Key | Display name | Default | Proposed UI range / notes |
|---|---|---:|---|
| `outerDiameter` D | Outer diameter | 50 mm | 20–150 mm |
| `innerToothDiameter` Di | Tooth ring inner diameter | 20 mm | Must be larger than bore; smaller than D |
| `bodyThickness` T | Reference body thickness | 12 mm | 3–40 mm |
| `toothCount` N | Number of teeth | 36 | Integer 8–120 |
| `toothDepth` H | Nominal peak-to-root depth | 1.6 mm | 0.3–5 mm, constrained by T |
| `boltDiameter` B | Nominal bolt diameter | 6 mm | Presets M3/M4/M5/M6/M8/M10/M12, or custom |
| `boreAllowance` Cb | Diametral bolt-hole clearance | 0.5 mm | 0–1.5 mm; not per-side |
| `hubRecess` R | Recess below theoretical crest plane | 1.8 mm | Must exceed H for this mesh implementation |
| `flatFraction` f | Nominal root and crest flat width / angular pitch | 0.10 | 0.02–0.25 |
| `tipTrim` Ct | Axial crest truncation | 0.15 mm | 0–H (exclusive) |
| `nozzleDiameter` dN | Printer nozzle diameter | 0.4 mm | 0.2–1.2 mm; advisory only |
| `segmentsPerTooth` M | Base angular samples per pitch | 12 | Even integer 4–32; advanced |
| `loftInnerOffset` A1 | Inner Fusion construction plane | 8 mm | CAD report only; derive default as Di/2 − 2 mm |
| `loftOuterOffset` A2 | Outer Fusion construction plane | 26 mm | CAD report only; derive default as D/2 + 1 mm |

Expose derived bore diameter as read-only. Offer an optional custom bore override only if explicitly implemented; do not silently use two competing inputs. Offer advanced settings in a collapsible panel.

Presets (starting points only):

- Default / general purpose: D=50, Di=20, N=36, H=1.6, T=12, M6.
- Coarse locking: same dimensions, N=24 (15° indexing).
- Fine indexing: same dimensions, N=48 (7.5° indexing); warn about fine teeth.
- Reset all values including print and preview settings when requested.

### 3.2 Output panel

Show dimensions in mm (normally 2–3 decimals), angular resolution in degrees, pitch at inner/mean/outer radii, nominal flank angle at those radii, crest/root widths, bore and hub dimensions, locked thickness, release travel, construction-plane offsets and triangle widths. Display geometry warnings with explicit corrective actions. Provide copy dimensions, JSON export, STL export and optional PNG snapshot actions.

## 4. Calculation engine

Create a pure TypeScript module with no DOM, React or Three.js dependencies. All dimensions are mm. Use radians in trigonometric functions; only format or convert for display. Never round intermediate results.

### 4.1 Basic geometry

```text
Db = B + Cb                  bolt bore diameter
rb = Db / 2                  bolt bore radius
ri = Di / 2                  inner tooth radius
ro = D / 2                   outer tooth radius
rm = (ri + ro) / 2           mean tooth radius
W  = ro - ri                 radial tooth ring width
P  = 2π / N                  angular pitch in radians
Pdeg = 360 / N               angular increment in degrees
HalfPitchDeg = Pdeg / 2      phase for complementary halves
A_ring = π * (ro² - ri²)     projected annular area (not actual contact area)
Z_root = T - H               tooth root height from bottom
Z_hub = T - R                recessed hub height from bottom
Z_crest = T - Ct             actual highest tooth crest
H_actual = H - Ct            actual crest-to-root depth
```

One complete tooth and one groove occupy a single angular pitch. **Do not create 2N teeth.** N teeth give N discrete relative positions over one full revolution.

### 4.2 Circular pitch and width calculations

For each r ∈ {ri, rm, ro}:

```text
ArcPitch(r)     = r * P
ChordPitch(r)   = 2 * r * sin(P/2)
TangentPitch(r) = 2 * r * tan(P/2)
```

These quantities are different: arc pitch is along a circle, chord pitch is straight between points, and tangent pitch is the span of a pitch wedge on a plane perpendicular to its radial centreline. Use arc pitch for circumferential tooth dimensions, tangent pitch for the legacy Fusion triangular sketch. Never use degrees directly in JavaScript `Math.sin` or `Math.tan`.

### 4.3 Printable tooth profile (canonical generator)

The radial tooth profile is defined by its axial height as a function of angle, with constant nominal depth at every radius. The flat-root and flat-crest fractions make the profile configurable. Crest trimming creates clearance at the opposite root while maintaining nominal flank engagement. All teeth are identical and periodic.

For any angle θ in radians, measured from the +X axis:

```text
u = positiveModulo(θ / P, 1)       normalized phase in [0,1)
q = min(u, 1-u)                     distance to nearest groove centre
 a = f / 2                          end of nominal root flat
 b = 0.5 - f / 2                    start of nominal crest flat
v = clamp((q - a) / (b - a), 0, 1)
h0(θ) = -H + H*v                    untrimmed height relative to T
h(θ)  = min(h0(θ), -Ct)              trimmed profile
z(θ)  = T + h(θ)                    actual top surface
```

At θ=0 the groove is at the root. At θ=P/2 the tooth is at the crest. For the untrimmed profile, `h0(θ) + h0(θ + P/2) = -H`. This complementarity is what permits two identical parts to mesh when correctly phased.

For the trimmed profile:

```text
qTrim = a + (b-a)*(1 - Ct/H)
RootFlatFraction = f
CrestFlatFraction = 1 - 2*qTrim = f + (1 - 2*f)*(Ct/H)
RootFlatArc(r) = r * P * f
CrestFlatArc(r) = r * P * CrestFlatFraction
RootFlatChord(r) = 2*r*sin(P*f/2)
CrestFlatChord(r) = 2*r*sin(P*CrestFlatFraction/2)
NominalFlankRun(r) = r * P * (0.5-f)
FlankAngleFromTangent(r) = atan(H / NominalFlankRun(r)) * 180/π
```

Flank angle here is measured from the local tangential horizontal direction, not the pressure-angle convention of industrial couplings. It varies with radius; do not label it as a single constant 45° flank angle. The trimmed flank has the same nominal slope but a shorter run. The root/crest widths are geometric estimates at each radius, not a guarantee of slicer resolution.

If an ideal sharp triangle is needed for CAD comparison, use the mathematical limit f=0, Ct=0. The MVP UI keeps f>0 to aid printability; exact zero is not needed in normal usage.

### 4.4 Fusion 360 construction calculator (secondary/legacy method)

Provide these values to reproduce the earlier simplified triangular loft-cut approach. The disc uses XY plane, extruded T along +Z. The two profile planes are offsets from YZ, located at x=A1 and x=A2. Both triangle upper edges lie on Z=T and the downward apex lies at Z=T-H.

```text
A1 = ri - 2 mm               default; must satisfy 0 < A1 < ri
A2 = ro + 1 mm               default; must satisfy A2 > ro
TriangleWidth1 = 2*A1*tan(π/N)
TriangleWidth2 = 2*A2*tan(π/N)
TriangleHeight = H
PlaneSpacing = A2 - A1
PatternCount = N
PatternAngle = 360°
```

Each sketch triangle has local world coordinates `(A, -width/2, T)`, `(A, +width/2, T)`, `(A, 0, T-H)`. Loft between the profiles as a cut, then circular-pattern the feature around Z. Recess the centre to Z_hub and add bore Db. Both triangles must be centered on the same radial line.

Important: this basic Fusion method produces sharp triangular grooves with a height law that is linear in tangent-plane coordinates (proportional to |tan θ|), not exactly the angular-linear flat/trimmed canonical profile in §4.3. The calculated sketch values are therefore a **legacy CAD reference**, not an exact description of the exported mesh. If an exact CAD match is required, implement a separate CAD export workflow or a future loft profile that incorporates the same breakpoints and verify the resulting geometry. Do not silently claim exact equivalence. STEP export is outside MVP.

### 4.5 Assembly calculations

The mesh is built in local coordinates Z=0 to approximately T. Lower part remains unchanged. Upper part is rotated 180° around X to face downward, then rotated around world Z by phase `φ = P/2 + k*P`, k integer.

```text
LockedHeight = 2*T - H                   bottom-to-bottom axial envelope
LockedTranslationZ = 2*T - H             upper part local origin position
HubFaceGap = 2*R - H                     gap between recessed hub faces
NominalCrestRootClearance = Ct           at paired crest/root locations
MinReleaseTravel = max(0, H - 2*Ct)      analytical full-rotation minimum lift
RecommendedReleaseTravel = H + 0.5       conservative visualization travel
UpperZ = 2*T - H + lift                   lift ≥ 0
IndexAngleDeg = k * 360/N                 user-facing indexed relative angle
```

The actual maximum/minimum of the paired tooth envelope is determined by its profile; the minimum release formula uses the global highest crests. Keep extra manufacturing clearance in the real bolt travel. Nominal locked flank contact exists when lift=0; positive lift adds a uniform axial separation. Do not add a default positive locked gap if claiming actual flank contact.

For ideal angular geometry, upper mating surface at world angle θ is `T-H+lift-h(φ-θ)`. Lower surface is `T+h(θ)`. Gap is `lift-H-h(θ)-h(φ-θ)` and is nonnegative at the correct phase for the trimmed profile. This is a useful test for no intersection. At off-index angles, do not allow closing before snapping to a valid position.

## 5. Default numeric example (golden test)

Input: D=50, Di=20, T=12, N=36, H=1.6, B=6, Cb=0.5, R=1.8, f=0.10, Ct=0.15, nozzle=0.4 mm.

| Output | Expected value |
|---|---:|
| Bolt bore diameter / radius | 6.5 / 3.25 mm |
| Inner / mean / outer radius | 10 / 17.5 / 25 mm |
| Radial tooth width | 15 mm |
| Index pitch / mating phase | 10° / 5° |
| Arc pitch (inner / mean / outer) | 1.745329 / 3.054326 / 4.363323 mm |
| Inner construction plane / outer construction plane | 8 / 26 mm |
| Triangle widths (inner / outer) | 1.399819 / 4.549410 mm |
| Nominal triangular depth | 1.6 mm |
| Root / hub / actual crest Z | 10.4 / 10.2 / 11.85 mm |
| Actual tooth depth | 1.45 mm |
| Root flat fraction / crest flat fraction | 0.10 / 0.175 |
| Root flat arc (inner / outer) | 0.174533 / 0.436332 mm |
| Crest flat arc (inner / outer) | 0.305433 / 0.763582 mm |
| Locked pair axial thickness | 22.4 mm |
| Recessed hub face gap | 2.0 mm |
| Crest-root clearance | 0.15 mm |
| Minimum analytical release travel | 1.30 mm |
| Recommended release travel | 2.1 mm |

The default fine inner features trigger a nozzle-width advisory. This is not a validation failure: suggest testing 24 teeth or increasing the inner tooth diameter, ring dimensions or appropriate flat fraction. Print a test pair before using it in a loaded arm.

## 6. Three.js implementation

Use the existing React application and TypeScript if available. Use `three` directly or the app's existing React Three Fiber renderer. Do not introduce a second competing rendering framework. Suggested package additions if missing: `three`, `@types/three` where appropriate; import OrbitControls and STLExporter from the matching installed Three.js addon package. All calculations and mesh generation should be deterministic.

### 6.1 Component structure

```text
features/hirth-coupling/
  HirthCouplingPage.tsx
  components/
    ParameterForm.tsx
    CouplingViewport.tsx
    ResultsPanel.tsx
    ToothProfileChart.tsx
    AssemblyControls.tsx
    ExportActions.tsx
  domain/
    types.ts
    defaults.ts
    validate.ts
    calculate.ts
    toothProfile.ts
    meshBuilder.ts
    assembly.ts
  export/
    exportStl.ts
    exportJson.ts
    exportReport.ts
  tests/
    calculate.test.ts
    geometry.test.ts
    assembly.test.ts
    integration.test.tsx
```

Adapt folder names to the existing project, rather than changing its architecture. Domain calculation functions should have no side effects.

### 6.2 Data types

```ts
interface HirthParameters {
  outerDiameter: number;
  innerToothDiameter: number;
  bodyThickness: number;
  toothCount: number;
  toothDepth: number;
  boltDiameter: number;
  boreAllowance: number;
  hubRecess: number;
  flatFraction: number;
  tipTrim: number;
  nozzleDiameter: number;
  segmentsPerTooth: number;
  loftInnerOffset?: number;
  loftOuterOffset?: number;
}
interface PitchDimensions {
  radius: number;
  arcPitch: number;
  chordPitch: number;
  tangentPitch: number;
  rootFlatArc: number;
  crestFlatArc: number;
  rootFlatChord: number;
  crestFlatChord: number;
  nominalFlankRun: number;
  flankAngleDeg: number;
}
interface HirthDerived {
  boreDiameter: number;
  boreRadius: number;
  innerRadius: number;
  meanRadius: number;
  outerRadius: number;
  radialWidth: number;
  pitchRad: number;
  pitchDeg: number;
  matingPhaseRad: number;
  projectedRingArea: number;
  rootZ: number;
  hubZ: number;
  crestZ: number;
  actualDepth: number;
  rootFlatFraction: number;
  crestFlatFraction: number;
  inner: PitchDimensions;
  mean: PitchDimensions;
  outer: PitchDimensions;
  lockedHeight: number;
  hubFaceGap: number;
  minReleaseTravel: number;
  recommendedReleaseTravel: number;
  loft: { innerOffset: number; outerOffset: number;
          innerWidth: number; outerWidth: number;
          height: number; spacing: number; patternCount: number;
          patternAngleDeg: number };
}
interface MeshData {
  positions: Float32Array;
  indices: Uint32Array;
}
```

### 6.3 Core profile implementation

```ts
const mod1 = (x: number) => ((x % 1) + 1) % 1;
const clamp01 = (x: number) => Math.max(0, Math.min(1, x));

function toothHeight(theta: number, p: HirthParameters): number {
  const pitch = 2 * Math.PI / p.toothCount;
  const u = mod1(theta / pitch);
  const q = Math.min(u, 1 - u);
  const a = p.flatFraction / 2;
  const b = 0.5 - p.flatFraction / 2;
  const h0 = -p.toothDepth + p.toothDepth * clamp01((q-a)/(b-a));
  return p.bodyThickness + Math.min(h0, -p.tipTrim);
}
```

### 6.4 Solid mesh generation (no CSG required)

Build a single closed solid with a central through hole. The cross-section has six circumferential bands:

1. Bottom annulus from rb to ro at Z=0.
2. Outer cylindrical wall at ro from Z=0 to z(θ).
3. Serrated top annulus from ri to ro at z(θ).
4. Inner vertical tooth shoulder at ri from Z_hub to z(θ).
5. Recessed hub annulus from rb to ri at Z_hub.
6. Bore inner wall at rb from Z=0 to Z_hub.

For each angular sample θ, create vertices on six rings:

```text
B0 = (rb*cosθ, rb*sinθ, 0)
O0 = (ro*cosθ, ro*sinθ, 0)
OT = (ro*cosθ, ro*sinθ, z(θ))
IT = (ri*cosθ, ri*sinθ, z(θ))
IH = (ri*cosθ, ri*sinθ, Z_hub)
BH = (rb*cosθ, rb*sinθ, Z_hub)
```

**Angular sampling:** Include all profile breakpoints (not only equally spaced angles), so tooth flat and slope transitions are accurately represented. Use a half-pitch/reflection-symmetric sample grid to ensure assembled mesh correspondence:

```text
qTrim = a + (b-a)*(1-Ct/H)
seed phases = {j/M | j=0..M-1} ∪ {0,a,b,qTrim,0.5}
for every seed s include mod1(s), mod1(-s), mod1(s+0.5), mod1(-s+0.5)
sort and deduplicate to tolerance 1e-10, including wraparound near 0/1
for k=0..N-1, for each phase u:
    θ = (k+u)*P
```

Do not duplicate the final 2π vertex; wrap `jNext=(j+1)%K`, where K is the total angular sample count. Use identical angle lists for all six rings. The tooth surface between each adjacent angular pair is generally a nonplanar quadrilateral. Use a **four-triangle fan about a face-center vertex** (arithmetic mean of its four vertices), instead of a single asymmetric diagonal. This avoids mismatched diagonals when the second part is flipped and rotated into engagement. Flat surfaces and vertical walls may use two triangles per quad. The fan gives a faceted approximation of the angular profile; increasing sampling improves curvature accuracy.

For each pair of adjacent angle indices j and n, outward-facing quad winding, where A[j] denotes ring A at index j:

```text
Bottom:        B0[j], B0[n], O0[n], O0[j]
Outer wall:    O0[j], O0[n], OT[n], OT[j]
Tooth surface: IT[j], OT[j], OT[n], IT[n]   (fan)
Inner shoulder: IH[j], IT[j], IT[n], IH[n]
Hub top:       BH[j], IH[j], IH[n], BH[n]
Bore wall:     B0[j], BH[j], BH[n], B0[n]
```

For flat quads, emit `(a,b,c)` and `(a,c,d)`. For fan quads, append center m and emit `(a,b,m),(b,c,m),(c,d,m),(d,a,m)`. This produces shared vertices at the common ring edges and a closed mesh. With K angle samples and no other details, expected counts are 7K vertices and 14K triangles. Require R>H to prevent degenerate inner shoulder faces. Do not merge parts or add preview bolts to the export mesh.

### 6.5 BufferGeometry and rendering

```ts
import * as THREE from 'three';

function toGeometry(data: MeshData): THREE.BufferGeometry {
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.BufferAttribute(data.positions, 3));
  g.setIndex(new THREE.BufferAttribute(data.indices, 1));
  g.computeVertexNormals();
  g.computeBoundingBox();
  g.computeBoundingSphere();
  return g;
}
```

Use a closed, consistently wound mesh and `FrontSide`; do not hide missing faces with DoubleSide. Keep the original indexed geometry for export/topology validation. For visual clarity use flatShading or a separately generated normal-split rendering geometry; do not smooth away sharp tooth ridges. If making a separate render geometry, dispose of it and the original when no longer used.

- Use Z as mechanical axis, set camera up to `(0,0,1)` before OrbitControls initialization, and provide an XY grid (rotate default GridHelper from XZ into XY).
- Use perspective or orthographic camera, with automatic fit based on the bounding sphere. Camera zoom should be preserved on small dimension changes unless user resets.
- Use neutral PETG-like material; distinguish upper/lower halves by color. Add ambient/hemisphere and directional lighting to show teeth.
- Show axial/radial dimension guides (not exported), toggle cross-section/profile chart and wireframe.
- Generate geometry only when valid design parameters change. Preview transformations must not trigger mesh rebuilding. Reuse the same immutable geometry for both halves.
- Debounce slider changes (~100 ms), use memoization, dispose stale GPU geometries/materials, and cancel stale worker results if a Web Worker is used. Do not depend on network access.

### 6.6 Assembly transforms and adjustment interaction

For a pair of identical meshes, group rotation order explicitly; do not rely on ambiguous Euler order. The upper part rotation is `Rz(phase) * Rx(π)`.

```ts
const qFlip = new THREE.Quaternion().setFromAxisAngle(
  new THREE.Vector3(1, 0, 0), Math.PI);
const qPhase = new THREE.Quaternion().setFromAxisAngle(
  new THREE.Vector3(0, 0, 1), phaseRad);
upper.quaternion.copy(qPhase).multiply(qFlip);
upper.position.set(0, 0, 2 * p.bodyThickness - p.toothDepth + lift);
```

Preview state machine:

| Mode | Behavior |
|---|---|
| Single | Show lower half only, teeth facing +Z. |
| Locked | lift=0; phase=P/2+kP. Angle selector moves through integer positions. |
| Exploded | lift≥recommended release travel; display both halves and optional schematic bolt. |
| Adjusting | First lift, then allow free relative angle rotation; closing snaps to nearest indexed angle before reducing lift to zero. |

When animating between locked positions, perform three stages: unlock/lift, rotate, reseat. Never rotate through engaged teeth. On lock, calculate `k = round(userAngleRad/P)` and normalize k modulo N for display. Here userAngle is relative to nominal mating phase; the phase offset is internal. For an arbitrary phase, refuse closing unless its normalized distance from the nearest permitted position is within numerical tolerance. Provide plus/minus index buttons, free angle control in adjusting mode and an exploded-distance slider. Optional preview M6 bolt, nut and washer may be illustrative only; do not invent their actual dimensions or include them in coupling STL.

## 7. Validation and printability warnings

Reject invalid input and disable export; keep the previous valid geometry with a clearly visible stale-preview message.

- All numeric inputs must be finite; toothCount and segmentsPerTooth must be integers; M even. Enforce UI bounds consistently.
- `0 < rb < ri < ro`; `T > R > H > 0`; `0 ≤ Ct < H`; `0 < f < 0.5` (enforce stricter configured bounds in UI).
- `B > 0`, `Cb ≥ 0`, nozzle > 0. Check `ro-ri` and `ri-rb` are nonzero and satisfy configured minimum practical widths or display a warning.
- For the legacy report: `0 < A1 < ri`, `A2 > ro`; invalid custom CAD values invalidate only the CAD report if solid inputs remain valid. If an automatically derived A1 is invalid, fall back to ri/2 and clearly report it.
- Warn if remaining thickness below hub `T-R` or tooth root `T-H` is less than an initial heuristic of 3 mm. Warn if radial material around bore `ri-rb` or tooth ring width `ro-ri` is less than 3 mm. These thresholds are guidance only, not validated safety limits.
- Warn if root or crest flat arc at ri is smaller than nozzle diameter, or actual depth is less than two chosen layer heights if layer height is added to the UI. Suggest fewer teeth, increased inner diameter or alternate tooth profile. Do not silently modify input.
- Clearances depend on printer calibration and material. PETG creep, layer adhesion, tooth shear, bolt preload, arm leverage and cyclic loading are not represented by this geometry. Recommend large steel washers, fillets at any arm connection and physical prototype testing with a dummy load. Do not label any configuration as safe for a rated load without separate analysis and testing.

## 8. Export and storage

- **STL:** Export the single lower coupling mesh at its local origin, Z=0, scale=1, no scene guides, camera, bolt or upper preview. Use `STLExporter.parse(mesh, {binary:true})`, update matrixWorld, create Blob and use existing download mechanism. STL has no embedded unit metadata; label it explicitly as mm and instruct import at mm scale. Export only after topology and geometry validation pass. Identical mating part can use the same STL twice.
- **JSON:** Store `schemaVersion`, `profileType: 'radial-angular-linear-v1'`, units `mm`, input parameters, optional preview preferences; derived values may be included but must always be recomputed on import. Reject unknown incompatible profile versions and non-finite or invalid imported values. Use existing local settings mechanism if available.
- **Dimension report:** Provide text/Markdown or existing app PDF functionality; include inputs, derived values, formulas, warnings, print notes and explicit distinction of legacy CAD reference from actual mesh.
- Optional PNG preview: capture the viewport on demand; exclude other private UI content. Future STEP/3MF support requires separate export implementation; do not rename STL as STEP.

## 9. Nonfunctional requirements

- Target geometry update within 150 ms for default configuration on a typical modern desktop; verify with actual profiling. Use a worker for expensive configurations if necessary. Avoid UI blocking and establish a configurable triangle-count cap.
- Offline-capable after application assets load; no external uploads or telemetry required by this feature.
- Keyboard-accessible input labels, focus indicators and control actions; text alternatives for the numerical model; responsive layout and readable contrast.
- Gracefully handle WebGL unavailable/context loss; calculation and report still work without preview. Explain when STL export is unavailable versus when only rendering is unavailable.
- Deterministic outputs from identical validated inputs and resolution. Avoid global mutable state and GPU resource leaks.

## 10. Test plan and acceptance criteria

1. **Formula tests:** Default values in §5 within 0.00001 mm or degree; 24 teeth→15°, 48→7.5°, 72→5°. Check arc, chord, tangent are not accidentally substituted for one another. Verify unit conversion and positive modulo.
2. **Profile tests:** At θ=0, z=T-H; at θ=P/2, z=T-Ct. Periodic across 2π, symmetric around groove centre. For random phases verify untrimmed complement `h0(θ)+h0(θ+P/2)=-H`; trimmed pair sum ≤ -H.
3. **Topology:** Every undirected indexed mesh edge appears exactly twice, once in each direction; no zero-area triangles, NaN/Infinity, duplicate seam vertices or unused vertices. Verify positive signed volume and expected vertex/triangle counts. An annulus-shaped solid with one bore has Euler characteristic V-E+F=0. Check actual bounds and measured dimensions within sampling tolerance. Do not count STL triangle-soup duplicate vertices until welded for verification.
4. **Assembly:** At every indexed phase verify sampled analytical and triangulated mating gap ≥ −epsilon (e.g. 1e-5 mm for default scale, scale appropriately). Verify actual crest/root clearance and zero nominal flank gap; test seam and face centers, not just vertices. Include random valid configurations. Test a half-step off-index angle produces interference if attempted to close under normal defaults. Full-rotation release must avoid intersection. Require snap-to-index before lock.
5. **Export:** Parse generated STL in test; verify watertightness after coordinate welding, units by bounding dimensions, bore remains open, no guides or duplicated meshes, consistent triangle winding. Import into Bambu Studio or another slicer as mm and verify no repair required for default test model.
6. **UI:** Editing inputs updates calculations and viewport; invalid input shows errors, disables affected export, preserves last valid geometry. Preview modes and angle controls work; reset and JSON round trip restore expected state. Responsive and WebGL unavailable fallbacks tested.
7. **Performance:** Test repeated parameter changes and navigating away; ensure stale geometry is disposed, memory does not grow unbounded, assembly rotation does not rebuild geometry.
8. **Physical acceptance:** Print two matching parts in PETG with the intended nozzle, evaluate actual engagement, loosen/relock and check for backlash or slipping under controlled dummy load. Record printer, filament, settings and results; do not assign load rating from geometry alone.

## 11. Implementation order

1. Inspect the existing web application structure, renderer, theme and navigation. Add the feature route and pure domain calculation/validation modules with unit tests.
2. Implement parameter form and calculated results; verify default golden values before 3D work.
3. Implement tooth sampling and indexed mesh builder. Validate closed topology, correct winding and bore. Render a single coupling.
4. Implement paired assembly and adjustment state machine, dimension guides and profile chart; verify nonintersection at locked indexed positions.
5. Implement JSON/report/STL export and validate slicer import. Add presets, persistence, responsive behavior and error states.
6. Run tests, profile interactive editing and physically prototype before using in a production mounting arm.

## 12. Official Three.js references

- BufferGeometry: https://threejs.org/docs/pages/BufferGeometry.html
- Custom BufferGeometry manual: https://threejs.org/manual/pages/custom-buffergeometry.html
- OrbitControls: https://threejs.org/docs/pages/OrbitControls.html
- STLExporter: https://threejs.org/docs/pages/STLExporter.html

Use documentation matching the Three.js version already installed in the project.
