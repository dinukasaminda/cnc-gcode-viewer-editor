/// <reference lib="webworker" />
/**
 * G-code timelapse worker: parsing, parking search, generation and
 * validation run here so the UI stays responsive. Stateful per loaded file;
 * cancel by terminating the worker.
 */
import { parseGcode } from '../core/timelapse/parser.ts';
import { buildOccupancy, checkParkPoint, checkRoute, occupancyImage, searchParking, type OccupancyGrid, type ParkCandidate, type ParkPointCheck, type RouteCheck } from '../core/timelapse/parking.ts';
import type { PlanSettings } from '../core/timelapse/planner.ts';
import type { PrinterProfile } from '../core/timelapse/profiles.ts';
import { generate, outputFileName } from '../core/timelapse/generator.ts';
import { validateOutput, type ValidationReport } from '../core/timelapse/validation.ts';
import type { ParseResult } from '../core/timelapse/types.ts';

export type TlRequest =
  | { type: 'load'; id: number; buffer: ArrayBuffer; name: string }
  | { type: 'park'; id: number; profile: PrinterProfile; settings: PlanSettings }
  | { type: 'generate'; id: number; profile: PrinterProfile; settings: PlanSettings; park: { x: number; y: number }; layers: number[]; planId: string };

export interface ParkResponse {
  type: 'park';
  id: number;
  image: { w: number; h: number; x0: number; y0: number; res: number; rgba: Uint8ClampedArray };
  candidates: ParkCandidate[];
  feasibleCount: number;
  testedCount: number;
  point: ParkPointCheck | null;
  routes: RouteCheck[];
  ms: number;
}

export interface GenerateResponse {
  type: 'generated';
  id: number;
  bytes: Uint8Array;
  sha256: string;
  fileName: string;
  headerText: string;
  previewBlock: string;
  endOffsetChanges: { line: number; from: number; to: number }[];
  insertedBytes: number;
  report: ValidationReport;
  ms: number;
}

export type TlResponse =
  | { type: 'progress'; id: number; stage: string; fraction: number }
  | { type: 'loaded'; id: number; result: ParseResult; sha256: string; ms: number }
  | ParkResponse
  | GenerateResponse
  | { type: 'error'; id: number; message: string };

const ctx = self as unknown as DedicatedWorkerGlobalScope;

let src: Uint8Array | null = null;
let parsed: ParseResult | null = null;
let fileName = 'print.gcode';
let sourceSha = '';
let grid: { key: string; g: OccupancyGrid } | null = null;

async function sha256Hex(bytes: Uint8Array): Promise<string> {
  const h = await crypto.subtle.digest('SHA-256', bytes as unknown as ArrayBuffer);
  return Array.from(new Uint8Array(h), (b) => b.toString(16).padStart(2, '0')).join('');
}

const now = () => performance.now();

