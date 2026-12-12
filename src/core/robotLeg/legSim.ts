/**
 * Gait simulation + input tuning for the quadruped leg. The engine is the Rust
 * crate `optimizer/crates/dpo-leg`, run by the desktop app (Tauri commands
 * `leg_sim_start / poll / stop / evaluate`). This module builds its request from
 * the leg inputs, lists the inputs it can tune and maps tuned values back.
 */
import { isDesktop } from '../platform.ts';
import { effective, hasPushrod, kneeEfficiency, type LegAnalysis, type LegDesign, type LegRequirements } from './model.ts';

export type SimMode = 'walk' | 'run' | 'stand' | 'down';
export type SimAlgorithm = 'de' | 'pso' | 'sa' | 'nm';

export const SIM_MODES: Record<SimMode, { label: string; hint: string }> = {
  walk: { label: 'Walking', hint: 'crawl, duty 0.75, cycloid swing' },
  run: { label: 'Running', hint: 'trot, duty 0.4, stride ×1.4, swing ×0.7' },
  stand: { label: 'Stand', hint: 'tall height, slow ±25 % weight shift' },
  down: { label: 'Down', hint: 'tall → crouch → tall in 3 s' },
};

/** label: short (select); name: full (results, sheet). */
export const SIM_ALGORITHMS: Record<SimAlgorithm, { label: string; name: string; hint: string }> = {
  de: { label: 'Diff. evolution', name: 'Differential evolution', hint: 'robust global search (default)' },
  pso: { label: 'Particle swarm', name: 'Particle swarm', hint: 'fast global search, 30 particles' },
  sa: { label: 'Sim. annealing', name: 'Simulated annealing', hint: 'single walker, cools over the budget' },
  nm: { label: 'Nelder–Mead', name: 'Nelder–Mead simplex', hint: 'local refinement from the current inputs' },
};

/** Priority choices → weights in the Rust cost (0 = objective off). */
export const PRIORITIES = { veryHigh: 10, high: 3, medium: 1, low: 0.3 } as const;
export type Priority = keyof typeof PRIORITIES;
export const PRIORITY_LABEL: Record<Priority, string> = { veryHigh: 'Very high', high: 'High', medium: 'Medium', low: 'Low' };

export type ObjectiveId = 'avoidFalling' | 'servoTorque' | 'structure' | 'roughTerrain' | 'power' | 'speed' | 'weight';

export const OBJECTIVES: { id: ObjectiveId; label: string; hint: string; priority: Priority }[] = [
  { id: 'avoidFalling', label: 'Avoid falling', hint: 'centre of mass inside the feet (crawl margin / trot diagonal), no servo stall', priority: 'veryHigh' },
  { id: 'servoTorque', label: 'Keep servo torque within safe limits', hint: 'hip / knee torque × SF under the torque–speed line', priority: 'veryHigh' },
  { id: 'structure', label: 'Structural strength', hint: 'link bending and pin bearing × SF_struct', priority: 'veryHigh' },
  { id: 'roughTerrain', label: 'Walk over dirt and small stones', hint: 'foot on a stone / in a hole, 1.25× impact, step clears the stone', priority: 'high' },
  { id: 'power', label: 'Reduce power consumption', hint: 'average servo power (copper loss + τ·ω)', priority: 'high' },
  { id: 'speed', label: 'Increase walking speed', hint: 'stride ÷ stance time (tune stride / swing time)', priority: 'medium' },
  { id: 'weight', label: 'Minimize robot weight', hint: 'thigh + shin mass; the robot mass follows', priority: 'medium' },
];

export interface ObjectiveSetting {
  on: boolean;
  priority: Priority;
}

export const DEFAULT_OBJECTIVES = Object.fromEntries(
  OBJECTIVES.map((o) => [o.id, { on: true, priority: o.priority }])
) as Record<ObjectiveId, ObjectiveSetting>;

