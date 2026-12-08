import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { NumberInput } from '../components/NumberInput';
import { CouplingViewport, type CouplingPose, type ViewPreset } from '../components/hirth/CouplingViewport';
import { ToothProfileChart } from '../components/hirth/ToothProfileChart';
import { FusionGuide } from '../components/hirth/FusionGuide';
import { saveFile } from '../core/platform';
import { calculateHirth } from '../core/hirth/calculate';
import { BOLT_PRESETS, DEFAULT_HIRTH, HIRTH_BOUNDS, HIRTH_PRESETS } from '../core/hirth/defaults';
import { buildCouplingMesh, checkTopology } from '../core/hirth/meshBuilder';
import { nearestIndex, normalizeIndex } from '../core/hirth/assembly';
import { validateHirth } from '../core/hirth/validate';
import type { HirthDerived, HirthParameters, MeshData, PitchDimensions, PreviewMode } from '../core/hirth/types';
import '../App.css';

const STORAGE_KEY = 'dhorix.hirth.params.v1';
const RAD = Math.PI / 180;

function loadParams(): HirthParameters {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return { ...DEFAULT_HIRTH };
    const parsed = JSON.parse(raw) as Partial<HirthParameters>;
    const out = { ...DEFAULT_HIRTH };
    for (const k of Object.keys(DEFAULT_HIRTH) as (keyof HirthParameters)[]) {
      const v = parsed[k];
      if (typeof v === 'number' && Number.isFinite(v)) (out as Record<string, number>)[k] = v;
    }
    if (typeof parsed.loftInnerOffset === 'number') out.loftInnerOffset = parsed.loftInnerOffset;
    if (typeof parsed.loftOuterOffset === 'number') out.loftOuterOffset = parsed.loftOuterOffset;
    return validateHirth(out).valid ? out : { ...DEFAULT_HIRTH };
  } catch {
    return { ...DEFAULT_HIRTH };
  }
}

function useDebounced<T>(value: T, ms: number): T {
  const [v, setV] = useState(value);
  useEffect(() => {
    const id = setTimeout(() => setV(value), ms);
    return () => clearTimeout(id);
  }, [value, ms]);
  return v;
}

const f3 = (x: number) => (Number.isFinite(x) ? x.toFixed(3) : '—');
const f6 = (x: number) => (Number.isFinite(x) ? x.toFixed(6) : '—');

type NumKey = keyof typeof HIRTH_BOUNDS;

