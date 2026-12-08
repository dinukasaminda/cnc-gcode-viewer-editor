import { useCallback, useEffect, useMemo, useRef, useState, type PointerEvent as RPointerEvent } from 'react';
import { NumberInput } from '../components/NumberInput';
import {
  DEFAULT_EXPORT,
  TEMPLATES,
  assetFileNames,
  baseName,
  buildTemplate,
  clampRegion,
  drawRegion,
  loadLayout,
  newRegionId,
  outputSize,
  regionColor,
  regionPixels,
  renderRegionBlob,
  saveLayout,
  type CropRegion,
  type ExportSettings,
  type Rotation,
  type TemplateId,
} from '../core/imageAssets';
import { saveFile, saveFiles, saveFilesAsZip, type NamedFile } from '../core/platform';
import '../App.css';

interface SourceImage {
  name: string;
  url: string;
  img: HTMLImageElement;
  w: number;
  h: number;
}

type Handle = 'n' | 's' | 'e' | 'w' | 'ne' | 'nw' | 'se' | 'sw';
type Drag =
  | { kind: 'move'; id: string; px: number; py: number; start: CropRegion }
  | { kind: 'resize'; id: string; handle: Handle; px: number; py: number; start: CropRegion }
  | { kind: 'draw'; id: string; px: number; py: number; created: boolean };

const HANDLES: Handle[] = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'];

function initialLayout() {
  const saved = loadLayout();
  return {
    regions: saved?.regions ?? buildTemplate('sides-grid'),
    settings: saved?.settings ?? DEFAULT_EXPORT,
  };
}