/** Body layout and terrain for the balance / rough-ground objectives (mm). */
export interface SimEnvironment {
  bodyLengthMm: number;
  bodyWidthMm: number;
  comOffsetXMm: number;
  /** 0 = rigid body … 1 = centre of mass over the support centroid. */
  sway: number;
  stabilityTargetMm: number;
  stoneMm: number;
}

export const DEFAULT_ENVIRONMENT: SimEnvironment = {
  bodyLengthMm: 200,
  bodyWidthMm: 120,
  comOffsetXMm: 0,
  sway: 0.5,
  stabilityTargetMm: 15,
  stoneMm: 15,
};

/** An input the engine can tune: where it lives, its unit and a default search range. */
export interface SimInput {
  id: string;
  label: string;
  unit: string;
  target: 'design' | 'requirements';
  integer?: boolean;
  /** Default range around the current value v. */
  range: (v: number) => [number, number];
  /** Shown only when it changes the leg (drive / parallelogram). */
  applies: (d: LegDesign) => boolean;
  /** Selected by default. */
  initial?: boolean;
}

const around = (lo: number, hi: number, k = 0.3) => (v: number): [number, number] => [
  Math.max(lo, +(v * (1 - k)).toFixed(1)),
  Math.min(hi, +(v * (1 + k)).toFixed(1)),
];
const linkage = (d: LegDesign) => hasPushrod(d);
const general = (d: LegDesign) => d.kneeDrive === 'bellcrank' || (d.kneeDrive === 'linkage' && !d.parallelogram);
const bell = (d: LegDesign) => d.kneeDrive === 'bellcrank';
const always = () => true;

export const SIM_INPUTS: SimInput[] = [
  { id: 'thighMm', label: 'Thigh L1', unit: 'mm', target: 'design', range: around(50, 250), applies: always, initial: true },
  { id: 'shinMm', label: 'Shin L2', unit: 'mm', target: 'design', range: around(50, 250), applies: always, initial: true },
  { id: 'crankMm', label: 'Crank r1', unit: 'mm', target: 'design', range: around(8, 60, 0.4), applies: linkage, initial: true },
  { id: 'leverMm', label: 'Shin lever r2', unit: 'mm', target: 'design', range: around(8, 60, 0.4), applies: general },
  { id: 'couplerMm', label: 'Pushrod Lc', unit: 'mm', target: 'design', range: around(30, 250), applies: general },
  { id: 'crankIndexDeg', label: 'Lever index', unit: '°', target: 'design', range: () => [0, 90], applies: linkage },
  { id: 'kneeServoXMm', label: 'Knee servo X', unit: 'mm', target: 'design', range: (v) => [v - 30, v + 30], applies: general },
  { id: 'kneeServoZMm', label: 'Knee servo Z', unit: 'mm', target: 'design', range: (v) => [v - 30, v + 30], applies: general },
  { id: 'bellPivotMm', label: 'Bell crank pivot (along thigh)', unit: 'mm', target: 'design', range: around(10, 200, 0.3), applies: bell, initial: true },
  { id: 'bellPivotOffsetMm', label: 'Bell crank pivot offset', unit: 'mm', target: 'design', range: (v) => [v - 15, v + 15], applies: bell },
  { id: 'bellInMm', label: 'Bell crank input arm', unit: 'mm', target: 'design', range: around(8, 60, 0.4), applies: bell, initial: true },
  { id: 'bellOutMm', label: 'Bell crank output arm', unit: 'mm', target: 'design', range: around(8, 60, 0.4), applies: bell, initial: true },
  { id: 'bellAngleDeg', label: 'Bell crank arm angle', unit: '°', target: 'design', range: (v) => [Math.max(30, v - 40), Math.min(330, v + 40)], applies: bell },
  { id: 'bellRod1Mm', label: 'Upper rod', unit: 'mm', target: 'design', range: around(20, 250, 0.2), applies: bell },
  { id: 'bellRod2Mm', label: 'Lower rod', unit: 'mm', target: 'design', range: around(20, 250, 0.2), applies: bell },
  {
    id: 'servoPulleyTeeth',
    label: 'Servo pulley',
    unit: 'T',
    target: 'design',
    integer: true,
    range: () => [12, 40],
    applies: (d) => d.kneeDrive === 'belt' && d.beltKind === 'timing',
  },
  {
    id: 'kneePulleyTeeth',
    label: 'Knee pulley',
    unit: 'T',
    target: 'design',
    integer: true,
    range: () => [12, 48],
    applies: (d) => d.kneeDrive === 'belt' && d.beltKind === 'timing',
  },
  { id: 'linkSectionWMm', label: 'Link width', unit: 'mm', target: 'design', range: around(4, 20, 0.4), applies: always },
  { id: 'linkSectionHMm', label: 'Link depth', unit: 'mm', target: 'design', range: around(6, 30, 0.4), applies: always, initial: true },
  { id: 'pinDiameterMm', label: 'Pin Ø', unit: 'mm', target: 'design', range: () => [2, 8], applies: always, initial: true },
  { id: 'walkHeightMm', label: 'Walk height', unit: 'mm', target: 'requirements', range: around(60, 400, 0.15), applies: always },
  { id: 'tallHeightMm', label: 'Tall height', unit: 'mm', target: 'requirements', range: around(60, 400, 0.15), applies: always },
  { id: 'crouchHeightMm', label: 'Crouch height', unit: 'mm', target: 'requirements', range: around(40, 400, 0.15), applies: always },
  { id: 'strideMm', label: 'Stride', unit: 'mm', target: 'requirements', range: around(10, 300, 0.4), applies: always },
  { id: 'strideCenterMm', label: 'Stride centre X', unit: 'mm', target: 'requirements', range: (v) => [v - 30, v + 30], applies: always, initial: true },
  { id: 'stepHeightMm', label: 'Step height', unit: 'mm', target: 'requirements', range: around(5, 80, 0.5), applies: always },
  { id: 'swingTimeS', label: 'Swing time', unit: 's', target: 'requirements', range: around(0.1, 2, 0.4), applies: always },
];

