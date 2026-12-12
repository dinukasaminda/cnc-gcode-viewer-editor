/**
 * Simulation sheet: the optimized input parameters as a drawing (A3 / A4),
 * with the leg poses and foot path over one cycle (start inputs grey, optimized
 * blue), the result table, the objectives used, servo margins over the cycle
 * and the optimizer's convergence.
 */
import { PAPER, SheetBuilder, type Pt, type Sheet } from '../drawing/sheet.ts';
import {
  OBJECTIVES,
  PRIORITIES,
  PRIORITY_LABEL,
  SIM_ALGORITHMS,
  SIM_METRICS,
  SIM_MODES,
  balanced,
  roundInput,
  simInput,
  type Priority,
  type SimResult,
  type SimSample,
} from './legSim.ts';
import type { LegDesign, LegRequirements } from './model.ts';
import { scaleSheetToPaper } from './sheets.ts';

const BLUE = '#1f4e8c';
const GREY = '#9aa4b2';
const OK = '#1d7a36';
const BAD = '#b3261e';
const MUTED = '#5a6472';

const f = (v: number | null | undefined, d = 1) => (v == null || !Number.isFinite(v) ? '—' : v.toFixed(d));

export interface SimSheetInput {
  result: SimResult;
  design: LegDesign;
  requirements: LegRequirements;
  servoName: string;
  title: string;
  paper: 'A3' | 'A4';
  date?: string;
}

function frame(b: SheetBuilder, w: number, h: number) {
  b.rect(5, 5, w - 10, h - 10, { width: 0.7 });
}

/** Side view: strobe of leg poses and the foot path, start (grey) vs optimized (blue). */
function sideView(b: SheetBuilder, res: SimResult, box: { x: number; y: number; w: number; h: number }) {
  b.text([box.x, box.y + 3], `SIDE VIEW — ${SIM_MODES[res.mode].label.toUpperCase()} CYCLE (hip pivot at ⊕, X forward)`, 2.8, { bold: true });
  const sets: [SimSample[], string, number][] = [
    [res.initial.report.samples, GREY, 0.35],
    [res.optimized.report.samples, BLUE, 0.5],
  ];
  const pts = sets.flatMap(([s]) => s.flatMap((p) => [p.knee, p.foot]));
  pts.push([0, 0]);
  const xs = pts.map((p) => p[0]);
  const zs = pts.map((p) => p[1]);
  const [x0, x1, z0, z1] = [Math.min(...xs), Math.max(...xs), Math.min(...zs), Math.max(...zs)];
  const inner = { x: box.x + 6, y: box.y + 10, w: box.w - 12, h: box.h - 22 };
  const s = Math.min(inner.w / Math.max(1, x1 - x0), inner.h / Math.max(1, z1 - z0));
  const cx = inner.x + inner.w / 2 - ((x0 + x1) / 2) * s;
  const cy = inner.y + inner.h / 2 + ((z0 + z1) / 2) * s;
  const P = (p: [number, number]): Pt => [cx + p[0] * s, cy - p[1] * s];
  // Ground under the lowest stance foot of the optimized cycle.
  const stance = res.optimized.report.samples.filter((p) => p.stance);
  if (stance.length) {
    const g = Math.min(...stance.map((p) => p.foot[1]));
    b.line([inner.x, P([0, g])[1]], [inner.x + inner.w, P([0, g])[1]], { width: 0.25, color: MUTED, dash: [2, 1] });
    b.text([inner.x + inner.w, P([0, g])[1] + 3.5], 'ground (optimized walk height)', 2, { anchor: 'end', color: MUTED });
  }
  for (const [samples, color, width] of sets) {
    const step = Math.max(1, Math.round(samples.length / 12));
    samples.forEach((p, i) => {
      if (i % step) return;
      b.line(P([0, 0]), P(p.knee), { color, width });
      b.line(P(p.knee), P(p.foot), { color, width });
      b.circle(P(p.foot), 0.6, { color, width: 0.2, fill: p.stance ? color : '#ffffff' });
    });
    const path = samples.map((p) => P(p.foot));
    b.poly(path, { closed: true, color, width: width + 0.15 });
  }
  b.centerMark(P([0, 0]), 2.2);
  b.text([box.x + box.w - 2, box.y + box.h - 3], `fitted scale 1:${f(1 / s, 2)} · filled dots = foot on the ground`, 2, { anchor: 'end', color: MUTED });
  b.line([box.x + 2, box.y + box.h - 8], [box.x + 8, box.y + box.h - 8], { color: GREY, width: 0.6 });
  b.text([box.x + 9, box.y + box.h - 7.2], 'start inputs', 2.1, { color: MUTED });
  b.line([box.x + 32, box.y + box.h - 8], [box.x + 38, box.y + box.h - 8], { color: BLUE, width: 0.8 });
  b.text([box.x + 39, box.y + box.h - 7.2], 'optimized inputs', 2.1, { color: BLUE });
  b.rect(box.x, box.y + 5, box.w, box.h - 5, { width: 0.25, color: '#c9cfd8' });
}

