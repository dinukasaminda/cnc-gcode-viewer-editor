import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type * as THREE from 'three';
import { MeshViewer3D, type SurfaceHitEvent, type ViewerPart } from '../components/MeshViewer3D';
import { NumberInput } from '../components/NumberInput';
import {
  NativeDialog,
  ScreeningDialog,
  UnitsDialog,
  type ScreeningSettings,
} from '../components/optimizer/OptimizerDialogs';
import {
  ModelReport,
  OverhangResults,
  ScreeningResults,
  SuggestionResults,
  SymmetryResults,
} from '../components/optimizer/OptimizerResults';
import {
  CustomServoDialog,
  LegControls,
  LegDrawingView,
  LegExportDialog,
  GaitExportDialog,
  LegOptimizeDialog,
  LegResults,
} from '../components/optimizer/LegDesigner';
import { saveFusionParameters, saveLegDesignJson, useLegDesign } from '../components/optimizer/useLegDesign';
import { formatNum } from '../core/format';
import {
  NATIVE_TARGETS,
  baseName,
  extensionOf,
  fetchMeshGeometry,
  optimizer,
  overhangColor,
  pickModelPath,
  pickSavePath,
  stemOf,
  symmetryColor,
  withFaceColors,
  type InputUnit,
  type ModelSummary,
  type NativeStatus,
  type NativeTarget,
  type OrientOp,
  type OverhangResult,
  type ScreeningReport,
  type SuggestReport,
  type SymmetryResult,
} from '../core/optimizer';
import { isDesktop, saveFile } from '../core/platform';
import '../App.css';

/** Desktop workflow order (optimizer/docs/WORKFLOW.md). */
const STAGES = [
  { id: 'model', label: 'Model' },
  { id: 'optimize', label: 'Optimization' },
  { id: 'inspect', label: 'Inspection' },
  { id: 'structure', label: 'Structural Analysis' },
  { id: 'printer', label: 'Printer Parameters' },
  { id: 'export', label: 'Export' },
] as const;
type StageId = (typeof STAGES)[number]['id'];

/** Optimization stage categories: each owns its controls, viewport and results. */
const OPT_CATEGORIES = [
  { id: 'orientation', label: 'Print orientation', hint: 'Rank rigid poses for overhang and build height.' },
  { id: 'supports', label: 'Overhang & supports', hint: 'Map overhangs, bridges and support landings.' },
  { id: 'leg', label: 'Robot leg mechanism', hint: 'Size leg links and servos; export CAD drawings.' },
  { id: 'stack', label: 'Objective stack', hint: 'Ordered objectives with history (native window).' },
] as const;
type OptCategory = (typeof OPT_CATEGORIES)[number]['id'];

const PRINTERS = {
  a1mini: { label: 'Bambu Lab A1 mini', bed: [180, 180, 180] as [number, number, number] },
  ender3v3plus: { label: 'Creality Ender-3 V3 Plus', bed: [300, 300, 330] as [number, number, number] },
  custom: { label: 'Custom envelope', bed: null },
};
type PrinterId = keyof typeof PRINTERS;

type Overlay = 'none' | 'overhang' | 'symmetry';

const MODEL_COLOR = 0x9fb3c8;
const NO_POINTS: never[] = [];