export const simInput = (id: string) => SIM_INPUTS.find((i) => i.id === id);

export function inputValue(design: LegDesign, r: LegRequirements, id: string): number {
  const i = simInput(id);
  if (!i) return NaN;
  const src = (i.target === 'design' ? design : r) as unknown as Record<string, number>;
  return src[id];
}

export interface SimVariable {
  id: string;
  min: number;
  max: number;
  integer?: boolean;
}

export interface SimSettings {
  mode: SimMode;
  algorithm: SimAlgorithm;
  budget: number;
  seed: number;
  /** Selected inputs with their ranges. */
  variables: SimVariable[];
  objectives: Record<ObjectiveId, ObjectiveSetting>;
  environment: SimEnvironment;
  /** Re-optimize and run again while the range of motion fails or the leg collapses. */
  autoRerun: boolean;
  /** Extra rounds allowed after the first run. */
  maxReruns: number;
}

/** Request sent to `leg_sim_start` / `leg_sim_evaluate` (camelCase, as the Rust serde types). */
export interface SimRequest {
  design: Record<string, unknown>;
  gait: Record<string, number>;
  limits: Record<string, number>;
  servo: { stallKgCm: number; speedSecPer60: number; voltageV: number };
  mode: SimMode;
  algorithm: SimAlgorithm;
  variables: SimVariable[];
  budget: number;
  seed: number;
  samples: number;
  objectives: Record<ObjectiveId, number>;
  environment: SimEnvironment;
}

