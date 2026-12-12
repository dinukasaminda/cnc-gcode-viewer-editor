/**
 * Gait simulation run state shared by the right panel (controls, results) and
 * the Simulation drawing tab. Settings persist; a run polls the Rust engine
 * (desktop app) every 150 ms until it finishes or is stopped.
 */
import { useSyncExternalStore } from 'react';
import {
  DEFAULT_ENVIRONMENT,
  DEFAULT_OBJECTIVES,
  ROM_FAILURE_LABEL,
  SIM_INPUTS,
  buildSimRequest,
  combineRounds,
  defaultVariable,
  legSimEngine,
  mergeBest,
  nextRoundVariables,
  patchesFor,
  romFailures,
  simAvailable,
  type RomFailure,
  type SimProgress,
  type SimRequest,
  type SimResult,
  type SimSettings,
  type SimVariable,
} from '../../core/robotLeg/legSim';
import { analyzeLeg, type LegAnalysis, type LegDesign, type LegRequirements, type ServoSpec } from '../../core/robotLeg/model';

const STORAGE_KEY = 'dhorix.legSim.v1';
const POLL_MS = 150;

export type SimStatus = 'idle' | 'running' | 'stopping' | 'done' | 'error';

/** One run of an auto re-optimize chain. */
export interface SimRound {
  round: number;
  /** Failures of the run before this one (empty for the first run). */
  fixing: RomFailure[];
  /** Inputs this round added to the search. */
  added: string[];
  bestCost: number;
  evaluations: number;
  /** Failures left after this round (range of motion / collapse). */
  failures: RomFailure[];
}

export const failureText = (f: RomFailure[]) => f.map((x) => ROM_FAILURE_LABEL[x]).join(', ');

export interface LegSimState {
  settings: SimSettings;
  status: SimStatus;
  id: number | null;
  progress: SimProgress | null;
  result: SimResult | null;
  error: string | null;
  /** Leg inputs the run started from (for "current" columns and the sheet). */
  base: { design: LegDesign; requirements: LegRequirements; request: SimRequest } | null;
  /** Runs so far in this chain (auto re-optimize); the last one may be running. */
  rounds: SimRound[];
}

const DEFAULT_SETTINGS: SimSettings = {
  mode: 'walk',
  algorithm: 'de',
  budget: 1500,
  seed: 7,
  variables: [],
  objectives: DEFAULT_OBJECTIVES,
  environment: DEFAULT_ENVIRONMENT,
  autoRerun: true,
  maxReruns: 3,
};

function loadSettings(): SimSettings {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_SETTINGS;
    const saved = JSON.parse(raw) as Partial<SimSettings>;
    return {
      ...DEFAULT_SETTINGS,
      ...saved,
      objectives: { ...DEFAULT_OBJECTIVES, ...saved.objectives },
      environment: { ...DEFAULT_ENVIRONMENT, ...saved.environment },
      variables: (saved.variables ?? []).filter((v) => SIM_INPUTS.some((i) => i.id === v.id)),
    };
  } catch {
    return DEFAULT_SETTINGS;
  }
}

let state: LegSimState | null = null;
const listeners = new Set<() => void>();
const get = () =>
  (state ??= { settings: loadSettings(), status: 'idle', id: null, progress: null, result: null, error: null, base: null, rounds: [] });
function set(update: Partial<LegSimState>) {
  const prev = get();
  state = { ...prev, ...update };
  if (update.settings && update.settings !== prev.settings) {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(update.settings));
    } catch {
      // Storage disabled: settings last for this session.
    }
  }
  listeners.forEach((l) => l());
}
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => {
    listeners.delete(l);
  };
};

let timer: ReturnType<typeof setTimeout> | null = null;

/** Auto re-optimize chain: what the next round starts from. */
interface Chain {
  servo: ServoSpec;
  /** Results of the finished rounds, first to last. */
  results: SimResult[];
  /** Best values of every round so far (later rounds win). */
  tuned: [string, number][];
  /** Inputs of the round now running. */
  variables: SimVariable[];
}
let chain: Chain | null = null;

/** Leg inputs with the tuned values applied (rounded as "Apply" would). */
function patched(design: LegDesign, r: LegRequirements, values: [string, number][]) {
  const p = patchesFor(values);
  return { design: { ...design, ...p.design }, requirements: { ...r, ...p.requirements } };
}

/** Start the engine on a request; polling takes over from there. */
async function launch(request: SimRequest) {
  try {
    const id = await legSimEngine.start(request);
    set({ id });
    timer = setTimeout(() => void poll(id), POLL_MS);
  } catch (e) {
    set({ status: 'error', error: e instanceof Error ? e.message : String(e) });
  }
}

