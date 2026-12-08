/**
 * FDM G-code parser with Klipper-style state tracking, slicer metadata,
 * layer detection and capture-boundary discovery.
 *
 * Works on raw bytes so line/byte offsets are exact and the original file can
 * be reproduced byte for byte. Pure TypeScript (no DOM) — runs in the worker
 * and in Node tests.
 *
 * Not a firmware interpreter: it understands the commands slicers emit for
 * planar layer-by-layer printing and flags everything else.
 */
import {
  KIND_DEPOSIT,
  KIND_INJECTED,
  KIND_TRAVEL,
  KIND_WIPE,
  KIND_ZMOVE,
  type Boundary,
  type EndOffsetRef,
  type GcodeMetadata,
  type Issue,
  type LayerInfo,
  type MotionState,
  type ParseResult,
  type RetractArrays,
  type ToolpathArrays,
} from './types.ts';

export interface ParseOptions {
  onProgress?: (fraction: number) => void;
  /** Max file size accepted (bytes). Default 512 MB. */
  maxBytes?: number;
}

// ---------------------------------------------------------------- utils

const EPS = 1e-9;

/** Fast ASCII/UTF-8 decode of a short byte range. */
function decodeRange(src: Uint8Array, s: number, e: number): string {
  let ascii = true;
  for (let i = s; i < e; i++) {
    if (src[i] >= 0x80) {
      ascii = false;
      break;
    }
  }
  if (!ascii) return new TextDecoder().decode(src.subarray(s, e));
  let out = '';
  const CHUNK = 4096;
  for (let i = s; i < e; i += CHUNK) {
    out += String.fromCharCode.apply(null, src.subarray(i, Math.min(e, i + CHUNK)) as unknown as number[]);
  }
  return out;
}

let numEnd = 0;
/** Parse a decimal number at src[i…end); sets numEnd. NaN when no digits. */
function readNum(src: Uint8Array, i: number, end: number): number {
  let neg = false;
  if (i < end && (src[i] === 45 || src[i] === 43)) {
    neg = src[i] === 45;
    i++;
  }
  let v = 0;
  let digits = 0;
  while (i < end) {
    const c = src[i] - 48;
    if (c < 0 || c > 9) break;
    v = v * 10 + c;
    digits++;
    i++;
  }
  if (i < end && src[i] === 46) {
    i++;
    let scale = 0.1;
    while (i < end) {
      const c = src[i] - 48;
      if (c < 0 || c > 9) break;
      v += c * scale;
      scale *= 0.1;
      digits++;
      i++;
    }
  }
  if (digits > 0 && i < end && (src[i] === 101 || src[i] === 69)) {
    let j = i + 1;
    let eneg = false;
    if (j < end && (src[j] === 45 || src[j] === 43)) {
      eneg = src[j] === 45;
      j++;
    }
    let ex = 0;
    let ed = 0;
    while (j < end) {
      const c = src[j] - 48;
      if (c < 0 || c > 9) break;
      ex = ex * 10 + c;
      ed++;
      j++;
    }
    if (ed > 0) {
      v *= Math.pow(10, eneg ? -ex : ex);
      i = j;
    }
  }
  numEnd = i;
  if (digits === 0) return NaN;
  return neg ? -v : v;
}

function parseDuration(s: string): number | undefined {
  // "4h 22m 36s", "1d 2h 3m 4s", "36s"
  const re = /(\d+(?:\.\d+)?)\s*([dhms])/g;
  let total = 0;
  let any = false;
  let m: RegExpExecArray | null;
  while ((m = re.exec(s))) {
    any = true;
    const v = parseFloat(m[1]);
    total += m[2] === 'd' ? v * 86400 : m[2] === 'h' ? v * 3600 : m[2] === 'm' ? v * 60 : v;
  }
  return any ? total : undefined;
}

function parsePolygon(s: string): [number, number][] | undefined {
  const pts = s
    .split(',')
    .map((p) => p.trim().split('x').map(Number))
    .filter((p) => p.length === 2 && p.every(Number.isFinite)) as [number, number][];
  return pts.length >= 3 ? pts : undefined;
}

// ---------------------------------------------------------------- command classes

const KNOWN_M = new Set([
  17, 73, 82, 83, 104, 105, 106, 107, 109, 117, 118, 140, 141, 190, 191, 201, 203, 204, 205, 220, 221, 400, 566, 900,
]);
const SHUTDOWN_M = new Set([18, 84]);
/** Klipper extended commands that do not move the toolhead or change coordinates. */
const KNOWN_EXT = new Set([
  'SET_VELOCITY_LIMIT',
  'SET_PRESSURE_ADVANCE',
  'SET_FAN_SPEED',
  'SET_HEATER_TEMPERATURE',
  'SET_TEMPERATURE_FAN_TARGET',
  'SET_PRINT_STATS_INFO',
  'SET_IDLE_TIMEOUT',
  'SET_LED',
  'RESPOND',
  'EXCLUDE_OBJECT_DEFINE',
  'EXCLUDE_OBJECT_START',
  'EXCLUDE_OBJECT_END',
  'SAVE_GCODE_STATE',
  'RESTORE_GCODE_STATE',
  'SET_GCODE_OFFSET',
  'SET_RETRACTION',
  'M191',
]);
/** Opaque start / end macros allowed outside the layer region. */
const START_MACROS = new Set(['START_PRINT', 'PRINT_START', 'START_GCODE']);
const END_MACROS = new Set(['END_PRINT', 'PRINT_END', 'END_GCODE']);
const NATIVE_TIMELAPSE = new Set(['TIMELAPSE_TAKE_FRAME', 'TIMELAPSE_RENDER', 'TAKE_FRAME']);

interface SavedState {
  pos: [number, number, number, number];
  base: [number, number, number, number];
  absCoord: boolean;
  absExtrude: boolean;
  feed: number;
  speedFactor: number;
  extrudeFactor: number;
}

interface Group {
  markerLine: number;
  z: number | null;
  height: number | null;
  segStart: number;
  retStart: number;
  deposits: number;
  firstDepositLine: number;
  lastDepositLine: number;
  firstDepositZ: number;
  zChangeDeposits: number;
  maxDepositZ: number;
  cand: Boundary | null;
  fail: string | null;
}

// ---------------------------------------------------------------- growable arrays