export function buildSimRequest(a: LegAnalysis, s: SimSettings): SimRequest {
  const d = a.design;
  const e = effective(d);
  const r = a.requirements;
  return {
    design: {
      kneeDrive: d.kneeDrive,
      thighMm: d.thighMm,
      shinMm: d.shinMm,
      crankMm: d.crankMm,
      leverMm: d.leverMm,
      couplerMm: d.couplerMm,
      crankIndexDeg: d.crankIndexDeg,
      kneeServoXMm: e.kneeServoXMm,
      kneeServoZMm: e.kneeServoZMm,
      parallelogram: d.parallelogram,
      beltCable: d.beltKind === 'cable',
      beltPitchMm: d.beltPitchMm,
      servoPulleyTeeth: d.servoPulleyTeeth,
      kneePulleyTeeth: d.kneePulleyTeeth,
      servoDrumRadiusMm: d.servoDrumRadiusMm,
      kneeDrumRadiusMm: d.kneeDrumRadiusMm,
      linkSectionWMm: d.linkSectionWMm,
      linkSectionHMm: d.linkSectionHMm,
      pinDiameterMm: d.pinDiameterMm,
      pinContactMm: d.pinContactMm,
      thighMassG: d.thighMassG,
      shinMassG: d.shinMassG,
      footMassG: d.footMassG,
      driveMassG: a.inertia.driveMassG,
      etaKnee: kneeEfficiency(d, r),
      bell: {
        pivotMm: d.bellPivotMm,
        pivotOffsetMm: d.bellPivotOffsetMm,
        inMm: d.bellInMm,
        outMm: d.bellOutMm,
        angleDeg: d.bellAngleDeg,
        rod1Mm: d.bellRod1Mm,
        rod2Mm: d.bellRod2Mm,
      },
    },
    gait: {
      massKg: r.massKg,
      tallHeightMm: r.tallHeightMm,
      walkHeightMm: r.walkHeightMm,
      crouchHeightMm: r.crouchHeightMm,
      crouchXMm: r.crouchXMm,
      strideMm: r.strideMm,
      strideCenterMm: r.strideCenterMm,
      stepHeightMm: r.stepHeightMm,
      swingTimeS: r.swingTimeS,
    },
    limits: {
      safetyFactor: r.safetyFactor,
      structSafetyFactor: r.structSafetyFactor,
      allowableStressMpa: r.allowableStressMPa,
      allowableBearingMpa: r.allowableBearingMPa,
      hipMinDeg: r.hipMinDeg,
      hipMaxDeg: r.hipMaxDeg,
      bendMinDeg: r.kneeBendMinDeg,
      bendMaxDeg: r.kneeBendMaxDeg,
      muMinDeg: r.muMinDeg,
      muMaxDeg: r.muMaxDeg,
      reachMarginMm: r.reachMarginMm,
      hipTravelLimitDeg: a.hipTravelLimitDeg,
      kneeTravelLimitDeg: a.kneeTravelLimitDeg,
    },
    servo: { stallKgCm: a.servo.stallKgCm, speedSecPer60: a.servo.rating.speedSecPer60, voltageV: a.servo.rating.voltageV },
    mode: s.mode,
    algorithm: s.algorithm,
    variables: s.variables.map((v) => ({ ...v, integer: !!(v.integer ?? simInput(v.id)?.integer) })),
    budget: Math.round(s.budget),
    seed: Math.round(s.seed),
    samples: 96,
    objectives: Object.fromEntries(
      OBJECTIVES.map((o) => {
        const set = s.objectives[o.id] ?? DEFAULT_OBJECTIVES[o.id];
        return [o.id, set.on ? PRIORITIES[set.priority] : 0];
      })
    ) as Record<ObjectiveId, number>,
    environment: { ...DEFAULT_ENVIRONMENT, ...s.environment },
  };
}

// ------------------------------------------------------------ engine results

export interface SimSample {
  t: number;
  foot: [number, number];
  knee: [number, number];
  stance: boolean;
  loadKgf: number;
  theta2: number;
  phi: number;
  alpha: number | null;
  hipKgCm: number;
  kneeKgCm: number;
  hipDegS: number;
  kneeDegS: number;
  hipMargin: number;
  kneeMargin: number;
  linkMargin: number;
  pinMargin: number;
}

