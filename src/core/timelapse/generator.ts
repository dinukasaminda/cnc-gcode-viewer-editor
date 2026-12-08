/**
 * Parking-block generation (spec FR-08) for Klipper and output assembly.
 * The original bytes are kept; blocks are inserted at validated boundaries.
 */
import { captureId, captureLine, fmt, headerLine, type TlCapture, type TlHeader } from './contract.ts';
import type { PlanSettings } from './planner.ts';
import type { PrinterProfile } from './profiles.ts';
import type { Boundary, LayerInfo, ParseResult } from './types.ts';

export interface GenerateInput {
  src: Uint8Array;
  parse: ParseResult;
  profile: PrinterProfile;
  settings: PlanSettings;
  park: { x: number; y: number };
  /** Selected layer numbers (1-based, ascending). */
  layers: number[];
  planId: string;
  sourceSha256?: string;
}

export interface GeneratedBlock {
  id: string;
  layer: number;
  boundaryLine: number;
  text: string;
  capture: TlCapture;
}

export interface GenerateOutput {
  bytes: Uint8Array;
  header: TlHeader;
  headerText: string;
  blocks: GeneratedBlock[];
  endOffsetChanges: { line: number; from: number; to: number }[];
  insertedBytes: number;
}

export function blockLines(layer: LayerInfo, b: Boundary, park: { x: number; y: number }, s: PlanSettings, planId: string): { lines: string[]; capture: TlCapture } {
  const st = b.state;
  const id = captureId(layer.number);
  // machine → active G-code coordinates
  const gx = park.x - (st.mx - st.x);
  const gy = park.y - (st.my - st.y);
  const parkedZ = st.mz + s.lift;
  const capture: TlCapture = {
    id,
    layer: layer.number,
    layer_z: layer.z,
    x: park.x,
    y: park.y,
    z: parkedZ,
    settle_ms: Math.round(s.settleMs),
    hold_ms: Math.round(s.holdMs),
  };
  const retract = s.retract && st.retractDepth < s.retractLength * 0.5;
  const L: string[] = [];
  L.push(`; DHORIX_TL_BEGIN id=${id}`);
  L.push('M400');
  L.push('SAVE_GCODE_STATE NAME=DHORIX_TL_ORIGINAL');
  L.push('G91');
  if (retract) L.push(`G1 E-${fmt(s.retractLength, 4)} F${fmt(s.retractSpeed * 60, 0)}`);
  L.push(`G1 Z${fmt(s.lift)} F${fmt(s.zSpeed * 60, 0)}`);
  L.push('G90');
  L.push('SAVE_GCODE_STATE NAME=DHORIX_TL_LIFTED');
  L.push(`G1 X${fmt(gx)} Y${fmt(gy)} F${fmt(s.xySpeed * 60, 0)}`);
  L.push('M400');
  L.push(`G4 P${Math.round(s.settleMs)}`);
  L.push('M400');
  L.push(captureLine(capture));
  if (s.trigger === 'event_position') L.push(`M118 DHORIX_TL_EVENT ${planId} ${id}`);
  L.push(`G4 P${Math.round(s.holdMs)}`);
  L.push('M400');
  L.push(`RESTORE_GCODE_STATE NAME=DHORIX_TL_LIFTED MOVE=1 MOVE_SPEED=${fmt(s.xySpeed)}`);
  L.push(`RESTORE_GCODE_STATE NAME=DHORIX_TL_ORIGINAL MOVE=1 MOVE_SPEED=${fmt(s.zSpeed)}`);
  if (retract) {
    L.push('SAVE_GCODE_STATE NAME=DHORIX_TL_PRIME');
    L.push('G91');
    L.push(`G1 E${fmt(s.retractLength, 4)} F${fmt(s.retractSpeed * 60, 0)}`);
    L.push('RESTORE_GCODE_STATE NAME=DHORIX_TL_PRIME');
  }
  L.push('M400');
  L.push(`; DHORIX_TL_END id=${id}`);
  return { lines: L, capture };
}

const enc = new TextEncoder();

