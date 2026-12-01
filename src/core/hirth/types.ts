/** Hirth coupling generator — shared types. Units: mm; angles radians unless suffixed `Deg`. */

export interface HirthParameters {
  /** D — outer diameter of the tooth ring. */
  outerDiameter: number;
  /** Di — inner diameter of the tooth ring. */
  innerToothDiameter: number;
  /** T — reference body thickness (bottom to theoretical crest plane). */
  bodyThickness: number;
  /** N — number of teeth (integer). */
  toothCount: number;
  /** H — nominal peak-to-root depth. */
  toothDepth: number;
  /** B — nominal bolt diameter. */
  boltDiameter: number;
  /** Cb — diametral bolt-hole clearance. */
  boreAllowance: number;
  /** R — hub recess below the theoretical crest plane. */
  hubRecess: number;
  /** f — root / crest flat width as a fraction of the angular pitch. */
  flatFraction: number;
  /** Ct — axial crest truncation. */
  tipTrim: number;
  /** dN — printer nozzle diameter (advisory only). */
  nozzleDiameter: number;
  /** M — base angular samples per pitch (even integer). */
  segmentsPerTooth: number;
  /** A1 — Fusion inner construction plane offset. Undefined = derived. */
  loftInnerOffset?: number;
  /** A2 — Fusion outer construction plane offset. Undefined = derived. */
  loftOuterOffset?: number;
}

export interface PitchDimensions {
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

export interface LoftReport {
  innerOffset: number;
  outerOffset: number;
  innerWidth: number;
  outerWidth: number;
  height: number;
  spacing: number;
  patternCount: number;
  patternAngleDeg: number;
  /** True when A1 fell back to ri/2 because the derived default was invalid. */
  innerFallback: boolean;
  /** Non-empty when custom CAD offsets are invalid (only the CAD report is affected). */
  errors: string[];
}

export interface HirthDerived {
  boreDiameter: number;
  boreRadius: number;
  innerRadius: number;
  meanRadius: number;
  outerRadius: number;
  radialWidth: number;
  pitchRad: number;
  pitchDeg: number;
  matingPhaseRad: number;
  matingPhaseDeg: number;
  projectedRingArea: number;
  rootZ: number;
  hubZ: number;
  crestZ: number;
  actualDepth: number;
  rootFlatFraction: number;
  crestFlatFraction: number;
  qTrim: number;
  inner: PitchDimensions;
  mean: PitchDimensions;
  outer: PitchDimensions;
  lockedHeight: number;
  hubFaceGap: number;
  crestRootClearance: number;
  minReleaseTravel: number;
  recommendedReleaseTravel: number;
  loft: LoftReport;
}

export interface MeshData {
  positions: Float32Array;
  indices: Uint32Array;
}

export type IssueLevel = 'error' | 'warning' | 'info';

export interface ValidationIssue {
  level: IssueLevel;
  field?: keyof HirthParameters;
  message: string;
  /** Explicit corrective action. */
  fix?: string;
}

export interface ValidationResult {
  /** True when the solid can be generated (no errors). */
  valid: boolean;
  issues: ValidationIssue[];
}

export type PreviewMode = 'single' | 'locked' | 'exploded' | 'adjusting';