export interface SimReport {
  mode: SimMode;
  dt: number;
  samples: SimSample[];
  violations: { reachMm: number; jointDeg: number; muDeg: number; travelDeg: number; assembly: number };
  minHipMargin: number;
  minKneeMargin: number;
  minLinkMargin: number;
  minPinMargin: number;
  peakHipKgCm: number;
  peakKneeKgCm: number;
  peakHipDegS: number;
  peakKneeDegS: number;
  hipTravelDeg: number;
  kneeTravelDeg: number;
  peakLinkMpa: number;
  peakPinMpa: number;
  linkMassG: number;
  avgPowerW: number;
  speedMmS: number;
  passed: boolean;
}

export interface StabilityReport {
  staticMarginMm: number | null;
  diagonalOffsetMm: number | null;
  flightFraction: number;
  minFeet: number;
}

export interface RoughReport {
  stoneMm: number;
  minMargin: number;
  violations: number;
  stepClearanceMm: number | null;
  passed: boolean;
}

/** One set of inputs: gait simulation, whole-robot balance and rough ground. */
export interface SimAssessment {
  report: SimReport;
  stability: StabilityReport;
  rough: RoughReport | null;
}

/** Balance passes when the static margin (if any) is positive. */
export const balanced = (a: SimAssessment) => a.stability.staticMarginMm == null || a.stability.staticMarginMm > 0;

export interface SimProgress {
  evaluations: number;
  budget: number;
  iteration: number;
  bestCost: number;
  initialCost: number;
  best: [string, number][];
  bestPassed: boolean;
  minHipMargin: number;
  minKneeMargin: number;
  minLinkMargin: number;
  minPinMargin: number;
  stabilityMm: number | null;
  avgPowerW: number;
  speedMmS: number;
  linkMassG: number;
  history: [number, number][];
}

export interface SimResult {
  progress: SimProgress;
  initial: SimAssessment;
  optimized: SimAssessment;
  mode: SimMode;
  algorithm: SimAlgorithm;
  objectives: Record<ObjectiveId, number>;
  initialValues: [string, number][];
  stopped: boolean;
}

export interface SimSnapshot {
  progress: SimProgress | null;
  result: SimResult | null;
  error: string | null;
  done: boolean;
}

// ------------------------------------------------- range of motion / collapse

/** Why a run's best inputs still fail on an axis: range of motion, or the leg collapsing. */
export type RomFailure = 'reach' | 'joint' | 'mu' | 'travel' | 'assembly' | 'hip' | 'knee' | 'balance';

export const ROM_FAILURE_LABEL: Record<RomFailure, string> = {
  reach: 'foot out of reach',
  joint: 'hip / knee joint limits',
  mu: 'transmission angle μ',
  travel: 'knee / hip servo travel',
  assembly: 'linkage cannot assemble',
  hip: 'hip collapses (servo torque)',
  knee: 'knee collapses (servo torque)',
  balance: 'robot tips over',
};

/** Range-of-motion failures and collapse on any axis for one assessment (empty = OK). */
export function romFailures(a: SimAssessment): RomFailure[] {
  const v = a.report.violations;
  const out: RomFailure[] = [];
  if (v.reachMm > 0.5) out.push('reach');
  if (v.jointDeg > 0.5) out.push('joint');
  if (v.muDeg > 0.5) out.push('mu');
  if (v.travelDeg > 0.5) out.push('travel');
  if (v.assembly > 0) out.push('assembly');
  if (a.report.minHipMargin < 1) out.push('hip');
  if (a.report.minKneeMargin < 1) out.push('knee');
  if (!balanced(a)) out.push('balance');
  return out;
}

/** Inputs that move each failure (only those that apply to the design are used). */
const FIX_INPUTS: Record<RomFailure, string[]> = {
  reach: ['thighMm', 'shinMm'],
  joint: ['thighMm', 'shinMm'],
  mu: ['crankMm', 'leverMm', 'couplerMm', 'crankIndexDeg', 'kneeServoXMm', 'kneeServoZMm', 'bellInMm', 'bellOutMm', 'bellAngleDeg', 'bellRod1Mm', 'bellRod2Mm'],
  travel: ['crankMm', 'leverMm', 'crankIndexDeg', 'bellInMm', 'bellOutMm', 'servoPulleyTeeth', 'kneePulleyTeeth'],
  assembly: ['crankMm', 'leverMm', 'couplerMm', 'kneeServoXMm', 'kneeServoZMm', 'bellRod1Mm', 'bellRod2Mm', 'bellAngleDeg'],
  hip: ['thighMm', 'shinMm'],
  knee: ['shinMm', 'crankMm', 'leverMm', 'crankIndexDeg', 'bellInMm', 'bellOutMm', 'servoPulleyTeeth', 'kneePulleyTeeth'],
  balance: ['thighMm', 'shinMm', 'strideCenterMm'],
};

