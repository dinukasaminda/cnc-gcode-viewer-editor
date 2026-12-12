/**
 * Deterministic leg-geometry optimizer: seeded random sampling followed by a
 * shrinking pattern search over the chosen free variables. Every candidate is
 * scored with the same `analyzeLeg` checks shown in the UI, so a reported
 * optimum always passes (or is the least-failing design found).
 */
import { analyzeLeg, hasPushrod, type LegAnalysis, type LegDesign, type LegRequirements, type ServoSpec } from './model.ts';

export type LegVariable =
  | 'thighMm'
  | 'shinMm'
  | 'crankMm'
  | 'leverMm'
  | 'couplerMm'
  | 'crankIndexDeg'
  | 'kneeServoXMm'
  | 'kneeServoZMm'
  | 'servoPulleyTeeth'
  | 'kneePulleyTeeth'
  | 'bellPivotMm'
  | 'bellInMm'
  | 'bellOutMm'
  | 'bellAngleDeg'
  | 'bellRod1Mm'
  | 'bellRod2Mm';

const linkage = (d: LegDesign) => hasPushrod(d);
const bell = (d: LegDesign) => d.kneeDrive === 'bellcrank';
/** Lever r2 and knee servo position are free (not locked by the parallelogram). */
const generalLinkage = (d: LegDesign) => bell(d) || (d.kneeDrive === 'linkage' && !d.parallelogram);

export const LEG_VARIABLES: {
  id: LegVariable;
  label: string;
  unit: string;
  /** Whether the variable affects this design (drive type / parallelogram lock). */
  applies: (d: LegDesign) => boolean;
  integer?: boolean;
}[] = [
  { id: 'thighMm', label: 'Thigh L1', unit: 'mm', applies: () => true },
  { id: 'shinMm', label: 'Shin L2', unit: 'mm', applies: () => true },
  { id: 'crankMm', label: 'Crank r1', unit: 'mm', applies: linkage },
  { id: 'leverMm', label: 'Lever r2', unit: 'mm', applies: generalLinkage },
  { id: 'couplerMm', label: 'Pushrod Lc', unit: 'mm', applies: (d) => d.kneeDrive === 'linkage' && !d.parallelogram },
  { id: 'crankIndexDeg', label: 'Crank index γ0', unit: '°', applies: linkage },
  { id: 'kneeServoXMm', label: 'Knee servo X', unit: 'mm', applies: generalLinkage },
  { id: 'kneeServoZMm', label: 'Knee servo Z', unit: 'mm', applies: generalLinkage },
  { id: 'servoPulleyTeeth', label: 'Servo pulley', unit: 'T', applies: (d) => d.kneeDrive === 'belt', integer: true },
  { id: 'kneePulleyTeeth', label: 'Knee pulley', unit: 'T', applies: (d) => d.kneeDrive === 'belt', integer: true },
  { id: 'bellPivotMm', label: 'Bell crank pivot', unit: 'mm', applies: bell },
  { id: 'bellInMm', label: 'Bell input arm', unit: 'mm', applies: bell },
  { id: 'bellOutMm', label: 'Bell output arm', unit: 'mm', applies: bell },
  { id: 'bellAngleDeg', label: 'Bell arm angle', unit: '°', applies: bell },
  { id: 'bellRod1Mm', label: 'Upper rod', unit: 'mm', applies: bell },
  { id: 'bellRod2Mm', label: 'Lower rod', unit: 'mm', applies: bell },
];

export interface VariableRange {
  free: boolean;
  min: number;
  max: number;
}

export type LegObjective = 'torque' | 'transmission' | 'travel' | 'inertia';

export const OBJECTIVES: Record<LegObjective, string> = {
  torque: 'Lowest peak servo torque',
  transmission: 'Best transmission angle (μ near 90°)',
  travel: 'Least knee servo travel',
  inertia: 'Lightest swinging leg (hip inertia)',
};

export const DEFAULT_RANGES: Record<LegVariable, VariableRange> = {
  thighMm: { free: true, min: 80, max: 150 },
  shinMm: { free: true, min: 80, max: 160 },
  crankMm: { free: true, min: 18, max: 35 },
  leverMm: { free: false, min: 18, max: 35 },
  couplerMm: { free: false, min: 70, max: 170 },
  crankIndexDeg: { free: true, min: 20, max: 70 },
  kneeServoXMm: { free: false, min: -30, max: 30 },
  kneeServoZMm: { free: false, min: -30, max: 30 },
  servoPulleyTeeth: { free: true, min: 16, max: 40 },
  kneePulleyTeeth: { free: true, min: 16, max: 60 },
  bellPivotMm: { free: false, min: 35, max: 75 },
  bellInMm: { free: true, min: 15, max: 35 },
  bellOutMm: { free: true, min: 15, max: 35 },
  bellAngleDeg: { free: true, min: 130, max: 190 },
  bellRod1Mm: { free: true, min: 40, max: 75 },
  bellRod2Mm: { free: true, min: 40, max: 75 },
};