class Toolpath {
  count = 0;
  cap: number;
  pos: Float32Array;
  kind: Uint8Array;
  feature: Uint8Array;
  line: Uint32Array;
  feed: Float32Array;
  width: Float32Array;
  constructor(cap: number) {
    this.cap = Math.max(1024, cap);
    this.pos = new Float32Array(this.cap * 6);
    this.kind = new Uint8Array(this.cap);
    this.feature = new Uint8Array(this.cap);
    this.line = new Uint32Array(this.cap);
    this.feed = new Float32Array(this.cap);
    this.width = new Float32Array(this.cap);
  }
  private grow() {
    const cap = Math.ceil(this.cap * 1.6);
    const g = <T extends Float32Array | Uint8Array | Uint32Array>(a: T, k: number): T => {
      const n = new (a.constructor as new (n: number) => T)(cap * k);
      n.set(a);
      return n;
    };
    this.pos = g(this.pos, 6);
    this.kind = g(this.kind, 1);
    this.feature = g(this.feature, 1);
    this.line = g(this.line, 1);
    this.feed = g(this.feed, 1);
    this.width = g(this.width, 1);
    this.cap = cap;
  }
  push(x0: number, y0: number, z0: number, x1: number, y1: number, z1: number, kind: number, feature: number, line: number, feed: number, width: number) {
    if (this.count >= this.cap) this.grow();
    const i = this.count++;
    const p = i * 6;
    this.pos[p] = x0;
    this.pos[p + 1] = y0;
    this.pos[p + 2] = z0;
    this.pos[p + 3] = x1;
    this.pos[p + 4] = y1;
    this.pos[p + 5] = z1;
    this.kind[i] = kind;
    this.feature[i] = feature;
    this.line[i] = line;
    this.feed[i] = feed;
    this.width[i] = width;
  }
  finish(): ToolpathArrays {
    const n = this.count;
    return {
      count: n,
      pos: this.pos.slice(0, n * 6),
      kind: this.kind.slice(0, n),
      feature: this.feature.slice(0, n),
      line: this.line.slice(0, n),
      feed: this.feed.slice(0, n),
      width: this.width.slice(0, n),
    };
  }
}

class Retracts {
  count = 0;
  pos = new Float32Array(3 * 4096);
  type = new Uint8Array(4096);
  line = new Uint32Array(4096);
  push(x: number, y: number, z: number, type: number, line: number) {
    if (this.count >= this.type.length) {
      const cap = this.type.length * 2;
      const p = new Float32Array(cap * 3);
      p.set(this.pos);
      this.pos = p;
      const t = new Uint8Array(cap);
      t.set(this.type);
      this.type = t;
      const l = new Uint32Array(cap);
      l.set(this.line);
      this.line = l;
    }
    const i = this.count++;
    this.pos[i * 3] = x;
    this.pos[i * 3 + 1] = y;
    this.pos[i * 3 + 2] = z;
    this.type[i] = type;
    this.line[i] = line;
  }
  finish(): RetractArrays {
    return { count: this.count, pos: this.pos.slice(0, this.count * 3), type: this.type.slice(0, this.count), line: this.line.slice(0, this.count) };
  }
}

// ---------------------------------------------------------------- input checks

export function sniffUnsupported(src: Uint8Array): string | null {
  if (src.length >= 4 && src[0] === 0x47 && src[1] === 0x43 && src[2] === 0x44 && src[3] === 0x45) {
    return 'This is a binary G-code file (bgcode). Export plain-text G-code from the slicer.';
  }
  const n = Math.min(src.length, 65536);
  let ctrl = 0;
  for (let i = 0; i < n; i++) {
    const c = src[i];
    if (c === 0) return 'The file contains NUL bytes — it is binary, not text G-code.';
    if (c < 9 || (c > 13 && c < 32)) ctrl++;
  }
  if (n > 0 && ctrl / n > 0.01) return 'The file does not look like text G-code.';
  return null;
}

// ---------------------------------------------------------------- parser