export default function PrintOptimizer() {
  const desktop = isDesktop();
  const [model, setModel] = useState<ModelSummary | null>(null);
  const [geometry, setGeometry] = useState<THREE.BufferGeometry | null>(null);
  const [resetKey, setResetKey] = useState(0);
  const [stage, setStage] = useState<StageId>(desktop ? 'model' : 'optimize');
  const [category, setCategory] = useState<OptCategory>(desktop ? 'orientation' : 'leg');
  const leg = useLegDesign();
  const [sheetIndex, setSheetIndex] = useState(0);
  const [legDialog, setLegDialog] = useState<'optimize' | 'export' | 'servo' | 'gait' | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [status, setStatus] = useState(
    desktop ? 'Open an STL, OBJ or 3MF model to start.' : 'Robot leg designer — model tools need the desktop app.'
  );
  const [error, setError] = useState<string | null>(null);

  const [printer, setPrinter] = useState<PrinterId>('a1mini');
  const [bedMm, setBedMm] = useState<[number, number, number]>(PRINTERS.a1mini.bed);
  const [overhangAngle, setOverhangAngle] = useState(45);
  const [maxBridge, setMaxBridge] = useState(20);
  const [screenCount, setScreenCount] = useState(24);
  const [seed, setSeed] = useState(42);
  const [angles, setAngles] = useState<[number, number, number]>([0, 0, 0]);
  const [picking, setPicking] = useState(false);
  const [wireframe, setWireframe] = useState(false);

  const [screening, setScreening] = useState<ScreeningReport | null>(null);
  const [suggestions, setSuggestions] = useState<SuggestReport | null>(null);
  const [overhang, setOverhang] = useState<OverhangResult | null>(null);
  const [symmetry, setSymmetry] = useState<SymmetryResult | null>(null);
  const [overlay, setOverlay] = useState<Overlay>('none');
  const [symAxis, setSymAxis] = useState<'x' | 'y' | 'z'>('x');
  const [symPlane, setSymPlane] = useState<'bounds' | 'centroid' | 'custom'>('bounds');
  const [symOffset, setSymOffset] = useState(0);
  const [symTolerance, setSymTolerance] = useState(0.2);

  const [pendingPath, setPendingPath] = useState<string | null>(null);
  const [screenDialog, setScreenDialog] = useState(false);
  const [nativeTarget, setNativeTarget] = useState<NativeTarget | null>(null);
  const [nativeStatus, setNativeStatus] = useState<NativeStatus | null>(null);

  const geometryRef = useRef<THREE.BufferGeometry | null>(null);

  useEffect(() => {
    if (!picking) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setPicking(false);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [picking]);

  /** Runs one engine call with a busy label; errors land in the status bar. */
  const run = useCallback(async <T,>(label: string, work: () => Promise<T>): Promise<T | undefined> => {
    setBusy(label);
    setError(null);
    try {
      return await work();
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      setError(message);
      setStatus(`${label} failed`);
      return undefined;
    } finally {
      setBusy(null);
    }
  }, []);

  /** New model or pose: refresh the mesh and drop results that described the old pose. */
  const adopt = useCallback(async (summary: ModelSummary, refit: boolean) => {
    const next = await fetchMeshGeometry();
    geometryRef.current?.dispose();
    geometryRef.current = next;
    setGeometry(next);
    setModel(summary);
    setAngles(summary.orientationDeg);
    setScreening(null);
    setSuggestions(null);
    setOverhang(null);
    setSymmetry(null);
    setOverlay('none');
    if (refit) setResetKey((k) => k + 1);
  }, []);

  // Reattach to a model kept open by the backend (e.g. after a webview reload).
  useEffect(() => {
    if (!desktop) return;
    void optimizer
      .current()
      .then((summary) => (summary ? adopt(summary, true) : undefined))
      .catch(() => undefined);
    void optimizer.nativeStatus().then(setNativeStatus).catch(() => undefined);
    return () => geometryRef.current?.dispose();
  }, [desktop, adopt]);

  const openPath = async (path: string, units?: InputUnit) => {
    const summary = await run(`Opening ${baseName(path)}`, async () => {
      const s = await optimizer.open(path, units);
      await adopt(s, true);
      return s;
    });
    if (summary) {
      setStatus(`Opened ${summary.name} — ${summary.report.triangle_count.toLocaleString()} triangles.`);
      setStage('model');
    }
  };

  const chooseFile = async () => {
    const path = await pickModelPath();
    if (!path) return;
    if (extensionOf(path) === '3mf') void openPath(path);
    else setPendingPath(path);
  };

  const orient = async (op: OrientOp, label: string) => {
    const summary = await run(label, async () => {
      const s = await optimizer.orient(op);
      await adopt(s, false);
      return s;
    });
    if (summary) setStatus(`${label}: ${summary.orientationDeg.map((a) => `${formatNum(a, 1)}°`).join(' / ')}`);
  };

  const onSurfaceHit = (ev: SurfaceHitEvent) => {
    if (!picking) return;
    setPicking(false);
    void orient({ kind: 'layFlatAt', point: [ev.point.x, ev.point.y, ev.point.z] }, 'Laid face on bed');
  };

  const runScreening = async (s: ScreeningSettings) => {
    setScreenDialog(false);
    setBedMm(s.bedMm);
    setScreenCount(s.maxCandidates);
    setSeed(s.seed);
    setOverhangAngle(s.overhangAngleDeg);
    const report = await run('Screening orientations', () => optimizer.screen(s));
    if (report) {
      setScreening(report);
      setStatus(`Screened ${report.candidates.length} poses · ${report.pareto_candidate_ids.length} on the Pareto front.`);
    }
  };

  const applyCandidate = async (id: string) => {
    const summary = await run('Applying candidate', async () => {
      const s = await optimizer.applyCandidate(id);
      await adopt(s, false);
      return s;
    });
    if (summary) setStatus(`Applied ${id} as the model orientation.`);
  };

  const runSuggest = async () => {
    const report = await run('Searching free-angle poses', () => optimizer.suggest({ bedMm, overhangAngleDeg: overhangAngle }));
    if (report) {
      setSuggestions(report);
      setStatus(`${report.suggestions.length} pose suggestions from ${report.poses_evaluated} evaluated.`);
    }
  };

  const runOverhang = async () => {
    const result = await run('Mapping overhangs', () =>
      optimizer.overhang({ overhangAngleDeg: overhangAngle, maxBridgeMm: maxBridge })
    );
    if (result) {
      setOverhang(result);
      setOverlay('overhang');
      setStatus(`Overhang ${formatNum(result.overhang.overhang_area_mm2, 0)} mm² · ${result.bridges.spans_mm.length} bridge region(s).`);
    }
  };

  const runSymmetry = async () => {
    const result = await run('Checking symmetry', () =>
      optimizer.symmetry({ axis: symAxis, plane: symPlane, offsetMm: symOffset, toleranceMm: symTolerance })
    );
    if (result) {
      setSymmetry(result);
      setOverlay('symmetry');
      setStatus(`Symmetry: ${formatNum(result.areaWithinTolerance * 100, 1)}% of the surface within ${symTolerance} mm.`);
    }
  };

  const exportGeometry = async (format: 'obj' | '3mf' | 'source', geometryKind: 'posed' | 'source') => {
    if (!model) return;
    const stem = stemOf(model.name);
    const ext = format === 'source' ? extensionOf(model.name) : format;
    const name = format === 'source' ? model.name : `${stem}${geometryKind === 'posed' ? '-optimized' : '-source'}.${ext}`;
    const path = await pickSavePath(name, ext);
    if (!path) return;
    const out = await run('Exporting', () => optimizer.export(path, format, geometryKind));
    if (out) setStatus(`Saved ${baseName(out.path)} (${(out.byteLength / 1024).toFixed(1)} KB).`);
  };

  const exportReport = async () => {
    if (!screening || !model) return;
    const ok = await saveFile(JSON.stringify(screening, null, 2), `${stemOf(model.name)}-screening.json`, 'application/json');
    if (ok) setStatus('Saved screening report.');
  };

  const openNative = async () => {
    if (!nativeTarget) return;
    const target = nativeTarget;
    setNativeTarget(null);
    const path = await run(`Opening ${NATIVE_TARGETS[target].title}`, () => optimizer.openNative(target));
    if (path) setStatus(`${NATIVE_TARGETS[target].title} opened in the Dhorix Print Optimizer window.`);
  };

  const askNative = (target: NativeTarget) => {
    setNativeTarget(target);
    void optimizer.nativeStatus().then(setNativeStatus).catch(() => undefined);
  };

  const choosePrinter = (id: PrinterId) => {
    setPrinter(id);
    const bed = PRINTERS[id].bed;
    if (bed) setBedMm(bed);
  };

  const setBedAxis = (i: number, v: number) => {
    const next = [...bedMm] as [number, number, number];
    next[i] = v;
    setBedMm(next);
    setPrinter('custom');
  };

  const parts = useMemo<ViewerPart[]>(() => {
    if (!geometry) return [];
    const faces = geometry.getAttribute('position').count / 3;
    if (overlay === 'overhang' && overhang && overhang.faceCodes.length === faces) {
      const g = withFaceColors(geometry, (f) => overhangColor(overhang.faceCodes[f], overhang.severity[f]));
      return [{ id: 'model', geometry: g, color: MODEL_COLOR, vertexColors: true }];
    }
    if (overlay === 'symmetry' && symmetry && symmetry.faceDeviationMm.length === faces) {
      const g = withFaceColors(geometry, (f) => symmetryColor(symmetry.faceDeviationMm[f], symTolerance));
      return [{ id: 'model', geometry: g, color: MODEL_COLOR, vertexColors: true }];
    }
    return [{ id: 'model', geometry, color: MODEL_COLOR }];
  }, [geometry, overlay, overhang, symmetry, symTolerance]);

  const stageIndex = STAGES.findIndex((s) => s.id === stage);
  const isBusy = busy != null;
  const posed = model ? model.orientationDeg.some((a) => Math.abs(a) > 1e-9) : false;

  const noModel = !model;
  const legView = stage === 'optimize' && category === 'leg';
  const categoryInfo = OPT_CATEGORIES.find((c) => c.id === category)!;

  const saveLegDesign = async () => {
    const name = await saveLegDesignJson(leg);
    if (name) setStatus(`Saved ${name}.`);
  };

  return (
    <div className="app tool-optimizer">
      <header className="topbar tool-topbar">
        <div className="brand">
          <span className="brand-mark opt-mark">PO</span>
          <div>
            <h1>Print Optimizer</h1>
            <p>{desktop ? 'Model → Optimization → Inspection → Structure → Printer → Export' : 'Robot leg designer (web) — model tools need the desktop app'}</p>
          </div>
        </div>
        <div className="top-actions opt-ribbon">
          <button type="button" className="primary" onClick={() => void chooseFile()} disabled={isBusy || !desktop}>
            Open model…
          </button>
          <div className="opt-stage-picker" role="group" aria-label="Workflow stage">
            <button
              type="button"
              className="icon"
              aria-label="Previous stage"
              disabled={!desktop || stageIndex <= 0}
              onClick={() => setStage(STAGES[stageIndex - 1].id)}
            >
              ◀
            </button>
            <select value={stage} onChange={(e) => setStage(e.target.value as StageId)} aria-label="Stage">
              {STAGES.map((s, i) => (
                <option key={s.id} value={s.id} disabled={!desktop && s.id !== 'optimize'}>
                  {i + 1}. {s.label}
                </option>
              ))}
            </select>
            <button
              type="button"
              className="icon"
              aria-label="Next stage"
              disabled={!desktop || stageIndex >= STAGES.length - 1}
              onClick={() => setStage(STAGES[stageIndex + 1].id)}
            >
              ▶
            </button>
          </div>
          {desktop && (
            <>
              <button type="button" onClick={() => askNative('section')} title="Live section plane in the native window">
                Section analysis ↗
              </button>
              <button type="button" onClick={() => askNative('robotLab')} title="Robot lab in the native window">
                Robot lab ↗
              </button>
            </>
          )}
        </div>
      </header>

      <div className="workspace workspace-optimizer">
        <aside className="panel left">
          <nav className="opt-stage-list" aria-label="Workflow">
            {STAGES.map((s, i) => (
              <button
                key={s.id}
                type="button"
                className={stage === s.id ? 'opt-stage active' : 'opt-stage'}
                onClick={() => setStage(s.id)}
                disabled={!desktop && s.id !== 'optimize'}
                title={!desktop && s.id !== 'optimize' ? 'Desktop app only' : undefined}
              >
                <span className="opt-stage-num">{i + 1}</span>
                {s.label}
              </button>
            ))}
          </nav>

          {stage === 'model' && (
            <>
              <section>
                <h2>Source</h2>
                {model ? (
                  <p className="muted tiny">
                    Source bytes stay untouched; every stage works on the posed copy resting on the bed.
                  </p>
                ) : (
                  <p className="muted tiny">STL and OBJ ask for their unit; 3MF uses its embedded unit.</p>
                )}
                <button type="button" className="wide" onClick={() => void chooseFile()} disabled={isBusy}>
                  {model ? 'Replace model…' : 'Open model…'}
                </button>
              </section>
              <section>
                <h2>Orientation</h2>
                {(['X', 'Y', 'Z'] as const).map((axis, i) => (
                  <div key={axis} className="opt-turn-row">
                    <span className="mono">{axis}</span>
                    <button type="button" disabled={noModel || isBusy} onClick={() => void orient({ kind: 'turn', axis: i as 0 | 1 | 2, degrees: -90 }, `Turned −90° about ${axis}`)}>
                      −90°
                    </button>
                    <button type="button" disabled={noModel || isBusy} onClick={() => void orient({ kind: 'turn', axis: i as 0 | 1 | 2, degrees: 90 }, `Turned +90° about ${axis}`)}>
                      +90°
                    </button>
                    <NumberInput
                      value={angles[i]}
                      step={1}
                      decimals={2}
                      disabled={noModel || isBusy}
                      onChange={(v) => {
                        const next = [...angles] as [number, number, number];
                        next[i] = v;
                        setAngles(next);
                      }}
                    />
                  </div>
                ))}
                <button type="button" className="wide" disabled={noModel || isBusy} onClick={() => void orient({ kind: 'set', rotationDeg: angles }, 'Set exact angles')}>
                  Apply exact angles
                </button>
                <div className="row-actions">
                  <button
                    type="button"
                    className={picking ? 'primary' : ''}
                    disabled={noModel || isBusy}
                    onClick={() => setPicking(!picking)}
                    title="Click a face in the 3D view to put it on the bed"
                  >
                    {picking ? 'Click a face…' : 'Lay face on bed'}
                  </button>
                  <button type="button" disabled={noModel || isBusy} onClick={() => void orient({ kind: 'square' }, 'Squared footprint')}>
                    Square footprint
                  </button>
                  <button type="button" disabled={noModel || isBusy || !posed} onClick={() => void orient({ kind: 'reset' }, 'Reset orientation')}>
                    Reset
                  </button>
                </div>
              </section>
              <section>
                <h2>Bodies</h2>
                <p className="muted tiny">Add / cut boxes, cylinders, spheres and tubes with permission checks.</p>
                <button type="button" className="wide" onClick={() => askNative('model')}>
                  Open body tools ↗
                </button>
              </section>
            </>
          )}

          {stage === 'optimize' && (
            <>
              <div className="opt-categories" role="tablist" aria-label="Optimization category">
                {OPT_CATEGORIES.map((c) => (
                  <button
                    key={c.id}
                    type="button"
                    role="tab"
                    aria-selected={category === c.id}
                    className={category === c.id ? 'opt-category active' : 'opt-category'}
                    disabled={!desktop && c.id !== 'leg'}
                    title={!desktop && c.id !== 'leg' ? 'Desktop app only' : c.hint}
                    onClick={() => setCategory(c.id)}
                  >
                    {c.label}
                  </button>
                ))}
              </div>
              <p className="muted tiny opt-category-hint">{categoryInfo.hint}</p>

              {category === 'orientation' && (
                <>
                  <EnvelopeSection printer={printer} bedMm={bedMm} onPrinter={choosePrinter} onBedAxis={setBedAxis} />
                  <section>
                    <h2>Orientation search</h2>
                    <label>
                      Overhang angle (° from vertical)
                      <NumberInput value={overhangAngle} min={1} max={89} step={1} decimals={1} onChange={setOverhangAngle} />
                    </label>
                    <button type="button" className="primary wide" disabled={noModel || isBusy} onClick={() => setScreenDialog(true)}>
                      Screen 90° orientations…
                    </button>
                    <button type="button" className="wide" disabled={noModel || isBusy} onClick={() => void runSuggest()}>
                      Suggest free-angle poses
                    </button>
                    {noModel && <p className="muted tiny">Open a model first (stage 1).</p>}
                  </section>
                </>
              )}

              {category === 'supports' && (
                <section>
                  <h2>Overhang &amp; supports</h2>
                  <div className="grid2">
                    <label>
                      Overhang angle (°)
                      <NumberInput value={overhangAngle} min={1} max={89} step={1} decimals={1} onChange={setOverhangAngle} />
                    </label>
                    <label>
                      Longest bridge (mm)
                      <NumberInput value={maxBridge} min={0.1} step={1} decimals={1} onChange={setMaxBridge} />
                    </label>
                  </div>
                  <button type="button" className="primary wide" disabled={noModel || isBusy} onClick={() => void runOverhang()}>
                    {overhang ? 'Refresh overhang map' : 'Show overhang map'}
                  </button>
                  {overhang && (
                    <label className="check">
                      <input type="checkbox" checked={overlay === 'overhang'} onChange={(e) => setOverlay(e.target.checked ? 'overhang' : 'none')} />
                      Colour the model
                    </label>
                  )}
                  {noModel && <p className="muted tiny">Open a model first (stage 1).</p>}
                </section>
              )}

              {category === 'leg' && (
                <LegControls
                  leg={leg}
                  onOptimize={() => setLegDialog('optimize')}
                  onExport={() => setLegDialog('export')}
                  onEditServo={() => setLegDialog('servo')}
                />
              )}

              {category === 'stack' && (
                <section>
                  <h2>Objective stack</h2>
                  <p className="muted tiny">
                    Ordered objectives (orientation, supports, material, strength) with undo/redo and a history timeline.
                  </p>
                  <button type="button" className="primary wide" onClick={() => askNative('optimize')}>
                    Open objective stack ↗
                  </button>
                  <p className="muted tiny">Topology optimization lives under Structural Analysis.</p>
                </section>
              )}
            </>
          )}

          {stage === 'inspect' && (
            <>
              <section>
                <h2>Symmetry</h2>
                <div className="grid2">
                  <label>
                    Mirror axis
                    <select value={symAxis} onChange={(e) => setSymAxis(e.target.value as 'x' | 'y' | 'z')}>
                      <option value="x">X</option>
                      <option value="y">Y</option>
                      <option value="z">Z</option>
                    </select>
                  </label>
                  <label>
                    Plane at
                    <select value={symPlane} onChange={(e) => setSymPlane(e.target.value as 'bounds' | 'centroid' | 'custom')}>
                      <option value="bounds">Bounding-box centre</option>
                      <option value="centroid">Surface centroid</option>
                      <option value="custom">Custom offset</option>
                    </select>
                  </label>
                </div>
                {symPlane === 'custom' && (
                  <label>
                    Offset (mm)
                    <NumberInput value={symOffset} step={0.1} decimals={3} onChange={setSymOffset} />
                  </label>
                )}
                <label>
                  Tolerance (mm)
                  <NumberInput value={symTolerance} min={0.001} step={0.05} decimals={3} onChange={setSymTolerance} />
                </label>
                <button type="button" className="primary wide" disabled={noModel || isBusy} onClick={() => void runSymmetry()}>
                  Check symmetry
                </button>
                {symmetry && (
                  <label className="check">
                    <input type="checkbox" checked={overlay === 'symmetry'} onChange={(e) => setOverlay(e.target.checked ? 'symmetry' : 'none')} />
                    Show heatmap
                  </label>
                )}
              </section>
              <section>
                <h2>Turntable &amp; showroom</h2>
                <p className="muted tiny">Turntable, table colour, spotlight, backdrops and render views.</p>
                <button type="button" className="wide" onClick={() => askNative('inspect')}>
                  Open showroom ↗
                </button>
              </section>
            </>
          )}

          {stage === 'structure' && (
            <>
              <section>
                <h2>Structural analysis</h2>
                <p className="muted tiny">{NATIVE_TARGETS.structure.what}</p>
                <button type="button" className="primary wide" onClick={() => askNative('structure')}>
                  Open structural analysis ↗
                </button>
              </section>
              <section>
                <h2>Topology optimization</h2>
                <p className="muted tiny">{NATIVE_TARGETS.topology.what}</p>
                <button type="button" className="wide" onClick={() => askNative('topology')}>
                  Open topology ↗
                </button>
              </section>
              <p className="muted tiny">Structural results are unverified estimates, not stress or strength certificates.</p>
            </>
          )}

          {stage === 'printer' && (
            <>
              <EnvelopeSection printer={printer} bedMm={bedMm} onPrinter={choosePrinter} onBedAxis={setBedAxis} />
              <section>
                <h2>Parameter lists</h2>
                <p className="muted tiny">{NATIVE_TARGETS.printer.what}</p>
                <button type="button" className="primary wide" onClick={() => askNative('printer')}>
                  Open printer parameters ↗
                </button>
              </section>
            </>
          )}

          {stage === 'export' && (
            <>
              <section>
                <h2>Optimized geometry</h2>
                <p className="muted tiny">Current pose resting on the bed, in millimetres.</p>
                <button type="button" className="primary wide" disabled={noModel || isBusy} onClick={() => void exportGeometry('3mf', 'posed')}>
                  Save posed 3MF…
                </button>
                <button type="button" className="wide" disabled={noModel || isBusy} onClick={() => void exportGeometry('obj', 'posed')}>
                  Save posed OBJ…
                </button>
              </section>
              <section>
                <h2>Original</h2>
                <button type="button" className="wide" disabled={noModel || isBusy} onClick={() => void exportGeometry('source', 'source')}>
                  Save exact source copy…
                </button>
                <button type="button" className="wide" disabled={noModel || isBusy} onClick={() => void exportGeometry('3mf', 'source')}>
                  Save source as 3MF (mm)…
                </button>
              </section>
              <section>
                <h2>Robot leg drawings</h2>
                <p className="muted tiny">
                  {leg.state.title} · {leg.servo.name} · {leg.analysis.passed ? 'checks pass' : 'checks fail'}
                </p>
                <button type="button" className="wide" onClick={() => setLegDialog('export')}>
                  Export leg drawings (PDF / PNG / SVG)…
                </button>
                <button type="button" className="wide" onClick={() => void saveLegDesign()}>
                  Save leg design &amp; calculations JSON…
                </button>
                <button
                  type="button"
                  className="wide"
                  onClick={() => void saveFusionParameters(leg).then((name) => name && setStatus(`Saved ${name}.`))}
                >
                  Fusion 360 parameters (CSV / JSON)…
                </button>
                <button type="button" className="wide" onClick={() => setLegDialog('gait')}>
                  Gait servo angles (Arduino .h / CSV / JSON)…
                </button>
              </section>
              <section>
                <h2>Reports &amp; project</h2>
                <button type="button" className="wide" disabled={!screening} onClick={() => void exportReport()}>
                  Save screening report JSON…
                </button>
                <button type="button" className="wide" onClick={() => askNative('export')}>
                  .dpo project &amp; parameter files ↗
                </button>
              </section>
            </>
          )}
        </aside>

        <main className="viewport-wrap">
          <div className="viewport-stage">
            {legView ? (
              <LegDrawingView sheets={leg.sheets} analysis={leg.analysis} index={sheetIndex} onIndex={setSheetIndex} onDesign={leg.setDesign} />
            ) : (
            <MeshViewer3D
              parts={parts}
              wireframe={wireframe}
              resetKey={resetKey}
              upAxis="z"
              bedColor="none"
              pickEnabled={false}
              measureMode={picking ? 'line' : 'off'}
              measurePoints={NO_POINTS}
              onSurfaceHit={onSurfaceHit}
            />
            )}
            {!legView && noModel && !isBusy && desktop && (
              <div className="viewport-empty">
                <p>No model open</p>
                <button type="button" className="primary" onClick={() => void chooseFile()}>
                  Open STL / OBJ / 3MF…
                </button>
              </div>
            )}
            {picking && <div className="opt-pick-banner">Click the face that should rest on the bed · Esc to cancel</div>}
            {busy && <div className="viewport-busy">{busy}…</div>}
          </div>
          {!legView && (
          <div className="opt-view-bar">
            <label className="check">
              <input type="checkbox" checked={wireframe} onChange={(e) => setWireframe(e.target.checked)} />
              Wireframe
            </label>
            <span className="muted tiny">
              Overlay:{' '}
              <select value={overlay} onChange={(e) => setOverlay(e.target.value as Overlay)}>
                <option value="none">None</option>
                <option value="overhang" disabled={!overhang}>
                  Overhang map
                </option>
                <option value="symmetry" disabled={!symmetry}>
                  Symmetry heatmap
                </option>
              </select>
            </span>
            {model && (
              <span className="muted tiny mono">
                pose {model.orientationDeg.map((a) => `${formatNum(a, 1)}°`).join(' · ')}
              </span>
            )}
          </div>
          )}
        </main>

        <aside className="panel right">
          {legView ? (
            <LegResults
              analysis={leg.analysis}
              onUse={(design, label) => {
                leg.setDesign(design);
                setStatus(`Knee actuation: ${label}.`);
              }}
            />
          ) : (
            <>
              {model ? <ModelReport model={model} bedMm={bedMm} /> : <p className="muted tiny">Model diagnostics appear here.</p>}
              {stage === 'optimize' && category === 'orientation' && screening && (
                <ScreeningResults report={screening} busy={isBusy} onApply={(id) => void applyCandidate(id)} onExport={() => void exportReport()} />
              )}
              {stage === 'optimize' && category === 'orientation' && suggestions && (
                <SuggestionResults
                  report={suggestions}
                  busy={isBusy}
                  onApply={(rotationDeg) => void orient({ kind: 'set', rotationDeg }, 'Applied suggestion')}
                />
              )}
              {(stage === 'optimize' ? category === 'supports' : overlay === 'overhang') && overhang && <OverhangResults result={overhang} />}
              {(stage === 'inspect' || overlay === 'symmetry') && symmetry && <SymmetryResults result={symmetry} toleranceMm={symTolerance} />}
            </>
          )}
        </aside>
      </div>

      <footer className="statusbar">
        <span className={error ? 'opt-warn' : undefined} title={error ?? undefined}>
          {error ? `${status}: ${error}` : status}
        </span>
        <span className="muted">
          {legView
            ? `Leg ${leg.analysis.passed ? 'PASS' : 'FAIL'} · ${leg.servo.name} · quasi-static estimate`
            : `${model ? `${model.report.triangle_count.toLocaleString()} tris · ${STAGES[stageIndex].label}` : 'No model'} · geometric proxies, not slicer results`}
        </span>
      </footer>

      {pendingPath && (
        <UnitsDialog
          fileName={baseName(pendingPath)}
          onCancel={() => setPendingPath(null)}
          onConfirm={(unit) => {
            const path = pendingPath;
            setPendingPath(null);
            void openPath(path, unit);
          }}
        />
      )}
      {screenDialog && (
        <ScreeningDialog
          initial={{ bedMm, maxCandidates: screenCount, seed, overhangAngleDeg: overhangAngle }}
          onCancel={() => setScreenDialog(false)}
          onRun={(s) => void runScreening(s)}
        />
      )}
      {legDialog === 'optimize' && (
        <LegOptimizeDialog
          leg={leg}
          onCancel={() => setLegDialog(null)}
          onApply={(design, summary) => {
            leg.setDesign(design);
            setLegDialog(null);
            setStatus(summary);
          }}
        />
      )}
      {legDialog === 'gait' && (
        <GaitExportDialog
          leg={leg}
          onCancel={() => setLegDialog(null)}
          onDone={(message) => {
            setLegDialog(null);
            setStatus(message);
          }}
        />
      )}
      {legDialog === 'export' && (
        <LegExportDialog
          leg={leg}
          current={Math.min(sheetIndex, leg.sheets.length - 1)}
          onCancel={() => setLegDialog(null)}
          onDone={(message) => {
            setLegDialog(null);
            setStatus(message);
          }}
        />
      )}
      {legDialog === 'servo' && (
        <CustomServoDialog
          initial={leg.state.custom}
          onCancel={() => setLegDialog(null)}
          onSave={(custom) => {
            leg.patch({ custom, servoId: 'custom', voltageV: null });
            setLegDialog(null);
            setStatus(`Using ${custom.name}.`);
          }}
        />
      )}
      {nativeTarget && (
        <NativeDialog
          target={nativeTarget}
          status={nativeStatus}
          modelName={model?.name ?? null}
          posed={posed}
          onCancel={() => setNativeTarget(null)}
          onOpen={() => void openNative()}
        />
      )}
    </div>
  );
}

function EnvelopeSection({
  printer,
  bedMm,
  onPrinter,
  onBedAxis,
}: {
  printer: PrinterId;
  bedMm: [number, number, number];
  onPrinter: (id: PrinterId) => void;
  onBedAxis: (i: number, v: number) => void;
}) {
  return (
    <section>
      <h2>Printer envelope</h2>
      <label>
        Printer
        <select value={printer} onChange={(e) => onPrinter(e.target.value as PrinterId)}>
          {(Object.keys(PRINTERS) as PrinterId[]).map((id) => (
            <option key={id} value={id}>
              {PRINTERS[id].label}
            </option>
          ))}
        </select>
      </label>
      <div className="opt-bed-grid">
        {(['X', 'Y', 'Z'] as const).map((axis, i) => (
          <label key={axis}>
            {axis} mm
            <NumberInput value={bedMm[i]} min={1} step={1} decimals={0} onChange={(v) => onBedAxis(i, v)} />
          </label>
        ))}
      </div>
      <p className="muted tiny">User-declared envelope, shared by Optimization and Printer Parameters.</p>
    </section>
  );
}
