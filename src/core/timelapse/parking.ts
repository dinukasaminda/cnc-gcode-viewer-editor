/**
 * Small parking-spot search (spec FR-06) and per-capture route validation.
 *
 * Occupied space = every deposited extrusion of the whole print (models,
 * supports, skirts, brims, purge lines), buffered by its extrusion width.
 * Travel moves are never treated as material.
 */
import { distPointSeg, pointInPolygon, distToPolygonEdge, type PrinterProfile } from './profiles.ts';
import type { PlanSettings } from './planner.ts';
import { KIND_DEPOSIT, type Boundary, type LayerInfo, type ToolpathArrays } from './types.ts';

export interface OccupancyGrid {
  x0: number;
  y0: number;
  res: number;
  w: number;
  h: number;
  /** Distance (mm) from each cell centre to the nearest occupied cell centre. */
  dist: Float32Array;
  occupied: Uint8Array;
  maxHalfWidth: number;
}

export interface ParkCandidate {
  x: number;
  y: number;
  score: number;
  /** Clearance from the raster (approximate, mm). */
  clearance: number;
  meanTravel: number;
}

export interface ParkPointCheck {
  x: number;
  y: number;
  ok: boolean;
  issues: string[];
  /** Exact XY distance to the nearest deposited material edge (mm). */
  clearance: number;
}

export interface RouteCheck {
  layer: number;
  ok: boolean;
  issues: string[];
  start: [number, number, number];
  liftZ: number;
  park: [number, number];
  distance: number;
}

export function effectiveSide(s: PlanSettings, p: PrinterProfile) {
  return s.preferredSide === 'profile' ? p.preferredSide : s.preferredSide;
}

// ---------------------------------------------------------------- raster

const FAR = 1e20;

/** 1-D squared Euclidean distance transform (Felzenszwalb & Huttenlocher). */
function edt1d(f: Float64Array, n: number, d: Float64Array, v: Int32Array, z: Float64Array) {
  let k = 0;
  v[0] = 0;
  z[0] = -Infinity;
  z[1] = Infinity;
  for (let q = 1; q < n; q++) {
    let s = (f[q] + q * q - (f[v[k]] + v[k] * v[k])) / (2 * q - 2 * v[k]);
    while (s <= z[k]) {
      k--;
      s = (f[q] + q * q - (f[v[k]] + v[k] * v[k])) / (2 * q - 2 * v[k]);
    }
    k++;
    v[k] = q;
    z[k] = s;
    z[k + 1] = Infinity;
  }
  k = 0;
  for (let q = 0; q < n; q++) {
    while (z[k + 1] < q) k++;
    d[q] = (q - v[k]) * (q - v[k]) + f[v[k]];
  }
}

export function buildOccupancy(tp: ToolpathArrays, profile: PrinterProfile, res = 0.5): OccupancyGrid {
  const t = profile.travel;
  const x0 = Math.min(t.xMin, ...profile.printable.map((p) => p[0])) - 2;
  const y0 = Math.min(t.yMin, ...profile.printable.map((p) => p[1])) - 2;
  const x1 = Math.max(t.xMax, ...profile.printable.map((p) => p[0])) + 2;
  const y1 = Math.max(t.yMax, ...profile.printable.map((p) => p[1])) + 2;
  const w = Math.max(2, Math.ceil((x1 - x0) / res));
  const h = Math.max(2, Math.ceil((y1 - y0) / res));
  const occ = new Uint8Array(w * h);
  let maxHalfWidth = 0;
  const mark = (x: number, y: number, rad: number) => {
    const cx = Math.floor((x - x0) / res);
    const cy = Math.floor((y - y0) / res);
    const rc = Math.ceil(rad / res);
    for (let j = cy - rc; j <= cy + rc; j++) {
      if (j < 0 || j >= h) continue;
      for (let i = cx - rc; i <= cx + rc; i++) {
        if (i < 0 || i >= w) continue;
        occ[j * w + i] = 1;
      }
    }
  };
  const { pos, kind, width } = tp;
  const step = res * 0.5;
  for (let s = 0; s < tp.count; s++) {
    if (kind[s] !== KIND_DEPOSIT) continue;
    const half = Math.max(0.1, width[s] / 2);
    if (half > maxHalfWidth) maxHalfWidth = half;
    const rad = half > res * 0.5 ? half : 0;
    const ax = pos[s * 6];
    const ay = pos[s * 6 + 1];
    const bx = pos[s * 6 + 3];
    const by = pos[s * 6 + 4];
    const len = Math.hypot(bx - ax, by - ay);
    const nStep = Math.max(1, Math.ceil(len / step));
    for (let k = 0; k <= nStep; k++) {
      const u = k / nStep;
      mark(ax + (bx - ax) * u, ay + (by - ay) * u, rad);
    }
  }
  // 2-D EDT: columns then rows
  const N = Math.max(w, h);
  const f = new Float64Array(N);
  const d = new Float64Array(N);
  const v = new Int32Array(N);
  const z = new Float64Array(N + 1);
  const tmp = new Float64Array(w * h);
  for (let i = 0; i < w; i++) {
    for (let j = 0; j < h; j++) f[j] = occ[j * w + i] ? 0 : FAR;
    edt1d(f, h, d, v, z);
    for (let j = 0; j < h; j++) tmp[j * w + i] = d[j];
  }
  const dist = new Float32Array(w * h);
  for (let j = 0; j < h; j++) {
    for (let i = 0; i < w; i++) f[i] = tmp[j * w + i];
    edt1d(f, w, d, v, z);
    for (let i = 0; i < w; i++) dist[j * w + i] = d[i] >= FAR / 2 ? 1e6 : Math.sqrt(d[i]) * res;
  }
  return { x0, y0, res, w, h, dist, occupied: occ, maxHalfWidth };
}

