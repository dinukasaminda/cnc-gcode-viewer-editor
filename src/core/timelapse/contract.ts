/**
 * Dhorix TL v1 — shared file contract (spec §5). Writer and strict reader.
 * Comments are offline metadata; they are parsed, validated and never executed.
 */

export const SUPPORTED_FPS = [24, 25, 30, 50, 60];
export const ID_RE = /^[A-Za-z0-9_-]{1,64}$/;

export interface TlHeader {
  v: 1;
  plan_id: string;
  profile_id: string;
  profile_rev: number;
  firmware: 'klipper';
  units: 'mm';
  coord: 'machine';
  total_layers: number;
  capture_count: number;
  fps: number;
  trigger: 'position' | 'event_position';
  source_sha256?: string;
}

export interface TlCapture {
  id: string;
  layer: number;
  layer_z: number;
  x: number;
  y: number;
  z: number;
  settle_ms: number;
  hold_ms: number;
}

export const HEADER_PREFIX = '; DHORIX_TL_HEADER ';
export const BEGIN_PREFIX = '; DHORIX_TL_BEGIN id=';
export const CAPTURE_PREFIX = '; DHORIX_TL_CAPTURE ';
export const END_PREFIX = '; DHORIX_TL_END id=';

/** Round to 3 decimals and normalise -0. */
export function r3(v: number): number {
  const r = Math.round(v * 1000) / 1000;
  return Object.is(r, -0) ? 0 : r;
}

/** Number as G-code / JSON text (max 3 decimals, no trailing zeros). */
export function fmt(v: number, dec = 3): string {
  const k = Math.pow(10, dec);
  let r = Math.round(v * k) / k;
  if (Object.is(r, -0)) r = 0;
  return String(r);
}

export function newPlanId(): string {
  const b = new Uint8Array(6);
  crypto.getRandomValues(b);
  return 'p-' + Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');
}

export function captureId(layer: number): string {
  return 'c' + String(layer).padStart(6, '0');
}

export function headerLine(h: TlHeader): string {
  const o: Record<string, unknown> = {
    v: 1,
    plan_id: h.plan_id,
    profile_id: h.profile_id,
    profile_rev: h.profile_rev,
    firmware: h.firmware,
    units: h.units,
    coord: h.coord,
    total_layers: h.total_layers,
    capture_count: h.capture_count,
    fps: h.fps,
    trigger: h.trigger,
  };
  if (h.source_sha256) o.source_sha256 = h.source_sha256;
  return HEADER_PREFIX + JSON.stringify(o);
}

export function captureLine(c: TlCapture): string {
  return (
    CAPTURE_PREFIX +
    JSON.stringify({
      id: c.id,
      layer: c.layer,
      layer_z: r3(c.layer_z),
      x: r3(c.x),
      y: r3(c.y),
      z: r3(c.z),
      settle_ms: Math.round(c.settle_ms),
      hold_ms: Math.round(c.hold_ms),
    })
  );
}

// ---------------------------------------------------------------- strict reading

/** Top-level keys of a flat JSON object, to detect duplicates JSON.parse would hide. */
function topLevelKeys(json: string): string[] | null {
  const keys: string[] = [];
  let depth = 0;
  let i = 0;
  let expectKey = false;
  while (i < json.length) {
    const c = json[i];
    if (c === '"') {
      let j = i + 1;
      let s = '';
      while (j < json.length && json[j] !== '"') {
        if (json[j] === '\\') {
          s += json[j + 1];
          j += 2;
          continue;
        }
        s += json[j];
        j++;
      }
      if (depth === 1 && expectKey) {
        keys.push(s);
        expectKey = false;
      }
      i = j + 1;
      continue;
    }
    if (c === '{' || c === '[') {
      depth++;
      if (c === '{' && depth === 1) expectKey = true;
    } else if (c === '}' || c === ']') depth--;
    else if (c === ',' && depth === 1) expectKey = true;
    i++;
  }
  return depth === 0 ? keys : null;
}

