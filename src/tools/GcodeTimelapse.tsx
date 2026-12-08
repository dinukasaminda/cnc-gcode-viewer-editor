import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { NumberInput } from '../components/NumberInput';
import ProfilePanel from '../components/timelapse/ProfilePanel';
import { KIND_COLORS, ROUTE_COLORS } from '../components/timelapse/viewColors';
import TimelapseViewport, {
  type CameraPreset,
  type CompareMode,
  type PickResult,
  type RouteGeom,
  type ViewData,
} from '../components/timelapse/TimelapseViewport';
import { saveFile } from '../core/platform';
import { captureId, newPlanId } from '../core/timelapse/contract';
import { featureColor, lineText } from '../core/timelapse/parser';
import {
  DEFAULT_PLAN,
  FPS_OPTIONS,
  captureOverheadSec,
  formatDuration,
  formatLayerList,
  parseLayerList,
  selectCaptures,
  type CaptureMode,
  type PlanSettings,
} from '../core/timelapse/planner';
import { PARK_SIDES, loadProfiles, loadSelectedProfileId, parkSideLabel, profileMismatches, saveProfiles, saveSelectedProfileId, type PrinterProfile } from '../core/timelapse/profiles';
import type { ParseResult } from '../core/timelapse/types';
import type { GenerateResponse, ParkResponse, TlRequest, TlResponse } from '../workers/timelapse.worker';

const PLAN_KEY = 'dhorix.timelapse.plan.v1';
const CONFIRM_KEY = 'dhorix.timelapse.confirmed.v1';
const KIND_NAMES = ['Extrusion', 'Travel', 'Z move / hop', 'Wipe (retract while moving)', 'Existing parking'];

function loadPlan(): PlanSettings {
  try {
    const raw = JSON.parse(localStorage.getItem(PLAN_KEY) ?? 'null') as Record<string, unknown> | null;
    if (!raw) return { ...DEFAULT_PLAN };
    const out = { ...DEFAULT_PLAN } as Record<string, unknown>;
    for (const k of Object.keys(DEFAULT_PLAN)) {
      const d = (DEFAULT_PLAN as unknown as Record<string, unknown>)[k];
      const v = raw[k];
      if (Array.isArray(d) ? Array.isArray(v) : typeof v === typeof d && (typeof v !== 'number' || Number.isFinite(v))) out[k] = v;
    }
    out.manualLayers = [];
    return out as unknown as PlanSettings;
  } catch {
    return { ...DEFAULT_PLAN };
  }
}

function loadConfirmed(): Record<string, number> {
  try {
    return JSON.parse(localStorage.getItem(CONFIRM_KEY) ?? '{}') as Record<string, number>;
  } catch {
    return {};
  }
}

const mb = (n: number) => `${(n / 1048576).toFixed(n > 10 * 1048576 ? 0 : 1)} MB`;
const f2 = (v: number) => (Number.isFinite(v) ? v.toFixed(2) : '—');
const f1 = (v: number) => (Number.isFinite(v) ? v.toFixed(1) : '—');

type Gen = GenerateResponse & { key: string };

interface PlayState {
  layer: number;
  seg: number;
  carry: number;
  phase: 'path' | 'park';
  parkT: number;
}