export interface LegOptimizeRequest {
  design: LegDesign;
  requirements: LegRequirements;
  servo: ServoSpec;
  ranges: Record<LegVariable, VariableRange>;
  objective: LegObjective;
  seed: number;
  /** Total evaluations (sampling + refinement). */
  budget: number;
  /** Round lengths to this step (mm) so parts are printable/measurable. */
  roundMm: number;
}

export interface LegOptimizeResult {
  best: LegAnalysis;
  start: LegAnalysis;
  evaluations: number;
  improved: boolean;
  variables: LegVariable[];
}

function mulberry32(seed: number) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Lower is better. Failed checks dominate; the objective breaks ties. */
export function score(a: LegAnalysis, objective: LegObjective): number {
  const r = a.requirements;
  let penalty = 0;
  for (const c of a.checks) if (c.level === 'fail') penalty += 1000;
  // Graded pressure toward feasibility so the search can climb out of failures.
  penalty += Math.max(0, a.kneeSpanDeg - a.kneeTravelLimitDeg) * 10;
  penalty += Math.max(0, r.muMinDeg - a.sweep.muMin) * 10 + Math.max(0, a.sweep.muMax - r.muMaxDeg) * 10;
  penalty += a.sweep.failures * 50;
  const peak = Math.max(a.hipRequiredKgCm, a.kneeRequiredKgCm) / a.servo.stallKgCm;
  // Belt and direct drives have no toggle position, so no transmission-angle term.
  const mu = Number.isFinite(a.sweep.muMin) ? Math.max(Math.abs(90 - a.sweep.muMin), Math.abs(a.sweep.muMax - 90)) / 90 : 0;
  const travel = a.kneeSpanDeg / a.kneeTravelLimitDeg;
  const inertia = a.inertia.hipKgCm2 / 10;
  const main = objective === 'torque' ? peak : objective === 'transmission' ? mu : objective === 'travel' ? travel : inertia;
  const value = Number.isFinite(main) ? main : 100;
  // Small secondary terms keep results compact and well-conditioned.
  return penalty + value + 0.05 * peak + 0.02 * mu;
}

export function optimizeLeg(req: LegOptimizeRequest): LegOptimizeResult {
  const vars = LEG_VARIABLES.filter((v) => req.ranges[v.id].free && v.applies(req.design)).map((v) => v.id);
  const integer = new Set(LEG_VARIABLES.filter((v) => v.integer).map((v) => v.id));
  const start = analyzeLeg(req.design, req.requirements, req.servo);
  if (vars.length === 0) return { best: start, start, evaluations: 1, improved: false, variables: vars };

  const rand = mulberry32(req.seed);
  const clamp = (id: LegVariable, v: number) => {
    const { min, max } = req.ranges[id];
    const c = Math.min(Math.max(min, max), Math.max(Math.min(min, max), v));
    const step = integer.has(id) ? 1 : id === 'crankIndexDeg' ? 0.5 : req.roundMm;
    return step > 0 ? Math.round(c / step) * step : c;
  };
  const evalDesign = (d: LegDesign) => {
    const a = analyzeLeg(d, req.requirements, req.servo);
    return { a, s: score(a, req.objective) };
  };
  let best = { d: req.design, ...evalDesign(req.design) };
  let evaluations = 1;
  const sampling = Math.floor(req.budget * 0.4);
  for (; evaluations < sampling; evaluations++) {
    const d = { ...req.design };
    for (const id of vars) {
      const { min, max } = req.ranges[id];
      d[id] = clamp(id, min + rand() * (max - min));
    }
    const e = evalDesign(d);
    if (e.s < best.s) best = { d, ...e };
  }
  // Pattern search from the best sample.
  const steps = Object.fromEntries(vars.map((id) => [id, (req.ranges[id].max - req.ranges[id].min) / 4])) as Record<
    LegVariable,
    number
  >;
  while (evaluations < req.budget) {
    let moved = false;
    for (const id of vars) {
      for (const sign of [1, -1]) {
        if (evaluations >= req.budget) break;
        const d = { ...best.d, [id]: clamp(id, best.d[id] + sign * steps[id]) };
        if (d[id] === best.d[id]) continue;
        evaluations++;
        const e = evalDesign(d);
        if (e.s < best.s - 1e-9) {
          best = { d, ...e };
          moved = true;
        }
      }
    }
    if (!moved) {
      let tiny = true;
      for (const id of vars) {
        steps[id] /= 2;
        const floor = id === 'crankIndexDeg' ? 0.5 : Math.max(req.roundMm, 0.1);
        if (steps[id] >= floor) tiny = false;
      }
      if (tiny) break;
    }
  }
  return {
    best: best.a,
    start,
    evaluations,
    improved: score(best.a, req.objective) < score(start, req.objective) - 1e-9,
    variables: vars,
  };
}