ctx.onmessage = async (ev: MessageEvent<TlRequest>) => {
  const req = ev.data;
  try {
    if (req.type === 'load') {
      const t0 = now();
      src = new Uint8Array(req.buffer);
      fileName = req.name;
      grid = null;
      ctx.postMessage({ type: 'progress', id: req.id, stage: 'Hashing (SHA-256)', fraction: 0 } satisfies TlResponse);
      sourceSha = await sha256Hex(src);
      parsed = parseGcode(src, {
        onProgress: (f) => ctx.postMessage({ type: 'progress', id: req.id, stage: 'Parsing', fraction: f } satisfies TlResponse),
      });
      const r = parsed;
      // Send copies; the worker keeps its own arrays for parking / generation.
      const copy: ParseResult = {
        ...r,
        toolpath: { ...r.toolpath, pos: r.toolpath.pos.slice(), kind: r.toolpath.kind.slice(), feature: r.toolpath.feature.slice(), line: r.toolpath.line.slice(), feed: r.toolpath.feed.slice(), width: r.toolpath.width.slice() },
        retracts: { ...r.retracts, pos: r.retracts.pos.slice(), type: r.retracts.type.slice(), line: r.retracts.line.slice() },
        lineStarts: r.lineStarts.slice(),
      };
      const msg: TlResponse = { type: 'loaded', id: req.id, result: copy, sha256: sourceSha, ms: now() - t0 };
      ctx.postMessage(msg, [
        copy.toolpath.pos.buffer,
        copy.toolpath.kind.buffer,
        copy.toolpath.feature.buffer,
        copy.toolpath.line.buffer,
        copy.toolpath.feed.buffer,
        copy.toolpath.width.buffer,
        copy.retracts.pos.buffer,
        copy.retracts.type.buffer,
        copy.retracts.line.buffer,
        copy.lineStarts.buffer,
      ]);
      return;
    }
    if (!src || !parsed) throw new Error('No file loaded.');
    if (req.type === 'park') {
      const t0 = now();
      const { profile, settings: s } = req;
      const key = `${profile.id}:${profile.rev}:${JSON.stringify(profile.travel)}:${JSON.stringify(profile.printable)}`;
      if (!grid || grid.key !== key) grid = { key, g: buildOccupancy(parsed.toolpath, profile, 0.5) };
      const g = grid.g;
      const boundaryLayers = parsed.layers.filter((l) => l.boundary);
      let candidates: ParkCandidate[] = [];
      let feasibleCount = 0;
      let testedCount = 0;
      let x = s.manualX;
      let y = s.manualY;
      if (s.parkMode === 'auto') {
        const starts = boundaryLayers.map((l) => [l.boundary!.state.mx, l.boundary!.state.my] as [number, number]);
        const sr = searchParking(g, profile, s, starts);
        candidates = sr.candidates;
        feasibleCount = sr.feasibleCount;
        testedCount = sr.testedCount;
        if (sr.best) {
          x = sr.best.x;
          y = sr.best.y;
        } else {
          x = NaN;
          y = NaN;
        }
      }
      let point: ParkPointCheck | null = null;
      let routes: RouteCheck[] = [];
      if (Number.isFinite(x) && Number.isFinite(y)) {
        point = checkParkPoint(parsed.toolpath, profile, s, x, y);
        routes = boundaryLayers.map((l) => checkRoute(l, l.boundary!, x, y, profile, s));
      }
      const rgba = occupancyImage(g, profile, s);
      const msg: ParkResponse = {
        type: 'park',
        id: req.id,
        image: { w: g.w, h: g.h, x0: g.x0, y0: g.y0, res: g.res, rgba },
        candidates,
        feasibleCount,
        testedCount,
        point,
        routes,
        ms: now() - t0,
      };
      ctx.postMessage(msg, [rgba.buffer]);
      return;
    }
    if (req.type === 'generate') {
      const t0 = now();
      ctx.postMessage({ type: 'progress', id: req.id, stage: 'Generating', fraction: 0.1 } satisfies TlResponse);
      const out = generate({ src, parse: parsed, profile: req.profile, settings: req.settings, park: req.park, layers: req.layers, planId: req.planId, sourceSha256: sourceSha });
      ctx.postMessage({ type: 'progress', id: req.id, stage: 'Validating (reparse + simulation)', fraction: 0.4 } satisfies TlResponse);
      const report = validateOutput({
        original: src,
        originalParse: parsed,
        output: out.bytes,
        profile: req.profile,
        settings: req.settings,
        planId: req.planId,
        expectedLayers: req.layers,
        park: req.park,
        fixEndOffsets: req.settings.fixEndOffsets,
      });
      ctx.postMessage({ type: 'progress', id: req.id, stage: 'Hashing output', fraction: 0.9 } satisfies TlResponse);
      const sha256 = await sha256Hex(out.bytes);
      const msg: GenerateResponse = {
        type: 'generated',
        id: req.id,
        bytes: out.bytes,
        sha256,
        fileName: outputFileName(fileName),
        headerText: out.headerText,
        previewBlock: out.blocks[0]?.text ?? '',
        endOffsetChanges: out.endOffsetChanges,
        insertedBytes: out.insertedBytes,
        report,
        ms: now() - t0,
      };
      ctx.postMessage(msg, [out.bytes.buffer]);
    }
  } catch (e) {
    ctx.postMessage({ type: 'error', id: req.id, message: e instanceof Error ? e.message : String(e) } satisfies TlResponse);
  }
};