/** Servo margins over the cycle (≥ 1 passes), clipped to 0…3. */
function marginChart(b: SheetBuilder, res: SimResult, x: number, y: number, w: number, h: number) {
  b.text([x, y - 3], 'SERVO MARGIN OVER THE CYCLE (≥ 1 passes)', 2.6, { bold: true });
  b.rect(x, y, w, h, { width: 0.3 });
  const top = 3;
  const Y = (m: number) => y + h - (Math.max(0, Math.min(top, m)) / top) * h;
  for (const m of [0, 1, 2, 3]) {
    b.line([x, Y(m)], [x + w, Y(m)], { width: m === 1 ? 0.35 : 0.1, color: m === 1 ? BAD : '#d5dae1', dash: m === 1 ? [1.5, 1] : undefined });
    b.text([x - 1.5, Y(m) + 0.8], `${m}`, 1.9, { anchor: 'end', color: MUTED });
  }
  const line = (samples: SimSample[], key: 'hipMargin' | 'kneeMargin', color: string, dash?: number[]) => {
    const n = samples.length;
    b.poly(
      samples.map((p, i) => [x + (i / Math.max(1, n - 1)) * w, Y(p[key])] as Pt),
      { color, width: 0.45, dash }
    );
  };
  line(res.initial.report.samples, 'hipMargin', GREY, [1.2, 0.8]);
  line(res.initial.report.samples, 'kneeMargin', '#c9a46a', [1.2, 0.8]);
  line(res.optimized.report.samples, 'hipMargin', BLUE);
  line(res.optimized.report.samples, 'kneeMargin', '#c46a00');
  b.text([x + w / 2, y + h + 3.5], 'cycle →  (solid optimized: blue hip, orange knee · dashed start)', 1.9, { anchor: 'middle', color: MUTED });
}

/** Best cost vs simulations (log scale). */
function convergence(b: SheetBuilder, res: SimResult, x: number, y: number, w: number, h: number) {
  b.text([x, y - 3], 'OPTIMIZER CONVERGENCE', 2.6, { bold: true });
  b.rect(x, y, w, h, { width: 0.3 });
  const hist = res.progress.history.filter(([, c]) => Number.isFinite(c) && c > 0);
  if (hist.length < 2) return;
  const n1 = Math.max(...hist.map(([n]) => n));
  const lc = hist.map(([, c]) => Math.log10(c));
  const [c0, c1] = [Math.min(...lc), Math.max(...lc)];
  const X = (n: number) => x + (n / Math.max(1, n1)) * w;
  const Y = (c: number) => y + h - 2 - ((Math.log10(c) - c0) / Math.max(1e-6, c1 - c0)) * (h - 4);
  b.poly(hist.map(([n, c]) => [X(n), Y(c)] as Pt), { color: BLUE, width: 0.5 });
  // Top right: the curve starts top-left and falls away from this corner.
  b.text([x + w - 1.5, y + 3.5], `cost ${f(res.progress.initialCost, 2)} → ${f(res.progress.bestCost, 3)}`, 2, { anchor: 'end', color: MUTED });
  b.text([x + w / 2, y + h + 3.5], `${res.progress.evaluations} simulations · log cost`, 1.9, { anchor: 'middle', color: MUTED });
}