export default function ImageAssets() {
  const [layout] = useState(initialLayout);
  const [regions, setRegions] = useState<CropRegion[]>(layout.regions);
  const [settings, setSettings] = useState<ExportSettings>(layout.settings);
  const [src, setSrc] = useState<SourceImage | null>(null);
  const [selected, setSelected] = useState<string | null>(layout.regions[0]?.id ?? null);
  const [drawTarget, setDrawTarget] = useState<string | null>(null);
  const [template, setTemplate] = useState<TemplateId>('sides-grid');
  const [newName, setNewName] = useState('');
  const [zoom, setZoom] = useState<'fit' | number>('fit');
  const [fit, setFit] = useState({ w: 0, h: 0 });
  const [thumbs, setThumbs] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState('Open an image, then place each crop box.');
  const [dragOver, setDragOver] = useState(false);

  const stageRef = useRef<HTMLDivElement>(null);
  const overlayRef = useRef<HTMLDivElement>(null);
  const fileRef = useRef<HTMLInputElement>(null);
  const dragRef = useRef<Drag | null>(null);

  // ---------- persistence ----------
  useEffect(() => {
    const id = setTimeout(() => saveLayout({ regions, settings }), 300);
    return () => clearTimeout(id);
  }, [regions, settings]);

  // ---------- image loading ----------
  const openFile = useCallback((file: File) => {
    if (!file.type.startsWith('image/')) {
      setStatus(`"${file.name}" is not an image.`);
      return;
    }
    const url = URL.createObjectURL(file);
    const img = new Image();
    img.onload = () => {
      setSrc((prev) => {
        if (prev) URL.revokeObjectURL(prev.url);
        return { name: file.name, url, img, w: img.naturalWidth, h: img.naturalHeight };
      });
      setZoom('fit');
      setStatus(`Loaded ${file.name} · ${img.naturalWidth} × ${img.naturalHeight} px`);
    };
    img.onerror = () => {
      URL.revokeObjectURL(url);
      setStatus(`Could not read "${file.name}".`);
    };
    img.src = url;
  }, []);

  useEffect(() => () => {
    if (src) URL.revokeObjectURL(src.url);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // ---------- fit size ----------
  useEffect(() => {
    const el = stageRef.current;
    if (!el || !src) return;
    const compute = () => {
      const pad = 32;
      const cw = Math.max(50, el.clientWidth - pad);
      const ch = Math.max(50, el.clientHeight - pad);
      const k = Math.min(cw / src.w, ch / src.h);
      setFit({ w: src.w * k, h: src.h * k });
    };
    const ro = new ResizeObserver(compute);
    ro.observe(el);
    compute();
    return () => ro.disconnect();
  }, [src]);

  const display = useMemo(() => {
    if (!src) return { w: 0, h: 0, scale: 1 };
    if (zoom === 'fit') return { w: fit.w, h: fit.h, scale: fit.w / src.w };
    return { w: src.w * zoom, h: src.h * zoom, scale: zoom };
  }, [src, zoom, fit]);

  // ---------- thumbnails (debounced) ----------
  useEffect(() => {
    if (!src) return;
    const id = setTimeout(() => {
      const next: Record<string, string> = {};
      for (const r of regions) {
        try {
          next[r.id] = drawRegion(src.img, src.w, src.h, r, { maxSide: 180 }).toDataURL('image/png');
        } catch {
          /* ignore */
        }
      }
      setThumbs(next);
    }, 150);
    return () => clearTimeout(id);
  }, [src, regions]);

  // ---------- region helpers ----------
  const update = (id: string, patch: Partial<CropRegion>) =>
    setRegions((rs) => rs.map((r) => (r.id === id ? clampRegion({ ...r, ...patch }) : r)));

  const toNorm = (clientX: number, clientY: number) => {
    const rect = overlayRef.current?.getBoundingClientRect();
    if (!rect || rect.width === 0) return { x: 0, y: 0 };
    return { x: (clientX - rect.left) / rect.width, y: (clientY - rect.top) / rect.height };
  };

  const aspect = src ? src.w / src.h : 1; // normalized-to-pixel ratio helper

  const onOverlayDown = (e: RPointerEvent<HTMLDivElement>) => {
    if (!src || e.button !== 0) return;
    const target = e.target as HTMLElement;
    const handle = target.dataset.handle as Handle | undefined;
    const regionId = target.closest<HTMLElement>('[data-region]')?.dataset.region;
    const p = toNorm(e.clientX, e.clientY);
    e.currentTarget.setPointerCapture(e.pointerId);
    e.preventDefault();

    if (regionId && !drawTarget) {
      const r = regions.find((x) => x.id === regionId);
      if (!r) return;
      setSelected(regionId);
      dragRef.current = handle
        ? { kind: 'resize', id: regionId, handle, px: p.x, py: p.y, start: r }
        : { kind: 'move', id: regionId, px: p.x, py: p.y, start: r };
      return;
    }
    // Draw: redraw the armed region, or create a new one.
    if (drawTarget) {
      update(drawTarget, { x: p.x, y: p.y, w: 0.002, h: 0.002 });
      dragRef.current = { kind: 'draw', id: drawTarget, px: p.x, py: p.y, created: false };
      setSelected(drawTarget);
      return;
    }
    const id = newRegionId();
    const n = regions.length + 1;
    setRegions((rs) => [
      ...rs,
      { id, name: `Part ${n}`, enabled: true, rotation: 0, color: regionColor(rs.length), x: p.x, y: p.y, w: 0.002, h: 0.002 },
    ]);
    setSelected(id);
    dragRef.current = { kind: 'draw', id, px: p.x, py: p.y, created: true };
  };

  const onOverlayMove = (e: RPointerEvent<HTMLDivElement>) => {
    const d = dragRef.current;
    if (!d) return;
    const p = toNorm(e.clientX, e.clientY);
    const dx = p.x - d.px;
    const dy = p.y - d.py;
    if (d.kind === 'move') {
      update(d.id, { x: d.start.x + dx, y: d.start.y + dy });
    } else if (d.kind === 'resize') {
      const s = d.start;
      let { x, y, w, h } = s;
      if (d.handle.includes('e')) w = Math.max(0.002, s.w + dx);
      if (d.handle.includes('s')) h = Math.max(0.002, s.h + dy);
      if (d.handle.includes('w')) {
        x = Math.min(s.x + dx, s.x + s.w - 0.002);
        w = s.x + s.w - x;
      }
      if (d.handle.includes('n')) {
        y = Math.min(s.y + dy, s.y + s.h - 0.002);
        h = s.y + s.h - y;
      }
      if (e.shiftKey && d.handle.length === 2) {
        // square in pixels: w·W = h·H
        const side = Math.max(w * aspect, h);
        const nw = side / aspect;
        const nh = side;
        if (d.handle.includes('w')) x = s.x + s.w - nw;
        if (d.handle.includes('n')) y = s.y + s.h - nh;
        w = nw;
        h = nh;
      }
      x = Math.max(0, x);
      y = Math.max(0, y);
      w = Math.min(w, 1 - x);
      h = Math.min(h, 1 - y);
      update(d.id, { x, y, w, h });
    } else {
      let w = Math.abs(dx);
      let h = Math.abs(dy);
      if (e.shiftKey) {
        const side = Math.max(w * aspect, h);
        w = side / aspect;
        h = side;
      }
      const x = dx < 0 ? d.px - w : d.px;
      const y = dy < 0 ? d.py - h : d.py;
      update(d.id, { x: Math.max(0, x), y: Math.max(0, y), w: Math.min(w, 1 - Math.max(0, x)), h: Math.min(h, 1 - Math.max(0, y)) });
    }
  };

  const onOverlayUp = () => {
    const d = dragRef.current;
    dragRef.current = null;
    if (!d || d.kind !== 'draw' || !src) return;
    const r = regions.find((x) => x.id === d.id);
    const px = r ? regionPixels(r, src.w, src.h) : null;
    if (d.created && px && (px.w < 4 || px.h < 4)) {
      setRegions((rs) => rs.filter((x) => x.id !== d.id));
      setSelected(null);
    }
    setDrawTarget(null);
  };

  // Arrow-key nudging of the selected region (1 px, Shift = 10 px).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!src || !selected) return;
      const t = e.target as HTMLElement;
      if (t.closest('input, select, textarea') || !stageRef.current?.isConnected || stageRef.current.offsetParent === null) return;
      const step = e.shiftKey ? 10 : 1;
      const map: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
      const v = map[e.key];
      if (!v) {
        if (e.key === 'Escape') setDrawTarget(null);
        return;
      }
      e.preventDefault();
      setRegions((rs) => rs.map((r) => (r.id === selected ? clampRegion({ ...r, x: r.x + v[0] / src.w, y: r.y + v[1] / src.h }) : r)));
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [src, selected]);

  // ---------- list actions ----------
  const addRegion = () => {
    const name = newName.trim() || `Part ${regions.length + 1}`;
    const id = newRegionId();
    setRegions((rs) => [...rs, { id, name, enabled: true, rotation: 0, color: regionColor(rs.length), x: 0.375, y: 0.375, w: 0.25, h: 0.25 }]);
    setSelected(id);
    setNewName('');
  };
  const applyTemplate = (mode: 'replace' | 'add') => {
    const t = buildTemplate(template);
    setRegions((rs) => (mode === 'replace' ? t : [...rs, ...t.map((r, i) => ({ ...r, color: regionColor(rs.length + i) }))]));
    setSelected(t[0]?.id ?? null);
    setStatus(`${mode === 'replace' ? 'Applied' : 'Added'} template: ${TEMPLATES.find((x) => x.id === template)?.label}`);
  };
  const sizeToAll = (id: string) => {
    const r = regions.find((x) => x.id === id);
    if (!r) return;
    setRegions((rs) => rs.map((x) => clampRegion({ ...x, w: r.w, h: r.h })));
    setStatus(`All regions resized to ${src ? `${regionPixels(r, src.w, src.h).w} × ${regionPixels(r, src.w, src.h).h} px` : 'the same size'}.`);
  };
  const remove = (id: string) => {
    setRegions((rs) => rs.filter((r) => r.id !== id));
    if (selected === id) setSelected(null);
    if (drawTarget === id) setDrawTarget(null);
  };
  const setPx = (r: CropRegion, key: 'x' | 'y' | 'w' | 'h', v: number) => {
    if (!src) return;
    const dim = key === 'x' || key === 'w' ? src.w : src.h;
    update(r.id, { [key]: Math.round(v) / dim } as Partial<CropRegion>);
  };

  // ---------- export ----------
  const enabled = regions.filter((r) => r.enabled);
  const names = useMemo(() => assetFileNames(src?.name ?? 'image.png', enabled, settings.format), [src?.name, enabled, settings.format]);

  const renderAll = async (list: CropRegion[]): Promise<NamedFile[]> => {
    if (!src) return [];
    const out: NamedFile[] = [];
    for (const r of list) {
      out.push({ name: names.get(r.id) ?? `${baseName(src.name)}_${r.name}`, blob: await renderRegionBlob(src.img, src.w, src.h, r, settings) });
    }
    return out;
  };
  const exportAll = async (zip: boolean) => {
    if (!src || enabled.length === 0) return;
    setBusy(true);
    try {
      const files = await renderAll(enabled);
      if (zip) {
        const ok = await saveFilesAsZip(files, `${baseName(src.name)}_assets.zip`);
        setStatus(ok ? `Saved ${files.length} images in ${baseName(src.name)}_assets.zip` : 'Save cancelled.');
      } else {
        const n = await saveFiles(files);
        setStatus(n ? `Saved ${n} images: ${files.map((f) => f.name).join(', ')}` : 'Save cancelled.');
      }
    } catch (err) {
      setStatus(err instanceof Error ? err.message : 'Export failed.');
    } finally {
      setBusy(false);
    }
  };
  const exportOne = async (r: CropRegion) => {
    if (!src) return;
    setBusy(true);
    try {
      const name = assetFileNames(src.name, [r], settings.format).get(r.id)!;
      const ok = await saveFile(await renderRegionBlob(src.img, src.w, src.h, r, settings), name);
      setStatus(ok ? `Saved ${name}` : 'Save cancelled.');
    } catch (err) {
      setStatus(err instanceof Error ? err.message : 'Export failed.');
    } finally {
      setBusy(false);
    }
  };

  const sel = regions.find((r) => r.id === selected) ?? null;
  const zoomPct = Math.round(display.scale * 100);

  return (
    <div className="app tool-assets">
      <header className="topbar">
        <div className="brand">
          <span className="brand-mark" style={{ background: 'linear-gradient(145deg, #4fd1c5, #2a8f86)' }}>
            IMG
          </span>
          <div>
            <h1>Image Assets</h1>
            <p>Crop named parts from one image · PNG / JPEG</p>
          </div>
        </div>
        <div className="top-actions">
          <input
            ref={fileRef}
            type="file"
            accept="image/*"
            hidden
            onChange={(e) => {
              const f = e.target.files?.[0];
              if (f) openFile(f);
              e.target.value = '';
            }}
          />
          <button type="button" onClick={() => fileRef.current?.click()}>
            Open image
          </button>
          <button type="button" className="primary" disabled={!src || busy || enabled.length === 0} onClick={() => void exportAll(false)}>
            {busy ? 'Saving…' : `Save ${enabled.length} image${enabled.length === 1 ? '' : 's'}`}
          </button>
        </div>
      </header>

      <div className="workspace workspace-assets">
        {/* ---------------- Regions ---------------- */}
        <aside className="panel left" aria-label="Crop regions">
          <section>
            <h2>Template</h2>
            <select value={template} onChange={(e) => setTemplate(e.target.value as TemplateId)} aria-label="Template">
              {TEMPLATES.map((t) => (
                <option key={t.id} value={t.id}>
                  {t.label}
                </option>
              ))}
            </select>
            <p className="muted tiny">{TEMPLATES.find((t) => t.id === template)?.hint}</p>
            <div className="row-actions">
              <button type="button" onClick={() => applyTemplate('replace')}>
                Replace regions
              </button>
              <button type="button" onClick={() => applyTemplate('add')} disabled={template === 'empty'}>
                Add to list
              </button>
            </div>
          </section>

          <section>
            <h2>Regions ({enabled.length}/{regions.length} enabled)</h2>
            <ul className="ia-list">
              {regions.map((r) => {
                const px = src ? regionPixels(r, src.w, src.h) : null;
                const isSel = r.id === selected;
                return (
                  <li key={r.id} className={isSel ? 'ia-item selected' : 'ia-item'} onClick={() => setSelected(r.id)}>
                    <div className="ia-item-row">
                      <span className="ia-dot" style={{ background: r.color }} />
                      <input
                        type="checkbox"
                        checked={r.enabled}
                        aria-label={`Export ${r.name}`}
                        onChange={(e) => update(r.id, { enabled: e.target.checked })}
                        onClick={(e) => e.stopPropagation()}
                      />
                      <input
                        type="text"
                        className="ia-name"
                        value={r.name}
                        aria-label="Region name"
                        onChange={(e) => update(r.id, { name: e.target.value })}
                      />
                      <button
                        type="button"
                        className={drawTarget === r.id ? 'primary ia-icon' : 'ia-icon'}
                        title="Draw this region on the image"
                        disabled={!src}
                        onClick={(e) => {
                          e.stopPropagation();
                          setSelected(r.id);
                          setDrawTarget((t) => (t === r.id ? null : r.id));
                        }}
                      >
                        ✎
                      </button>
                      <button
                        type="button"
                        className="ia-icon"
                        title="Delete region"
                        onClick={(e) => {
                          e.stopPropagation();
                          remove(r.id);
                        }}
                      >
                        ✕
                      </button>
                    </div>
                    {isSel && (
                      <div className="ia-detail">
                        {px ? (
                          <div className="ia-px">
                            {(['x', 'y', 'w', 'h'] as const).map((k) => (
                              <label key={k}>
                                {k.toUpperCase()} px
                                <NumberInput value={px[k]} step={1} decimals={0} onChange={(v) => setPx(r, k, v)} />
                              </label>
                            ))}
                          </div>
                        ) : (
                          <p className="muted tiny">Open an image to edit pixel values.</p>
                        )}
                        <div className="ia-detail-row">
                          <label className="ia-inline">
                            Rotate
                            <select value={r.rotation} onChange={(e) => update(r.id, { rotation: Number(e.target.value) as Rotation })}>
                              <option value={0}>0°</option>
                              <option value={90}>90°</option>
                              <option value={180}>180°</option>
                              <option value={270}>270°</option>
                            </select>
                          </label>
                          <button type="button" onClick={() => sizeToAll(r.id)} title="Give every region this width and height">
                            Size → all
                          </button>
                          {px && (
                            <button
                              type="button"
                              title="Make this region square (keeps the shorter side)"
                              onClick={() => {
                                const side = Math.min(px.w, px.h);
                                update(r.id, { w: side / src!.w, h: side / src!.h });
                              }}
                            >
                              Square
                            </button>
                          )}
                        </div>
                      </div>
                    )}
                  </li>
                );
              })}
            </ul>
            {regions.length === 0 && <p className="muted tiny">No regions. Drag on the image to draw one, or apply a template.</p>}
            <form
              className="ia-add"
              onSubmit={(e) => {
                e.preventDefault();
                addRegion();
              }}
            >
              <input type="text" placeholder="New part name, e.g. Logo" value={newName} onChange={(e) => setNewName(e.target.value)} aria-label="New region name" />
              <button type="submit">Add</button>
            </form>
          </section>

          <section>
            <h2>How to</h2>
            <ul className="help-list tiny muted">
              <li>Drag a box to move it; drag its edges / corners to resize.</li>
              <li>Drag on an empty spot to draw a new region. ✎ redraws an existing one.</li>
              <li>Hold Shift for a square. Arrow keys nudge 1 px (Shift = 10 px).</li>
              <li>Layout is remembered and reused for the next image.</li>
            </ul>
          </section>
        </aside>

        {/* ---------------- Stage ---------------- */}
        <main className="viewport-wrap ia-main">
          <div className="hirth-toolbar">
            <div className="hirth-seg">
              <button type="button" className={zoom === 'fit' ? 'primary' : ''} onClick={() => setZoom('fit')} disabled={!src}>
                Fit
              </button>
              <button type="button" className={zoom === 1 ? 'primary' : ''} onClick={() => setZoom(1)} disabled={!src}>
                100%
              </button>
              <button type="button" onClick={() => setZoom(Math.max(0.05, display.scale / 1.25))} disabled={!src}>
                −
              </button>
              <button type="button" onClick={() => setZoom(Math.min(8, display.scale * 1.25))} disabled={!src}>
                +
              </button>
            </div>
            <span className="muted tiny">{src ? `${src.name} · ${src.w} × ${src.h} px · ${zoomPct}%` : 'No image'}</span>
            {drawTarget && (
              <span className="ia-draw-hint tiny">
                Drag on the image to draw “{regions.find((r) => r.id === drawTarget)?.name}” · Esc to cancel
              </span>
            )}
          </div>
          <div
            ref={stageRef}
            className={dragOver ? 'ia-stage drag' : 'ia-stage'}
            onDragOver={(e) => {
              e.preventDefault();
              setDragOver(true);
            }}
            onDragLeave={() => setDragOver(false)}
            onDrop={(e) => {
              e.preventDefault();
              setDragOver(false);
              const f = e.dataTransfer.files?.[0];
              if (f) openFile(f);
            }}
          >
            {!src ? (
              <div className="ia-empty">
                <p>Drop an image here</p>
                <button type="button" className="primary" onClick={() => fileRef.current?.click()}>
                  Open image
                </button>
                <p className="muted tiny">PNG, JPEG, WebP, GIF … — stays on this device.</p>
              </div>
            ) : (
              <div className="ia-canvas" style={{ width: display.w, height: display.h }}>
                <img src={src.url} alt={src.name} draggable={false} />
                <div
                  ref={overlayRef}
                  className={drawTarget ? 'ia-overlay drawing' : 'ia-overlay'}
                  onPointerDown={onOverlayDown}
                  onPointerMove={onOverlayMove}
                  onPointerUp={onOverlayUp}
                  onPointerCancel={onOverlayUp}
                >
                  {regions.map((r) => (
                    <div
                      key={r.id}
                      data-region={r.id}
                      className={['ia-rect', r.id === selected ? 'selected' : '', r.enabled ? '' : 'disabled'].join(' ')}
                      style={{
                        left: `${r.x * 100}%`,
                        top: `${r.y * 100}%`,
                        width: `${r.w * 100}%`,
                        height: `${r.h * 100}%`,
                        ['--c' as string]: r.color,
                      }}
                    >
                      <span className="ia-tag">
                        {r.name}
                        {r.rotation ? ` ↻${r.rotation}°` : ''}
                      </span>
                      {r.id === selected && HANDLES.map((h) => <span key={h} data-handle={h} className={`ia-handle h-${h}`} />)}
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        </main>

        {/* ---------------- Export ---------------- */}
        <aside className="panel right" aria-label="Export">
          <section>
            <h2>Format</h2>
            <div className="hirth-seg">
              <button type="button" className={settings.format === 'png' ? 'primary' : ''} onClick={() => setSettings((s) => ({ ...s, format: 'png' }))}>
                PNG
              </button>
              <button type="button" className={settings.format === 'jpeg' ? 'primary' : ''} onClick={() => setSettings((s) => ({ ...s, format: 'jpeg' }))}>
                JPEG
              </button>
            </div>
            {settings.format === 'jpeg' ? (
              <>
                <label className="slider-field" style={{ marginTop: '0.6rem' }}>
                  <span>
                    Quality <span className="mono">{Math.round(settings.quality * 100)}%</span>
                  </span>
                  <input
                    type="range"
                    min={0.3}
                    max={1}
                    step={0.01}
                    value={settings.quality}
                    onChange={(e) => setSettings((s) => ({ ...s, quality: parseFloat(e.target.value) }))}
                  />
                </label>
                <label className="ia-inline">
                  Background (for transparent pixels)
                  <input type="color" value={settings.background} onChange={(e) => setSettings((s) => ({ ...s, background: e.target.value }))} />
                </label>
              </>
            ) : (
              <p className="muted tiny">Lossless, keeps transparency.</p>
            )}
          </section>

          <section>
            <h2>Files ({enabled.length})</h2>
            {!src && <p className="muted tiny">Open an image to preview the crops.</p>}
            <ul className="ia-files">
              {src &&
                enabled.map((r) => {
                  const o = outputSize(r, src.w, src.h);
                  return (
                    <li key={r.id} className={r.id === selected ? 'selected' : ''} onClick={() => setSelected(r.id)}>
                      <div className="ia-thumb" style={{ borderColor: r.color }}>
                        {thumbs[r.id] && <img src={thumbs[r.id]} alt={r.name} />}
                      </div>
                      <div className="ia-file-meta">
                        <span className="mono ia-file-name" title={names.get(r.id)}>
                          {names.get(r.id)}
                        </span>
                        <span className="muted tiny">
                          {o.w} × {o.h} px
                        </span>
                      </div>
                      <button
                        type="button"
                        className="ia-icon"
                        title={`Save ${names.get(r.id)}`}
                        disabled={busy}
                        onClick={(e) => {
                          e.stopPropagation();
                          void exportOne(r);
                        }}
                      >
                        ⤓
                      </button>
                    </li>
                  );
                })}
            </ul>
            <button type="button" className="primary wide" disabled={!src || busy || enabled.length === 0} onClick={() => void exportAll(false)}>
              Save {enabled.length} image{enabled.length === 1 ? '' : 's'}
            </button>
            <button type="button" className="wide" disabled={!src || busy || enabled.length === 0} onClick={() => void exportAll(true)}>
              Save as .zip
            </button>
            <p className="muted tiny">
              Named <span className="mono">{src ? baseName(src.name) : 'original'}_Part.{settings.format === 'jpeg' ? 'jpg' : 'png'}</span>. Desktop asks for a
              folder once; the browser downloads each file.
            </p>
          </section>
        </aside>
      </div>

      <footer className="statusbar">
        <span>{status}</span>
        <span className="muted">{sel && src ? `${sel.name}: ${regionPixels(sel, src.w, src.h).w} × ${regionPixels(sel, src.w, src.h).h} px` : ''}</span>
      </footer>
    </div>
  );
}
