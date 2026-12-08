/**
 * Output validation (spec FR-09): reparse the generated file, prove the
 * original bytes and toolpaths are intact, read the contract strictly and
 * simulate every parking block with Klipper state semantics.
 */
import { readContract, type TlCapture } from './contract.ts';
import { endOffsetValid, lineText, parseGcode } from './parser.ts';
import type { PlanSettings } from './planner.ts';
import type { PrinterProfile } from './profiles.ts';
import { KIND_INJECTED, type MotionState, type ParseResult } from './types.ts';

export type PathKind = 'lift' | 'park' | 'return' | 'lower';

export interface BlockPath {
  id: string;
  layer: number;
  /** Polyline segments in machine coordinates. */
  segments: { kind: PathKind; from: [number, number, number]; to: [number, number, number] }[];
  dwell: [number, number, number] | null;
  ok: boolean;
  issues: string[];
  /** Approximate time spent in the block (s). */
  seconds: number;
}

export interface ValidationReport {
  ok: boolean;
  errors: string[];
  warnings: string[];
  blocks: BlockPath[];
  captures: TlCapture[];
  checks: { name: string; ok: boolean; detail: string }[];
  reparseMs: number;
}

interface SimState {
  pos: [number, number, number, number];
  base: [number, number, number, number];
  absCoord: boolean;
  absExtrude: boolean;
  feed: number;
  speedFactor: number;
  extrudeFactor: number;
}

function simFrom(st: MotionState): SimState {
  return {
    pos: [st.mx, st.my, st.mz, st.me],
    base: [st.mx - st.x, st.my - st.y, st.mz - st.z, st.me - st.e],
    absCoord: st.absCoord,
    absExtrude: st.absExtrude,
    feed: st.feed,
    speedFactor: st.speedFactor,
    extrudeFactor: st.extrudeFactor,
  };
}

const near = (a: number, b: number, tol = 1e-6) => Math.abs(a - b) <= tol;