export function parseGcode(src: Uint8Array, opts: ParseOptions = {}): ParseResult {
  const t0 = typeof performance !== 'undefined' ? performance.now() : Date.now();
  const issues: Issue[] = [];
  const issueOnce = new Set<string>();
  const addIssue = (severity: Issue['severity'], code: string, message: string, line?: number, once = true) => {
    if (once) {
      if (issueOnce.has(code)) return;
      issueOnce.add(code);
    }
    issues.push({ severity, code, message, line: line === undefined ? undefined : line + 1 });
  };

  const maxBytes = opts.maxBytes ?? 512 * 1024 * 1024;
  const n = src.length;
  let editable = true;
  if (n > maxBytes) {
    throw new Error(`File is ${(n / 1048576).toFixed(0)} MB — larger than the ${(maxBytes / 1048576).toFixed(0)} MB limit.`);
  }
  const sniff = sniffUnsupported(src);
  if (sniff) throw new Error(sniff);

  // ---- outputs
  let lineStarts = new Uint32Array(Math.max(1024, (n / 28) | 0));
  let lineCount = 0;
  const tp = new Toolpath((n / 40) | 0);
  const rt = new Retracts();
  const meta: GcodeMetadata = {};
  const rawMeta = new Map<string, string>();
  const featureNames: string[] = ['Unknown'];
  const featureIds = new Map<string, number>([['Unknown', 0]]);
  const unknown: Record<string, number> = {};
  const endOffsets: EndOffsetRef[] = [];
  let lf = 0;
  let crlf = 0;
  let commands = 0;
  let arcs = 0;
  let invalidArcs = 0;
  let hasDhorix = false;
  let headerLine = -1;
  let executableBlockLine = -1;
  let firstExecLine = -1;

  // ---- Klipper-style state
  const pos: [number, number, number, number] = [0, 0, 0, 0];
  const base: [number, number, number, number] = [0, 0, 0, 0];
  const gcodeOffset: [number, number, number] = [0, 0, 0];
  let absCoord = true;
  let absExtrude = true;
  let feed = 1500;
  let speedFactor = 1;
  let extrudeFactor = 1;
  let homed = false;
  let posKnown = [false, false, false];
  let modesKnown = true;
  let retractDepth = 0;
  let fwRetracted = false;
  let objectOpen = false;
  let curFeature = 0;
  let curWidth = 0.45;
  let lastElapsed: number | null = null;
  let estimate = 0;
  let inThumb = false;
  let inDhorix = false;
  let printingStarted = false;
  let shutdownSeen = false;
  const saved = new Map<string, SavedState>();
  const unknownInPrint = new Map<string, number>();

  // ---- layers
  const groups: Group[] = [];
  let groupOpen = false;
  let markersSeen = 0;
  const implicitGroups: Group[] = [];
  let unknownSinceDeposit = 0;
  /** Group index whose boundary is being searched, or -1. */
  let searchGroup = -1;
  let finalSearch = false;
  let finalCand: Boundary | null = null;
  let finalFail: string | null = null;
  let startupDeposits = 0;
  let maxDepositZ = -Infinity;
  const bmin: [number, number, number] = [Infinity, Infinity, Infinity];
  const bmax: [number, number, number] = [-Infinity, -Infinity, -Infinity];

  const snapshot = (): MotionState => ({
    x: pos[0] - base[0],
    y: pos[1] - base[1],
    z: pos[2] - base[2],
    e: pos[3] - base[3],
    mx: pos[0],
    my: pos[1],
    mz: pos[2],
    me: pos[3],
    absCoord,
    absExtrude,
    feed,
    speedFactor,
    extrudeFactor,
    retractDepth,
    fwRetracted,
    homed,
    positionKnown: posKnown[0] && posKnown[1] && posKnown[2],
    modesKnown,
    objectOpen,
  });

  const makeBoundary = (line: number, final: boolean): Boundary => {
    const st = snapshot();
    const reasons: string[] = [];
    if (!st.homed) reasons.push('Printer homing not established before this point.');
    if (!st.positionKnown) reasons.push('Toolhead position is not fully known here.');
    if (!st.modesKnown) reasons.push('Coordinate / extrusion modes unknown after an opaque macro.');
    if (unknownSinceDeposit > 0) reasons.push('Unknown command between the last extrusion and this point.');
    if (fwRetracted) reasons.push('Firmware retraction (G10) is active here.');
    if (inDhorix) reasons.push('Inside an existing DHORIX_TL block.');
    return {
      line,
      byteOffset: 0, // filled after the pass
      state: st,
      ok: reasons.length === 0,
      reasons,
      elapsed: lastElapsed,
      estimate,
      final,
    };
  };

  const newGroup = (line: number): Group => ({
    markerLine: line,
    z: null,
    height: null,
    segStart: tp.count,
    retStart: rt.count,
    deposits: 0,
    firstDepositLine: -1,
    lastDepositLine: -1,
    firstDepositZ: NaN,
    zChangeDeposits: 0,
    maxDepositZ: -Infinity,
    cand: null,
    fail: null,
  });

  const startMarker = (line: number) => {
    markersSeen++;
    if (groupOpen && groups.length) return; // same layer change, deduplicate
    const prev = groups[groups.length - 1];
    const g = newGroup(line);
    if (prev && prev.deposits === 0) {
      // Empty previous group (e.g. PrusaSlicer's ;LAYER_CHANGE then ;AFTER_LAYER_CHANGE
      // separated by the Z move): carry its Z / height forward.
      g.z = prev.z;
      g.height = prev.height;
    }
    groups.push(g);
    groupOpen = true;
    if (searchGroup >= 0 && !groups[searchGroup].cand && !groups[searchGroup].fail) {
      groups[searchGroup].fail = 'No safe insertion point before the next layer marker.';
    }
    searchGroup = groups.length - 1;
  };

  /** Called before executing a "significant" line while a boundary search is active. */
  const settleSearch = (line: number) => {
    if (searchGroup >= 0) {
      const g = groups[searchGroup];
      if (!g.cand && !g.fail) {
        if (objectOpen) g.fail = 'An EXCLUDE_OBJECT region is still open at the layer change — Klipper would skip moves inside it.';
        else g.cand = makeBoundary(line, false);
      }
      searchGroup = -1;
    }
    if (finalSearch) {
      if (objectOpen) {
        finalCand = null;
        finalFail = 'An EXCLUDE_OBJECT region is still open after the final extrusion.';
      } else {
        finalCand = makeBoundary(line, true);
        finalFail = null;
      }
      finalSearch = false;
    }
  };

  const curGroup = (): Group | null => {
    if (markersSeen > 0) return groups.length ? groups[groups.length - 1] : null;
    return implicitGroups.length ? implicitGroups[implicitGroups.length - 1] : null;
  };

  const onDeposit = (line: number, z0: number, z1: number) => {
    unknownSinceDeposit = 0;
    if (markersSeen === 0) {
      // Fallback (no markers): new implicit layer when depositing at a higher Z.
      const g = implicitGroups[implicitGroups.length - 1];
      if (!g || z1 > (g.firstDepositZ || 0) + 1e-4) {
        if (!g || g.deposits > 0) implicitGroups.push(newGroup(line));
      }
    }
    const g = curGroup();
    if (!g) {
      startupDeposits++;
      return;
    }
    if (g.deposits === 0) {
      g.firstDepositLine = line;
      g.firstDepositZ = z1;
    }
    g.deposits++;
    g.lastDepositLine = line;
    if (Math.abs(z1 - z0) > 1e-4) g.zChangeDeposits++;
    if (z1 > g.maxDepositZ) g.maxDepositZ = z1;
    if (z1 > maxDepositZ) maxDepositZ = z1;
    groupOpen = false;
    finalSearch = true;
    finalCand = null;
    finalFail = null;
  };

  const markUnknown = (name: string, line: number) => {
    unknown[name] = (unknown[name] ?? 0) + 1;
    if (printingStarted && !shutdownSeen) {
      unknownInPrint.set(name, (unknownInPrint.get(name) ?? 0) + 1);
      unknownSinceDeposit++;
      if (!issueOnce.has('unknown:' + name)) addIssue('warning', 'unknown:' + name, `Unknown command "${name}" inside the print — boundaries next to it are not used.`, line);
    }
  };

  // ---- motion helpers
  const pushMove = (nx: number, ny: number, nz: number, ne: number, line: number) => {
    const dx = nx - pos[0];
    const dy = ny - pos[1];
    const dz = nz - pos[2];
    const de = ne - pos[3];
    const xy = Math.abs(dx) > EPS || Math.abs(dy) > EPS;
    const zm = Math.abs(dz) > EPS;
    if (xy || zm) {
      const dist = Math.sqrt(dx * dx + dy * dy + dz * dz);
      const v = (feed / 60) * speedFactor;
      if (v > 0) estimate += dist / v;
      let kind: number;
      if (inDhorix) kind = KIND_INJECTED;
      else if (xy && de > EPS) kind = KIND_DEPOSIT;
      else if (xy && de < -EPS) kind = KIND_WIPE;
      else if (xy) kind = KIND_TRAVEL;
      else kind = de > EPS ? KIND_DEPOSIT : KIND_ZMOVE;
      if (kind !== KIND_DEPOSIT && searchGroup >= 0) settleSearch(line);
      if (kind === KIND_DEPOSIT && (searchGroup >= 0 || finalSearch)) settleSearch(line);
      if (posKnown[0] && posKnown[1] && posKnown[2]) {
        tp.push(pos[0], pos[1], pos[2], nx, ny, nz, kind, kind === KIND_DEPOSIT ? curFeature : 0, line, feed, curWidth);
      }
      if (kind === KIND_DEPOSIT) {
        if (nx < bmin[0]) bmin[0] = nx;
        if (ny < bmin[1]) bmin[1] = ny;
        if (nz < bmin[2]) bmin[2] = nz;
        if (nx > bmax[0]) bmax[0] = nx;
        if (ny > bmax[1]) bmax[1] = ny;
        if (nz > bmax[2]) bmax[2] = nz;
        printingStarted = true;
        retractDepth = Math.max(0, retractDepth - de);
        onDeposit(line, pos[2], nz);
      } else if (kind === KIND_WIPE) {
        retractDepth += -de;
      }
    } else if (Math.abs(de) > EPS) {
      if (de < 0) {
        retractDepth += -de;
        rt.push(pos[0], pos[1], pos[2], 0, line);
      } else {
        retractDepth = Math.max(0, retractDepth - de);
        rt.push(pos[0], pos[1], pos[2], 1, line);
      }
    }
    pos[0] = nx;
    pos[1] = ny;
    pos[2] = nz;
    pos[3] = ne;
  };

  // param slots (A..Z)
  const pv = new Float64Array(26);
  let pmask = 0;
  const has = (ch: number) => (pmask & (1 << (ch - 65))) !== 0;
  const val = (ch: number) => pv[ch - 65];

  const handleG = (code: number, line: number) => {
    switch (code) {
      case 0:
      case 1: {
        let nx = pos[0];
        let ny = pos[1];
        let nz = pos[2];
        let ne = pos[3];
        if (has(70) && val(70) > 0) feed = val(70);
        if (has(88)) {
          nx = absCoord ? val(88) + base[0] : pos[0] + val(88);
          if (absCoord) posKnown[0] = true;
        }
        if (has(89)) {
          ny = absCoord ? val(89) + base[1] : pos[1] + val(89);
          if (absCoord) posKnown[1] = true;
        }
        if (has(90)) {
          nz = absCoord ? val(90) + base[2] : pos[2] + val(90);
          if (absCoord) posKnown[2] = true;
        }
        if (has(69)) {
          const ev = val(69) * extrudeFactor;
          ne = !absCoord || !absExtrude ? pos[3] + ev : ev + base[3];
        }
        pushMove(nx, ny, nz, ne, line);
        return;
      }
      case 2:
      case 3: {
        arcs++;
        if (has(82)) {
          invalidArcs++;
          addIssue('error', 'arc-r', 'G2/G3 arcs with R radius are not supported — export with I/J arcs or disable arc fitting.', line);
          editable = false;
        }
        if (has(70) && val(70) > 0) feed = val(70);
        const sx = pos[0];
        const sy = pos[1];
        const sz = pos[2];
        const se = pos[3];
        const ex = has(88) ? (absCoord ? val(88) + base[0] : sx + val(88)) : sx;
        const ey = has(89) ? (absCoord ? val(89) + base[1] : sy + val(89)) : sy;
        const ez = has(90) ? (absCoord ? val(90) + base[2] : sz + val(90)) : sz;
        let ee = se;
        if (has(69)) {
          const ev = val(69) * extrudeFactor;
          ee = !absCoord || !absExtrude ? se + ev : ev + base[3];
        }
        const cx = sx + (has(73) ? val(73) : 0);
        const cy = sy + (has(74) ? val(74) : 0);
        const r0 = Math.hypot(sx - cx, sy - cy);
        const r1 = Math.hypot(ex - cx, ey - cy);
        if (!(r0 > 1e-6) || Math.abs(r0 - r1) > Math.max(0.05, 0.01 * r0)) {
          invalidArcs++;
          addIssue('error', 'arc-invalid', `Arc geometry does not validate (start radius ${r0.toFixed(3)} vs end ${r1.toFixed(3)} mm). Export is blocked.`, line);
          editable = false;
          pushMove(ex, ey, ez, ee, line);
          return;
        }
        const a0 = Math.atan2(sy - cy, sx - cx);
        const a1 = Math.atan2(ey - cy, ex - cx);
        const cw = code === 2;
        let sweep = cw ? a0 - a1 : a1 - a0;
        while (sweep <= 1e-9) sweep += Math.PI * 2;
        if (Math.hypot(ex - sx, ey - sy) < 1e-6) sweep = Math.PI * 2;
        const step = 2 * Math.acos(Math.max(-1, 1 - Math.min(0.02, r0) / r0));
        const segs = Math.max(1, Math.min(128, Math.ceil(sweep / Math.max(step, 1e-3))));
        for (let k = 1; k <= segs; k++) {
          const t = k / segs;
          const a = a0 + (cw ? -sweep : sweep) * t;
          const px = k === segs ? ex : cx + Math.cos(a) * r0;
          const py = k === segs ? ey : cy + Math.sin(a) * r0;
          pushMove(px, py, sz + (ez - sz) * t, se + (ee - se) * t, line);
        }
        return;
      }
      case 4: {
        const ms = has(80) ? val(80) : has(83) ? val(83) * 1000 : 0;
        estimate += ms / 1000;
        return;
      }
      case 10:
        fwRetracted = true;
        rt.push(pos[0], pos[1], pos[2], 0, line);
        return;
      case 11:
        fwRetracted = false;
        rt.push(pos[0], pos[1], pos[2], 1, line);
        return;
      case 17:
      case 21:
        return;
      case 20:
        addIssue('error', 'inches', 'G20 (inch units) is not supported.', line);
        editable = false;
        return;
      case 28: {
        homed = true;
        const all = !has(88) && !has(89) && !has(90);
        if (all || has(88)) posKnown[0] = false;
        if (all || has(89)) posKnown[1] = false;
        if (all || has(90)) posKnown[2] = false;
        for (let i = 0; i < 3; i++) base[i] = gcodeOffset[i];
        return;
      }
      case 29:
        if (printingStarted) markUnknown('G29', line);
        return;
      case 90:
        absCoord = true;
        return;
      case 91:
        absCoord = false;
        return;
      case 92: {
        const axes = [88, 89, 90, 69];
        let anyAxis = false;
        for (let i = 0; i < 4; i++) {
          if (has(axes[i])) {
            anyAxis = true;
            base[i] = pos[i] - val(axes[i]);
          }
        }
        if (!anyAxis) for (let i = 0; i < 4; i++) base[i] = pos[i];
        if (has(88) || has(89) || has(90)) addIssue('info', 'g92-xyz', 'G92 changes the X/Y/Z coordinate offset; parking coordinates are converted to active G-code coordinates.', line);
        return;
      }
      default:
        if (code === 18 || code === 19) {
          addIssue('warning', 'plane', 'G18/G19 arc plane changes are not supported.', line);
          editable = false;
          return;
        }
        markUnknown('G' + code, line);
    }
  };

  const handleM = (code: number, line: number) => {
    if (SHUTDOWN_M.has(code)) {
      if (searchGroup >= 0 || finalSearch) settleSearch(line);
      shutdownSeen = true;
      return;
    }
    switch (code) {
      case 82:
        absExtrude = true;
        modesKnown = true;
        return;
      case 83:
        absExtrude = false;
        modesKnown = true;
        return;
      case 106:
      case 107:
        // Part-fan off after the last extrusion is part of the shutdown sequence.
        if (finalSearch && searchGroup < 0 && (code === 107 || (has(83) && val(83) === 0))) settleSearch(line);
        return;
      case 220:
        if (has(83)) speedFactor = val(83) / 100;
        return;
      case 221:
        if (has(83)) extrudeFactor = val(83) / 100;
        return;
      case 104:
      case 109:
      case 140:
      case 190:
        if (has(83) && val(83) === 0 && printingStarted) {
          if (searchGroup >= 0 || finalSearch) settleSearch(line);
          shutdownSeen = true;
        }
        return;
      case 600:
      case 601:
      case 0:
      case 1:
      case 25:
      case 125:
        markUnknown('M' + code, line);
        addIssue('warning', 'pause', `M${code} (pause / filament change) found — boundaries around it are not used.`, line);
        return;
      default:
        if (!KNOWN_M.has(code)) markUnknown('M' + code, line);
    }
  };

  const handleExtended = (name: string, rest: string, line: number) => {
    const param = (key: string): string | undefined => {
      const m = new RegExp('(?:^|\\s)' + key + '=("[^"]*"|\\S+)', 'i').exec(rest);
      return m ? m[1].replace(/^"|"$/g, '') : undefined;
    };
    if (name === 'EXCLUDE_OBJECT_START') {
      if (searchGroup >= 0 || finalSearch) settleSearch(line);
      objectOpen = true;
      return;
    }
    if (name === 'EXCLUDE_OBJECT_END') {
      objectOpen = false;
      return;
    }
    if (name === 'SAVE_GCODE_STATE') {
      const key = (param('NAME') ?? 'default').toLowerCase();
      saved.set(key, { pos: [...pos], base: [...base], absCoord, absExtrude, feed, speedFactor, extrudeFactor });
      return;
    }
    if (name === 'RESTORE_GCODE_STATE') {
      const key = (param('NAME') ?? 'default').toLowerCase();
      const st = saved.get(key);
      if (!st) {
        addIssue('error', 'restore-unknown', `RESTORE_GCODE_STATE NAME=${key} without a matching SAVE_GCODE_STATE.`, line, false);
        editable = false;
        return;
      }
      absCoord = st.absCoord;
      absExtrude = st.absExtrude;
      base[0] = st.base[0];
      base[1] = st.base[1];
      base[2] = st.base[2];
      base[3] = st.base[3];
      feed = st.feed;
      speedFactor = st.speedFactor;
      extrudeFactor = st.extrudeFactor;
      // Klipper keeps the current G-code E coordinate continuous.
      base[3] += pos[3] - st.pos[3];
      const move = param('MOVE');
      if (move && Number(move) !== 0) {
        const sp = Number(param('MOVE_SPEED'));
        const savedFeed = feed;
        if (Number.isFinite(sp) && sp > 0) feed = sp * 60;
        pushMove(st.pos[0], st.pos[1], st.pos[2], pos[3], line);
        feed = savedFeed;
      }
      return;
    }
    if (name === 'SET_GCODE_OFFSET') {
      const axes = ['X', 'Y', 'Z'];
      for (let i = 0; i < 3; i++) {
        const abs = param(axes[i]);
        const adj = param(axes[i] + '_ADJUST');
        let d = 0;
        if (abs !== undefined && Number.isFinite(Number(abs))) d = Number(abs) - gcodeOffset[i];
        else if (adj !== undefined && Number.isFinite(Number(adj))) d = Number(adj);
        if (d !== 0) {
          gcodeOffset[i] += d;
          base[i] += d;
        }
      }
      return;
    }
    if (KNOWN_EXT.has(name)) return;
    if (START_MACROS.has(name)) {
      homed = true;
      posKnown = [false, false, false];
      modesKnown = false;
      if (printingStarted) markUnknown(name, line);
      return;
    }
    if (END_MACROS.has(name)) {
      if (searchGroup >= 0 || finalSearch) settleSearch(line);
      shutdownSeen = true;
      return;
    }
    if (NATIVE_TIMELAPSE.has(name)) {
      addIssue('error', 'native-timelapse', `Native timelapse command ${name} found. Reslice with the slicer timelapse turned off.`, line);
      editable = false;
      return;
    }
    if (/^T\d+$/.test(name)) return;
    markUnknown(name, line);
  };

  const handleComment = (c: string, line: number) => {
    // c: text after ';' (not trimmed)
    const t = c.trimStart();
    if (inThumb) {
      if (/^(THUMBNAIL_BLOCK_END|thumbnail(_\w+)? end|png end)/.test(t)) inThumb = false;
      return;
    }
    if (/^(THUMBNAIL_BLOCK_START|thumbnail(_\w+)? begin)/.test(t)) {
      inThumb = true;
      return;
    }
    if (t.startsWith('DHORIX_TL_')) {
      hasDhorix = true;
      if (t.startsWith('DHORIX_TL_BEGIN')) inDhorix = true;
      else if (t.startsWith('DHORIX_TL_END')) inDhorix = false;
      return;
    }
    const ch0 = t.charCodeAt(0);
    // Upper-case marker comments
    if (ch0 >= 65 && ch0 <= 90) {
      if (t === 'LAYER_CHANGE' || t === 'CHANGE_LAYER' || t === 'BEFORE_LAYER_CHANGE' || /^LAYER:\s*-?\d+\s*$/.test(t)) {
        startMarker(line);
        return;
      }
      if (t === 'AFTER_LAYER_CHANGE') {
        if (searchGroup >= 0) settleSearch(line);
        startMarker(line);
        return;
      }
      if (t.startsWith('Z:')) {
        const g = groups[groups.length - 1];
        const v = parseFloat(t.slice(2));
        if (g && groupOpen && Number.isFinite(v)) g.z = v;
        return;
      }
      if (t.startsWith('HEIGHT:')) {
        const g = groups[groups.length - 1];
        const v = parseFloat(t.slice(7));
        if (g && groupOpen && Number.isFinite(v)) g.height = v;
        return;
      }
      if (t.startsWith('TYPE:')) {
        const name = t.slice(5).trim() || 'Unknown';
        let id = featureIds.get(name);
        if (id === undefined) {
          id = featureNames.length < 31 ? featureNames.length : 0;
          if (id > 0) {
            featureNames.push(name);
            featureIds.set(name, id);
          }
        }
        curFeature = id;
        return;
      }
      if (t.startsWith('WIDTH:')) {
        const v = parseFloat(t.slice(6));
        if (v > 0 && v < 5) curWidth = v;
        return;
      }
      if (t.startsWith('TIME_ELAPSED:')) {
        const v = parseFloat(t.slice(13));
        if (Number.isFinite(v)) lastElapsed = v;
        return;
      }
      if (t.startsWith('EXECUTABLE_BLOCK_START')) {
        if (executableBlockLine < 0) executableBlockLine = line;
        return;
      }
      if (t.startsWith('EXCLUDE_OBJECT_ID ')) {
        const m = /END_OFFSET=(\d+)/.exec(t);
        if (m) endOffsets.push({ line, offset: Number(m[1]), valid: false });
      }
    }
    // "; key = value" / "; key: value" metadata
    if (c.charCodeAt(0) === 32 && c.length < 2000) {
      const g = /^\s*generated by (.+?)(?: on \d{4}-\d\d-\d\d.*)?$/i.exec(c);
      if (g) {
        if (!meta.generator) meta.generator = g[1];
        return;
      }
      const m = /^\s*([A-Za-z_][\w [\]().%-]{0,60}?)\s*(=|:)\s*(.*?)\s*$/.exec(c);
      if (m && !rawMeta.has(m[1])) rawMeta.set(m[1], m[3].slice(0, 400));
    }
  };

  // ---- main loop
  const progressEvery = 4 * 1024 * 1024;
  let nextProgress = progressEvery;
  let i = 0;
  while (i < n) {
    const s = i;
    let e = src.indexOf(10, i);
    if (e < 0) e = n;
    if (lineCount >= lineStarts.length) {
      const g = new Uint32Array(lineStarts.length * 2);
      g.set(lineStarts);
      lineStarts = g;
    }
    lineStarts[lineCount] = s;
    let end = e;
    if (end > s && src[end - 1] === 13) {
      end--;
      crlf++;
    } else if (e < n) lf++;
    const line = lineCount;
    lineCount++;
    i = e + 1;
    if (i >= nextProgress) {
      nextProgress += progressEvery;
      opts.onProgress?.(i / n);
    }

    // skip leading whitespace
    let p = s;
    while (p < end && (src[p] === 32 || src[p] === 9)) p++;
    if (p >= end) continue;
    if (src[p] === 59) {
      handleComment(decodeRange(src, p + 1, end), line);
      continue;
    }
    // executable command; strip inline comment
    let ce = p;
    while (ce < end && src[ce] !== 59) ce++;
    while (ce > p && (src[ce - 1] === 32 || src[ce - 1] === 9)) ce--;
    if (ce <= p) continue;
    commands++;
    if (firstExecLine < 0) firstExecLine = line;
    const c0 = src[p] & ~32;
    if (c0 === 78 /* N */ && src[p + 1] >= 48 && src[p + 1] <= 57) {
      addIssue('error', 'numbered', 'Line-numbered / checksummed G-code (N… *…) is not supported. Export plain G-code from the slicer.', line);
      editable = false;
      continue;
    }
    let star = false;
    for (let k = p; k < ce; k++) {
      if (src[k] === 42 /* * */) {
        star = true;
        break;
      }
    }
    if (star) {
      // '*' is legal inside Klipper string params (rare); only treat as checksum on classic commands
      if (c0 === 71 || c0 === 77) {
        addIssue('error', 'checksum', 'Checksummed G-code (*nn) is not supported.', line);
        editable = false;
        continue;
      }
    }
    const isClassic = (c0 === 71 || c0 === 77 || c0 === 84) && p + 1 < ce && src[p + 1] >= 48 && src[p + 1] <= 57;
    if (isClassic) {
      const code = readNum(src, p + 1, ce);
      let q = numEnd;
      // Extended-looking classic? (e.g. "M118 text") – params parsed loosely
      pmask = 0;
      if (c0 === 84) {
        // Tool change
        if (code !== 0) {
          addIssue('error', 'multitool', `Tool change T${code} found — multi-tool prints are not supported for editing.`, line);
          editable = false;
        }
        continue;
      }
      if (!(c0 === 77 && (code === 117 || code === 118))) {
        while (q < ce) {
          const ch = src[q] & ~32;
          if (ch >= 65 && ch <= 90) {
            const v = readNum(src, q + 1, ce);
            if (!Number.isNaN(v)) {
              pv[ch - 65] = v;
              pmask |= 1 << (ch - 65);
              q = numEnd;
              continue;
            }
          }
          q++;
        }
      }
      if (c0 === 71) handleG(code, line);
      else handleM(code, line);
      continue;
    }
    // Klipper extended command
    const text = decodeRange(src, p, ce);
    const sp = text.search(/\s/);
    const name = (sp < 0 ? text : text.slice(0, sp)).toUpperCase();
    handleExtended(name, sp < 0 ? '' : text.slice(sp + 1), line);
  }
  // A search still open at EOF settles at EOF
  if (searchGroup >= 0 || finalSearch) settleSearch(lineCount);
  if (lineCount >= lineStarts.length) {
    const g = new Uint32Array(lineStarts.length + 1);
    g.set(lineStarts);
    lineStarts = g;
  }
  lineStarts[lineCount] = n;
  lineStarts = lineStarts.slice(0, lineCount + 1);

  // ---------------------------------------------------------------- metadata
  const num = (k: string) => {
    const v = rawMeta.get(k);
    if (v === undefined) return undefined;
    const f = parseFloat(v);
    return Number.isFinite(f) ? f : undefined;
  };
  meta.printerModel = rawMeta.get('printer_model');
  meta.printerSettings = rawMeta.get('printer_settings_id');
  const pa = rawMeta.get('printable_area') ?? rawMeta.get('bed_shape');
  meta.printableArea = pa ? parsePolygon(pa) : undefined;
  meta.printableHeight = num('printable_height') ?? num('max_print_height');
  meta.layerCount = num('total layer number') ?? num('total_layer_count') ?? num('LAYER_COUNT');
  meta.layerHeight = num('layer_height');
  meta.firstLayerHeight = num('initial_layer_print_height') ?? num('first_layer_height');
  meta.nozzleDiameter = num('nozzle_diameter');
  meta.lineWidth = num('line_width') ?? num('extrusion_width');
  meta.printSequence = rawMeta.get('print_sequence') ?? rawMeta.get('complete_objects');
  meta.timelapseType = rawMeta.get('timelapse_type');
  meta.timeLapseGcode = rawMeta.get('time_lapse_gcode');
  meta.flavor = rawMeta.get('gcode_flavor');
  const spiral = rawMeta.get('spiral_mode') ?? rawMeta.get('spiral_vase');
  meta.spiralMode = spiral !== undefined ? spiral.trim() === '1' || spiral.trim() === 'true' : undefined;
  const pt = rawMeta.get('enable_prime_tower') ?? rawMeta.get('wipe_tower');
  meta.primeTower = pt !== undefined ? pt.trim() === '1' || pt.trim() === 'true' : undefined;
  meta.estimatedTime = rawMeta.get('estimated printing time (normal mode)') ?? rawMeta.get('estimated printing time');
  meta.estimatedSeconds = meta.estimatedTime ? parseDuration(meta.estimatedTime) : num('TIME');
  meta.filamentMm = num('filament used [mm]');
  meta.filamentG = num('total filament used [g]') ?? num('filament used [g]');
  meta.filamentType = rawMeta.get('filament_type');
  const rel = rawMeta.get('use_relative_e_distances');
  meta.relativeE = rel !== undefined ? rel.trim() === '1' : undefined;
  const fwr = rawMeta.get('use_firmware_retraction');
  meta.firmwareRetraction = fwr !== undefined ? fwr.trim() === '1' : undefined;
  const ob = rawMeta.get('OBJECTS_BOUNDING');
  meta.objectsBounding = ob ? ob.split(',').map(Number) : undefined;
  if (!meta.generator) {
    const g = rawMeta.get('generated by');
    if (g) meta.generator = g;
  }

  // ---------------------------------------------------------------- layers
  const useGroups = markersSeen > 0 ? groups : implicitGroups;
  if (markersSeen === 0) {
    addIssue('warning', 'no-markers', 'No slicer layer markers found — layers are inferred from Z for viewing; automatic editing is disabled.');
    editable = false;
  }
  const kept: number[] = [];
  for (let k = 0; k < useGroups.length; k++) if (useGroups[k].deposits > 0) kept.push(k);
  const layers: LayerInfo[] = [];
  let runningMax = -Infinity;
  let prevZ = 0;
  for (let k = 0; k < kept.length; k++) {
    const gi = kept[k];
    const g = useGroups[gi];
    const next = k + 1 < kept.length ? useGroups[kept[k + 1]] : null;
    const z = g.z ?? g.firstDepositZ;
    const height = g.height ?? (layers.length ? z - prevZ : z);
    prevZ = z;
    runningMax = Math.max(runningMax, g.maxDepositZ);
    const nonPlanar = g.zChangeDeposits > 10 && g.zChangeDeposits > g.deposits * 0.02;
    let boundary: Boundary | null = null;
    let failReason: string | null = null;
    if (markersSeen > 0) {
      if (next) {
        const nextIdx = kept[k + 1];
        for (let q = gi + 1; q <= nextIdx; q++) {
          const cg = useGroups[q];
          if (cg.cand) {
            boundary = cg.cand;
            break;
          }
          if (cg.fail && !failReason) failReason = cg.fail;
        }
      } else {
        boundary = finalCand;
        if (!boundary) failReason = finalFail ?? 'No safe point after the final extrusion.';
      }
    }
    if (boundary) {
      boundary = { ...boundary, reasons: [...boundary.reasons] };
      boundary.byteOffset = boundary.line < lineCount ? lineStarts[boundary.line] : n;
      if (nonPlanar) boundary.reasons.push('Layer has non-planar extrusion.');
      if (boundary.state.mz < runningMax - 1e-3) boundary.reasons.push('Nozzle is below the printed height at this point.');
      boundary.ok = boundary.reasons.length === 0;
    } else if (markersSeen > 0) {
      boundary = null;
    }
    layers.push({
      number: layers.length + 1,
      z,
      height,
      markerLine: g.markerLine,
      segStart: g.segStart,
      segEnd: next ? next.segStart : tp.count,
      retStart: g.retStart,
      retEnd: next ? next.retStart : rt.count,
      firstDepositLine: g.firstDepositLine,
      lastDepositLine: g.lastDepositLine,
      depositCount: g.deposits,
      maxZ: runningMax,
      nonPlanar,
      boundary,
    });
    if (!boundary && failReason) {
      // Keep the reason visible on a placeholder-free basis via issues (first few only)
      if (layers.length <= 3 || !issueOnce.has('boundary-fail')) addIssue('warning', 'boundary-fail', `Layer ${layers.length}: ${failReason}`, g.markerLine);
    }
    layers[layers.length - 1].failReason = failReason ?? undefined;
  }
  // segments of prelude belong to "layer 0"; that's [0, layers[0].segStart)

  // Fix the last layer's segEnd to stop at the final boundary's line (exclude shutdown moves)
  if (layers.length) {
    const last = layers[layers.length - 1];
    if (last.boundary) {
      let s = last.segStart;
      while (s < tp.count && tp.line[s] < last.boundary.line) s++;
      last.segEnd = s;
    }
  }

  // ---------------------------------------------------------------- checks
  if (meta.spiralMode) {
    addIssue('error', 'spiral', 'Spiral vase mode is enabled — the print has no layer boundaries to pause at.');
    editable = false;
  }
  if (meta.printSequence && /object|^1$/i.test(meta.printSequence) && !/layer/i.test(meta.printSequence)) {
    addIssue('error', 'sequential', `Print sequence "${meta.printSequence}" (one object at a time) is not supported for editing.`);
    editable = false;
  }
  for (let k = 1; k < layers.length; k++) {
    if (layers[k].z < layers[k - 1].z - 0.5) {
      addIssue('error', 'z-drop', `Layer ${k + 1} is ${(layers[k - 1].z - layers[k].z).toFixed(2)} mm lower than layer ${k} — sequential printing suspected.`, layers[k].markerLine);
      editable = false;
      break;
    }
  }
  if (layers.some((l) => l.nonPlanar)) {
    addIssue('warning', 'nonplanar', `${layers.filter((l) => l.nonPlanar).length} layer(s) extrude while Z changes (non-planar / vase) — those boundaries are not used.`);
  }
  if (meta.timelapseType && meta.timelapseType.trim() !== '0') {
    addIssue('error', 'native-timelapse-setting', `Slicer timelapse is enabled (timelapse_type = ${meta.timelapseType}). Reslice with the native timelapse off.`);
    editable = false;
  }
  if (meta.timeLapseGcode && meta.timeLapseGcode.trim() && meta.timelapseType && meta.timelapseType.trim() !== '0') {
    addIssue('warning', 'timelapse-gcode', 'The printer profile has custom timelapse G-code.');
  }
  if (meta.primeTower) addIssue('warning', 'prime-tower', 'A prime tower is enabled; it is part of the occupied footprint. Check it does not conflict with parking.');
  if (hasDhorix) {
    addIssue('error', 'dhorix-present', 'This file already contains DHORIX_TL markers. Import the original (unmodified) G-code instead.');
  }
  if (meta.flavor && !/klipper/i.test(meta.flavor)) {
    addIssue('warning', 'flavor', `G-code flavor is "${meta.flavor}". Parking blocks use Klipper commands (SAVE_GCODE_STATE / RESTORE_GCODE_STATE).`);
  }
  if (meta.layerCount !== undefined && layers.length && Math.round(meta.layerCount) !== layers.length) {
    addIssue('warning', 'layer-count', `Slicer reports ${meta.layerCount} layers, ${layers.length} printable layers were detected.`);
  }
  if (startupDeposits > 0) addIssue('info', 'startup', `${startupDeposits} extrusion move(s) before the first layer (startup purge) are not counted as layers.`);
  if (unknownInPrint.size) {
    const list = [...unknownInPrint.entries()].map(([k, v]) => `${k}×${v}`).join(', ');
    addIssue('warning', 'unknown-summary', `Unknown commands inside the print: ${list}.`);
  }
  for (const r of endOffsets) r.valid = endOffsetValid(src, r.offset);
  if (endOffsets.length && endOffsets.some((r) => !r.valid)) {
    addIssue('warning', 'end-offset', 'Some EXCLUDE_OBJECT_ID END_OFFSET values do not point at EXCLUDE_OBJECT_END; they are left unchanged.');
  }
  if (!layers.length) addIssue('error', 'no-layers', 'No printed layers were found.');

  headerLine = executableBlockLine >= 0 && (firstExecLine < 0 || executableBlockLine < firstExecLine) ? executableBlockLine : Math.max(0, firstExecLine);

  opts.onProgress?.(1);
  const t1 = typeof performance !== 'undefined' ? performance.now() : Date.now();
  return {
    meta,
    layers,
    toolpath: tp.finish(),
    retracts: rt.finish(),
    featureNames,
    lineCount,
    lineStarts,
    lineEnding: crlf > lf ? 'CRLF' : 'LF',
    issues,
    editable: editable && layers.length > 0 && !hasDhorix,
    hasDhorix,
    headerLine,
    firstExecLine,
    bbox: Number.isFinite(bmin[0]) ? { min: [...bmin], max: [...bmax] } : null,
    endOffsets,
    stats: { commands, arcs, invalidArcs, unknown, startupDeposits, parseMs: t1 - t0 },
    estimateSeconds: estimate,
  };
}