export function rasterDistance(g: OccupancyGrid, x: number, y: number): number {
  const i = Math.floor((x - g.x0) / g.res);
  const j = Math.floor((y - g.y0) / g.res);
  if (i < 0 || j < 0 || i >= g.w || j >= g.h) return 0;
  return g.dist[j * g.w + i];
}

/** Exact XY clearance from a point to the deposited material edge (whole print). */
export function exactClearance(tp: ToolpathArrays, x: number, y: number): number {
  let best = Infinity;
  const { pos, kind, width } = tp;
  for (let s = 0; s < tp.count; s++) {
    if (kind[s] !== KIND_DEPOSIT) continue;
    const o = s * 6;
    // cheap reject with bbox
    const ax = pos[o];
    const ay = pos[o + 1];
    const bx = pos[o + 3];
    const by = pos[o + 4];
    const minx = ax < bx ? ax : bx;
    const maxx = ax < bx ? bx : ax;
    const miny = ay < by ? ay : by;
    const maxy = ay < by ? by : ay;
    const half = width[s] / 2;
    const dx = x < minx ? minx - x : x > maxx ? x - maxx : 0;
    const dy = y < miny ? miny - y : y > maxy ? y - maxy : 0;
    if (dx - half > best || dy - half > best) continue;
    const dd = distPointSeg(x, y, ax, ay, bx, by) - half;
    if (dd < best) best = dd;
  }
  return best === Infinity ? 1e6 : Math.max(0, best);
}

// ---------------------------------------------------------------- region tests

/** Why the nozzle may not park at (x, y) — empty when the region allows it. */
export function regionIssues(x: number, y: number, profile: PrinterProfile, margin: number): string[] {
  const out: string[] = [];
  const t = profile.travel;
  if (x < t.xMin + margin || x > t.xMax - margin || y < t.yMin + margin || y > t.yMax - margin) {
    out.push(`Outside verified travel limits minus ${margin} mm edge margin.`);
  }
  if (!profile.parkOutsidePrintable) {
    if (!pointInPolygon(x, y, profile.printable)) out.push('Outside the printable polygon (profile does not allow parking outside it).');
    else if (distToPolygonEdge(x, y, profile.printable) < margin - 1e-9) out.push(`Within ${margin} mm of the printable edge.`);
  }
  for (const z of profile.excluded) {
    if (x >= z.x - margin && x <= z.x + z.w + margin && y >= z.y - margin && y <= z.y + z.h + margin) out.push(`Inside excluded zone "${z.name}" (+${margin} mm).`);
  }
  return out;
}

function segIntersectsRect(ax: number, ay: number, bx: number, by: number, rx0: number, ry0: number, rx1: number, ry1: number): boolean {
  // Liang–Barsky clip
  let t0 = 0;
  let t1 = 1;
  const dx = bx - ax;
  const dy = by - ay;
  const p = [-dx, dx, -dy, dy];
  const q = [ax - rx0, rx1 - ax, ay - ry0, ry1 - ay];
  for (let i = 0; i < 4; i++) {
    if (p[i] === 0) {
      if (q[i] < 0) return false;
    } else {
      const r = q[i] / p[i];
      if (p[i] < 0) {
        if (r > t1) return false;
        if (r > t0) t0 = r;
      } else {
        if (r < t0) return false;
        if (r < t1) t1 = r;
      }
    }
  }
  return t0 <= t1;
}