/** A run finished: rerun with more inputs while the range of motion fails or the leg collapses. */
function finished(result: SimResult) {
  const s = get();
  const c = chain;
  const base = s.base;
  const failures = romFailures(result.optimized);
  const rounds = s.rounds.map((r, i) =>
    i === s.rounds.length - 1 ? { ...r, bestCost: result.progress.bestCost, evaluations: result.progress.evaluations, failures } : r
  );
  if (!c || !base) {
    set({ status: 'done', progress: result.progress, result, rounds });
    return;
  }
  c.results.push(result);
  c.tuned = mergeBest(c.tuned, result.progress.best);
  const combined = combineRounds(c.results[0], c.results, base);
  const prevCost = c.results.length > 1 ? c.results[c.results.length - 2].progress.bestCost : result.progress.initialCost;
  const improving = result.progress.bestCost < prevCost - 1e-9 || c.results.length === 1;
  const again =
    s.settings.autoRerun && failures.length > 0 && !result.stopped && c.results.length <= Math.max(0, s.settings.maxReruns) && improving;
  if (!again) {
    chain = null;
    set({ status: 'done', progress: combined.progress, result: combined, rounds });
    return;
  }
  const leg = patched(base.design, base.requirements, c.tuned);
  const next = nextRoundVariables(failures, c.variables, leg.design, leg.requirements);
  const analysis = analyzeLeg(leg.design, leg.requirements, c.servo);
  c.variables = next.variables;
  const request = buildSimRequest(analysis, { ...s.settings, variables: next.variables, seed: s.settings.seed + c.results.length });
  set({
    status: 'running',
    progress: null,
    result: combined,
    id: null,
    rounds: [...rounds, { round: rounds.length + 1, fixing: failures, added: next.added, bestCost: NaN, evaluations: 0, failures: [] }],
  });
  void launch(request);
}

async function poll(id: number) {
  timer = null;
  if (get().id !== id) return;
  try {
    const snap = await legSimEngine.poll(id);
    if (get().id !== id) return;
    if (snap.error) {
      set({ status: 'error', error: snap.error });
      return;
    }
    if (snap.done && snap.result) {
      finished(snap.result);
      return;
    }
    if (snap.progress) set({ progress: snap.progress });
    timer = setTimeout(() => void poll(id), POLL_MS);
  } catch (e) {
    set({ status: 'error', error: e instanceof Error ? e.message : String(e) });
  }
}

/** Selected inputs that apply to this design, with a default range for any not chosen yet. */
export function defaultVariables(design: LegDesign, r: LegRequirements): SimVariable[] {
  return SIM_INPUTS.filter((i) => i.initial && i.applies(design)).map((i) => variableFor(i.id, design, r));
}

export const variableFor = defaultVariable;

export const legSim = {
  get,
  setSettings(p: Partial<SimSettings>) {
    set({ settings: { ...get().settings, ...p } });
  },
  async start(a: LegAnalysis) {
    if (!simAvailable()) {
      set({ status: 'error', error: 'The gait simulator (Rust) runs in the Dhorix Prints desktop app.' });
      return;
    }
    const s = get().settings;
    const applicable = s.variables.filter((v) => SIM_INPUTS.find((i) => i.id === v.id)?.applies(a.design));
    const variables = applicable.length ? applicable : defaultVariables(a.design, a.requirements);
    const request = buildSimRequest(a, { ...s, variables });
    if (timer) clearTimeout(timer);
    chain = { servo: a.servo, results: [], tuned: [], variables };
    set({
      status: 'running',
      progress: null,
      result: null,
      error: null,
      id: null,
      base: { design: a.design, requirements: a.requirements, request },
      rounds: [{ round: 1, fixing: [], added: [], bestCost: NaN, evaluations: 0, failures: [] }],
    });
    await launch(request);
  },
  async stop() {
    const { id, status } = get();
    if (id == null || status !== 'running') return;
    set({ status: 'stopping' });
    try {
      await legSimEngine.stop(id);
    } catch (e) {
      set({ status: 'error', error: e instanceof Error ? e.message : String(e) });
    }
  },
  clear() {
    if (timer) clearTimeout(timer);
    timer = null;
    chain = null;
    set({ status: 'idle', id: null, progress: null, result: null, error: null, base: null, rounds: [] });
  },
};

export function useLegSim() {
  return useSyncExternalStore(subscribe, get);
}