function strictJson(text: string): { value: Record<string, unknown> | null; error: string | null } {
  let v: unknown;
  try {
    v = JSON.parse(text);
  } catch (e) {
    return { value: null, error: `Invalid JSON: ${(e as Error).message}` };
  }
  if (!v || typeof v !== 'object' || Array.isArray(v)) return { value: null, error: 'JSON must be an object.' };
  const keys = topLevelKeys(text);
  if (!keys) return { value: null, error: 'Unbalanced JSON.' };
  const seen = new Set<string>();
  for (const k of keys) {
    if (seen.has(k)) return { value: null, error: `Duplicate key "${k}".` };
    seen.add(k);
  }
  return { value: v as Record<string, unknown>, error: null };
}

const isInt = (v: unknown): v is number => typeof v === 'number' && Number.isInteger(v);
const isFiniteNum = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);

export function parseHeader(json: string): { header: TlHeader | null; errors: string[] } {
  const { value: o, error } = strictJson(json);
  if (!o) return { header: null, errors: [error ?? 'Invalid header.'] };
  const errors: string[] = [];
  if (o.v !== 1) errors.push(`Unsupported contract version v=${JSON.stringify(o.v)} (only v=1).`);
  if (typeof o.plan_id !== 'string' || !/^[\x21-\x7e]{1,64}$/.test(o.plan_id)) errors.push('plan_id must be a printable ASCII token.');
  if (typeof o.profile_id !== 'string' || !o.profile_id) errors.push('profile_id must be a non-empty string.');
  if (!isInt(o.profile_rev) || o.profile_rev < 0) errors.push('profile_rev must be a non-negative integer.');
  if (o.firmware !== 'klipper') errors.push('firmware must be "klipper".');
  if (o.units !== 'mm') errors.push('units must be "mm".');
  if (o.coord !== 'machine') errors.push('coord must be "machine".');
  if (!isInt(o.total_layers) || o.total_layers < 1) errors.push('total_layers must be a positive integer.');
  if (!isInt(o.capture_count) || o.capture_count < 1) errors.push('capture_count must be a positive integer.');
  if (isInt(o.total_layers) && isInt(o.capture_count) && o.capture_count > o.total_layers) errors.push('capture_count exceeds total_layers.');
  if (!isInt(o.fps) || !SUPPORTED_FPS.includes(o.fps)) errors.push(`fps must be one of ${SUPPORTED_FPS.join(', ')}.`);
  if (o.trigger !== 'position' && o.trigger !== 'event_position') errors.push('trigger must be "position" or "event_position".');
  if (o.source_sha256 !== undefined && (typeof o.source_sha256 !== 'string' || !/^[0-9a-f]{64}$/.test(o.source_sha256))) errors.push('source_sha256 must be 64 lowercase hex characters.');
  return { header: errors.length ? null : (o as unknown as TlHeader), errors };
}

export function parseCapture(json: string): { capture: TlCapture | null; errors: string[] } {
  const { value: o, error } = strictJson(json);
  if (!o) return { capture: null, errors: [error ?? 'Invalid capture.'] };
  const errors: string[] = [];
  if (typeof o.id !== 'string' || !ID_RE.test(o.id)) errors.push('id must match [A-Za-z0-9_-]{1,64}.');
  if (!isInt(o.layer) || o.layer < 1) errors.push('layer must be a positive integer.');
  for (const k of ['layer_z', 'x', 'y', 'z'] as const) if (!isFiniteNum(o[k])) errors.push(`${k} must be a finite number.`);
  if (!isInt(o.settle_ms) || o.settle_ms < 0) errors.push('settle_ms must be a non-negative integer.');
  if (!isInt(o.hold_ms) || o.hold_ms < 1) errors.push('hold_ms must be a positive integer.');
  return { capture: errors.length ? null : (o as unknown as TlCapture), errors };
}

export interface ContractBlock {
  id: string;
  beginLine: number;
  captureLine: number;
  endLine: number;
  capture: TlCapture | null;
  /** Executable lines inside the block (0-based line numbers). */
  lines: number[];
}

export interface ContractReadResult {
  header: TlHeader | null;
  headerLine: number;
  blocks: ContractBlock[];
  errors: string[];
}

/**
 * Read all Dhorix TL markers from file lines. `getLine(i)` returns line text
 * without line ending. Structure errors are reported, nothing is executed.
 */
