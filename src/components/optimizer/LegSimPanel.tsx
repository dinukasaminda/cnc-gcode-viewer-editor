/**
 * Right-panel card: run a gait simulation (walk / run / stand / down) in the
 * Rust engine, let it tune the chosen inputs against the chosen objectives, and
 * show the optimized inputs next to the current ones so they can be applied to
 * the left panel (all or one by one) or edited and re-run.
 */
import { useMemo } from 'react';
import { NumberInput } from '../NumberInput';
import {
  OBJECTIVES,
  PRIORITY_LABEL,
  SIM_ALGORITHMS,
  SIM_INPUTS,
  SIM_MODES,
  SIM_METRICS,
  balanced,
  inputValue,
  patchesFor,
  roundInput,
  simAvailable,
  simInput,
  type ObjectiveId,
  type Priority,
  type SimAlgorithm,
  type SimMode,
  type SimVariable,
} from '../../core/robotLeg/legSim';
import { defaultVariables, failureText, legSim, useLegSim, variableFor } from './useLegSim';
import type { LegDesigner } from './useLegDesign';

const f = (v: number | null | undefined, d = 1) => (v == null || !Number.isFinite(v) ? '—' : v.toFixed(d));
const signed = (v: number, d = 1) => `${v > 0 ? '+' : ''}${v.toFixed(d)}`;