// ---------------------------------------------------------------- search

export interface SearchResult {
  best: ParkCandidate | null;
  candidates: ParkCandidate[];
  feasibleCount: number;
  testedCount: number;
  requiredRaster: number;
}

export function searchParking(g: OccupancyGrid, profile: PrinterProfile, s: PlanSettings, starts: [number, number][]): SearchResult {
  const margin = Math.max(s.edgeMargin, profile.edgeMargin);
  // Raster distances are between cell centres; pad so a passing cell is truly clear.
  const pad = g.res * Math.SQRT1_2 + g.maxHalfWidth;
  const required = s.clearance + pad;
  const t = profile.travel;
  const W = t.xMax - t.xMin;
  const H = t.yMax - t.yMin;
  const diag = Math.hypot(W, H);
  const side = effectiveSide(s, profile);
  const fromLeft = (x: number) => (x - t.xMin) / W;
  const fromRight = (x: number) => (t.xMax - x) / W;
  const fromFront = (y: number) => (y - t.yMin) / H;
  const fromBack = (y: number) => (t.yMax - y) / H;
  /** 0 at the preferred side / corner, growing away from it (0…1). */
  const sideCost = (x: number, y: number) => {
    switch (side) {
      case 'left':
        return fromLeft(x);
      case 'right':
        return fromRight(x);
      case 'front':
        return fromFront(y);
      case 'back':
        return fromBack(y);
      case 'back-right':
        return (fromBack(y) + fromRight(x)) / 2;
      case 'back-left':
        return (fromBack(y) + fromLeft(x)) / 2;
      case 'front-right':
        return (fromFront(y) + fromRight(x)) / 2;
      case 'front-left':
        return (fromFront(y) + fromLeft(x)) / 2;
      default:
        return 0;
    }
  };
  const meanTravel = (x: number, y: number) => {
    if (!starts.length) return 0;
    let sum = 0;
    for (const [sx, sy] of starts) sum += Math.hypot(x - sx, y - sy);
    return sum / starts.length;
  };
  const evaluate = (x: number, y: number): ParkCandidate | null => {
    const c = rasterDistance(g, x, y);
    if (c < required) return null;
    if (regionIssues(x, y, profile, margin).length) return null;
    const mt = meanTravel(x, y);
    // The preferred side dominates (camera visibility); clearance and travel break ties.
    const score = (1.2 * Math.min(c, 40)) / 40 - (0.6 * mt) / diag - 2.0 * sideCost(x, y);
    return { x, y, score, clearance: c - pad, meanTravel: mt };
  };
  const out: ParkCandidate[] = [];
  let tested = 0;
  const step = Math.max(0.5, Math.min(5, s.grid));
  const scan = (st: number) => {
    for (let y = t.yMin + margin; y <= t.yMax - margin + 1e-9; y += st) {
      for (let x = t.xMin + margin; x <= t.xMax - margin + 1e-9; x += st) {
        tested++;
        const c = evaluate(Math.round(x * 1000) / 1000, Math.round(y * 1000) / 1000);
        if (c) out.push(c);
      }
    }
  };
  scan(step);
  if (!out.length) scan(g.res); // refine: narrow valid regions
  out.sort((a, b) => b.score - a.score);
  // local refinement around the best few
  const refined: ParkCandidate[] = [];
  for (const c of out.slice(0, 6)) {
    let best = c;
    for (let dy = -step; dy <= step + 1e-9; dy += g.res) {
      for (let dx = -step; dx <= step + 1e-9; dx += g.res) {
        const r = evaluate(Math.round((c.x + dx) * 100) / 100, Math.round((c.y + dy) * 100) / 100);
        tested++;
        if (r && r.score > best.score) best = r;
      }
    }
    refined.push(best);
  }
  const all = [...refined, ...out].sort((a, b) => b.score - a.score);
  // de-duplicate nearby candidates for display
  const shown: ParkCandidate[] = [];
  for (const c of all) {
    if (shown.every((o) => Math.hypot(o.x - c.x, o.y - c.y) > 6)) shown.push(c);
    if (shown.length >= 12) break;
  }
  return { best: shown[0] ?? null, candidates: shown, feasibleCount: out.length, testedCount: tested, requiredRaster: required };
}