export function readContract(lineCount: number, getLine: (i: number) => string, firstExecLine: number): ContractReadResult {
  const errors: string[] = [];
  let header: TlHeader | null = null;
  let headerLine = -1;
  let headers = 0;
  const blocks: ContractBlock[] = [];
  let open: ContractBlock | null = null;
  const ids = new Set<string>();
  for (let i = 0; i < lineCount; i++) {
    const raw = getLine(i);
    const t = raw.trimStart();
    if (!t.startsWith(';')) {
      if (open && t.length) open.lines.push(i);
      continue;
    }
    const c = t.slice(1).trimStart();
    if (!c.startsWith('DHORIX_TL_')) continue;
    if (c.startsWith('DHORIX_TL_HEADER ')) {
      headers++;
      headerLine = i;
      const r = parseHeader(c.slice('DHORIX_TL_HEADER '.length));
      if (r.errors.length) errors.push(...r.errors.map((e) => `Header (line ${i + 1}): ${e}`));
      header = r.header;
      if (firstExecLine >= 0 && i > firstExecLine) errors.push(`Header is after the first executable command (line ${i + 1}).`);
      continue;
    }
    if (c.startsWith('DHORIX_TL_BEGIN ')) {
      const m = /^DHORIX_TL_BEGIN id=([A-Za-z0-9_-]{1,64})\s*$/.exec(c);
      if (!m) {
        errors.push(`Malformed BEGIN marker at line ${i + 1}.`);
        continue;
      }
      if (open) errors.push(`Nested BEGIN id=${m[1]} at line ${i + 1} (block ${open.id} not closed).`);
      if (ids.has(m[1])) errors.push(`Duplicate capture id ${m[1]} at line ${i + 1}.`);
      ids.add(m[1]);
      open = { id: m[1], beginLine: i, captureLine: -1, endLine: -1, capture: null, lines: [] };
      continue;
    }
    if (c.startsWith('DHORIX_TL_CAPTURE ')) {
      if (!open) {
        errors.push(`CAPTURE outside a block at line ${i + 1}.`);
        continue;
      }
      if (open.captureLine >= 0) errors.push(`Second CAPTURE in block ${open.id} at line ${i + 1}.`);
      const r = parseCapture(c.slice('DHORIX_TL_CAPTURE '.length));
      if (r.errors.length) errors.push(...r.errors.map((e) => `Capture (line ${i + 1}): ${e}`));
      open.captureLine = i;
      open.capture = r.capture;
      if (r.capture && r.capture.id !== open.id) errors.push(`Capture id ${r.capture.id} does not match BEGIN id ${open.id} (line ${i + 1}).`);
      continue;
    }
    if (c.startsWith('DHORIX_TL_END ')) {
      const m = /^DHORIX_TL_END id=([A-Za-z0-9_-]{1,64})\s*$/.exec(c);
      if (!m || !open) {
        errors.push(`Unexpected END marker at line ${i + 1}.`);
        continue;
      }
      if (m[1] !== open.id) errors.push(`END id=${m[1]} does not match BEGIN id=${open.id} (line ${i + 1}).`);
      if (open.captureLine < 0) errors.push(`Block ${open.id} has no CAPTURE marker.`);
      open.endLine = i;
      blocks.push(open);
      open = null;
      continue;
    }
    errors.push(`Unknown DHORIX_TL marker at line ${i + 1}.`);
  }
  if (open) errors.push(`Block ${open.id} is not closed.`);
  if (headers === 0) errors.push('No DHORIX_TL_HEADER found.');
  if (headers > 1) errors.push(`${headers} DHORIX_TL_HEADER lines found (exactly one required).`);
  // ordering
  let prevLayer = 0;
  for (const b of blocks) {
    if (!b.capture) continue;
    if (b.capture.layer <= prevLayer) errors.push(`Capture layers must strictly increase (layer ${b.capture.layer} after ${prevLayer}).`);
    prevLayer = b.capture.layer;
  }
  if (header) {
    if (header.capture_count !== blocks.length) errors.push(`Header capture_count ${header.capture_count} but ${blocks.length} blocks found.`);
    for (const b of blocks) if (b.capture && b.capture.layer > header.total_layers) errors.push(`Capture layer ${b.capture.layer} exceeds total_layers ${header.total_layers}.`);
    const xy = blocks.filter((b) => b.capture).map((b) => [b.capture!.x, b.capture!.y]);
    if (xy.some((p) => p[0] !== xy[0][0] || p[1] !== xy[0][1])) errors.push('v1 requires all captures to share the same X/Y.');
  }
  return { header, headerLine, blocks, errors };
}