export function LegSimPanel({ leg, onStatus }: { leg: LegDesigner; onStatus: (message: string) => void }) {
  const sim = useLegSim();
  const { settings, status, progress, result, error, base, rounds } = sim;
  const a = leg.analysis;
  const d = a.design;
  const r = a.requirements;
  const desktop = simAvailable();
  const busy = status === 'running' || status === 'stopping';

  const applicable = useMemo(() => SIM_INPUTS.filter((i) => i.applies(d)), [d]);
  const chosen: SimVariable[] = useMemo(() => {
    const list = settings.variables.filter((v) => applicable.some((i) => i.id === v.id));
    return list.length ? list : defaultVariables(d, r);
  }, [settings.variables, applicable, d, r]);
  const isOn = (id: string) => chosen.some((v) => v.id === id);
  const setVariables = (variables: SimVariable[]) => legSim.setSettings({ variables });
  const toggle = (id: string) =>
    setVariables(isOn(id) ? chosen.filter((v) => v.id !== id) : [...chosen, variableFor(id, d, r)]);
  const setRange = (id: string, p: Partial<SimVariable>) => setVariables(chosen.map((v) => (v.id === id ? { ...v, ...p } : v)));
  const setObjective = (id: ObjectiveId, p: { on?: boolean; priority?: Priority }) =>
    legSim.setSettings({ objectives: { ...settings.objectives, [id]: { ...settings.objectives[id], ...p } } });
  const env = settings.environment;
  const setEnv = (p: Partial<typeof env>) => legSim.setSettings({ environment: { ...env, ...p } });

  const run = () => {
    legSim.setSettings({ variables: chosen });
    void legSim.start(a);
  };

  const pct = progress ? Math.min(100, (progress.evaluations / Math.max(1, progress.budget)) * 100) : 0;
  const optimized = result?.progress.best ?? progress?.best ?? [];
  const apply = (values: [string, number][], label: string) => {
    const p = patchesFor(values);
    if (Object.keys(p.design).length) leg.setDesign(p.design);
    if (Object.keys(p.requirements).length) leg.setRequirements(p.requirements);
    onStatus(label);
  };

  return (
    <section className="leg-sim">
      <h2>
        Gait simulation
        <span className="opt-badge">Rust</span>
        {result && <span className={result.optimized.report.passed && balanced(result.optimized) ? 'opt-badge' : 'opt-badge warn'}>{result.optimized.report.passed && balanced(result.optimized) ? 'pass' : 'fail'}</span>}
      </h2>
      <div className="grid2">
        <label>
          Simulate
          <select value={settings.mode} disabled={busy} onChange={(e) => legSim.setSettings({ mode: e.target.value as SimMode })}>
            {Object.entries(SIM_MODES).map(([id, m]) => (
              <option key={id} value={id}>
                {m.label}
              </option>
            ))}
          </select>
        </label>
        <label>
          Algorithm
          <select value={settings.algorithm} disabled={busy} onChange={(e) => legSim.setSettings({ algorithm: e.target.value as SimAlgorithm })}>
            {Object.entries(SIM_ALGORITHMS).map(([id, m]) => (
              <option key={id} value={id} title={m.hint}>
                {m.label}
              </option>
            ))}
          </select>
        </label>
      </div>
      <p className="muted tiny">
        {SIM_MODES[settings.mode].hint} · {SIM_ALGORITHMS[settings.algorithm].name}: {SIM_ALGORITHMS[settings.algorithm].hint}
      </p>
      <div className="leg-sim-auto">
        <label className="check" title="When the best leg still runs out of range of motion (reach, joint limits, μ, servo travel, assembly) or collapses (servo torque, tipping), add the inputs that move it, re-centre the ranges on the best values and run again.">
          <input type="checkbox" checked={settings.autoRerun} disabled={busy} onChange={(e) => legSim.setSettings({ autoRerun: e.target.checked })} />
          Auto re-optimize if range of motion fails or the leg collapses
        </label>
        <label>
          Max reruns
          <NumberInput value={settings.maxReruns} min={1} max={10} step={1} decimals={0} disabled={busy || !settings.autoRerun} onChange={(v) => legSim.setSettings({ maxReruns: Math.round(v) })} />
        </label>
      </div>
      <div className="leg-sim-buttons">
        <button type="button" className="primary" disabled={!desktop || busy || chosen.length === 0} onClick={run}>
          {result ? 'Re-run simulation' : 'Run simulation'}
        </button>
        <button type="button" disabled={status !== 'running'} onClick={() => void legSim.stop()}>
          {status === 'stopping' ? 'Stopping…' : 'Stop'}
        </button>
      </div>
      {!desktop && <p className="muted tiny">The Rust gait engine runs in the Dhorix Prints desktop app. In the browser you can set up the run here.</p>}

      {(busy || progress) && (
        <div className="leg-sim-progress">
          <span className="leg-bar">
            <span style={{ width: `${pct}%` }} />
          </span>
          <span className="mono tiny">
            {busy && rounds.length > 1 ? `Round ${rounds.length} / ${settings.maxReruns + 1} · ` : ''}
            {progress ? `${progress.evaluations} / ${progress.budget} · cost ${f(progress.initialCost, 2)} → ${f(progress.bestCost, 2)}` : 'starting…'}
          </span>
          {busy && rounds.length > 1 && <span className="muted tiny">Fixing: {failureText(rounds[rounds.length - 1].fixing)}</span>}
        </div>
      )}
      {rounds.length > 1 && !busy && (
        <ol className="leg-sim-rounds tiny">
          {rounds.map((rd) => (
            <li key={rd.round}>
              <strong>Round {rd.round}</strong>
              {rd.fixing.length > 0 && <> · fixing {failureText(rd.fixing)}</>}
              {rd.added.length > 0 && <> · added {rd.added.map((id) => simInput(id)?.label ?? id).join(', ')}</>} · cost {f(rd.bestCost, 2)} ·{' '}
              {rd.failures.length ? <span className="leg-sim-bad">still: {failureText(rd.failures)}</span> : <span className="leg-ok">range of motion OK</span>}
            </li>
          ))}
        </ol>
      )}
      {error && <p className="leg-sim-error tiny">{error}</p>}

      {result && base && !busy && (
        <>
          <p className="muted tiny">
            {result.stopped ? 'Stopped' : 'Finished'}{rounds.length > 1 ? ` after ${rounds.length} rounds` : ''} · {SIM_MODES[result.mode].label} · {SIM_ALGORITHMS[result.algorithm].name} · {result.progress.evaluations} simulations.
            {!result.optimized.report.passed || !balanced(result.optimized) ? ' Not every objective is met: widen the ranges, tune more inputs or pick a stronger servo.' : ''}
          </p>
          <div className="opt-table-wrap">
            <table className="opt-table leg-sim-table">
              <thead>
                <tr>
                  <th>Input</th>
                  <th>Now</th>
                  <th>Best</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {optimized.map(([id, v]) => {
                  const info = simInput(id);
                  const cur = inputValue(d, r, id);
                  const best = roundInput(id, v);
                  const same = Math.abs(best - cur) < 1e-9;
                  return (
                    <tr key={id} title={same ? 'unchanged' : `Δ ${signed(best - cur, info?.unit === 's' ? 2 : 1)} ${info?.unit ?? ''}`}>
                      <td>
                        {info?.label ?? id} <span className="muted">{info?.unit}</span>
                      </td>
                      <td className="mono">{f(cur, info?.unit === 's' ? 2 : 1)}</td>
                      <td className="mono">
                        <strong>{f(best, info?.unit === 's' ? 2 : 1)}</strong>
                      </td>
                      <td>
                        <button type="button" className="opt-mini" disabled={same} onClick={() => apply([[id, v]], `Set ${info?.label ?? id} to ${best} ${info?.unit ?? ''}.`)}>
                          Use
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
          <div className="leg-sim-buttons">
            <button type="button" className="primary" onClick={() => apply(optimized, `Applied ${optimized.length} optimized inputs to the left panel.`)}>
              Apply all to left panel
            </button>
            <button type="button" onClick={() => legSim.clear()}>
              Discard
            </button>
          </div>
          <div className="opt-table-wrap">
            <table className="opt-table leg-sim-table">
              <thead>
                <tr>
                  <th>Result</th>
                  <th>Start</th>
                  <th>Best</th>
                </tr>
              </thead>
              <tbody>
                {SIM_METRICS.map((m) => {
                  const v0 = m.value(result.initial);
                  const v1 = m.value(result.optimized);
                  const bad = v1 != null && m.ok && !m.ok(v1);
                  return (
                    <tr key={m.label} title={m.title}>
                      <td>{m.label}</td>
                      <td className="mono">{f(v0, m.digits)}</td>
                      <td className={bad ? 'mono leg-sim-bad' : 'mono'}>{f(v1, m.digits)}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
          <p className="muted tiny">Open the Simulation tab for the poses, foot path and margins over the cycle. Quasi-dynamic estimate: confirm on the printed leg.</p>
        </>
      )}

      <details className="leg-group" open={!result}>
        <summary>Objectives</summary>
        <div className="leg-group-body leg-sim-list">
          {OBJECTIVES.map((o) => {
            const s = settings.objectives[o.id];
            return (
              <div key={o.id} className="leg-sim-row" title={o.hint}>
                <label className="check">
                  <input type="checkbox" checked={s.on} disabled={busy} onChange={(e) => setObjective(o.id, { on: e.target.checked })} />
                  {o.label}
                </label>
                <select value={s.priority} disabled={busy || !s.on} onChange={(e) => setObjective(o.id, { priority: e.target.value as Priority })}>
                  {Object.entries(PRIORITY_LABEL).map(([id, label]) => (
                    <option key={id} value={id}>
                      {label}
                    </option>
                  ))}
                </select>
              </div>
            );
          })}
          <p className="muted tiny">Reach, joint limits, μ window and servo travel are always hard limits.</p>
        </div>
      </details>

      <details className="leg-group" open={!result}>
        <summary>Inputs to tune ({chosen.length})</summary>
        <div className="leg-group-body leg-sim-list">
          {applicable.map((i) => {
            const v = chosen.find((x) => x.id === i.id);
            const cur = inputValue(d, r, i.id);
            const digits = i.integer ? 0 : i.unit === 's' ? 2 : 1;
            return (
              <div key={i.id} className="leg-sim-var">
                <label className="check" title={`${i.target === 'design' ? 'Leg input' : 'Requirement'} · now ${f(cur, digits)} ${i.unit}`}>
                  <input type="checkbox" checked={!!v} disabled={busy} onChange={() => toggle(i.id)} />
                  {i.label} <span className="muted">{f(cur, digits)} {i.unit}</span>
                </label>
                {v && (
                  <span className="leg-sim-range">
                    <NumberInput value={v.min} decimals={digits} step={i.integer ? 1 : 0.5} disabled={busy} onChange={(x) => setRange(i.id, { min: x })} />
                    <span className="muted">–</span>
                    <NumberInput value={v.max} decimals={digits} step={i.integer ? 1 : 0.5} disabled={busy} onChange={(x) => setRange(i.id, { max: x })} />
                  </span>
                )}
              </div>
            );
          })}
        </div>
      </details>

      <details className="leg-group" open={false}>
        <summary>Robot body, terrain & run</summary>
        <div className="leg-group-body">
          <div className="grid2">
            <label title="Hip pitch axes, front to rear">
              Body length (mm)
              <NumberInput value={env.bodyLengthMm} min={40} step={5} decimals={0} disabled={busy} onChange={(v) => setEnv({ bodyLengthMm: v })} />
            </label>
            <label title="Left to right leg planes">
              Body width (mm)
              <NumberInput value={env.bodyWidthMm} min={20} step={5} decimals={0} disabled={busy} onChange={(v) => setEnv({ bodyWidthMm: v })} />
            </label>
            <label title="Centre of mass ahead of the body centre">
              CoM ahead (mm)
              <NumberInput value={env.comOffsetXMm} step={1} decimals={0} disabled={busy} onChange={(v) => setEnv({ comOffsetXMm: v })} />
            </label>
            <label title="0 = rigid body, 1 = centre of mass over the support centroid while a foot swings">
              Body sway (0–1)
              <NumberInput value={env.sway} min={0} max={1} step={0.1} decimals={2} disabled={busy} onChange={(v) => setEnv({ sway: v })} />
            </label>
            <label title="Static stability margin the optimizer aims for">
              Balance target (mm)
              <NumberInput value={env.stabilityTargetMm} min={1} step={1} decimals={0} disabled={busy} onChange={(v) => setEnv({ stabilityTargetMm: v })} />
            </label>
            <label title="Stone / hole height for the dirt and small stones objective">
              Stone height (mm)
              <NumberInput value={env.stoneMm} min={0} step={1} decimals={0} disabled={busy} onChange={(v) => setEnv({ stoneMm: v })} />
            </label>
            <label title="Simulations (gait cycles) per run">
              Budget
              <NumberInput value={settings.budget} min={10} max={50000} step={100} decimals={0} disabled={busy} onChange={(v) => legSim.setSettings({ budget: Math.round(v) })} />
            </label>
            <label title="Random seed (same seed + inputs = same result)">
              Seed
              <NumberInput value={settings.seed} min={0} step={1} decimals={0} disabled={busy} onChange={(v) => legSim.setSettings({ seed: Math.round(v) })} />
            </label>
          </div>
        </div>
      </details>
    </section>
  );
}
