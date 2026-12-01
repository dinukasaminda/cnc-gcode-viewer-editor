import { HIRTH_BOUNDS, MAX_TRIANGLES, MIN_WALL_MM } from './defaults.ts';
import { calculateHirth } from './calculate.ts';
import { samplePhases } from './toothProfile.ts';
import type { HirthParameters, ValidationIssue, ValidationResult } from './types.ts';

const LABELS: Record<keyof HirthParameters, string> = {
  outerDiameter: 'Outer diameter',
  innerToothDiameter: 'Tooth ring inner diameter',
  bodyThickness: 'Body thickness',
  toothCount: 'Number of teeth',
  toothDepth: 'Tooth depth',
  boltDiameter: 'Bolt diameter',
  boreAllowance: 'Bore clearance',
  hubRecess: 'Hub recess',
  flatFraction: 'Flat fraction',
  tipTrim: 'Tip trim',
  nozzleDiameter: 'Nozzle diameter',
  segmentsPerTooth: 'Segments per tooth',
  loftInnerOffset: 'CAD inner plane A1',
  loftOuterOffset: 'CAD outer plane A2',
};

export function fieldLabel(k: keyof HirthParameters): string {
  return LABELS[k];
}

const mm = (x: number) => `${x.toFixed(3)} mm`;

/** Estimated triangle count for the solid (14 per angular sample). */
export function estimateTriangles(p: HirthParameters): number {
  return 14 * p.toothCount * samplePhases(p).length;
}

export function validateHirth(p: HirthParameters): ValidationResult {
  const issues: ValidationIssue[] = [];
  const err = (field: keyof HirthParameters | undefined, message: string, fix?: string) =>
    issues.push({ level: 'error', field, message, fix });
  const warn = (field: keyof HirthParameters | undefined, message: string, fix?: string) =>
    issues.push({ level: 'warning', field, message, fix });

  // 1. Finite numbers, integer / even constraints, UI bounds.
  for (const key of Object.keys(HIRTH_BOUNDS) as (keyof typeof HIRTH_BOUNDS)[]) {
    const v = p[key];
    const b = HIRTH_BOUNDS[key];
    if (typeof v !== 'number' || !Number.isFinite(v)) {
      err(key, `${LABELS[key]} must be a finite number.`);
      continue;
    }
    if (b.integer && !Number.isInteger(v)) err(key, `${LABELS[key]} must be a whole number.`);
    if (b.even && v % 2 !== 0) err(key, `${LABELS[key]} must be an even number.`);
    if (v < b.min || v > b.max) err(key, `${LABELS[key]} must be between ${b.min} and ${b.max}.`);
  }
  for (const key of ['loftInnerOffset', 'loftOuterOffset'] as const) {
    const v = p[key];
    if (v != null && !Number.isFinite(v)) err(key, `${LABELS[key]} must be a finite number.`);
  }
  if (issues.some((i) => i.level === 'error')) return { valid: false, issues };

  const T = p.bodyThickness;
  const H = p.toothDepth;
  const R = p.hubRecess;
  const Ct = p.tipTrim;
  const rb = (p.boltDiameter + p.boreAllowance) / 2;
  const ri = p.innerToothDiameter / 2;
  const ro = p.outerDiameter / 2;

  // 2. Geometric ordering.
  if (!(rb < ri)) {
    err('innerToothDiameter', `Bore Ø${mm(2 * rb)} must be smaller than the tooth ring inner diameter.`, 'Increase the inner tooth diameter or use a smaller bolt.');
  }
  if (!(ri < ro)) {
    err('outerDiameter', 'Outer diameter must be larger than the tooth ring inner diameter.', 'Increase D or reduce Di.');
  }
  if (!(R > H)) {
    err('hubRecess', `Hub recess (${mm(R)}) must exceed tooth depth (${mm(H)}).`, 'Increase the hub recess or reduce tooth depth.');
  }
  if (!(T > R)) {
    err('bodyThickness', `Body thickness (${mm(T)}) must exceed hub recess (${mm(R)}).`, 'Increase thickness or reduce hub recess.');
  }
  if (!(Ct >= 0 && Ct < H)) {
    err('tipTrim', 'Tip trim must be ≥ 0 and smaller than tooth depth.', 'Reduce tip trim.');
  }
  if (!(p.flatFraction > 0 && p.flatFraction < 0.5)) {
    err('flatFraction', 'Flat fraction must be between 0 and 0.5.');
  }
  const tris = estimateTriangles(p);
  if (tris > MAX_TRIANGLES) {
    err('segmentsPerTooth', `Mesh would have ${tris.toLocaleString()} triangles (cap ${MAX_TRIANGLES.toLocaleString()}).`, 'Reduce segments per tooth or tooth count.');
  }
  if (issues.some((i) => i.level === 'error')) return { valid: false, issues };

  // 3. Printability heuristics (warnings only).
  const d = calculateHirth(p);
  if (T - R < MIN_WALL_MM) {
    warn('hubRecess', `Material under the hub (T − R = ${mm(T - R)}) is below ${MIN_WALL_MM} mm.`, 'Increase thickness or reduce the hub recess.');
  }
  if (T - H < MIN_WALL_MM) {
    warn('toothDepth', `Material under the tooth root (T − H = ${mm(T - H)}) is below ${MIN_WALL_MM} mm.`, 'Increase thickness or reduce tooth depth.');
  }
  if (ri - rb < MIN_WALL_MM) {
    warn('innerToothDiameter', `Radial wall around the bore (ri − rb = ${mm(ri - rb)}) is below ${MIN_WALL_MM} mm.`, 'Increase the inner tooth diameter or use a smaller bolt.');
  }
  if (ro - ri < MIN_WALL_MM) {
    warn('outerDiameter', `Tooth ring width (ro − ri = ${mm(ro - ri)}) is below ${MIN_WALL_MM} mm.`, 'Increase D or reduce Di.');
  }
  if (d.inner.rootFlatArc < p.nozzleDiameter || d.inner.crestFlatArc < p.nozzleDiameter) {
    warn(
      'toothCount',
      `At the inner radius the root flat (${mm(d.inner.rootFlatArc)}) / crest flat (${mm(d.inner.crestFlatArc)}) is narrower than the ${mm(p.nozzleDiameter)} nozzle.`,
      'Try fewer teeth (e.g. 24), a larger inner tooth diameter or a larger flat fraction, and print a test pair.'
    );
  }
  if (d.inner.arcPitch < 4 * p.nozzleDiameter) {
    warn('toothCount', `Inner tooth pitch (${mm(d.inner.arcPitch)}) is under 4 nozzle widths — teeth will print poorly.`, 'Reduce tooth count or enlarge the inner diameter.');
  }
  if (d.loft.innerFallback) {
    issues.push({ level: 'info', field: 'loftInnerOffset', message: `Derived A1 = ri − 2 mm is invalid; CAD report uses ri/2 = ${mm(ri / 2)}.` });
  }
  for (const e of d.loft.errors) {
    issues.push({ level: 'warning', field: 'loftInnerOffset', message: `${e} Only the CAD report is affected.` });
  }
  return { valid: true, issues };
}
