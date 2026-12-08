import type { ParkSide } from './profiles.ts';

/**
 * Capture count / distribution (spec FR-05) and timing estimates.
 */

export const FPS_OPTIONS = [24, 25, 30, 50, 60] as const;
export type CaptureMode = 'all' | 'every' | 'frames' | 'duration' | 'height' | 'manual';

export interface PlanSettings {
  fps: number;
  mode: CaptureMode;
  everyN: number;
  frames: number;
  durationSec: number;
  /** Explicit for every-N and height modes (uniform always includes both ends). */
  includeFirst: boolean;
  includeFinal: boolean;
  manualLayers: number[];
  // parking motion
  lift: number;
  xySpeed: number;
  zSpeed: number;
  settleMs: number;
  holdMs: number;
  trigger: 'position' | 'event_position';
  retract: boolean;
  retractLength: number;
  retractSpeed: number;
  // parking search
  clearance: number;
  edgeMargin: number;
  grid: number;
  preferredSide: 'profile' | ParkSide;
  parkMode: 'auto' | 'manual';
  manualX: number;
  manualY: number;
  /** Rewrite Creality EXCLUDE_OBJECT_ID END_OFFSET comments so they stay correct. */
  fixEndOffsets: boolean;
}

export const DEFAULT_PLAN: PlanSettings = {
  fps: 30,
  mode: 'all',
  everyN: 2,
  frames: 120,
  durationSec: 5,
  includeFirst: true,
  includeFinal: true,
  manualLayers: [],
  lift: 1,
  xySpeed: 100,
  zSpeed: 10,
  settleMs: 300,
  holdMs: 2000,
  trigger: 'position',
  retract: false,
  retractLength: 0.8,
  retractSpeed: 30,
  clearance: 8,
  edgeMargin: 5,
  grid: 2,
  preferredSide: 'profile',
  parkMode: 'auto',
  manualX: 290,
  manualY: 150,
  fixEndOffsets: true,
};

/** Uniform pick of K out of N sorted items: floor(i*(N-1)/(K-1)+0.5); K=1 → last. */
export function uniformIndices(n: number, k: number): number[] {
  if (n <= 0 || k <= 0) return [];
  const kk = Math.min(k, n);
  if (kk === 1) return [n - 1];
  const out: number[] = [];
  for (let i = 0; i < kk; i++) out.push(Math.floor((i * (n - 1)) / (kk - 1) + 0.5));
  return out;
}

export interface Selection {
  /** Selected layer numbers (1-based), ascending. */
  layers: number[];
  requested: number;
  maxFrames: number;
  maxDurationSec: number;
  durationSec: number;
  note: string | null;
}

/**
 * @param eligible ascending eligible layer numbers
 * @param zOf nominal Z per layer number
 */