/** Simulate one block's executable lines. */
function simulateBlock(
  lines: string[],
  entry: MotionState,
  capture: TlCapture | null,
  captureIndex: number,
  planId: string,
  s: PlanSettings,
  profile: PrinterProfile,
  trigger: 'position' | 'event_position',
  id: string,
  layer: number
): BlockPath {
  const issues: string[] = [];
  const st = simFrom(entry);
  const saved = new Map<string, SimState>();
  const segments: BlockPath['segments'] = [];
  let dwell: [number, number, number] | null = null;
  let seconds = 0;
  let phase: 'out' | 'back' = 'out';
  const liftedMin = entry.mz + s.lift - 1e-6;
  const t = profile.travel;
  const clone = (x: SimState): SimState => ({ ...x, pos: [...x.pos], base: [...x.base] });

  const moveTo = (nx: number, ny: number, nz: number, ne: number, speed: number) => {
    const [x, y, z] = st.pos;
    const xy = !near(nx, x) || !near(ny, y);
    const zm = !near(nz, z);
    if (xy || zm) {
      const kind: PathKind = xy ? (phase === 'out' ? 'park' : 'return') : nz > z ? 'lift' : 'lower';
      if (xy && (z < liftedMin || nz < liftedMin)) issues.push(`XY move at Z ${Math.min(z, nz).toFixed(3)} below the lifted height ${(liftedMin + 1e-6).toFixed(3)}.`);
      if (xy && zm) issues.push('A move changes XY and Z at the same time.');
      for (const p of [nx, ny, nz]) if (!Number.isFinite(p)) issues.push('Non-finite coordinate.');
      if (nx < t.xMin - 1e-6 || nx > t.xMax + 1e-6 || ny < t.yMin - 1e-6 || ny > t.yMax + 1e-6 || nz > t.zMax + 1e-6 || nz < t.zMin - 1e-6) {
        issues.push(`Position (${nx.toFixed(3)}, ${ny.toFixed(3)}, ${nz.toFixed(3)}) is outside the travel limits.`);
      }
      for (const zone of profile.excluded) {
        if (nx >= zone.x && nx <= zone.x + zone.w && ny >= zone.y && ny <= zone.y + zone.h) issues.push(`Parked inside excluded zone "${zone.name}".`);
      }
      segments.push({ kind, from: [x, y, z], to: [nx, ny, nz] });
      if (speed > 0) seconds += Math.hypot(nx - x, ny - y, nz - z) / speed;
    }
    st.pos = [nx, ny, nz, ne];
  };

  let captureSeen = false;
  const execBeforeCapture: string[] = [];
  const execAfterCapture: string[] = [];
  for (const raw of lines) {
    const line = raw.replace(/;.*$/, '').trim();
    if (raw.trimStart().startsWith('; DHORIX_TL_CAPTURE')) {
      captureSeen = true;
      dwell = [st.pos[0], st.pos[1], st.pos[2]];
      phase = 'back';
      if (capture) {
        if (!near(capture.x, st.pos[0], 0.0015) || !near(capture.y, st.pos[1], 0.0015) || !near(capture.z, st.pos[2], 0.0015)) {
          issues.push(`Capture XYZ (${capture.x}, ${capture.y}, ${capture.z}) does not match the simulated parked position (${st.pos[0].toFixed(3)}, ${st.pos[1].toFixed(3)}, ${st.pos[2].toFixed(3)}).`);
        }
      }
      continue;
    }
    if (!line) continue;
    (captureSeen ? execAfterCapture : execBeforeCapture).push(line);
    const words = line.split(/\s+/);
    const cmd = words[0].toUpperCase();
    const num = (k: string): number | undefined => {
      const w = words.find((x) => x.toUpperCase().startsWith(k) && !x.includes('='));
      if (!w) return undefined;
      const v = Number(w.slice(k.length));
      return Number.isFinite(v) ? v : undefined;
    };
    const kv = (k: string): string | undefined => {
      const w = words.find((x) => x.toUpperCase().startsWith(k + '='));
      return w ? w.slice(k.length + 1) : undefined;
    };
    switch (cmd) {
      case 'M400':
        break;
      case 'G4': {
        const p = num('P');
        if (p === undefined) issues.push('G4 without P.');
        else seconds += p / 1000;
        break;
      }
      case 'G90':
        st.absCoord = true;
        break;
      case 'G91':
        st.absCoord = false;
        break;
      case 'M82':
        st.absExtrude = true;
        break;
      case 'M83':
        st.absExtrude = false;
        break;
      case 'G0':
      case 'G1': {
        const f = num('F');
        if (f !== undefined && f > 0) st.feed = f;
        const axes = ['X', 'Y', 'Z'];
        const target = [st.pos[0], st.pos[1], st.pos[2]];
        for (let i = 0; i < 3; i++) {
          const v = num(axes[i]);
          if (v !== undefined) target[i] = st.absCoord ? v + st.base[i] : st.pos[i] + v;
        }
        let ne = st.pos[3];
        const e = num('E');
        if (e !== undefined) {
          const ev = e * st.extrudeFactor;
          ne = !st.absCoord || !st.absExtrude ? st.pos[3] + ev : ev + st.base[3];
        }
        moveTo(target[0], target[1], target[2], ne, (st.feed / 60) * st.speedFactor);
        break;
      }
      case 'SAVE_GCODE_STATE': {
        const name = (kv('NAME') ?? 'default').toLowerCase();
        saved.set(name, clone(st));
        break;
      }
      case 'RESTORE_GCODE_STATE': {
        const name = (kv('NAME') ?? 'default').toLowerCase();
        const sv = saved.get(name);
        if (!sv) {
          issues.push(`RESTORE_GCODE_STATE ${name} without SAVE.`);
          break;
        }
        st.absCoord = sv.absCoord;
        st.absExtrude = sv.absExtrude;
        st.base = [...sv.base];
        st.feed = sv.feed;
        st.speedFactor = sv.speedFactor;
        st.extrudeFactor = sv.extrudeFactor;
        st.base[3] += st.pos[3] - sv.pos[3];
        if (Number(kv('MOVE') ?? 0) !== 0) {
          const sp = Number(kv('MOVE_SPEED'));
          moveTo(sv.pos[0], sv.pos[1], sv.pos[2], st.pos[3], Number.isFinite(sp) && sp > 0 ? sp : st.feed / 60);
        }
        break;
      }
      case 'M118':
        if (!captureSeen) issues.push('M118 event before the capture marker.');
        break;
      default:
        issues.push(`Unsupported command in parking block: ${cmd}.`);
    }
  }

  // capture placement: arrival and settling barriers, then event, then dwell
  if (!captureSeen) issues.push('Block has no capture marker.');
  else {
    const tail = execBeforeCapture.slice(-3).map((x) => x.toUpperCase());
    if (tail.length < 3 || tail[0] !== 'M400' || !/^G4 P\d+$/.test(tail[1]) || tail[2] !== 'M400') {
      issues.push('Capture marker must follow M400, G4 P<settle>, M400.');
    } else if (capture && Number(tail[1].slice(4)) !== capture.settle_ms) {
      issues.push(`Settle dwell ${tail[1].slice(4)} ms does not match settle_ms ${capture.settle_ms}.`);
    }
    let k = 0;
    if (trigger === 'event_position') {
      const ev = `M118 DHORIX_TL_EVENT ${planId} ${id}`;
      if (execAfterCapture[0] !== ev) issues.push(`Expected "${ev}" right after the capture marker.`);
      else k = 1;
    } else if (execAfterCapture.some((x) => x.toUpperCase().startsWith('M118'))) {
      issues.push('trigger=position but the block contains an M118 event.');
    }
    const hold = execAfterCapture[k];
    if (!hold || !/^G4 P\d+$/i.test(hold)) issues.push('Stationary dwell (G4 P<hold>) must follow the capture marker / event.');
    else if (capture && Number(hold.slice(4)) !== capture.hold_ms) issues.push(`Hold dwell ${hold.slice(4)} ms does not match hold_ms ${capture.hold_ms}.`);
  }
  if (capture && capture.layer !== layer) issues.push(`Capture layer ${capture.layer} does not match the boundary layer ${layer}.`);

  // state equivalence at block exit
  const g = (i: number) => st.pos[i] - st.base[i];
  const exitChecks: [string, boolean][] = [
    ['machine X', near(st.pos[0], entry.mx)],
    ['machine Y', near(st.pos[1], entry.my)],
    ['machine Z', near(st.pos[2], entry.mz)],
    ['G-code X', near(g(0), entry.x)],
    ['G-code Y', near(g(1), entry.y)],
    ['G-code Z', near(g(2), entry.z)],
    ['G-code E', near(g(3), entry.e)],
    ['physical E', near(st.pos[3], entry.me)],
    ['G90/G91', st.absCoord === entry.absCoord],
    ['M82/M83', st.absExtrude === entry.absExtrude],
    ['feed rate', near(st.feed, entry.feed)],
    ['M220', near(st.speedFactor, entry.speedFactor)],
    ['M221', near(st.extrudeFactor, entry.extrudeFactor)],
  ];
  const bad = exitChecks.filter(([, ok]) => !ok).map(([n]) => n);
  if (bad.length) issues.push(`State after the block differs from before it: ${bad.join(', ')}.`);
  if (!segments.some((x) => x.kind === 'return')) issues.push('Block has no return movement.');
  void captureIndex;
  return { id, layer, segments, dwell, ok: issues.length === 0, issues, seconds };
}

