import { useMemo, useSyncExternalStore } from 'react';
import { DEFAULT_LEG, DEFAULT_REQUIREMENTS, KNEE_DRIVES, analyzeLeg, migrateRequirements, type LegDesign, type LegRequirements } from '../../core/robotLeg/model';
import { buildLegSheets } from '../../core/robotLeg/sheets';
import { fusionParametersCsv, fusionParametersJson } from '../../core/robotLeg/fusion';
import { saveFile, saveFiles } from '../../core/platform';
import { SERVO_LIBRARY, customFrom, findServo, resolveServo, type ServoEntry } from '../../core/servos/library';

const STORAGE_KEY = 'dhorix.legDesigner.v1';
export const DEFAULT_SERVO_ID = 'ds3225';

export interface LegDesignState {
  title: string;
  design: LegDesign;
  requirements: LegRequirements;
  /** Library id, or 'custom'. */
  servoId: string;
  /** Supply voltage; null = highest rating. */
  voltageV: number | null;
  custom: ServoEntry;
  paper: 'A3' | 'A4';
}

function initialState(): LegDesignState {
  const base: LegDesignState = {
    title: 'Quadruped leg',
    design: DEFAULT_LEG,
    requirements: DEFAULT_REQUIREMENTS,
    servoId: DEFAULT_SERVO_ID,
    voltageV: null,
    custom: customFrom(findServo('mg996r-metal') ?? SERVO_LIBRARY[0]),
    paper: 'A3',
  };
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return base;
    const saved = JSON.parse(raw) as Partial<LegDesignState>;
    return {
      ...base,
      ...saved,
      // Merge so fields added in later versions get their defaults.
      design: {
        ...base.design,
        ...saved.design,
        kneeDrive: saved.design?.kneeDrive && saved.design.kneeDrive in KNEE_DRIVES ? saved.design.kneeDrive : base.design.kneeDrive,
      },
      requirements: { ...base.requirements, ...migrateRequirements(saved.requirements ?? {}) },
      custom: { ...base.custom, ...saved.custom },
      servoId: saved.servoId === 'custom' || (saved.servoId && findServo(saved.servoId)) ? saved.servoId : base.servoId,
    };
  } catch {
    return base;
  }
}

// One store shared by every view of the leg designer (Print Optimizer category
// and the Quadruped Leg tool), so edits in one show up in the other.
let current: LegDesignState | null = null;
const listeners = new Set<() => void>();
const getState = () => (current ??= initialState());
function setState(update: (s: LegDesignState) => LegDesignState) {
  current = update(getState());
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(current));
  } catch {
    // Storage full or disabled: the design still works for this session.
  }
  listeners.forEach((l) => l());
}
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => {
    listeners.delete(l);
  };
};

/** Robot leg designer state: inputs persist across sessions; analysis and sheets are derived. */
export function useLegDesign() {
  const state = useSyncExternalStore(subscribe, getState);

  const entry = state.servoId === 'custom' ? state.custom : (findServo(state.servoId) ?? SERVO_LIBRARY[0]);
  const servo = useMemo(() => resolveServo(entry, state.voltageV ?? undefined), [entry, state.voltageV]);
  const analysis = useMemo(() => analyzeLeg(state.design, state.requirements, servo), [state.design, state.requirements, servo]);
  const sheets = useMemo(
    () => buildLegSheets(analysis, { paper: state.paper, title: state.title }),
    [analysis, state.paper, state.title]
  );

  const patch = (p: Partial<LegDesignState>) => setState((s) => ({ ...s, ...p }));
  const setDesign = (p: Partial<LegDesign>) => setState((s) => ({ ...s, design: { ...s.design, ...p } }));
  const setRequirements = (p: Partial<LegRequirements>) =>
    setState((s) => ({ ...s, requirements: { ...s.requirements, ...p } }));
  const reset = () =>
    setState((s) => ({ ...s, design: DEFAULT_LEG, requirements: DEFAULT_REQUIREMENTS, servoId: DEFAULT_SERVO_ID, voltageV: null }));

  return { state, entry, servo, analysis, sheets, patch, setDesign, setRequirements, reset };
}

export type LegDesigner = ReturnType<typeof useLegDesign>;

/** Saves the Fusion 360 user parameters (CSV) and the same set as JSON. */
export async function saveFusionParameters(leg: LegDesigner): Promise<string | null> {
  const base = leg.state.title.trim().toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'leg';
  const saved = await saveFiles([
    { name: `${base}-fusion-parameters.csv`, blob: new Blob([fusionParametersCsv(leg.analysis)], { type: 'text/csv' }) },
    {
      name: `${base}-fusion-parameters.json`,
      blob: new Blob([fusionParametersJson(leg.analysis, leg.state.title)], { type: 'application/json' }),
    },
  ]);
  return saved > 0 ? `${base}-fusion-parameters.csv / .json` : null;
}

/** Saves the design inputs, servo and calculated results as JSON. */
export async function saveLegDesignJson(leg: LegDesigner): Promise<string | null> {
  const a = leg.analysis;
  const data = {
    title: leg.state.title,
    design: leg.state.design,
    requirements: leg.state.requirements,
    servo: leg.servo,
    results: {
      passed: a.passed,
      mechanism: a.mechanism,
      checks: a.checks,
      requiredKgCm: { hip: a.hipRequiredKgCm, knee: a.kneeRequiredKgCm, roll: a.rollRequiredKgCm },
      postures: a.postures.map((p) => ({
        id: p.id,
        target: p.target,
        theta2: p.pose.theta2,
        theta3: p.pose.theta3,
        phi: p.pose.phi,
        mu: p.pose.mu,
        alpha: p.pose.alpha,
        ka: p.ka,
        kh: p.kh,
        hipKgCm: p.hipKgCm,
        kneeKgCm: p.kneeKgCm,
      })),
      gravity: a.gravity,
      speed: a.speed,
      structure: a.structure,
      power: a.power,
      calibration: a.calibration,
    },
  };
  const name = `${leg.state.title.trim().toLowerCase().replace(/[^a-z0-9]+/g, '-') || 'leg'}-design.json`;
  return (await saveFile(JSON.stringify(data, null, 2), name, 'application/json')) ? name : null;
}