/**
 * Creality's `; EXCLUDE_OBJECT_ID … END_OFFSET=n` points at the end (the line
 * feed) of that object's last `EXCLUDE_OBJECT_END` line.
 */
export function endOffsetValid(src: Uint8Array, o: number): boolean {
  if (o <= 0 || o > src.length) return false;
  let s = o;
  while (s > 0 && src[s - 1] !== 10) s--;
  const target = 'EXCLUDE_OBJECT_END';
  if (o - s < target.length) return false;
  for (let k = 0; k < target.length; k++) if (src[s + k] !== target.charCodeAt(k)) return false;
  return o === src.length || src[o] === 10 || src[o] === 13;
}

/** Text of one source line (without line ending). */
export function lineText(src: Uint8Array, lineStarts: Uint32Array, line: number): string {
  if (line < 0 || line + 1 >= lineStarts.length) return '';
  let e = lineStarts[line + 1];
  const s = lineStarts[line];
  if (e > s && src[e - 1] === 10) e--;
  if (e > s && src[e - 1] === 13) e--;
  return decodeRange(src, s, Math.min(e, s + 2000));
}

export const FEATURE_COLORS: Record<string, string> = {
  'Outer wall': '#f0a040',
  'Inner wall': '#e8d25a',
  Perimeter: '#e8d25a',
  'External perimeter': '#f0a040',
  'Overhang wall': '#3d6cf0',
  'Overhang perimeter': '#3d6cf0',
  'Sparse infill': '#b03a48',
  'Internal infill': '#b03a48',
  'Internal solid infill': '#a050c8',
  'Solid infill': '#a050c8',
  'Top surface': '#f05050',
  'Top solid infill': '#f05050',
  'Bottom surface': '#7a68d8',
  Bridge: '#4fa8c8',
  'Bridge infill': '#4fa8c8',
  'Internal Bridge': '#5fb8b8',
  'Gap infill': '#ffffff',
  'Gap fill': '#ffffff',
  Skirt: '#30b090',
  Brim: '#30b090',
  'Skirt/Brim': '#30b090',
  Support: '#7fd962',
  'Support material': '#7fd962',
  'Support interface': '#3fa040',
  'Support material interface': '#3fa040',
  'Support transition': '#5f9f50',
  'Prime tower': '#c0c0c0',
  'Wipe tower': '#c0c0c0',
  Custom: '#8090a0',
  Ironing: '#ff9cce',
};

export function featureColor(name: string, i: number): string {
  if (FEATURE_COLORS[name]) return FEATURE_COLORS[name];
  const palette = ['#3d9cf0', '#e0a050', '#7fd962', '#f07178', '#c792ea', '#4fd1c5', '#f0b429', '#ff9cce'];
  return palette[i % palette.length];
}

export { KIND_DEPOSIT, KIND_TRAVEL, KIND_ZMOVE, KIND_WIPE, KIND_INJECTED };