export default function HirthCoupling() {
  /** Applied (calculated) parameters — drive results and 3D. */
  const [params, setParams] = useState<HirthParameters>(loadParams);
  /** What the user is typing; applied on "Calculate" (or Enter). */
  const [draft, setDraft] = useState<HirthParameters>(params);
  const [calcNote, setCalcNote] = useState<{ ok: boolean; text: string } | null>(null);
  const [saving, setSaving] = useState(false);
  const [saveNote, setSaveNote] = useState<string | null>(null);
  const [advanced, setAdvanced] = useState(false);
  const [mode, setMode] = useState<PreviewMode>('locked');
  const [indexK, setIndexK] = useState(0);
  const [freeAngleDeg, setFreeAngleDeg] = useState(0);
  /** Lift of the upper half in Locked / Exploded modes (mm). 0 = seated. */
  const [lift, setLift] = useState(0);
  const [wireframe, setWireframe] = useState(false);
  const [section, setSection] = useState(false);
  const [showBolt, setShowBolt] = useState(true);
  const [fitKey, setFitKey] = useState(0);
  const [view, setView] = useState<{ preset: ViewPreset; key: number }>({ preset: 'iso', key: 0 });
  const [snapNote, setSnapNote] = useState<string | null>(null);
  const [centerTab, setCenterTab] = useState<'3d' | 'fusion'>('3d');

  // Validation + calculations: immediate.
  const validation = useMemo(() => validateHirth(params), [params]);
  const [lastValid, setLastValid] = useState<HirthParameters | null>(() => (validateHirth(params).valid ? params : null));
  if (validation.valid && lastValid !== params) setLastValid(params);
  const stale = !validation.valid;
  const shownParams = validation.valid ? params : lastValid;
  const derived: HirthDerived | null = useMemo(() => (shownParams ? calculateHirth(shownParams) : null), [shownParams]);

  // Geometry: debounced, rebuilt only for valid design changes.
  const meshParams = useDebounced(lastValid, 100);
  const mesh: MeshData | null = useMemo(() => (meshParams ? buildCouplingMesh(meshParams) : null), [meshParams]);
  const topo = useMemo(() => (mesh ? checkTopology(mesh) : null), [mesh]);

  useEffect(() => {
    const id = setTimeout(() => {
      try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(params));
      } catch {
        /* storage unavailable */
      }
    }, 300);
    return () => clearTimeout(id);
  }, [params]);

  const draftValidation = useMemo(() => validateHirth(draft), [draft]);
  const dirty = useMemo(() => JSON.stringify(draft) !== JSON.stringify(params), [draft, params]);
  const errorsFor = (k: keyof HirthParameters) => draftValidation.issues.filter((i) => i.field === k && i.level === 'error');
  const set = <K extends keyof HirthParameters>(k: K, v: HirthParameters[K]) => {
    setDraft((p) => ({ ...p, [k]: v }));
    setCalcNote(null);
  };
  /** Apply both the form and the calculated state at once (presets / reset). */
  const applyAll = (next: HirthParameters) => {
    setDraft(next);
    setParams(next);
    setCalcNote(null);
  };
  const saveImage = async () => {
    if (!shownParams || !derived) return;
    setSaving(true);
    setSaveNote(null);
    try {
      const { buildHirthSheetPng, sheetFileName } = await import('../components/hirth/hirthSheet');
      const png = await buildHirthSheetPng(shownParams, derived);
      const saved = await saveFile(png, sheetFileName(shownParams), 'image/png');
      if (saved) setSaveNote(dirty ? 'Image saved (last calculated values — press Calculate to include your edits).' : 'Image saved.');
    } catch (err) {
      setSaveNote(err instanceof Error ? err.message : 'Could not save the image.');
    } finally {
      setSaving(false);
    }
  };
  const calculate = () => {
    const next = draft;
    const res = validateHirth(next);
    if (!res.valid) {
      const n = res.issues.filter((i) => i.level === 'error').length;
      setCalcNote({ ok: false, text: `${n} input error${n === 1 ? '' : 's'} — fix the highlighted fields, then calculate again.` });
      return;
    }
    setParams({ ...next });
    setCalcNote({ ok: true, text: `Calculated ${new Date().toLocaleTimeString()}` });
  };

  const pitchDeg = derived?.pitchDeg ?? 10;
  const release = derived?.recommendedReleaseTravel ?? 2;
  const maxLift = Math.max(2 * (shownParams?.bodyThickness ?? 12), 20);
  const minRelease = derived?.minReleaseTravel ?? 0;
  const N = meshParams?.toothCount ?? params.toothCount;

  const pose: CouplingPose = useMemo(() => {
    const P = pitchDeg * RAD;
    switch (mode) {
      case 'single':
        return { lift: 0, angle: 0 };
      case 'locked':
      case 'exploded':
        return { lift, angle: indexK * P };
      case 'adjusting':
        return { lift: release, angle: freeAngleDeg * RAD };
    }
  }, [mode, indexK, freeAngleDeg, lift, release, pitchDeg]);

  const startAdjust = () => {
    setFreeAngleDeg(indexK * pitchDeg);
    setMode('adjusting');
    setSnapNote(null);
  };
  const closeAndSnap = () => {
    if (!meshParams) return;
    const k = nearestIndex(meshParams, freeAngleDeg * RAD);
    setIndexK(k);
    setFreeAngleDeg(k * pitchDeg);
    setLift(0);
    setMode('locked');
    setSnapNote(`Snapped to index ${normalizeIndex(meshParams, k)} (${f3(normalizeIndex(meshParams, k) * pitchDeg)}°) before closing.`);
  };
  const stepIndex = (delta: number) => {
    setIndexK((k) => k + delta);
    setSnapNote(null);
  };
  const displayIndex = ((indexK % N) + N) % N;

  const selectMode = (m: PreviewMode) => {
    if (m === 'adjusting') return startAdjust();
    if (m === 'locked' && mode === 'adjusting') return closeAndSnap();
    if (m === 'locked') setLift(0);
    if (m === 'exploded') setLift((l) => Math.max(l, Math.min(maxLift, release * 2.5)));
    setMode(m);
  };
  /** Set lift from the slider / quick buttons; 0 = Locked, > 0 = Exploded. */
  const applyLift = (v: number) => {
    const next = Math.max(0, Math.min(maxLift, v));
    setLift(next);
    setMode(next > 0 ? 'exploded' : 'locked');
  };
  const liftState =
    lift <= 1e-9
      ? { cls: 'hirth-ok', text: 'Seated — flanks in contact' }
      : lift < minRelease
        ? { cls: 'hirth-warn', text: `Teeth still overlap — lift ≥ ${f3(minRelease)} mm to rotate` }
        : { cls: 'hirth-ok', text: 'Teeth clear — free to rotate' };

  const field = (k: NumKey, label: string, unit: string, hint?: ReactNode) => {
    const errs = errorsFor(k);
    const b = HIRTH_BOUNDS[k];
    return (
      <label className={errs.length ? 'hirth-field has-error' : 'hirth-field'}>
        <span className="hirth-field-label">
          {label} <span className="muted">{unit}</span>
        </span>
        <NumberInput
          value={draft[k]}
          step={b.step}
          decimals={b.integer ? 0 : undefined}
          onChange={(v) => set(k, v)}
          title={`${b.min} – ${b.max}`}
        />
        {hint && !errs.length && <span className="hirth-hint">{hint}</span>}
        {errs.map((e) => (
          <span key={e.message} className="hirth-err">
            {e.message}
          </span>
        ))}
      </label>
    );
  };

  const boltPreset = BOLT_PRESETS.find((b) => b.diameter === draft.boltDiameter)?.label ?? 'custom';
  const warnings = draftValidation.issues.filter((i) => i.level !== 'error' || !i.field);
  const globalErrors = draftValidation.issues.filter((i) => i.level === 'error');

  return (
    <div className="app tool-hirth">
      <header className="topbar">
        <div className="brand">
          <span className="brand-mark" style={{ background: 'linear-gradient(145deg, #e0a050, #b0662a)' }}>
            HC
          </span>
          <div>
            <h1>Hirth Coupling</h1>
            <p>Indexed face-serrated joint · enter dimensions, verify in 3D</p>
          </div>
        </div>
        <div className="top-actions">
          {saveNote && <span className="hirth-save-note tiny muted" role="status">{saveNote}</span>}
          <button
            type="button"
            className="primary"
            disabled={!derived || saving}
            onClick={() => void saveImage()}
            title="Save one PNG with all inputs, calculated values and the Fusion 360 drawings"
          >
            {saving ? 'Saving…' : 'Save image'}
          </button>
          <select
            aria-label="Load preset"
            value=""
            onChange={(e) => {
              const pr = HIRTH_PRESETS.find((x) => x.id === e.target.value);
              if (pr) {
                applyAll({ ...pr.params });
                setIndexK(0);
                setFitKey((k) => k + 1);
              }
            }}
          >
            <option value="">Load preset…</option>
            {HIRTH_PRESETS.map((pr) => (
              <option key={pr.id} value={pr.id}>
                {pr.label} — {pr.description}
              </option>
            ))}
          </select>
          <button
            type="button"
            onClick={() => {
              applyAll({ ...DEFAULT_HIRTH });
              setMode('locked');
              setIndexK(0);
              setLift(0);
              setWireframe(false);
              setSection(false);
              setShowBolt(true);
              setFitKey((k) => k + 1);
            }}
          >
            Reset all
          </button>
        </div>
      </header>

      <div className="workspace workspace-hirth">
        {/* ---------------- Parameters ---------------- */}
        <form
          className="panel left"
          aria-label="Parameters"
          onSubmit={(e) => {
            e.preventDefault();
            (document.activeElement as HTMLElement | null)?.blur?.();
            calculate();
          }}
        >
          <section>
            <h2>Tooth ring</h2>
            <div className="grid2">
              {field('outerDiameter', 'Outer Ø D', 'mm')}
              {field('innerToothDiameter', 'Inner tooth Ø Di', 'mm')}
              {field('bodyThickness', 'Thickness T', 'mm')}
              {field('toothCount', 'Teeth N', '', derived ? `${f3(derived.pitchDeg)}° per step` : undefined)}
              {field('toothDepth', 'Tooth depth H', 'mm')}
              {field('hubRecess', 'Hub recess R', 'mm', 'must exceed H')}
            </div>
          </section>
          <section>
            <h2>Bolt</h2>
            <div className="grid2">
              <label className="hirth-field">
                <span className="hirth-field-label">Bolt size</span>
                <select
                  value={boltPreset}
                  onChange={(e) => {
                    const b = BOLT_PRESETS.find((x) => x.label === e.target.value);
                    if (b) set('boltDiameter', b.diameter);
                  }}
                >
                  {BOLT_PRESETS.map((b) => (
                    <option key={b.label} value={b.label}>
                      {b.label}
                    </option>
                  ))}
                  <option value="custom" disabled>
                    Custom
                  </option>
                </select>
              </label>
              {field('boltDiameter', 'Bolt Ø B', 'mm')}
              {field('boreAllowance', 'Bore clearance Cb', 'mm', 'diametral')}
              <div className="hirth-readonly">
                <span className="muted tiny">Bore Ø Db (derived)</span>
                <strong className="mono">{f3(draft.boltDiameter + draft.boreAllowance)} mm</strong>
              </div>
            </div>
            <button type="submit" className={dirty ? 'primary wide hirth-calc' : 'wide hirth-calc'}>
              {dirty ? 'Calculate ⏎' : 'Calculate'}
            </button>
            <p className={calcNote ? (calcNote.ok ? 'hirth-calc-note hirth-ok' : 'hirth-calc-note hirth-bad') : 'hirth-calc-note muted'} role="status">
              {calcNote ? calcNote.text : dirty ? 'Inputs changed — press Calculate (or Enter) to update results and 3D.' : 'Results are up to date.'}
            </p>
          </section>
          <section>
            <button type="button" className="hirth-collapse" aria-expanded={advanced} onClick={() => setAdvanced((a) => !a)}>
              {advanced ? '▾' : '▸'} Advanced profile & print
            </button>
            {advanced && (
              <div className="grid2" style={{ marginTop: '0.5rem' }}>
                {field('flatFraction', 'Flat fraction f', '× pitch', '0.02 – 0.25')}
                {field('tipTrim', 'Tip trim Ct', 'mm', 'crest clearance')}
                {field('nozzleDiameter', 'Nozzle', 'mm', 'advisory only')}
                {field('segmentsPerTooth', 'Segments / tooth M', '', 'even, 4 – 32')}
                <label className="check hirth-span2">
                  <input
                    type="checkbox"
                    checked={draft.loftInnerOffset != null}
                    onChange={(e) =>
                      setDraft((p) =>
                        e.target.checked && derived
                          ? { ...p, loftInnerOffset: derived.loft.innerOffset, loftOuterOffset: derived.loft.outerOffset }
                          : { ...p, loftInnerOffset: undefined, loftOuterOffset: undefined }
                      )
                    }
                  />
                  Custom Fusion 360 planes (A1 / A2)
                </label>
                {draft.loftInnerOffset != null && (
                  <>
                    <label className="hirth-field">
                      <span className="hirth-field-label">A1 <span className="muted">mm</span></span>
                      <NumberInput value={draft.loftInnerOffset} step={0.5} onChange={(v) => set('loftInnerOffset', v)} />
                    </label>
                    <label className="hirth-field">
                      <span className="hirth-field-label">A2 <span className="muted">mm</span></span>
                      <NumberInput value={draft.loftOuterOffset ?? 0} step={0.5} onChange={(v) => set('loftOuterOffset', v)} />
                    </label>
                  </>
                )}
              </div>
            )}
          </section>
          <section>
            <h2>Checks</h2>
            {globalErrors.length === 0 && warnings.length === 0 && <p className="muted tiny">No issues.</p>}
            <ul className="warn-list hirth-issues">
              {globalErrors.map((i) => (
                <li key={i.message} className="error">
                  {i.message}
                  {i.fix && <div className="hirth-fix">→ {i.fix}</div>}
                </li>
              ))}
              {warnings
                .filter((i) => i.level !== 'error')
                .map((i) => (
                  <li key={i.message} className={i.level === 'info' ? 'info' : ''}>
                    {i.message}
                    {i.fix && <div className="hirth-fix">→ {i.fix}</div>}
                  </li>
                ))}
            </ul>
            <p className="muted tiny">
              Geometry tool only — not a strength calculation. Print a test pair and check it under a dummy load before relying on it.
            </p>
          </section>
        </form>

        {/* ---------------- Viewport ---------------- */}
        <main className="viewport-wrap hirth-main">
          <div className="hirth-toolbar" role="toolbar" aria-label="Preview">
            <div className="hirth-seg hirth-tabs" role="tablist" aria-label="Centre view">
              <button type="button" role="tab" aria-selected={centerTab === '3d'} className={centerTab === '3d' ? 'primary' : ''} onClick={() => setCenterTab('3d')}>
                3D view
              </button>
              <button type="button" role="tab" aria-selected={centerTab === 'fusion'} className={centerTab === 'fusion' ? 'primary' : ''} onClick={() => setCenterTab('fusion')}>
                Fusion 360 guide
              </button>
            </div>
            {centerTab === '3d' && (
            <>
            <div className="hirth-seg" role="radiogroup" aria-label="Preview mode">
              {(
                [
                  ['single', 'Single'],
                  ['locked', 'Locked'],
                  ['exploded', 'Exploded'],
                  ['adjusting', 'Adjust'],
                ] as [PreviewMode, string][]
              ).map(([m, label]) => (
                <button
                  key={m}
                  type="button"
                  role="radio"
                  aria-checked={mode === m}
                  className={mode === m ? 'primary' : ''}
                  onClick={() => selectMode(m)}
                >
                  {label}
                </button>
              ))}
            </div>
            <div className="hirth-seg" aria-label="Camera">
              <button type="button" onClick={() => setView((v) => ({ preset: 'iso', key: v.key + 1 }))}>Iso</button>
              <button type="button" onClick={() => setView((v) => ({ preset: 'top', key: v.key + 1 }))}>Top</button>
              <button type="button" onClick={() => setView((v) => ({ preset: 'front', key: v.key + 1 }))}>Front</button>
            </div>
            <label className="check">
              <input type="checkbox" checked={section} onChange={(e) => setSection(e.target.checked)} /> Section
            </label>
            <label className="check">
              <input type="checkbox" checked={wireframe} onChange={(e) => setWireframe(e.target.checked)} /> Wireframe
            </label>
            {mode !== 'single' && (
              <label className="check">
                <input type="checkbox" checked={showBolt} onChange={(e) => setShowBolt(e.target.checked)} /> Bolt
              </label>
            )}
            </>
            )}
          </div>

          <div className="viewport-stage hirth-stage">
            <CouplingViewport
              mesh={mesh}
              params={meshParams}
              mode={mode}
              pose={pose}
              releaseTravel={release}
              wireframe={wireframe}
              section={section}
              showBolt={showBolt}
              fitKey={fitKey}
              view={view}
            />
            {centerTab === 'fusion' && derived && shownParams && (
              <div className="hirth-guide-wrap">
                <FusionGuide params={shownParams} derived={derived} />
              </div>
            )}
            {stale && (
              <div className="hirth-stale" role="status">
                Input invalid — showing the last valid geometry. Fix the highlighted fields to update.
              </div>
            )}
          </div>

          {mode !== 'single' && centerTab === '3d' && (
            <div className="hirth-assembly">
              {(mode === 'locked' || mode === 'exploded') && (
                <div className="hirth-index">
                  <button type="button" onClick={() => stepIndex(-1)} aria-label="Previous indexed position">
                    −
                  </button>
                  <div className="hirth-index-read">
                    <span className="muted tiny">Index position</span>
                    <strong className="mono">
                      {displayIndex} / {N} · {f3(displayIndex * pitchDeg)}°
                    </strong>
                  </div>
                  <button type="button" onClick={() => stepIndex(1)} aria-label="Next indexed position">
                    +
                  </button>
                  <span className="muted tiny">Lift → rotate → reseat, never through engaged teeth.</span>
                </div>
              )}
              {(mode === 'locked' || mode === 'exploded') && (
                <label className="slider-field hirth-slider">
                  <span>
                    Lift upper part <span className="mono">{f3(lift)} mm</span>{' '}
                    <span className={`tiny ${liftState.cls}`}>· {liftState.text}</span>
                  </span>
                  <input
                    type="range"
                    min={0}
                    max={maxLift}
                    step={0.05}
                    value={Math.min(lift, maxLift)}
                    onChange={(e) => applyLift(parseFloat(e.target.value))}
                    aria-label="Lift the upper half"
                  />
                  <span className="hirth-lift-marks tiny muted">
                    <button type="button" onClick={() => applyLift(0)}>Seat</button>
                    <button type="button" onClick={() => applyLift(minRelease)}>Min release {f3(minRelease)}</button>
                    <button type="button" onClick={() => applyLift(release)}>Recommended {f3(release)}</button>
                    <button type="button" onClick={() => applyLift(release * 5)}>Open wide</button>
                  </span>
                </label>
              )}
              {mode === 'adjusting' && (
                <>
                  <label className="slider-field hirth-slider">
                    <span>
                      Free angle <span className="mono">{f3(freeAngleDeg)}°</span>{' '}
                      <span className="muted tiny">(lifted {f3(release)} mm)</span>
                    </span>
                    <input
                      type="range"
                      min={-180}
                      max={180}
                      step={0.1}
                      value={freeAngleDeg}
                      onChange={(e) => setFreeAngleDeg(parseFloat(e.target.value))}
                    />
                  </label>
                  <button type="button" className="primary" onClick={closeAndSnap}>
                    Close & snap to nearest index
                  </button>
                </>
              )}
              {snapNote && <span className="muted tiny">{snapNote}</span>}
            </div>
          )}
        </main>

        {/* ---------------- Results ---------------- */}
        <aside className="panel right hirth-results" aria-label="Calculated dimensions">
          {!derived ? (
            <p className="muted">Enter valid dimensions to see results.</p>
          ) : (
            <>
              {stale && <p className="hirth-stale-inline">Showing last valid values.</p>}
              <section>
                <h2>Indexing</h2>
                <div className="hirth-hero">
                  <div>
                    <strong className="mono">{f3(derived.pitchDeg)}°</strong>
                    <span className="muted tiny">per step · {shownParams!.toothCount} positions</span>
                  </div>
                  <div>
                    <strong className="mono">{f3(derived.minReleaseTravel)}</strong>
                    <span className="muted tiny">mm min. lift to rotate</span>
                  </div>
                </div>
              </section>
              <section>
                <h2>Basic geometry</h2>
                <dl className="kv mono-dd">
                  <dt>Bolt bore Ø / r</dt>
                  <dd>{f3(derived.boreDiameter)} / {f3(derived.boreRadius)} mm</dd>
                  <dt>Inner / mean / outer r</dt>
                  <dd>{f3(derived.innerRadius)} / {f3(derived.meanRadius)} / {f3(derived.outerRadius)} mm</dd>
                  <dt>Tooth ring width</dt>
                  <dd>{f3(derived.radialWidth)} mm</dd>
                  <dt>Mating phase</dt>
                  <dd>{f3(derived.matingPhaseDeg)}°</dd>
                  <dt>Projected ring area</dt>
                  <dd>{f3(derived.projectedRingArea)} mm²</dd>
                </dl>
              </section>
              <section>
                <h2>Heights (from bottom)</h2>
                <dl className="kv mono-dd">
                  <dt>Theoretical crest T</dt>
                  <dd>{f3(shownParams!.bodyThickness)} mm</dd>
                  <dt>Actual crest T − Ct</dt>
                  <dd>{f3(derived.crestZ)} mm</dd>
                  <dt>Tooth root T − H</dt>
                  <dd>{f3(derived.rootZ)} mm</dd>
                  <dt>Hub face T − R</dt>
                  <dd>{f3(derived.hubZ)} mm</dd>
                  <dt>Actual tooth depth</dt>
                  <dd>{f3(derived.actualDepth)} mm</dd>
                  <dt>Root / crest flat</dt>
                  <dd>{f3(derived.rootFlatFraction)} / {f3(derived.crestFlatFraction)} × pitch</dd>
                </dl>
              </section>
              <section>
                <h2>Tooth profile</h2>
                <ToothProfileChart params={shownParams!} derived={derived} />
              </section>
              <section>
                <h2>Pitch at radius (mm)</h2>
                <PitchTable rows={[['Inner', derived.inner], ['Mean', derived.mean], ['Outer', derived.outer]]} />
                <p className="muted tiny">Flank angle is from the local tangent and varies with radius.</p>
              </section>
              <section>
                <h2>Assembly</h2>
                <dl className="kv mono-dd">
                  <dt>Locked pair height</dt>
                  <dd>{f3(derived.lockedHeight)} mm</dd>
                  <dt>Hub face gap</dt>
                  <dd>{f3(derived.hubFaceGap)} mm</dd>
                  <dt>Crest–root clearance</dt>
                  <dd>{f3(derived.crestRootClearance)} mm</dd>
                  <dt>Min. release travel</dt>
                  <dd>{f3(derived.minReleaseTravel)} mm</dd>
                  <dt>Recommended travel</dt>
                  <dd>{f3(derived.recommendedReleaseTravel)} mm</dd>
                </dl>
              </section>
              <section>
                <h2>Fusion 360 construction (legacy)</h2>
                <dl className="kv mono-dd">
                  <dt>Plane A1 / A2</dt>
                  <dd>
                    {f3(derived.loft.innerOffset)} / {f3(derived.loft.outerOffset)} mm
                    {derived.loft.innerFallback ? ' (A1 = ri/2)' : ''}
                  </dd>
                  <dt>Triangle width @A1</dt>
                  <dd>{f6(derived.loft.innerWidth)} mm</dd>
                  <dt>Triangle width @A2</dt>
                  <dd>{f6(derived.loft.outerWidth)} mm</dd>
                  <dt>Triangle height</dt>
                  <dd>{f3(derived.loft.height)} mm</dd>
                  <dt>Plane spacing</dt>
                  <dd>{f3(derived.loft.spacing)} mm</dd>
                  <dt>Pattern</dt>
                  <dd>{derived.loft.patternCount} × 360°</dd>
                </dl>
                <p className="muted tiny">
                  Sharp triangular loft-cut reference. It is close to, but not exactly, the flat/trimmed profile shown in 3D.
                </p>
              </section>
              {topo && (
                <section>
                  <h2>Mesh check</h2>
                  <dl className="kv mono-dd">
                    <dt>Watertight</dt>
                    <dd className={topo.closed && topo.degenerateTriangles === 0 ? 'hirth-ok' : 'hirth-bad'}>
                      {topo.closed && topo.degenerateTriangles === 0 ? 'yes' : `no (${topo.badEdges} open edges)`}
                    </dd>
                    <dt>Euler V − E + F</dt>
                    <dd>{topo.euler} (ring with one bore = 0)</dd>
                    <dt>Volume</dt>
                    <dd>{(topo.volume / 1000).toFixed(3)} cm³</dd>
                    <dt>Vertices / triangles</dt>
                    <dd>
                      {topo.vertices.toLocaleString()} / {topo.triangles.toLocaleString()}
                    </dd>
                  </dl>
                </section>
              )}
            </>
          )}
        </aside>
      </div>

      <footer className="statusbar">
        <span>
          {stale
            ? 'Invalid input — preview frozen at last valid geometry'
            : `D${f3(params.outerDiameter)} · Di${f3(params.innerToothDiameter)} · T${f3(params.bodyThickness)} · N${params.toothCount} · H${f3(params.toothDepth)}`}
        </span>
        <span className="muted">Z is the bolt axis · grid 1 mm / 10 mm</span>
      </footer>
    </div>
  );
}

function PitchTable({ rows }: { rows: [string, PitchDimensions][] }) {
  return (
    <div className="hirth-table-wrap">
      <table className="hirth-table">
        <thead>
          <tr>
            <th></th>
            {rows.map(([l, d]) => (
              <th key={l}>
                {l}
                <span className="muted"> r{d.radius.toFixed(2)}</span>
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {(
            [
              ['Arc pitch', 'arcPitch'],
              ['Chord pitch', 'chordPitch'],
              ['Tangent pitch', 'tangentPitch'],
              ['Root flat arc', 'rootFlatArc'],
              ['Crest flat arc', 'crestFlatArc'],
              ['Flank run', 'nominalFlankRun'],
            ] as [string, keyof PitchDimensions][]
          ).map(([label, key]) => (
            <tr key={key}>
              <th scope="row">{label}</th>
              {rows.map(([l, d]) => (
                <td key={l}>{f3(d[key])}</td>
              ))}
            </tr>
          ))}
          <tr>
            <th scope="row">Flank angle</th>
            {rows.map(([l, d]) => (
              <td key={l}>{d.flankAngleDeg.toFixed(2)}°</td>
            ))}
          </tr>
        </tbody>
      </table>
    </div>
  );
}