function titleBlock(b: SheetBuilder, inp: SimSheetInput, pass: boolean) {
  const [x, y, w] = [245, 260, 170];
  b.rect(x, y, w, 32, { width: 0.6 });
  b.line([x, y + 12], [x + w, y + 12], { width: 0.3 });
  b.line([x, y + 22], [x + w, y + 22], { width: 0.3 });
  b.line([x + 85, y + 12], [x + 85, y + 32], { width: 0.3 });
  b.text([x + 3, y + 8.2], inp.title || 'Robot leg', 5, { bold: true });
  b.text([x + w - 3, y + 8.2], 'DHORIX PRINTS', 3.2, { anchor: 'end', bold: true, color: BLUE });
  b.text([x + 3, y + 18.5], 'GAIT SIMULATION — OPTIMIZED INPUTS', 3.2, { bold: true });
  b.text([x + 88, y + 18.5], `${inp.servoName} · ${inp.date ?? new Date().toISOString().slice(0, 10)}`, 2.6);
  b.text([x + 3, y + 28.5], `${SIM_MODES[inp.result.mode].label} · ${SIM_ALGORITHMS[inp.result.algorithm].name}${inp.result.stopped ? ' (stopped)' : ''}`, 2.6);
  b.text([x + 88, y + 28.5], 'RESULT', 2, { color: MUTED });
  b.text([x + 104, y + 28.8], pass ? 'PASS' : 'FAIL', 3.4, { bold: true, color: pass ? OK : BAD });
}

const priorityOf = (w: number): Priority | null => {
  if (w <= 0) return null;
  const entries = Object.entries(PRIORITIES) as [Priority, number][];
  return entries.reduce((best, e) => (Math.abs(e[1] - w) < Math.abs(best[1] - w) ? e : best))[0];
};

export function buildSimSheet(inp: SimSheetInput): Sheet {
  const [w, h] = PAPER.A3;
  const b = new SheetBuilder();
  const res = inp.result;
  frame(b, w, h);
  const pass = res.optimized.report.passed && balanced(res.optimized);

  sideView(b, res, { x: 12, y: 10, w: 222, h: 172 });
  marginChart(b, res, 20, 196, 100, 44);
  convergence(b, res, 132, 196, 100, 44);
  b.text([12, 252], 'NOTES', 2.6, { bold: true });
  const notes = [
    'Quasi-dynamic replay: foot path from the requirements, half-sine stance force, link weights and joint inertia.',
    'Servo margin = available torque on the torque–speed line / (SF × required). Link / pin: allowable / (SF_struct × stress).',
    'Balance: centre of mass vs support polygon of all four feet (crawl: lateral sequence, body sway as set).',
    'Stones: foot on a stone and in a hole (± stone height) with 1.25× impact load. Power is an estimate.',
    'Optimized values are rounded to printable precision. Confirm on the printed leg.',
  ];
  notes.forEach((t, i) => b.text([12, 257.5 + i * 5], `${i + 1}. ${t}`, 2.2));

  let y = 12;
  b.text([245, y + 3], 'OPTIMIZED INPUT PARAMETERS', 2.8, { bold: true });
  const inputRows = [['Input', 'Start', 'Optimized', 'Δ']];
  for (const [id, v] of res.progress.best) {
    const info = simInput(id);
    const src = (info?.target === 'requirements' ? inp.requirements : inp.design) as unknown as Record<string, number>;
    const start = res.initialValues.find(([k]) => k === id)?.[1] ?? src[id];
    const best = roundInput(id, v);
    const d = info?.unit === 's' ? 2 : 1;
    inputRows.push([`${info?.label ?? id} (${info?.unit ?? ''})`, f(start, d), f(best, d), Math.abs(best - start) < 1e-9 ? '—' : `${best - start > 0 ? '+' : ''}${(best - start).toFixed(d)}`]);
  }
  y = b.table(245, y + 5, [62, 34, 38, 34], inputRows, { header: true, size: 2.3, rowH: 4.4 });

  y += 7;
  b.text([245, y], 'RESULTS', 2.8, { bold: true });
  const metricRows = [['Result', 'Start', 'Optimized']];
  for (const m of SIM_METRICS) metricRows.push([m.label, f(m.value(res.initial), m.digits), f(m.value(res.optimized), m.digits)]);
  y = b.table(245, y + 2, [78, 45, 45], metricRows, { header: true, size: 2.2, rowH: 4.1 });

  y += 7;
  b.text([245, y], 'OBJECTIVES', 2.8, { bold: true });
  const objRows = [['Objective', 'Priority']];
  for (const o of OBJECTIVES) {
    const p = priorityOf(res.objectives[o.id] ?? 0);
    objRows.push([o.label, p ? PRIORITY_LABEL[p] : 'off']);
  }
  b.table(245, y + 2, [128, 40], objRows, { header: true, size: 2.2, rowH: 4.1 });

  titleBlock(b, inp, pass);
  const sheet: Sheet = { title: 'Simulation', widthMm: w, heightMm: h, prims: b.prims };
  return inp.paper === 'A4' ? scaleSheetToPaper(sheet, 'A4') : sheet;
}