/** Default tuning range for an input around its current value. */
export function defaultVariable(id: string, design: LegDesign, r: LegRequirements): SimVariable {
  const i = simInput(id);
  const v = inputValue(design, r, id);
  const [min, max] = i ? i.range(v) : [v * 0.7, v * 1.3];
  return { id, min, max, integer: i?.integer };
}

/**
 * Inputs for the next round: every input of the last round, re-centred on its
 * new value (the union of the old range and the default one around it), plus
 * the design inputs that move each failure.
 */
export function nextRoundVariables(
  failures: RomFailure[],
  previous: SimVariable[],
  design: LegDesign,
  r: LegRequirements
): { variables: SimVariable[]; added: string[] } {
  const widen = (v: SimVariable): SimVariable => {
    const d = defaultVariable(v.id, design, r);
    return { ...v, min: Math.min(v.min, d.min), max: Math.max(v.max, d.max) };
  };
  const variables = previous.map(widen);
  const added: string[] = [];
  for (const f of failures) {
    for (const id of FIX_INPUTS[f]) {
      const i = simInput(id);
      if (!i || !i.applies(design) || variables.some((v) => v.id === id)) continue;
      variables.push(defaultVariable(id, design, r));
      added.push(id);
    }
  }
  return { variables, added };
}

/** Best values of a chain of rounds: later rounds override earlier ones. */
export function mergeBest(prev: [string, number][], next: [string, number][]): [string, number][] {
  const m = new Map(prev);
  for (const [id, v] of next) m.set(id, v);
  return [...m];
}

/**
 * One result for a chain of rounds: the first round's start, the last round's
 * best, every tuned input, and the cost history laid end to end.
 */
export function combineRounds(first: SimResult, rounds: SimResult[], origin: { design: LegDesign; requirements: LegRequirements }): SimResult {
  const last = rounds[rounds.length - 1];
  if (rounds.length === 1) return last;
  const best = rounds.reduce<[string, number][]>((acc, r) => mergeBest(acc, r.progress.best), []);
  const known = new Set(first.initialValues.map(([id]) => id));
  const initialValues: [string, number][] = [
    ...first.initialValues,
    ...best.filter(([id]) => !known.has(id)).map(([id]) => [id, inputValue(origin.design, origin.requirements, id)] as [string, number]),
  ];
  let offset = 0;
  const history: [number, number][] = [];
  for (const r of rounds) {
    for (const [e, c] of r.progress.history) history.push([e + offset, c]);
    offset += r.progress.evaluations;
  }
  const budget = rounds.reduce((n, r) => n + r.progress.budget, 0);
  return {
    ...last,
    initial: first.initial,
    initialValues,
    progress: { ...last.progress, best, evaluations: offset, budget, initialCost: first.progress.initialCost, history },
  };
}

/** Display precision for a tuned value. */
export function roundInput(id: string, v: number): number {
  const i = simInput(id);
  if (i?.integer) return Math.round(v);
  if (i?.unit === 's') return Math.round(v * 100) / 100;
  return i?.unit === '°' ? Math.round(v * 2) / 2 : Math.round(v * 10) / 10;
}

/** Design / requirement patches for tuned values (rounded to printable precision). */
export function patchesFor(values: [string, number][]): { design: Partial<LegDesign>; requirements: Partial<LegRequirements> } {
  const design: Record<string, number> = {};
  const requirements: Record<string, number> = {};
  for (const [id, v] of values) {
    const i = simInput(id);
    if (!i) continue;
    (i.target === 'design' ? design : requirements)[id] = roundInput(id, v);
  }
  return { design: design as Partial<LegDesign>, requirements: requirements as Partial<LegRequirements> };
}