export function checkParkPoint(tp: ToolpathArrays, profile: PrinterProfile, s: PlanSettings, x: number, y: number): ParkPointCheck {
  const margin = Math.max(s.edgeMargin, profile.edgeMargin);
  const issues = regionIssues(x, y, profile, margin);
  if (!Number.isFinite(x) || !Number.isFinite(y)) issues.push('Coordinates are not finite numbers.');
  const clearance = exactClearance(tp, x, y);
  if (clearance < s.clearance) issues.push(`Only ${clearance.toFixed(2)} mm from printed material (needs ${s.clearance} mm).`);
  return { x, y, ok: issues.length === 0, issues, clearance };
}

/** Validate the full outbound / return route for one capture boundary. */
export function checkRoute(layer: LayerInfo, b: Boundary, px: number, py: number, profile: PrinterProfile, s: PlanSettings): RouteCheck {
  const st = b.state;
  const issues: string[] = [];
  const t = profile.travel;
  const liftZ = st.mz + s.lift;
  if (!(s.lift > 0)) issues.push('Lift must be greater than 0 mm.');
  if (liftZ > t.zMax + 1e-9) issues.push(`Lifted Z ${liftZ.toFixed(3)} exceeds Z max ${t.zMax}.`);
  if (liftZ < layer.maxZ + Math.min(s.lift, 0.2) - 1e-6) issues.push(`Lifted Z ${liftZ.toFixed(3)} is not above the printed height ${layer.maxZ.toFixed(3)}.`);
  if (st.mx < t.xMin - 1e-6 || st.mx > t.xMax + 1e-6 || st.my < t.yMin - 1e-6 || st.my > t.yMax + 1e-6) issues.push('Start position is outside the travel limits.');
  if (s.xySpeed > profile.maxTravelSpeed) issues.push(`XY speed ${s.xySpeed} mm/s exceeds the profile maximum ${profile.maxTravelSpeed}.`);
  if (s.zSpeed > profile.maxZSpeed) issues.push(`Z speed ${s.zSpeed} mm/s exceeds the profile maximum ${profile.maxZSpeed}.`);
  for (const z of profile.excluded) {
    if (segIntersectsRect(st.mx, st.my, px, py, z.x, z.y, z.x + z.w, z.y + z.h)) issues.push(`Route crosses excluded zone "${z.name}".`);
  }
  if (!b.ok) issues.push(...b.reasons);
  return {
    layer: layer.number,
    ok: issues.length === 0,
    issues,
    start: [st.mx, st.my, st.mz],
    liftZ,
    park: [px, py],
    distance: Math.hypot(px - st.mx, py - st.my),
  };
}

/** RGBA overlay of the bed: occupied, too close, not allowed, feasible. */
export function occupancyImage(g: OccupancyGrid, profile: PrinterProfile, s: PlanSettings): Uint8ClampedArray {
  const margin = Math.max(s.edgeMargin, profile.edgeMargin);
  const img = new Uint8ClampedArray(g.w * g.h * 4);
  const pad = g.res * Math.SQRT1_2 + g.maxHalfWidth;
  for (let j = 0; j < g.h; j++) {
    const y = g.y0 + (j + 0.5) * g.res;
    for (let i = 0; i < g.w; i++) {
      const x = g.x0 + (i + 0.5) * g.res;
      const k = j * g.w + i;
      // image row 0 = top = max Y
      const o = ((g.h - 1 - j) * g.w + i) * 4;
      if (g.occupied[k]) {
        img[o] = 240;
        img[o + 1] = 150;
        img[o + 2] = 60;
        img[o + 3] = 95;
        continue;
      }
      const allowed = regionIssues(x, y, profile, margin).length === 0;
      if (!allowed) {
        const hatch = (i + j) % 8 < 2;
        img[o] = 90;
        img[o + 1] = 100;
        img[o + 2] = 115;
        img[o + 3] = hatch ? 150 : 70;
        continue;
      }
      if (g.dist[k] < s.clearance + pad) {
        img[o] = 240;
        img[o + 1] = 113;
        img[o + 2] = 120;
        img[o + 3] = 60;
        continue;
      }
      img[o] = 80;
      img[o + 1] = 200;
      img[o + 2] = 120;
      img[o + 3] = 45;
    }
  }
  return img;
}