export function selectCaptures(eligible: number[], s: PlanSettings, zOf: (layer: number) => number): Selection {
  const n = eligible.length;
  const fps = s.fps > 0 ? s.fps : 30;
  const maxDurationSec = n / fps;
  let note: string | null = null;
  let layers: number[] = [];
  let requested = 0;
  if (n === 0) {
    return { layers: [], requested: 0, maxFrames: 0, maxDurationSec: 0, durationSec: 0, note: 'No eligible layers — generation is disabled.' };
  }
  switch (s.mode) {
    case 'all':
      layers = [...eligible];
      requested = n;
      break;
    case 'every': {
      const step = Math.max(1, Math.floor(s.everyN));
      for (let i = 0; i < n; i += step) layers.push(eligible[i]);
      if (!s.includeFirst && layers.length > 1) layers.shift();
      if (s.includeFinal && layers[layers.length - 1] !== eligible[n - 1]) layers.push(eligible[n - 1]);
      requested = layers.length;
      break;
    }
    case 'frames':
    case 'duration': {
      const k = s.mode === 'frames' ? Math.round(s.frames) : Math.round(s.durationSec * fps);
      requested = k;
      if (k > n) note = `Requested ${k} frames (${(k / fps).toFixed(1)} s) — only ${n} eligible layers, ${maxDurationSec.toFixed(1)} s max. Frames are not padded or interpolated.`;
      const kk = Math.max(1, Math.min(n, k));
      layers = uniformIndices(n, kk).map((i) => eligible[i]);
      break;
    }
    case 'height': {
      const k = Math.max(1, Math.min(n, Math.round(s.frames)));
      requested = Math.round(s.frames);
      if (requested > n) note = `Requested ${requested} frames — only ${n} eligible layers.`;
      const z0 = zOf(eligible[0]);
      const z1 = zOf(eligible[n - 1]);
      const chosen = new Set<number>();
      for (let i = 0; i < k; i++) {
        const target = k === 1 ? z1 : z0 + ((z1 - z0) * i) / (k - 1);
        let best = -1;
        let bd = Infinity;
        for (let j = 0; j < n; j++) {
          if (chosen.has(eligible[j])) continue;
          const d = Math.abs(zOf(eligible[j]) - target);
          if (d < bd) {
            bd = d;
            best = eligible[j];
          }
        }
        if (best >= 0) chosen.add(best);
      }
      if (s.includeFirst) chosen.add(eligible[0]);
      if (s.includeFinal) chosen.add(eligible[n - 1]);
      layers = [...chosen].sort((a, b) => a - b);
      break;
    }
    case 'manual': {
      const ok = new Set(eligible);
      const bad = s.manualLayers.filter((l) => !ok.has(l));
      layers = [...new Set(s.manualLayers.filter((l) => ok.has(l)))].sort((a, b) => a - b);
      requested = s.manualLayers.length;
      if (bad.length) note = `${bad.length} manually picked layer(s) are not eligible and were skipped: ${bad.slice(0, 8).join(', ')}${bad.length > 8 ? '…' : ''}.`;
      break;
    }
  }
  layers = [...new Set(layers)].sort((a, b) => a - b);
  return { layers, requested, maxFrames: n, maxDurationSec, durationSec: layers.length / fps, note };
}

/** Parse "1-10, 20, 30-40/5" into layer numbers. */
export function parseLayerList(text: string, maxLayer: number): number[] {
  const out = new Set<number>();
  for (const part of text.split(/[,\s]+/)) {
    if (!part) continue;
    const m = /^(\d+)(?:-(\d+)(?:\/(\d+))?)?$/.exec(part);
    if (!m) continue;
    const a = Number(m[1]);
    const b = m[2] ? Number(m[2]) : a;
    const st = m[3] ? Math.max(1, Number(m[3])) : 1;
    for (let v = Math.min(a, b); v <= Math.max(a, b) && v <= maxLayer; v += st) if (v >= 1) out.add(v);
  }
  return [...out].sort((x, y) => x - y);
}

export function formatLayerList(layers: number[]): string {
  const out: string[] = [];
  let i = 0;
  while (i < layers.length) {
    let j = i;
    while (j + 1 < layers.length && layers[j + 1] === layers[j] + 1) j++;
    out.push(j > i ? `${layers[i]}-${layers[j]}` : `${layers[i]}`);
    i = j + 1;
  }
  return out.join(', ');
}

/**
 * Approximate extra time for one capture (s): lift, travel out and back,
 * lower, optional retract / prime, settle, hold and a small sync overhead.
 * Ignores acceleration — label as approximate.
 */
export function captureOverheadSec(distanceXY: number, s: PlanSettings): number {
  const z = (2 * s.lift) / Math.max(0.1, s.zSpeed);
  const xy = (2 * distanceXY) / Math.max(1, s.xySpeed);
  const r = s.retract ? (2 * s.retractLength) / Math.max(1, s.retractSpeed) : 0;
  const sync = 0.15; // M400 barriers / planner flush, rough
  return z + xy + r + s.settleMs / 1000 + s.holdMs / 1000 + sync;
}

export function formatDuration(sec: number): string {
  if (!Number.isFinite(sec)) return '—';
  const s = Math.round(sec);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const ss = s % 60;
  if (h > 0) return `${h}h ${String(m).padStart(2, '0')}m ${String(ss).padStart(2, '0')}s`;
  if (m > 0) return `${m}m ${String(ss).padStart(2, '0')}s`;
  return `${ss}s`;
}