export default function GcodeTimelapse() {
  // ---------------- profiles
  const [profiles, setProfiles] = useState<PrinterProfile[]>(loadProfiles);
  const [profileId, setProfileId] = useState<string>(() => loadSelectedProfileId() ?? '');
  const profile = profiles.find((p) => p.id === profileId) ?? profiles[0];
  const [confirmedMap, setConfirmedMap] = useState<Record<string, number>>(loadConfirmed);
  const confirmed = confirmedMap[profile.id] === profile.rev;

  // ---------------- plan settings
  const [settings, setSettings] = useState<PlanSettings>(loadPlan);
  const upd = useCallback((patch: Partial<PlanSettings>) => setSettings((s) => ({ ...s, ...patch })), []);
  useEffect(() => {
    try {
      localStorage.setItem(PLAN_KEY, JSON.stringify({ ...settings, manualLayers: [] }));
    } catch {
      /* ignore */
    }
  }, [settings]);

  // ---------------- file + worker
  const [file, setFile] = useState<{ name: string; size: number; bytes: Uint8Array } | null>(null);
  const [res, setRes] = useState<ParseResult | null>(null);
  const [sha, setSha] = useState('');
  const [loadMs, setLoadMs] = useState(0);
  const [progress, setProgress] = useState<{ stage: string; fraction: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [parkRes, setParkRes] = useState<ParkResponse | null>(null);
  const [gen, setGen] = useState<Gen | null>(null);
  const [genBusy, setGenBusy] = useState(false);
  const [genError, setGenError] = useState<string | null>(null);
  const [ack, setAck] = useState(false);
  const workerRef = useRef<Worker | null>(null);
  const seq = useRef(0);
  const ids = useRef({ load: -1, park: -1, gen: -1, genKey: '' });

  // ---------------- view state
  const [layerIndex, setLayerIndex] = useState(0);
  const [singleLayer, setSingleLayer] = useState(false);
  const [kindVis, setKindVis] = useState([true, true, true, true, true]);
  const [featureVis, setFeatureVis] = useState<boolean[]>([]);
  const [showRetracts, setShowRetracts] = useState(true);
  const [compare, setCompare] = useState<CompareMode>('modified');
  const [showOccupancy, setShowOccupancy] = useState(true);
  const [camera, setCamera] = useState<{ preset: CameraPreset; nonce: number }>({ preset: 'iso', nonce: 0 });
  const [pickMode, setPickMode] = useState(false);
  const [pick, setPick] = useState<PickResult | null>(null);
  const [playing, setPlaying] = useState(false);
  const [playhead, setPlayhead] = useState<number | null>(null);
  const [headPos, setHeadPos] = useState<[number, number, number] | null>(null);
  const [playSpeed, setPlaySpeed] = useState(20);
  const [manualText, setManualText] = useState('');
  const playRef = useRef<PlayState | null>(null);
  const fileInput = useRef<HTMLInputElement>(null);
  const [dragOver, setDragOver] = useState(false);

  const onWorkerMessage = useCallback((ev: MessageEvent<TlResponse>) => {
    const m = ev.data;
    if (m.type === 'progress') {
      if (m.id === ids.current.load || m.id === ids.current.gen) setProgress({ stage: m.stage, fraction: m.fraction });
      return;
    }
    if (m.type === 'error') {
      if (m.id === ids.current.load) {
        setError(m.message);
        setProgress(null);
        setFile(null);
      } else if (m.id === ids.current.gen) {
        setGenError(m.message);
        setGenBusy(false);
        setProgress(null);
      }
      return;
    }
    if (m.type === 'loaded' && m.id === ids.current.load) {
      setRes(m.result);
      setSha(m.sha256);
      setLoadMs(m.ms);
      setProgress(null);
      setLayerIndex(Math.max(0, m.result.layers.length - 1));
      setFeatureVis(m.result.featureNames.map(() => true));
      setCamera((c) => ({ preset: 'iso', nonce: c.nonce + 1 }));
      return;
    }
    if (m.type === 'park' && m.id === ids.current.park) {
      setParkRes(m);
      return;
    }
    if (m.type === 'generated' && m.id === ids.current.gen) {
      setGen({ ...m, key: ids.current.genKey });
      setGenBusy(false);
      setProgress(null);
      setAck(false);
    }
  }, []);

  const worker = useCallback(() => {
    if (!workerRef.current) {
      const w = new Worker(new URL('../workers/timelapse.worker.ts', import.meta.url), { type: 'module' });
      w.onmessage = onWorkerMessage;
      w.onerror = (e) => {
        setError(`Worker error: ${e.message}`);
        setProgress(null);
        setGenBusy(false);
      };
      workerRef.current = w;
    }
    return workerRef.current;
  }, [onWorkerMessage]);

  useEffect(
    () => () => {
      workerRef.current?.terminate();
      workerRef.current = null;
    },
    []
  );

  const post = (req: TlRequest, transfer: Transferable[] = []) => worker().postMessage(req, transfer);

  const cancel = () => {
    workerRef.current?.terminate();
    workerRef.current = null;
    setProgress(null);
    setGenBusy(false);
    if (!res) setFile(null);
    else if (ids.current.load >= 0 && progress?.stage !== 'Generating') {
      // cancelling a reload: the worker state is gone, so drop the file
      setRes(null);
      setFile(null);
    }
    ids.current = { load: -1, park: -1, gen: -1, genKey: '' };
  };

  const openFile = async (f: File) => {
    if (!/\.(gcode|gco|g|txt)$/i.test(f.name) && !window.confirm(`"${f.name}" does not have a .gcode extension. Open anyway?`)) return;
    workerRef.current?.terminate();
    workerRef.current = null;
    setError(null);
    setGen(null);
    setGenError(null);
    setParkRes(null);
    setRes(null);
    setPick(null);
    setPlaying(false);
    setPlayhead(null);
    setHeadPos(null);
    setManualText('');
    upd({ manualLayers: [] });
    setProgress({ stage: 'Reading file', fraction: 0 });
    try {
      const buf = await f.arrayBuffer();
      const bytes = new Uint8Array(buf);
      setFile({ name: f.name, size: f.size, bytes });
      const id = ++seq.current;
      ids.current = { load: id, park: -1, gen: -1, genKey: '' };
      const copy = buf.slice(0);
      post({ type: 'load', id, buffer: copy, name: f.name }, [copy]);
    } catch (e) {
      setError((e as Error).message);
      setProgress(null);
    }
  };

  // ---------------- profile handling
  const changeProfiles = (list: PrinterProfile[], selectId?: string) => {
    setProfiles(list);
    saveProfiles(list);
    if (selectId) {
      setProfileId(selectId);
      saveSelectedProfileId(selectId);
    }
  };
  const setConfirmed = (v: boolean) => {
    const next = { ...confirmedMap };
    if (v) next[profile.id] = profile.rev;
    else delete next[profile.id];
    setConfirmedMap(next);
    try {
      localStorage.setItem(CONFIRM_KEY, JSON.stringify(next));
    } catch {
      /* ignore */
    }
  };
  const effectivePref = settings.preferredSide === 'profile' ? profile.preferredSide : settings.preferredSide;
  const mismatches = useMemo(() => (res ? profileMismatches(profile, res.meta) : []), [profile, res]);

  // ---------------- parking request (debounced)
  const parkKey = JSON.stringify([
    settings.clearance,
    settings.edgeMargin,
    settings.grid,
    settings.preferredSide,
    settings.parkMode,
    settings.parkMode === 'manual' ? [settings.manualX, settings.manualY] : 0,
    settings.lift,
    settings.xySpeed,
    settings.zSpeed,
  ]);
  useEffect(() => {
    if (!res || !res.layers.length) return;
    const t = setTimeout(() => {
      const id = ++seq.current;
      ids.current.park = id;
      worker().postMessage({ type: 'park', id, profile, settings } satisfies TlRequest);
    }, 180);
    return () => clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [res, profile, parkKey]);

  // ---------------- eligibility & selection
  const point = parkRes?.point ?? null;
  const routeMap = useMemo(() => new Map((parkRes?.routes ?? []).map((r) => [r.layer, r])), [parkRes]);
  const eligible = useMemo(() => {
    if (!res) return [];
    return res.layers.filter((l) => l.boundary?.ok && (!point || routeMap.get(l.number)?.ok !== false)).map((l) => l.number);
  }, [res, point, routeMap]);
  const selection = useMemo(() => selectCaptures(eligible, settings, (n) => res?.layers[n - 1]?.z ?? 0), [eligible, settings, res]);
  const selectedSet = useMemo(() => new Set(selection.layers), [selection]);
  const invalidRoutes = useMemo(() => (parkRes?.routes ?? []).filter((r) => !r.ok), [parkRes]);
  const boundaryFails = useMemo(() => (res ? res.layers.filter((l) => !l.boundary?.ok) : []), [res]);

  const extraSec = useMemo(() => selection.layers.reduce((sum, n) => sum + captureOverheadSec(routeMap.get(n)?.distance ?? 0, settings), 0), [selection, routeMap, settings]);
  const originalSec = res ? (res.meta.estimatedSeconds ?? res.estimateSeconds) : 0;

  const planKey = useMemo(
    () => JSON.stringify([profile, settings.fps, settings.lift, settings.xySpeed, settings.zSpeed, settings.settleMs, settings.holdMs, settings.trigger, settings.retract, settings.retractLength, settings.retractSpeed, settings.fixEndOffsets, point?.x, point?.y, selection.layers, sha]),
    [profile, settings, point, selection, sha]
  );
  const genCurrent = gen && gen.key === planKey ? gen : null;

  const routes: RouteGeom[] = useMemo(() => {
    if (genCurrent) {
      return genCurrent.report.blocks.map((b) => ({ layer: b.layer, ok: b.ok, segments: b.segments, dwell: b.dwell }));
    }
    if (!point) return [];
    const out: RouteGeom[] = [];
    for (const n of selection.layers) {
      const r = routeMap.get(n);
      if (!r) continue;
      const [sx, sy, sz] = r.start;
      const lz = r.liftZ;
      const [px, py] = r.park;
      out.push({
        layer: n,
        ok: r.ok && point.ok,
        dwell: [px, py, lz],
        segments: [
          { kind: 'lift', from: [sx, sy, sz], to: [sx, sy, lz] },
          { kind: 'park', from: [sx, sy, lz], to: [px, py, lz] },
          { kind: 'return', from: [px, py, lz], to: [sx, sy, lz] },
          { kind: 'lower', from: [sx, sy, lz], to: [sx, sy, sz] },
        ],
      });
    }
    return out;
  }, [genCurrent, point, selection, routeMap]);
  const routeByLayer = useMemo(() => new Map(routes.map((r) => [r.layer, r])), [routes]);

  // ---------------- view data
  const viewData: ViewData | null = useMemo(() => (res ? { toolpath: res.toolpath, retracts: res.retracts, layers: res.layers, featureNames: res.featureNames } : null), [res]);
  const nLayers = res?.layers.length ?? 0;
  const curLayer = res && nLayers ? res.layers[Math.min(layerIndex, nLayers - 1)] : null;

  const goLayer = (i: number) => {
    if (!nLayers) return;
    setPlaying(false);
    setPlayhead(null);
    setHeadPos(null);
    playRef.current = null;
    setLayerIndex(Math.max(0, Math.min(nLayers - 1, i)));
  };
  const goCapture = (dir: 1 | -1) => {
    if (!curLayer) return;
    const list = selection.layers;
    const n = curLayer.number;
    const target = dir > 0 ? list.find((l) => l > n) : [...list].reverse().find((l) => l < n);
    if (target) goLayer(target - 1);
  };

  // keyboard: ← → layers, shift = captures
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT' || t.isContentEditable)) return;
      if (!res || !res.layers.length) return;
      const pane = document.querySelector('.tool-gcode-timelapse');
      if (!pane || (pane as HTMLElement).offsetParent === null) return;
      if (e.key === 'ArrowRight' || e.key === 'ArrowUp') {
        e.preventDefault();
        if (e.shiftKey) goCapture(1);
        else goLayer(layerIndex + 1);
      } else if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') {
        e.preventDefault();
        if (e.shiftKey) goCapture(-1);
        else goLayer(layerIndex - 1);
      } else if (e.key === 'Escape') setPickMode(false);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  // ---------------- playback
  const parkTimeline = useCallback(
    (r: RouteGeom) => {
      // [segment, duration] with the dwell after the park move
      const items: { from: [number, number, number]; to: [number, number, number]; t: number }[] = [];
      for (const s of r.segments) {
        const d = Math.hypot(s.to[0] - s.from[0], s.to[1] - s.from[1], s.to[2] - s.from[2]);
        const v = s.kind === 'lift' || s.kind === 'lower' ? settings.zSpeed : settings.xySpeed;
        items.push({ from: s.from, to: s.to, t: d / Math.max(0.1, v) });
        if (s.kind === 'park') items.push({ from: s.to, to: s.to, t: (settings.settleMs + settings.holdMs) / 1000 });
      }
      return items;
    },
    [settings]
  );

  useEffect(() => {
    if (!playing || !res || !res.layers.length) return;
    const tp = res.toolpath;
    const layers = res.layers;
    let raf = 0;
    let last = performance.now();
    const tick = (now: number) => {
      let budget = Math.min(0.1, (now - last) / 1000) * playSpeed;
      last = now;
      const st = playRef.current;
      if (!st) return;
      let head: [number, number, number] | null = null;
      let stop = false;
      let guard = 0;
      while (budget > 0 && guard++ < 200000) {
        const L = layers[st.layer];
        if (st.phase === 'path') {
          if (st.seg >= L.segEnd) {
            const route = compare !== 'original' ? routeByLayer.get(L.number) : undefined;
            if (route) {
              st.phase = 'park';
              st.parkT = 0;
              continue;
            }
            if (st.layer + 1 >= layers.length) {
              stop = true;
              break;
            }
            st.layer++;
            st.seg = layers[st.layer].segStart;
            st.carry = 0;
            continue;
          }
          const o = st.seg * 6;
          const len = Math.hypot(tp.pos[o + 3] - tp.pos[o], tp.pos[o + 4] - tp.pos[o + 1], tp.pos[o + 5] - tp.pos[o + 2]);
          const tSeg = len / Math.max(1, tp.feed[st.seg] / 60);
          if (st.carry + budget < tSeg) {
            st.carry += budget;
            budget = 0;
          } else {
            budget -= tSeg - st.carry;
            st.carry = 0;
            st.seg++;
          }
        } else {
          const route = routeByLayer.get(L.number);
          const items = route ? parkTimeline(route) : [];
          const total = items.reduce((s, it) => s + it.t, 0);
          st.parkT += budget;
          budget = 0;
          if (st.parkT >= total) {
            st.phase = 'path';
            if (st.layer + 1 >= layers.length) {
              stop = true;
              break;
            }
            st.layer++;
            st.seg = layers[st.layer].segStart;
            st.carry = 0;
          } else {
            let t = st.parkT;
            for (const it of items) {
              if (t <= it.t) {
                const u = it.t > 0 ? t / it.t : 1;
                head = [it.from[0] + (it.to[0] - it.from[0]) * u, it.from[1] + (it.to[1] - it.from[1]) * u, it.from[2] + (it.to[2] - it.from[2]) * u];
                break;
              }
              t -= it.t;
            }
          }
        }
      }
      const L = layers[st.layer];
      if (!head) {
        const s = Math.min(st.seg, L.segEnd - 1, tp.count - 1);
        if (s >= 0) {
          const o = s * 6;
          const o3 = st.phase === 'path' && st.seg < L.segEnd ? 0 : 3;
          const tSeg = Math.hypot(tp.pos[o + 3] - tp.pos[o], tp.pos[o + 4] - tp.pos[o + 1], tp.pos[o + 5] - tp.pos[o + 2]) / Math.max(1, tp.feed[s] / 60);
          const u = o3 === 0 && tSeg > 0 ? Math.min(1, st.carry / tSeg) : 1;
          head = [tp.pos[o] + (tp.pos[o + 3] - tp.pos[o]) * u, tp.pos[o + 1] + (tp.pos[o + 4] - tp.pos[o + 1]) * u, tp.pos[o + 2] + (tp.pos[o + 5] - tp.pos[o + 2]) * u];
        }
      }
      setLayerIndex(st.layer);
      setPlayhead(Math.min(L.segEnd, st.seg + 1));
      setHeadPos(head);
      if (stop) {
        setPlaying(false);
        return;
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [playing, res, playSpeed, compare, routeByLayer, parkTimeline]);

  const togglePlay = () => {
    if (!res || !curLayer) return;
    if (playing) {
      setPlaying(false);
      return;
    }
    if (!playRef.current || playRef.current.layer !== layerIndex || playhead === null) {
      playRef.current = { layer: layerIndex, seg: curLayer.segStart, carry: 0, phase: 'path', parkT: 0 };
    }
    setPlaying(true);
  };
  const step = (dir: 1 | -1) => {
    if (!res || !curLayer) return;
    setPlaying(false);
    const base = playhead === null ? (dir > 0 ? curLayer.segStart : curLayer.segEnd) : playhead + (dir > 0 ? 0 : -2);
    const s = Math.max(curLayer.segStart, Math.min(curLayer.segEnd - 1, base));
    playRef.current = { layer: layerIndex, seg: s + 1, carry: 0, phase: 'path', parkT: 0 };
    setPlayhead(s + 1);
    const o = s * 6;
    const p = res.toolpath.pos;
    setHeadPos([p[o + 3], p[o + 4], p[o + 5]]);
    setPick({ type: 'segment', index: s });
  };
  const resetPlay = () => {
    setPlaying(false);
    setPlayhead(null);
    setHeadPos(null);
    playRef.current = null;
  };

  // ---------------- manual capture editing
  const toggleManual = (n: number) => {
    const base = settings.mode === 'manual' ? settings.manualLayers : selection.layers;
    const set = new Set(base);
    if (set.has(n)) set.delete(n);
    else set.add(n);
    const list = [...set].sort((a, b) => a - b);
    upd({ mode: 'manual', manualLayers: list });
    setManualText(formatLayerList(list));
  };

  // ---------------- generate / export
  const genBlockers: string[] = [];
  if (!res) genBlockers.push('Import a G-code file.');
  else {
    if (!res.editable) genBlockers.push('Automatic editing is disabled for this file (see the import issues).');
    if (!point) genBlockers.push(settings.parkMode === 'auto' ? 'No safe parking spot was found. Reduce clearance / margins or set a point manually.' : 'Set a parking point.');
    else if (!point.ok) genBlockers.push('The parking point is not valid: ' + point.issues.join(' '));
    if (!selection.layers.length) genBlockers.push('No captures are selected.');
    if (settings.trigger === 'event_position' && !profile.commands.m118) genBlockers.push('Trigger "event + position" needs M118 marked as supported in the printer profile.');
  }
  const runGenerate = () => {
    if (genBlockers.length || !point) return;
    const id = ++seq.current;
    ids.current.gen = id;
    ids.current.genKey = planKey;
    setGenBusy(true);
    setGenError(null);
    setProgress({ stage: 'Generating', fraction: 0 });
    post({ type: 'generate', id, profile, settings, park: { x: point.x, y: point.y }, layers: selection.layers, planId: newPlanId() });
  };

  const warnings: string[] = [];
  if (res) {
    for (const i of res.issues) if (i.severity === 'warning') warnings.push(i.message);
    warnings.push(...mismatches);
    if (selection.note) warnings.push(selection.note);
    if (invalidRoutes.length) warnings.push(`${invalidRoutes.length} layer(s) are not eligible with this parking point (route checks failed).`);
    if (genCurrent) warnings.push(...genCurrent.report.warnings);
    warnings.push('Software validation does not guarantee physical collision safety. Run a supervised, non-extruding test first.');
  }
  const exportBlockers: string[] = [];
  if (!genCurrent) exportBlockers.push(gen ? 'The plan changed after generation — generate and validate again.' : 'Generate & validate first.');
  else if (!genCurrent.report.ok) exportBlockers.push('Validation failed — fix the errors listed above.');
  if (!profile.verified) exportBlockers.push('The printer profile is not verified. Edit it, enter the real travel limits from printer.cfg and tick "Values verified".');
  if (!confirmed) exportBlockers.push('Confirm the printer profile values (checkbox under Printer profile).');
  if (warnings.length && !ack) exportBlockers.push('Review and acknowledge the warnings.');
  const canExport = exportBlockers.length === 0;

  const exportFile = async () => {
    if (!genCurrent || !canExport) return;
    await saveFile(new Blob([genCurrent.bytes as BlobPart], { type: 'text/plain' }), genCurrent.fileName, 'text/plain');
  };
  const exportReport = async () => {
    if (!genCurrent || !res || !file) return;
    const report = {
      tool: 'Dhorix Prints · G-code Timelapse',
      generated_at: new Date().toISOString(),
      source: { name: file.name, bytes: file.size, sha256: sha, slicer: res.meta.generator, printer_model: res.meta.printerModel },
      output: { name: genCurrent.fileName, bytes: genCurrent.bytes.length, sha256: genCurrent.sha256 },
      profile: { id: profile.id, rev: profile.rev, verified: profile.verified },
      header: genCurrent.headerText,
      capture_count: genCurrent.report.captures.length,
      fps: settings.fps,
      captures: genCurrent.report.captures,
      checks: genCurrent.report.checks,
      warnings,
      end_offset_changes: genCurrent.endOffsetChanges,
    };
    await saveFile(JSON.stringify(report, null, 2), genCurrent.fileName.replace(/\.gcode$/i, '') + '.report.json', 'application/json');
  };

  // ---------------- selection details
  const pickInfo = useMemo(() => {
    if (!pick || !res || !file) return null;
    if (pick.type === 'route') {
      return {
        title: `Parking ${pick.kind} · ${captureId(pick.layer)}`,
        rows: [
          ['Capture', `${captureId(pick.layer)} after layer ${pick.layer}`],
          ['From', pick.from.map(f2).join(', ')],
          ['To', pick.to.map(f2).join(', ')],
          ['Speed', `${pick.kind === 'lift' || pick.kind === 'lower' ? settings.zSpeed : settings.xySpeed} mm/s`],
        ],
        code: null as string | null,
      };
    }
    const s = pick.index;
    const tp = res.toolpath;
    const o = s * 6;
    let lo = 0;
    let hi = res.layers.length - 1;
    let li = -1;
    while (lo <= hi) {
      const mid = (lo + hi) >> 1;
      if (res.layers[mid].segStart <= s) {
        li = mid;
        lo = mid + 1;
      } else hi = mid - 1;
    }
    const layer = li >= 0 ? res.layers[li] : null;
    const k = tp.kind[s];
    const line = tp.line[s];
    return {
      title: `${KIND_NAMES[k]}${k === 0 ? ' · ' + res.featureNames[tp.feature[s]] : ''}`,
      rows: [
        ['Line', String(line + 1)],
        ['Layer', layer ? `${layer.number} (Z ${f2(layer.z)})` : 'startup'],
        ['From', `${f2(tp.pos[o])}, ${f2(tp.pos[o + 1])}, ${f2(tp.pos[o + 2])}`],
        ['To', `${f2(tp.pos[o + 3])}, ${f2(tp.pos[o + 4])}, ${f2(tp.pos[o + 5])}`],
        ['Feed', `${Math.round(tp.feed[s])} mm/min (${f1(tp.feed[s] / 60)} mm/s)`],
        ...(k === 0 ? [['Width', `${f2(tp.width[s])} mm`]] : []),
        ...(layer && selectedSet.has(layer.number) ? [['Capture', `${captureId(layer.number)} after this layer`]] : []),
      ],
      code: lineText(file.bytes, res.lineStarts, line),
    };
  }, [pick, res, file, settings, selectedSet]);

  const bbox = res?.bbox;
  const parkZ = curLayer?.boundary ? curLayer.boundary.state.mz + settings.lift : settings.lift;

  // ---------------- render helpers
  const num = (label: string, key: keyof PlanSettings, unit: string, o: { step?: number; min?: number; max?: number; decimals?: number; title?: string } = {}) => (
    <label className="tl-field" title={o.title}>
      <span>
        {label} <span className="muted">{unit}</span>
      </span>
      <NumberInput value={settings[key] as number} onChange={(v) => upd({ [key]: v } as Partial<PlanSettings>)} step={o.step ?? 1} min={o.min} max={o.max} decimals={o.decimals ?? 2} />
    </label>
  );

  const modes: { id: CaptureMode; label: string }[] = [
    { id: 'all', label: 'All' },
    { id: 'every', label: 'Every N' },
    { id: 'frames', label: 'Frames' },
    { id: 'duration', label: 'Duration' },
    { id: 'height', label: 'By height' },
    { id: 'manual', label: 'Manual' },
  ];

  return (
    <div className="app tool-gcode-timelapse">
      <header className="topbar">
        <div className="brand">
          <span className="brand-mark" style={{ background: 'linear-gradient(145deg, #f0b429, #b07a10)' }}>
            TL
          </span>
          <div>
            <h1>G-code Timelapse</h1>
            <p>View a sliced print, pick capture layers, park the head safely and export G-code for Dhorix Timelapse Studio</p>
          </div>
        </div>
        <div className="top-actions">
          {progress && (
            <div className="tl-progress" role="status">
              <span className="tiny">{progress.stage}…</span>
              <progress max={1} value={progress.fraction} />
              <button type="button" onClick={cancel}>
                Cancel
              </button>
            </div>
          )}
          <button type="button" className={res ? '' : 'primary'} onClick={() => fileInput.current?.click()}>
            Open G-code…
          </button>
          <input
            ref={fileInput}
            type="file"
            accept=".gcode,.gco,.g,text/plain"
            hidden
            onChange={(e) => {
              const f = e.target.files?.[0];
              if (f) void openFile(f);
              e.target.value = '';
            }}
          />
        </div>
      </header>

      <div className="workspace workspace-tl">
        {/* ================= LEFT ================= */}
        <aside className="panel left" aria-label="Import, profile and plan">
          <section>
            <h2>G-code file</h2>
            {!file && !error && <p className="muted tiny">Open a plain-text .gcode sliced for planar, layer-by-layer printing (Creality Print, Orca, Prusa…). The original file is never changed.</p>}
            {error && <p className="tl-err tiny">{error}</p>}
            {file && (
              <dl className="tl-kv">
                <dt>File</dt>
                <dd title={file.name}>{file.name}</dd>
                <dt>Size</dt>
                <dd>
                  {mb(file.size)} · {res ? `${res.lineCount.toLocaleString()} lines · ${res.lineEnding}` : '…'}
                </dd>
                <dt>SHA-256</dt>
                <dd className="mono tl-hash" title={sha}>
                  {sha ? sha.slice(0, 16) + '…' : '…'}
                </dd>
                {res && (
                  <>
                    <dt>Slicer</dt>
                    <dd>{res.meta.generator ?? '—'}</dd>
                    <dt>Machine</dt>
                    <dd>{res.meta.printerModel ?? '—'}</dd>
                    <dt>Flavor</dt>
                    <dd>
                      {res.meta.flavor ?? '—'} · {res.meta.relativeE ? 'relative E' : 'absolute E'}
                    </dd>
                    <dt>Est. time</dt>
                    <dd>{res.meta.estimatedTime ?? formatDuration(res.estimateSeconds) + ' (approx.)'}</dd>
                    <dt>Material</dt>
                    <dd>
                      {res.meta.filamentType ?? '—'} · {res.meta.filamentG !== undefined ? `${f1(res.meta.filamentG)} g` : ''} {res.meta.filamentMm !== undefined ? `· ${f2(res.meta.filamentMm / 1000)} m` : ''}
                    </dd>
                    <dt>Layers</dt>
                    <dd>
                      {res.layers.length} detected{res.meta.layerCount !== undefined ? ` · slicer ${res.meta.layerCount}` : ''} · {res.meta.layerHeight ?? '—'} mm (first {res.meta.firstLayerHeight ?? '—'})
                    </dd>
                    <dt>Nozzle</dt>
                    <dd>
                      {res.meta.nozzleDiameter ?? '—'} mm · line {res.meta.lineWidth ?? '—'} mm · {res.meta.printSequence ?? '—'}
                    </dd>
                    <dt>Bed (slicer)</dt>
                    <dd>
                      {res.meta.printableArea ? res.meta.printableArea.map((p) => p.join('×')).join(', ') : '—'} · H {res.meta.printableHeight ?? '—'}
                    </dd>
                    <dt>Parsed</dt>
                    <dd>
                      {res.toolpath.count.toLocaleString()} moves · {res.stats.arcs.toLocaleString()} arcs · {(loadMs / 1000).toFixed(2)} s
                    </dd>
                  </>
                )}
              </dl>
            )}
            {res && (
              <>
                <p className={res.editable ? 'tl-ok tiny' : 'tl-err tiny'}>{res.editable ? '✓ Supported for automatic editing' : '✗ View only — automatic editing disabled'}</p>
                {res.issues.length > 0 && (
                  <ul className="warn-list tl-issues">
                    {res.issues.map((i, k) => (
                      <li key={k} className={i.severity === 'error' ? 'error' : i.severity === 'info' ? 'info' : ''}>
                        {i.message}
                        {i.line ? <span className="muted"> (line {i.line})</span> : null}
                      </li>
                    ))}
                  </ul>
                )}
              </>
            )}
          </section>

          <ProfilePanel
            profiles={profiles}
            selectedId={profile.id}
            onSelect={(id) => {
              setProfileId(id);
              saveSelectedProfileId(id);
            }}
            onChange={changeProfiles}
            confirmed={confirmed}
            onConfirm={setConfirmed}
            mismatches={mismatches}
          />

          <section>
            <h2>Capture plan</h2>
            <div className="grid2">
              <label className="tl-field">
                <span>Output FPS</span>
                <select value={settings.fps} onChange={(e) => upd({ fps: Number(e.target.value) })}>
                  {FPS_OPTIONS.map((f) => (
                    <option key={f} value={f}>
                      {f} fps
                    </option>
                  ))}
                </select>
              </label>
              <div className="tl-field">
                <span>Max length</span>
                <strong className="mono">
                  {selection.maxFrames} fr · {f1(selection.maxDurationSec)} s
                </strong>
              </div>
            </div>
            <div className="tl-seg tl-modes" role="radiogroup" aria-label="Capture mode">
              {modes.map((m) => (
                <button key={m.id} type="button" role="radio" aria-checked={settings.mode === m.id} className={settings.mode === m.id ? 'active' : ''} onClick={() => upd({ mode: m.id })}>
                  {m.label}
                </button>
              ))}
            </div>
            <div className="grid2 tl-mode-fields">
              {settings.mode === 'every' && num('Every', 'everyN', 'layers', { min: 1, decimals: 0 })}
              {(settings.mode === 'frames' || settings.mode === 'height') && num('Frames', 'frames', 'images', { min: 1, decimals: 0 })}
              {settings.mode === 'duration' && num('Duration', 'durationSec', 's', { min: 0.1, step: 0.5, decimals: 1 })}
              {(settings.mode === 'every' || settings.mode === 'height') && (
                <div className="tl-checks">
                  <label className="check-row">
                    <input type="checkbox" checked={settings.includeFirst} onChange={(e) => upd({ includeFirst: e.target.checked })} />
                    first layer
                  </label>
                  <label className="check-row">
                    <input type="checkbox" checked={settings.includeFinal} onChange={(e) => upd({ includeFinal: e.target.checked })} />
                    final layer
                  </label>
                </div>
              )}
            </div>
            {(settings.mode === 'frames' || settings.mode === 'duration') && <p className="muted tiny">Uniform spread over eligible layers; always includes the first and final layer when more than one frame.</p>}
            {settings.mode === 'manual' && (
              <>
                <label className="tl-field">
                  <span>Layers (e.g. 1-20, 40, 60-200/5)</span>
                  <input
                    type="text"
                    className="mono"
                    value={manualText}
                    onChange={(e) => {
                      setManualText(e.target.value);
                      upd({ manualLayers: parseLayerList(e.target.value, nLayers) });
                    }}
                  />
                </label>
                <p className="muted tiny">Or use “Toggle capture” under the 3D view.</p>
              </>
            )}
            {selection.note && <p className="tl-warn tiny">{selection.note}</p>}
            <p className="tiny">
              <strong>{selection.layers.length}</strong> frames → <strong>{f1(selection.durationSec)} s</strong> at {settings.fps} fps
              {selection.layers.length > 1 && <span className="muted"> · about every {f1(eligible.length / selection.layers.length)} layers</span>}
            </p>
          </section>

          <section>
            <h2>Parking</h2>
            <div className="grid2">
              <label className="tl-field">
                <span>
                  Park X <span className="muted">mm</span>
                </span>
                <NumberInput
                  value={settings.parkMode === 'auto' && point ? point.x : settings.manualX}
                  onChange={(v) => upd({ parkMode: 'manual', manualX: v, manualY: settings.parkMode === 'auto' && point ? point.y : settings.manualY })}
                  step={1}
                  decimals={1}
                />
              </label>
              <label className="tl-field">
                <span>
                  Park Y <span className="muted">mm</span>
                </span>
                <NumberInput
                  value={settings.parkMode === 'auto' && point ? point.y : settings.manualY}
                  onChange={(v) => upd({ parkMode: 'manual', manualY: v, manualX: settings.parkMode === 'auto' && point ? point.x : settings.manualX })}
                  step={1}
                  decimals={1}
                />
              </label>
            </div>
            <div className="tl-park-actions">
              <button
                type="button"
                className={settings.parkMode === 'auto' ? 'active' : 'primary'}
                aria-pressed={settings.parkMode === 'auto'}
                onClick={() => upd({ parkMode: 'auto' })}
                title="Search the best free spot (preferred corner first) and fill X / Y"
              >
                {settings.parkMode === 'auto' ? '✓ Automatic' : 'Automatic'}
              </button>
              <button type="button" className={pickMode ? 'primary' : ''} onClick={() => setPickMode((v) => !v)}>
                {pickMode ? 'Click the bed… (Esc)' : 'Pick on the bed'}
              </button>
            </div>
            <p className="muted tiny tl-park-mode">
              {settings.parkMode === 'auto'
                ? `Automatic: best free spot towards the ${parkSideLabel(effectivePref).toLowerCase()}. Edit X / Y or pick on the bed to set your own.`
                : 'Your own point. Press Automatic to go back to the searched spot.'}
            </p>
            <div className="grid2 tl-mt">
              <label className="tl-field tl-span2">
                <span>Preferred parking</span>
                <select value={settings.preferredSide} onChange={(e) => upd({ preferredSide: e.target.value as PlanSettings['preferredSide'] })}>
                  <option value="profile">Printer profile ({parkSideLabel(profile.preferredSide).toLowerCase()})</option>
                  {PARK_SIDES.map((ps) => (
                    <option key={ps.id} value={ps.id}>
                      {ps.label}
                    </option>
                  ))}
                </select>
              </label>
              {num('Clearance from print', 'clearance', 'mm', { min: 0, step: 1, decimals: 1, title: 'Minimum XY distance from any deposited material (whole print)' })}
              {num('Edge margin', 'edgeMargin', 'mm', { min: 0, step: 1, decimals: 1 })}
              {num('Search grid', 'grid', 'mm', { min: 0.5, max: 5, step: 0.5, decimals: 1 })}
            </div>
            {res && (
              <div className={`tl-park-result ${point?.ok ? 'ok' : 'bad'}`}>
                {point ? (
                  <>
                    <strong className="mono">
                      X {f2(point.x)} · Y {f2(point.y)}
                    </strong>
                    <span className="tiny">
                      {f1(point.clearance)} mm from print · Y fixed for all captures{parkRes && settings.parkMode === 'auto' ? ` · ${parkRes.feasibleCount.toLocaleString()} feasible of ${parkRes.testedCount.toLocaleString()} tested` : ''}
                    </span>
                    {point.issues.map((i) => (
                      <span key={i} className="tiny tl-err">
                        {i}
                      </span>
                    ))}
                  </>
                ) : (
                  <span className="tiny">{parkRes ? 'No feasible parking point — lower the clearance / edge margin, or choose fewer captures / a new configuration.' : 'Searching…'}</span>
                )}
              </div>
            )}
            {parkRes && parkRes.candidates.length > 1 && settings.parkMode === 'auto' && (
              <details className="tl-details">
                <summary className="tiny">Other candidates ({parkRes.candidates.length - 1})</summary>
                <ul className="tl-cands">
                  {parkRes.candidates.slice(1).map((c) => (
                    <li key={`${c.x},${c.y}`}>
                      <button type="button" className="tiny" onClick={() => upd({ parkMode: 'manual', manualX: c.x, manualY: c.y })}>
                        X {f1(c.x)} Y {f1(c.y)} · {f1(c.clearance)} mm clear
                      </button>
                    </li>
                  ))}
                </ul>
              </details>
            )}
            <h3 className="tl-sub">Parking motion</h3>
            <div className="grid2">
              {num('Lift', 'lift', 'mm', { min: 0.1, step: 0.1, decimals: 2 })}
              {num('XY speed', 'xySpeed', 'mm/s', { min: 1, step: 10, decimals: 0 })}
              {num('Z speed', 'zSpeed', 'mm/s', { min: 0.5, step: 1, decimals: 1 })}
              {num('Settle', 'settleMs', 'ms', { min: 0, step: 50, decimals: 0 })}
              {num('Hold (dwell)', 'holdMs', 'ms', { min: 1, step: 100, decimals: 0 })}
              <label className="tl-field">
                <span>Trigger</span>
                <select value={settings.trigger} onChange={(e) => upd({ trigger: e.target.value as PlanSettings['trigger'] })}>
                  <option value="position">position (comment only)</option>
                  <option value="event_position">event + position (M118)</option>
                </select>
              </label>
            </div>
            <label className="check-row tl-mt">
              <input type="checkbox" checked={settings.retract} onChange={(e) => upd({ retract: e.target.checked })} />
              Retract while parked (state-preserving, off by default)
            </label>
            {settings.retract && (
              <div className="grid2">
                {num('Retract', 'retractLength', 'mm', { min: 0.1, step: 0.1, decimals: 2 })}
                {num('Retract speed', 'retractSpeed', 'mm/s', { min: 1, step: 5, decimals: 0 })}
              </div>
            )}
            <label className="check-row">
              <input type="checkbox" checked={settings.fixEndOffsets} onChange={(e) => upd({ fixEndOffsets: e.target.checked })} />
              Keep Creality EXCLUDE_OBJECT END_OFFSET comments correct
            </label>
            <p className="muted tiny">Starting values for supervised tests only: 1 mm lift, 100 mm/s XY, 10 mm/s Z, 300 ms settle, 2000 ms hold. Measure camera latency on your printer.</p>
          </section>
        </aside>

        {/* ================= CENTER ================= */}
        <main
          className={`viewport-wrap tl-main${dragOver ? ' is-drop' : ''}`}
          onDragOver={(e) => {
            e.preventDefault();
            setDragOver(true);
          }}
          onDragLeave={() => setDragOver(false)}
          onDrop={(e) => {
            e.preventDefault();
            setDragOver(false);
            const f = e.dataTransfer.files?.[0];
            if (f) void openFile(f);
          }}
        >
          <div className="tl-toolbar" role="toolbar" aria-label="View">
            <div className="tl-seg" aria-label="Camera">
              {(['iso', 'top', 'front', 'side'] as CameraPreset[]).map((p) => (
                <button key={p} type="button" onClick={() => setCamera((c) => ({ preset: p, nonce: c.nonce + 1 }))}>
                  {p === 'iso' ? 'Perspective' : p[0].toUpperCase() + p.slice(1)}
                </button>
              ))}
            </div>
            <button type="button" onClick={() => setCamera((c) => ({ ...c, nonce: c.nonce + 1 }))} title="Fit / reset view">
              Fit
            </button>
            <div className="tl-seg" role="radiogroup" aria-label="Layers">
              <button type="button" className={!singleLayer ? 'active' : ''} onClick={() => setSingleLayer(false)}>
                Cumulative
              </button>
              <button type="button" className={singleLayer ? 'active' : ''} onClick={() => setSingleLayer(true)}>
                Single layer
              </button>
            </div>
            <div className="tl-seg" role="radiogroup" aria-label="Compare">
              {(['original', 'modified', 'overlay'] as CompareMode[]).map((m) => (
                <button key={m} type="button" className={compare === m ? 'active' : ''} onClick={() => setCompare(m)}>
                  {m[0].toUpperCase() + m.slice(1)}
                </button>
              ))}
            </div>
            <label className="check">
              <input type="checkbox" checked={showOccupancy} onChange={(e) => setShowOccupancy(e.target.checked)} />
              Free space
            </label>
            <details className="tl-filters">
              <summary>Filters</summary>
              <div className="tl-filter-pop">
                {KIND_NAMES.map((n, k) => (
                  <label key={n} className="check-row">
                    <input type="checkbox" checked={kindVis[k]} onChange={(e) => setKindVis((v) => v.map((x, i) => (i === k ? e.target.checked : x)))} />
                    <span className="tl-swatch" style={{ background: k === 0 ? 'linear-gradient(90deg,#f0a040,#e8d25a,#7fd962)' : KIND_COLORS[k] }} />
                    {n}
                  </label>
                ))}
                <label className="check-row">
                  <input type="checkbox" checked={showRetracts} onChange={(e) => setShowRetracts(e.target.checked)} />
                  <span className="tl-swatch" style={{ background: '#ff5f5f' }} />
                  Retract / prime points
                </label>
                {res && (
                  <>
                    <hr />
                    {res.featureNames.map((n, i) =>
                      i === 0 ? null : (
                        <label key={n} className="check-row">
                          <input type="checkbox" checked={featureVis[i] !== false} onChange={(e) => setFeatureVis((v) => v.map((x, j) => (j === i ? e.target.checked : x)))} />
                          <span className="tl-swatch" style={{ background: featureColor(n, i) }} />
                          {n}
                        </label>
                      )
                    )}
                  </>
                )}
              </div>
            </details>
          </div>

          <div className="viewport-stage tl-stage">
            <TimelapseViewport
              data={viewData}
              layerIndex={Math.min(layerIndex, Math.max(0, nLayers - 1))}
              singleLayer={singleLayer}
              kindVis={kindVis}
              featureVis={featureVis}
              showRetracts={showRetracts}
              compare={compare}
              playhead={playhead}
              profile={profile}
              occupancy={parkRes?.image ?? null}
              showOccupancy={showOccupancy}
              park={point ? { x: point.x, y: point.y, ok: point.ok } : null}
              parkZ={parkZ}
              candidates={settings.parkMode === 'auto' ? (parkRes?.candidates ?? []).slice(1) : []}
              routes={routes}
              activeCapture={curLayer?.number ?? null}
              headPos={headPos}
              pickMode={pickMode}
              onPick={(x, y) => {
                upd({ parkMode: 'manual', manualX: x, manualY: y });
                setPickMode(false);
              }}
              onSelect={setPick}
              selectedSegment={pick?.type === 'segment' ? pick.index : null}
              camera={camera}
            />
            {!res && !progress && (
              <div className="tl-empty">
                <p>Drop a .gcode file here or</p>
                <button type="button" className="primary" onClick={() => fileInput.current?.click()}>
                  Open G-code…
                </button>
              </div>
            )}
            {progress && !res && (
              <div className="tl-empty">
                <div className="spinner" />
                <p className="tiny">
                  {progress.stage}… {Math.round(progress.fraction * 100)}%
                </p>
              </div>
            )}
            {curLayer && (
              <div className="tl-hud mono tiny">
                Layer {curLayer.number}/{nLayers} · Z {f2(curLayer.z)} · h {f2(curLayer.height)}
                {selectedSet.has(curLayer.number) ? ` · capture ${captureId(curLayer.number)}` : ''}
                {!curLayer.boundary?.ok ? ' · no capture boundary' : ''}
              </div>
            )}
          </div>

          <div className="tl-timeline">
            <div className="tl-tl-row">
              <button type="button" title="Previous capture (Shift+←)" onClick={() => goCapture(-1)} disabled={!res}>
                ⇤
              </button>
              <button type="button" title="Previous layer (←)" onClick={() => goLayer(layerIndex - 1)} disabled={!res}>
                ‹
              </button>
              <div className="tl-slider">
                <input type="range" min={0} max={Math.max(0, nLayers - 1)} value={Math.min(layerIndex, Math.max(0, nLayers - 1))} onChange={(e) => goLayer(Number(e.target.value))} disabled={!res} aria-label="Layer" />
                <svg className="tl-ticks" viewBox="0 0 1000 8" preserveAspectRatio="none" aria-hidden="true">
                  {nLayers > 1 &&
                    selection.layers.map((n) => <rect key={n} x={((n - 1) / (nLayers - 1)) * 1000 - 0.6} y={0} width={1.2} height={8} fill={routeByLayer.get(n)?.ok === false ? '#ff3b3b' : '#f0b429'} />)}
                </svg>
              </div>
              <button type="button" title="Next layer (→)" onClick={() => goLayer(layerIndex + 1)} disabled={!res}>
                ›
              </button>
              <button type="button" title="Next capture (Shift+→)" onClick={() => goCapture(1)} disabled={!res}>
                ⇥
              </button>
              <label className="tl-layer-input">
                <span className="tiny muted">Layer</span>
                <NumberInput value={curLayer?.number ?? 0} onChange={(v) => goLayer(Math.round(v) - 1)} step={1} min={1} max={nLayers} decimals={0} disabled={!res} />
              </label>
            </div>
            <div className="tl-tl-row">
              <button type="button" onClick={togglePlay} disabled={!res} className={playing ? 'primary' : ''}>
                {playing ? 'Pause' : 'Play'}
              </button>
              <button type="button" onClick={() => step(-1)} disabled={!res} title="Step back one move">
                ◂ Step
              </button>
              <button type="button" onClick={() => step(1)} disabled={!res} title="Step one move">
                Step ▸
              </button>
              <button type="button" onClick={resetPlay} disabled={!res || playhead === null}>
                Reset
              </button>
              <label className="tl-inline tiny">
                Speed
                <select value={playSpeed} onChange={(e) => setPlaySpeed(Number(e.target.value))}>
                  {[1, 5, 20, 100, 500].map((s) => (
                    <option key={s} value={s}>
                      {s}×
                    </option>
                  ))}
                </select>
              </label>
              <span className="tiny muted">Approximate timing (feed rates, no acceleration). Nothing is sent to a printer.</span>
              <span className="tl-grow" />
              {curLayer && (
                <button type="button" onClick={() => toggleManual(curLayer.number)} disabled={!eligible.includes(curLayer.number)} title={eligible.includes(curLayer.number) ? '' : 'This layer is not eligible'}>
                  {selectedSet.has(curLayer.number) ? 'Remove capture here' : 'Add capture here'}
                </button>
              )}
            </div>
          </div>
        </main>

        {/* ================= RIGHT ================= */}
        <aside className="panel right tl-right" aria-label="Summary and export">
          <section>
            <h2>Summary</h2>
            <dl className="stats">
              <div>
                <dt>Printable layers</dt>
                <dd>{nLayers || '—'}</dd>
              </div>
              <div>
                <dt>Eligible layers</dt>
                <dd>{res ? eligible.length : '—'}</dd>
              </div>
              <div>
                <dt>Max frames / video</dt>
                <dd>{res ? `${selection.maxFrames} · ${f1(selection.maxDurationSec)} s` : '—'}</dd>
              </div>
              <div>
                <dt>Selected</dt>
                <dd>{res ? `${selection.layers.length} · ${f1(selection.durationSec)} s` : '—'}</dd>
              </div>
              <div>
                <dt>Model size</dt>
                <dd>{bbox ? `${f1(bbox.max[0] - bbox.min[0])}×${f1(bbox.max[1] - bbox.min[1])}×${f1(bbox.max[2])}` : '—'}</dd>
              </div>
              <div>
                <dt>Extra time ≈</dt>
                <dd>{res ? formatDuration(extraSec) : '—'}</dd>
              </div>
              <div>
                <dt>Original ≈</dt>
                <dd>{res ? formatDuration(originalSec) : '—'}</dd>
              </div>
              <div>
                <dt>Modified ≈</dt>
                <dd>{res ? formatDuration(originalSec + extraSec) : '—'}</dd>
              </div>
            </dl>
            {res && (boundaryFails.length > 0 || invalidRoutes.length > 0) && (
              <details className="tl-details">
                <summary className="tiny">
                  {boundaryFails.length + invalidRoutes.length} layer(s) not eligible
                </summary>
                <ul className="warn-list">
                  {boundaryFails.slice(0, 40).map((l) => (
                    <li key={'b' + l.number}>
                      <button type="button" className="tl-link" onClick={() => goLayer(l.number - 1)}>
                        Layer {l.number}
                      </button>
                      : {l.failReason ?? l.boundary?.reasons.join(' ') ?? 'no boundary'}
                    </li>
                  ))}
                  {invalidRoutes.slice(0, 40).map((r) => (
                    <li key={'r' + r.layer} className="error">
                      <button type="button" className="tl-link" onClick={() => goLayer(r.layer - 1)}>
                        Layer {r.layer}
                      </button>
                      : {r.issues.join(' ')}
                    </li>
                  ))}
                </ul>
              </details>
            )}
          </section>

          <section>
            <h2>Legend</h2>
            <ul className="tl-legend tiny">
              <li>
                <span className="tl-swatch" style={{ background: 'linear-gradient(90deg,#f0a040,#e8d25a,#7fd962,#a050c8)' }} /> Extrusion (by feature)
              </li>
              <li>
                <span className="tl-swatch" style={{ background: KIND_COLORS[1] }} /> Travel
              </li>
              <li>
                <span className="tl-swatch" style={{ background: KIND_COLORS[2] }} /> Z lift / hop
              </li>
              <li>
                <span className="tl-swatch" style={{ background: '#ff5f5f' }} /> Retraction · <span className="tl-swatch" style={{ background: '#7fd962' }} /> prime
              </li>
              <li>
                <span className="tl-swatch" style={{ background: ROUTE_COLORS.lift }} /> Parking lift · <span className="tl-swatch" style={{ background: ROUTE_COLORS.lower }} /> lower
              </li>
              <li>
                <span className="tl-swatch" style={{ background: ROUTE_COLORS.park }} /> Parking travel · <span className="tl-swatch" style={{ background: ROUTE_COLORS.return }} /> return
              </li>
              <li>
                <span className="tl-swatch" style={{ background: '#fff' }} /> Capture dwell point · <span className="tl-swatch" style={{ background: ROUTE_COLORS.invalid }} /> invalid path
              </li>
              <li>
                <span className="tl-swatch" style={{ background: 'rgba(80,200,120,.5)' }} /> free · <span className="tl-swatch" style={{ background: 'rgba(240,113,120,.6)' }} /> too close · <span className="tl-swatch" style={{ background: 'rgba(90,100,115,.8)' }} /> not allowed
              </li>
            </ul>
          </section>

          <section>
            <h2>Selection</h2>
            {pickInfo ? (
              <div className="tl-pick">
                <strong className="tiny">{pickInfo.title}</strong>
                <dl className="tl-kv">
                  {pickInfo.rows.map(([k, v]) => (
                    <div key={k} className="tl-kv-row">
                      <dt>{k}</dt>
                      <dd className="mono">{v}</dd>
                    </div>
                  ))}
                </dl>
                {pickInfo.code !== null && <pre className="tl-code">{pickInfo.code}</pre>}
              </div>
            ) : (
              <p className="muted tiny">Click a path in the current layer (or a parking route) to inspect its command.</p>
            )}
          </section>

          <section>
            <h2>Export</h2>
            {genBlockers.length > 0 && (
              <ul className="warn-list tl-mini-list">
                {genBlockers.map((b) => (
                  <li key={b} className="error">
                    {b}
                  </li>
                ))}
              </ul>
            )}
            <button type="button" className="primary tl-wide" disabled={genBlockers.length > 0 || genBusy} onClick={runGenerate}>
              {genBusy ? 'Generating & validating…' : genCurrent ? 'Regenerate & validate' : 'Generate & validate'}
            </button>
            {genError && <p className="tl-err tiny">{genError}</p>}
            {gen && !genCurrent && <p className="tl-warn tiny">The plan changed — the generated output is no longer current.</p>}
            {genCurrent && (
              <>
                <ul className="tl-checks-list">
                  {genCurrent.report.checks.map((c) => (
                    <li key={c.name} className={c.ok ? 'ok' : 'bad'}>
                      <span aria-hidden="true">{c.ok ? '✓' : '✗'}</span>
                      <span>
                        <strong>{c.name}</strong> <span className="muted">{c.detail}</span>
                      </span>
                    </li>
                  ))}
                </ul>
                <dl className="tl-kv tl-mt">
                  <dt>Output</dt>
                  <dd title={genCurrent.fileName}>{genCurrent.fileName}</dd>
                  <dt>Size</dt>
                  <dd>
                    {mb(genCurrent.bytes.length)} (+{genCurrent.insertedBytes.toLocaleString()} bytes)
                  </dd>
                  <dt>Frames</dt>
                  <dd>
                    {genCurrent.report.captures.length} at {settings.fps} fps
                  </dd>
                  <dt>Profile</dt>
                  <dd>
                    {profile.id} rev {profile.rev}
                  </dd>
                  <dt>Source SHA</dt>
                  <dd className="mono tl-hash" title={sha}>
                    {sha.slice(0, 16)}…
                  </dd>
                  <dt>Output SHA</dt>
                  <dd className="mono tl-hash" title={genCurrent.sha256}>
                    {genCurrent.sha256.slice(0, 16)}…
                  </dd>
                  <dt>Changes</dt>
                  <dd>
                    1 header + {genCurrent.report.captures.length} parking blocks inserted
                    {genCurrent.endOffsetChanges.length ? `, ${genCurrent.endOffsetChanges.length} END_OFFSET values updated` : ''}; no original command changed.
                  </dd>
                  <dt>Validated in</dt>
                  <dd>{(genCurrent.ms / 1000).toFixed(2)} s</dd>
                </dl>
                <details className="tl-details">
                  <summary className="tiny">Preview: header and first block</summary>
                  <pre className="tl-code tl-block">{genCurrent.headerText + '\n…\n' + genCurrent.previewBlock}</pre>
                </details>
              </>
            )}
            {res && warnings.length > 0 && (
              <>
                <h3 className="tl-sub">Warnings</h3>
                <ul className="warn-list tl-mini-list">
                  {warnings.map((w) => (
                    <li key={w}>{w}</li>
                  ))}
                </ul>
                <label className="check-row tl-mt">
                  <input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} disabled={!genCurrent} />
                  I reviewed these warnings
                </label>
              </>
            )}
            {genCurrent && exportBlockers.length > 0 && (
              <ul className="warn-list tl-mini-list">
                {exportBlockers.map((b) => (
                  <li key={b} className="error">
                    {b}
                  </li>
                ))}
              </ul>
            )}
            <button type="button" className="primary tl-wide tl-mt" disabled={!canExport} onClick={() => void exportFile()}>
              Save G-code
            </button>
            <button type="button" className="tl-wide tl-mt" disabled={!genCurrent} onClick={() => void exportReport()}>
              Save validation report (JSON, optional)
            </button>
            <p className="muted tiny">Print the saved file and import the same file into Dhorix Timelapse Studio. No printer controls here.</p>
          </section>
        </aside>
      </div>
    </div>
  );
}