/** Weakest of the four margins (≥ 1 passes). */
export const worstMargin = (r: { minHipMargin: number; minKneeMargin: number; minLinkMargin: number; minPinMargin: number }) =>
  Math.min(r.minHipMargin, r.minKneeMargin, r.minLinkMargin, r.minPinMargin);

// ------------------------------------------------------------ desktop engine

export const simAvailable = () => isDesktop();

async function call<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  if (!isDesktop()) throw new Error('The gait simulator (Rust) runs in the Dhorix Prints desktop app.');
  const { invoke } = await import('@tauri-apps/api/core');
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e));
  }
}

export const legSimEngine = {
  start: (request: SimRequest) => call<number>('leg_sim_start', { request }),
  poll: (id: number) => call<SimSnapshot>('leg_sim_poll', { id }),
  stop: (id: number) => call<void>('leg_sim_stop', { id }),
  evaluate: (request: SimRequest) => call<SimAssessment>('leg_sim_evaluate', { request }),
};

/** Result rows shown in the panel and on the Simulation sheet. */
export interface SimMetric {
  label: string;
  title: string;
  value: (a: SimAssessment) => number | null;
  digits: number;
  /** Higher is better (for the arrow colour). */
  higher: boolean;
  ok?: (v: number) => boolean;
}

export const SIM_METRICS: SimMetric[] = [
  { label: 'Weakest margin', title: 'min of servo, link and pin margins (≥ 1 passes)', value: (a) => worstMargin(a.report), digits: 2, higher: true, ok: (v) => v >= 1 },
  { label: 'Hip servo margin', title: 'available torque at speed / (SF × required)', value: (a) => a.report.minHipMargin, digits: 2, higher: true, ok: (v) => v >= 1 },
  { label: 'Knee servo margin', title: 'available torque at speed / (SF × required)', value: (a) => a.report.minKneeMargin, digits: 2, higher: true, ok: (v) => v >= 1 },
  { label: 'Link / pin margin', title: 'allowable / (SF_struct × stress)', value: (a) => Math.min(a.report.minLinkMargin, a.report.minPinMargin), digits: 2, higher: true, ok: (v) => v >= 1 },
  {
    label: 'Balance margin (mm)',
    title: 'centre of mass inside the support polygon (crawl / stand / down); trot: offset from the diagonal (negative shown)',
    value: (a) => a.stability.staticMarginMm ?? (a.stability.diagonalOffsetMm != null ? -a.stability.diagonalOffsetMm : null),
    digits: 1,
    higher: true,
    ok: (v) => v > 0,
  },
  { label: 'Stones: margin', title: 'weakest margin with the foot on a stone / in a hole, 1.25× impact', value: (a) => a.rough?.minMargin ?? null, digits: 2, higher: true, ok: (v) => v >= 1 },
  { label: 'Stones: reach miss', title: 'mean reach / joint / travel violation per sample on stones and holes', value: (a) => a.rough?.violations ?? null, digits: 2, higher: false, ok: (v) => v < 1e-6 },
  { label: 'Power, 4 legs (W)', title: 'average servo power estimate (copper loss + τ·ω)', value: (a) => a.report.avgPowerW * 4, digits: 1, higher: false },
  { label: 'Speed (mm/s)', title: 'stride ÷ stance time', value: (a) => a.report.speedMmS, digits: 0, higher: true },
  { label: 'Peak hip / knee (kg·cm)', title: 'peak servo torque over the cycle (no SF)', value: (a) => Math.max(a.report.peakHipKgCm, a.report.peakKneeKgCm), digits: 1, higher: false },
  { label: 'Leg links (g)', title: 'thigh + shin mass, one leg', value: (a) => a.report.linkMassG, digits: 0, higher: false },
];
