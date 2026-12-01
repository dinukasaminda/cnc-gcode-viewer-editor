import { pitchOf, qTrimOf } from './toothProfile.ts';
import type { HirthDerived, HirthParameters, LoftReport, PitchDimensions } from './types.ts';

const RAD2DEG = 180 / Math.PI;

export function pitchDimensions(r: number, p: HirthParameters, crestFlatFraction: number): PitchDimensions {
  const P = pitchOf(p);
  const f = p.flatFraction;
  const nominalFlankRun = r * P * (0.5 - f);
  return {
    radius: r,
    arcPitch: r * P,
    chordPitch: 2 * r * Math.sin(P / 2),
    tangentPitch: 2 * r * Math.tan(P / 2),
    rootFlatArc: r * P * f,
    crestFlatArc: r * P * crestFlatFraction,
    rootFlatChord: 2 * r * Math.sin((P * f) / 2),
    crestFlatChord: 2 * r * Math.sin((P * crestFlatFraction) / 2),
    nominalFlankRun,
    flankAngleDeg: Math.atan(p.toothDepth / nominalFlankRun) * RAD2DEG,
  };
}

/** Legacy Fusion 360 triangular loft-cut construction values (§4.4). */
export function loftReport(p: HirthParameters): LoftReport {
  const ri = p.innerToothDiameter / 2;
  const ro = p.outerDiameter / 2;
  const errors: string[] = [];
  let innerFallback = false;

  let A1: number;
  if (p.loftInnerOffset != null) {
    A1 = p.loftInnerOffset;
    if (!(Number.isFinite(A1) && A1 > 0 && A1 < ri)) {
      errors.push(`Inner construction plane A1 must satisfy 0 < A1 < ri (${ri.toFixed(3)} mm).`);
    }
  } else {
    A1 = ri - 2;
    if (!(A1 > 0 && A1 < ri)) {
      A1 = ri / 2;
      innerFallback = true;
    }
  }

  let A2: number;
  if (p.loftOuterOffset != null) {
    A2 = p.loftOuterOffset;
    if (!(Number.isFinite(A2) && A2 > ro)) {
      errors.push(`Outer construction plane A2 must be greater than ro (${ro.toFixed(3)} mm).`);
    }
  } else {
    A2 = ro + 1;
  }

  const t = Math.tan(Math.PI / p.toothCount);
  return {
    innerOffset: A1,
    outerOffset: A2,
    innerWidth: 2 * A1 * t,
    outerWidth: 2 * A2 * t,
    height: p.toothDepth,
    spacing: A2 - A1,
    patternCount: p.toothCount,
    patternAngleDeg: 360,
    innerFallback,
    errors,
  };
}

/** Pure calculation of every derived dimension. Assumes validated inputs. */
export function calculateHirth(p: HirthParameters): HirthDerived {
  const T = p.bodyThickness;
  const H = p.toothDepth;
  const Ct = p.tipTrim;
  const f = p.flatFraction;
  const boreDiameter = p.boltDiameter + p.boreAllowance;
  const ri = p.innerToothDiameter / 2;
  const ro = p.outerDiameter / 2;
  const P = pitchOf(p);
  const pitchDeg = 360 / p.toothCount;
  const crestFlatFraction = f + (1 - 2 * f) * (Ct / H);

  return {
    boreDiameter,
    boreRadius: boreDiameter / 2,
    innerRadius: ri,
    meanRadius: (ri + ro) / 2,
    outerRadius: ro,
    radialWidth: ro - ri,
    pitchRad: P,
    pitchDeg,
    matingPhaseRad: P / 2,
    matingPhaseDeg: pitchDeg / 2,
    projectedRingArea: Math.PI * (ro * ro - ri * ri),
    rootZ: T - H,
    hubZ: T - p.hubRecess,
    crestZ: T - Ct,
    actualDepth: H - Ct,
    rootFlatFraction: f,
    crestFlatFraction,
    qTrim: qTrimOf(p),
    inner: pitchDimensions(ri, p, crestFlatFraction),
    mean: pitchDimensions((ri + ro) / 2, p, crestFlatFraction),
    outer: pitchDimensions(ro, p, crestFlatFraction),
    lockedHeight: 2 * T - H,
    hubFaceGap: 2 * p.hubRecess - H,
    crestRootClearance: Ct,
    minReleaseTravel: Math.max(0, H - 2 * Ct),
    recommendedReleaseTravel: H + 0.5,
    loft: loftReport(p),
  };
}