export interface ValidateInput {
  original: Uint8Array;
  originalParse: ParseResult;
  output: Uint8Array;
  profile: PrinterProfile;
  settings: PlanSettings;
  planId: string;
  expectedLayers: number[];
  park: { x: number; y: number };
  fixEndOffsets: boolean;
}

export function validateOutput(input: ValidateInput): ValidationReport {
  const t0 = typeof performance !== 'undefined' ? performance.now() : Date.now();
  const { original, originalParse: op, output, profile, settings: s } = input;
  const errors: string[] = [];
  const warnings: string[] = [];
  const checks: ValidationReport['checks'] = [];
  const check = (name: string, ok: boolean, detail: string) => {
    checks.push({ name, ok, detail });
    if (!ok) errors.push(`${name}: ${detail}`);
  };

  // 1. reparse
  let rp: ParseResult;
  try {
    rp = parseGcode(output);
  } catch (e) {
    return { ok: false, errors: [`Output does not parse: ${(e as Error).message}`], warnings, blocks: [], captures: [], checks, reparseMs: 0 };
  }
  const rpErrors = rp.issues.filter((i) => i.severity === 'error' && i.code !== 'dhorix-present');
  check('Reparse', rpErrors.length === 0, rpErrors.length ? rpErrors.map((i) => i.message).join(' ') : 'Output parses without errors.');
  check('Layer count', rp.layers.length === op.layers.length, `${rp.layers.length} layers after editing, ${op.layers.length} in the original.`);
  let zMismatch = 0;
  for (let k = 0; k < Math.min(rp.layers.length, op.layers.length); k++) if (!near(rp.layers[k].z, op.layers[k].z, 1e-6)) zMismatch++;
  check('Layer heights', zMismatch === 0, zMismatch ? `${zMismatch} layer Z values changed.` : 'All nominal layer Z values unchanged.');

  // 2. original toolpaths intact (non-injected segments identical, in order)
  {
    const a = op.toolpath;
    const b = rp.toolpath;
    let j = 0;
    let diff = -1;
    let injected = 0;
    for (let k = 0; k < b.count; k++) {
      if (b.kind[k] === KIND_INJECTED) {
        injected++;
        continue;
      }
      if (j >= a.count) {
        diff = k;
        break;
      }
      let same = b.kind[k] === a.kind[j] && b.feed[k] === a.feed[j];
      for (let q = 0; same && q < 6; q++) same = b.pos[k * 6 + q] === a.pos[j * 6 + q];
      if (!same) {
        diff = k;
        break;
      }
      j++;
    }
    const ok = diff < 0 && j === a.count;
    check('Original toolpaths', ok, ok ? `${a.count.toLocaleString()} original moves identical; ${injected} parking moves added.` : `Original move ${j + 1} differs after editing.`);
  }

  // 3. contract
  const getLine = (i: number) => lineText(output, rp.lineStarts, i);
  const contract = readContract(rp.lineCount, getLine, rp.firstExecLine);
  check('Contract markers', contract.errors.length === 0, contract.errors.length ? contract.errors.slice(0, 6).join(' ') : 'Header, BEGIN / CAPTURE / END markers are well-formed.');
  if (contract.header) {
    check('Header', contract.header.plan_id === input.planId && contract.header.profile_id === profile.id && contract.header.profile_rev === profile.rev && contract.header.total_layers === op.layers.length && contract.header.fps === s.fps && contract.header.trigger === s.trigger, `plan ${contract.header.plan_id}, profile ${contract.header.profile_id} rev ${contract.header.profile_rev}, ${contract.header.capture_count}/${contract.header.total_layers} layers, ${contract.header.fps} fps, ${contract.header.trigger}.`);
  }
  const gotLayers = contract.blocks.map((b) => b.capture?.layer ?? -1);
  const sameLayers = gotLayers.length === input.expectedLayers.length && gotLayers.every((l, i) => l === input.expectedLayers[i]);
  check('Capture count', sameLayers, sameLayers ? `${gotLayers.length} captures at the planned layers.` : `Planned ${input.expectedLayers.length} captures, found ${gotLayers.length}.`);

  // 4. byte-level: removing the inserted lines gives back the original
  const removed = new Uint8Array(rp.lineCount);
  if (contract.headerLine >= 0) removed[contract.headerLine] = 1;
  for (const b of contract.blocks) for (let i = b.beginLine; i <= b.endLine; i++) removed[i] = 1;
  const blockOrigLine = new Map<string, number>();
  {
    let kept = 0;
    let bi = 0;
    for (let i = 0; i < rp.lineCount; i++) {
      if (bi < contract.blocks.length && contract.blocks[bi].beginLine === i) {
        blockOrigLine.set(contract.blocks[bi].id, kept);
        bi++;
      }
      if (!removed[i]) kept++;
    }
    const endOffsetLines = new Map(op.endOffsets.map((r) => [r.line, r]));
    let ol = 0;
    let firstDiff = -1;
    for (let i = 0; i < rp.lineCount && firstDiff < 0; i++) {
      if (removed[i]) continue;
      const os = op.lineStarts[ol];
      const oe = op.lineStarts[ol + 1];
      const ns = rp.lineStarts[i];
      const ne = rp.lineStarts[i + 1];
      let same = oe - os === ne - ns;
      for (let k = 0; same && k < oe - os; k++) same = original[os + k] === output[ns + k];
      if (!same) {
        const ref = endOffsetLines.get(ol);
        if (ref && input.fixEndOffsets) {
          const a = lineText(original, op.lineStarts, ol).replace(/END_OFFSET=\d+/, '');
          const b = getLine(i).replace(/END_OFFSET=\d+/, '');
          same = a === b;
        }
      }
      if (!same) firstDiff = ol;
      ol++;
    }
    const ok = firstDiff < 0 && ol === op.lineCount;
    check('Original bytes', ok, ok ? 'Removing the inserted lines restores the original file exactly (apart from END_OFFSET values).' : `Original line ${firstDiff + 1} was changed.`);
  }
  // END_OFFSET targets in the output
  if (input.fixEndOffsets && op.endOffsets.some((r) => r.valid)) {
    let bad = 0;
    for (let i = 0; i < rp.endOffsets.length; i++) {
      const ref = rp.endOffsets[i];
      if (op.endOffsets[i]?.valid && !endOffsetValid(output, ref.offset)) bad++;
    }
    check('EXCLUDE_OBJECT END_OFFSET', bad === 0, bad ? `${bad} END_OFFSET value(s) do not point at EXCLUDE_OBJECT_END.` : `${rp.endOffsets.length} END_OFFSET values updated and verified.`);
  }

  // 5. per-block placement and simulation
  const blocks: BlockPath[] = [];
  const captures: TlCapture[] = [];
  let placementBad = 0;
  for (let bi = 0; bi < contract.blocks.length; bi++) {
    const b = contract.blocks[bi];
    const layerNo = b.capture?.layer ?? -1;
    const layer = op.layers[layerNo - 1];
    const lines: string[] = [];
    for (let i = b.beginLine + 1; i < b.endLine; i++) lines.push(getLine(i));
    if (!layer || !layer.boundary) {
      placementBad++;
      blocks.push({ id: b.id, layer: layerNo, segments: [], dwell: null, ok: false, issues: ['Capture layer has no boundary.'], seconds: 0 });
      continue;
    }
    if (blockOrigLine.get(b.id) !== layer.boundary.line) placementBad++;
    const sim = simulateBlock(lines, layer.boundary.state, b.capture, bi, input.planId, s, profile, s.trigger, b.id, layerNo);
    if (b.capture) {
      captures.push(b.capture);
      if (!near(b.capture.layer_z, Math.round(layer.z * 1000) / 1000, 1e-9)) sim.issues.push(`layer_z ${b.capture.layer_z} does not match layer ${layerNo} Z ${layer.z}.`);
      if (!near(b.capture.x, input.park.x, 0.0015) || !near(b.capture.y, input.park.y, 0.0015)) sim.issues.push('Capture X/Y differs from the selected parking point.');
      if (sim.issues.length) sim.ok = false;
    }
    if (sim.dwell && sim.dwell[2] < layer.maxZ + Math.min(s.lift, 0.2) - 1e-6) {
      sim.issues.push('Parked Z is not above the printed height.');
      sim.ok = false;
    }
    blocks.push(sim);
  }
  check('Marker placement', placementBad === 0, placementBad ? `${placementBad} block(s) are not at their layer boundary.` : 'Every block sits at its validated completed-layer boundary, outside EXCLUDE_OBJECT regions.');
  const badBlocks = blocks.filter((b) => !b.ok);
  check(
    'Block simulation',
    badBlocks.length === 0,
    badBlocks.length
      ? `${badBlocks.length} block(s) failed: ` + badBlocks.slice(0, 3).map((b) => `${b.id}: ${b.issues[0]}`).join(' | ')
      : `${blocks.length} blocks: lift → park → settle → capture → hold → return → lower; state restored exactly.`
  );
  // commands supported by the profile
  const cmdOk = profile.commands.saveRestoreState && profile.commands.m400 && profile.commands.g4 && (s.trigger === 'position' || profile.commands.m118);
  check('Firmware commands', cmdOk, cmdOk ? 'SAVE/RESTORE_GCODE_STATE, M400, G4' + (s.trigger === 'event_position' ? ', M118' : '') + ' marked as supported in the profile.' : 'The profile does not confirm support for every command used.');

  if (!profile.verified) warnings.push('The printer profile is not marked as verified against the real machine.');
  const t1 = typeof performance !== 'undefined' ? performance.now() : Date.now();
  return { ok: errors.length === 0, errors, warnings, blocks, captures, checks, reparseMs: t1 - t0 };
}