export function generate(input: GenerateInput): GenerateOutput {
  const { src, parse, profile, settings: s, park } = input;
  if (!parse.editable) throw new Error('This file cannot be edited automatically (see import issues).');
  if (!input.layers.length) throw new Error('No captures selected.');
  const eol = parse.lineEnding === 'CRLF' ? '\r\n' : '\n';
  const header: TlHeader = {
    v: 1,
    plan_id: input.planId,
    profile_id: profile.id,
    profile_rev: profile.rev,
    firmware: 'klipper',
    units: 'mm',
    coord: 'machine',
    total_layers: parse.layers.length,
    capture_count: input.layers.length,
    fps: s.fps,
    trigger: s.trigger,
    source_sha256: input.sourceSha256,
  };
  const headerText = headerLine(header);

  interface Edit {
    offset: number;
    remove: number;
    bytes: Uint8Array;
  }
  const edits: Edit[] = [];
  const headerOffset = parse.lineStarts[Math.min(parse.headerLine, parse.lineCount)];
  edits.push({ offset: headerOffset, remove: 0, bytes: enc.encode(headerText + eol) });

  const blocks: GeneratedBlock[] = [];
  let prev = 0;
  for (const n of input.layers) {
    if (n <= prev) throw new Error('Capture layers must strictly increase.');
    prev = n;
    const layer = parse.layers[n - 1];
    if (!layer || !layer.boundary || !layer.boundary.ok) throw new Error(`Layer ${n} has no valid insertion boundary.`);
    if (layer.boundary.state.objectOpen) throw new Error(`Layer ${n}: boundary is inside an EXCLUDE_OBJECT region.`);
    const { lines, capture } = blockLines(layer, layer.boundary, park, s, input.planId);
    const text = lines.join(eol) + eol;
    blocks.push({ id: capture.id, layer: n, boundaryLine: layer.boundary.line, text, capture });
    edits.push({ offset: layer.boundary.byteOffset, remove: 0, bytes: enc.encode(text) });
  }
  edits.sort((a, b) => a.offset - b.offset);
  for (let k = 1; k < edits.length; k++) if (edits[k].offset === edits[k - 1].offset) throw new Error('Two insertions at the same position.');

  // Creality END_OFFSET comments: shift by the bytes inserted before the target.
  const endOffsetChanges: { line: number; from: number; to: number }[] = [];
  if (s.fixEndOffsets) {
    const insertsBefore = (o: number) => edits.reduce((sum, e) => (e.offset <= o ? sum + e.bytes.length - e.remove : sum), 0);
    const lastInsert = edits[edits.length - 1].offset;
    for (const ref of parse.endOffsets) {
      if (!ref.valid) continue;
      const ls = parse.lineStarts[ref.line];
      if (ls < lastInsert || ls < ref.offset) continue; // only rewrite trailing metadata lines
      let le = parse.lineStarts[ref.line + 1];
      while (le > ls && (src[le - 1] === 10 || src[le - 1] === 13)) le--;
      const text = new TextDecoder().decode(src.subarray(ls, le));
      const to = ref.offset + insertsBefore(ref.offset);
      const replaced = text.replace(/END_OFFSET=\d+/, `END_OFFSET=${to}`);
      if (replaced === text) continue;
      endOffsetChanges.push({ line: ref.line, from: ref.offset, to });
      edits.push({ offset: ls, remove: le - ls, bytes: enc.encode(replaced) });
    }
    edits.sort((a, b) => a.offset - b.offset);
  }

  let total = src.length;
  for (const e of edits) total += e.bytes.length - e.remove;
  const out = new Uint8Array(total);
  let r = 0;
  let w = 0;
  for (const e of edits) {
    out.set(src.subarray(r, e.offset), w);
    w += e.offset - r;
    out.set(e.bytes, w);
    w += e.bytes.length;
    r = e.offset + e.remove;
  }
  out.set(src.subarray(r), w);
  const insertedBytes = total - src.length;
  return { bytes: out, header, headerText, blocks, endOffsetChanges, insertedBytes };
}

export function outputFileName(source: string): string {
  const base = source.replace(/\.(gcode|gco|g)$/i, '') || 'print';
  return `${base}-dhorix-timelapse.gcode`;
}
