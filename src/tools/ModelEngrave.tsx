import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type DragEvent,
  type PointerEvent as ReactPointerEvent,
} from 'react';
import {
  MeshViewer3D,
  type SurfaceDragEvent,
  type SurfaceHitEvent,
  type ViewerGuide,
  type ViewerPart,
} from '../components/MeshViewer3D';
import { NumberInput } from '../components/NumberInput';
import { formatNum } from '../core/format';
import { download3mf, exportGeometriesTo3mf, load3mfFromArrayBuffer, suggested3mfName } from '../core/threemf';
import { loadImageFromFile } from '../core/imageRegions';
import {
  boxMesh,
  cupMesh,
  checkClosed,
  DEFAULT_DESIGN_OPTIONS,
  DEFAULT_ENGRAVE_SETTINGS,
  displayGeometry,
  engraveSurface,
  meshFromGeometry,
  meshToGeometry,
  nearestTriangle,
  orientOutward,
  planEngraving,
  selectSurface,
  TAG_SURFACE,
  traceDesign,
  type ClosedCheck,
  type DesignOptions,
  type EngraveDesign,
  type EngraveProfile,
  type EngraveResult,
  type EngraveSettings,
  type IndexedMesh,
  type SurfaceRegion,
  type Vec3,
} from '../core/engrave';

const COLOR_MODEL = 0x9aa8b8;
const COLOR_SURFACE = 0x8fc3f2;
const COLOR_SURFACE_DONE = 0xb4c8dc;
const COLOR_ENGRAVE = 0xf0a050;
/** Larger images are scaled down before tracing (outline detail is plenty). */
const MAX_IMAGE_EDGE = 2048;

interface LoadedModel {
  name: string;
  mesh: IndexedMesh;
  closed: ClosedCheck;
  /** Inside-out parts that were turned the right way round on load. */
  flipped: number;
}

interface LoadedImage {
  name: string;
  url: string;
  width: number;
  height: number;
  data: Uint8ClampedArray;
  scaled: boolean;
}

type ClickMode = 'surface' | 'place';

interface Note {
  kind: 'error' | 'warn' | 'info';
  text: string;
}

const PROFILES: { id: EngraveProfile; label: string; hint: string; path: string }[] = [
  { id: 'straight', label: 'Straight', hint: 'Vertical walls, flat floor', path: 'M2 4h8v12h20V4h8' },
  { id: 'rounded', label: 'Curved', hint: 'Walls curve into the floor', path: 'M2 4h8v3q0 9 9 9h2q9 0 9-9V4h8' },
  { id: 'v', label: 'V-groove', hint: 'Triangular, like a V-bit', path: 'M2 4h8l10 12 10-12h8' },
];

function imageToRgba(img: CanvasImageSource, w: number, h: number): Uint8ClampedArray {
  const canvas = document.createElement('canvas');
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
  ctx.clearRect(0, 0, w, h);
  ctx.drawImage(img, 0, 0, w, h);
  return ctx.getImageData(0, 0, w, h).data;
}

/** Bold demo lettering on transparency (for trying the tool without files). */
function demoDesign(): LoadedImage {
  const w = 900;
  const h = 300;
  const canvas = document.createElement('canvas');
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext('2d')!;
  ctx.fillStyle = '#000';
  ctx.font = 'bold 190px ui-sans-serif, system-ui, -apple-system, Helvetica, Arial, sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText('DHORIX', w / 2, h / 2 + 8);
  ctx.lineWidth = 14;
  ctx.strokeStyle = '#000';
  ctx.strokeRect(14, 14, w - 28, h - 28);
  return {
    name: 'demo-text.png',
    url: canvas.toDataURL('image/png'),
    width: w,
    height: h,
    data: ctx.getImageData(0, 0, w, h).data,
    scaled: false,
  };
}

/** Design width that fits ~70 % of the surface, keeping the image aspect. */
function fitWidth(region: SurfaceRegion, design: EngraveDesign, fill = 0.7): number {
  let rw = region.bbox.maxX - region.bbox.minX;
  // Round walls: aim for at most half way around.
  if (region.cylinder) rw = Math.min(rw, Math.PI * region.cylinder.radiusMm);
  const rh = region.bbox.maxY - region.bbox.minY;
  const bw = design.bbox.maxX + 1 - design.bbox.minX;
  const bh = design.bbox.maxY + 1 - design.bbox.minY;
  const w = Math.min(rw * fill, rh * fill * (bw / bh));
  return Math.max(1, Math.round(w * 10) / 10);
}

function describeSurface(r: SurfaceRegion): string {
  const c = r.cylinder;
  if (!c) return `Flat ${describeNormal(r.normal)}`;
  const arc = c.arcDeg >= 359.5 ? 'all round' : `${formatNum(c.arcDeg, 0)}°`;
  return `Round ${c.convex ? 'outside' : 'bore'} Ø${formatNum(c.radiusMm * 2, 2)} · ${arc}`;
}

function describeNormal(n: Vec3): string {
  const axes: [string, number][] = [
    ['+X', n[0]],
    ['−X', -n[0]],
    ['+Y', n[1]],
    ['−Y', -n[1]],
    ['+Z (top)', n[2]],
    ['−Z (bottom)', -n[2]],
  ];
  const best = axes.reduce((a, b) => (b[1] > a[1] ? b : a));
  if (best[1] > 0.999) return best[0];
  return `${n.map((x) => formatNum(x, 2)).join(', ')}`;
}

// ---------------------------------------------------------------- hand editing

type P2 = { x: number; y: number };
type Grip = 'move' | 'nw' | 'ne' | 'se' | 'sw' | 'rotate';

/** The design's box on the surface (surface mm): centre, axes, half sizes, rotate-knob distance. */
interface DesignFrame {
  c: P2;
  ex: P2;
  ey: P2;
  hw: number;
  hh: number;
  knob: number;
}

function designFrame(region: SurfaceRegion, design: EngraveDesign, s: EngraveSettings): DesignFrame {
  const bw = design.bbox.maxX + 1 - design.bbox.minX;
  const bh = design.bbox.maxY + 1 - design.bbox.minY;
  const w = Math.max(1e-6, s.widthMm);
  const h = (w * bh) / bw;
  const r = (s.rotationDeg * Math.PI) / 180;
  return {
    c: { x: region.center.x + s.offsetXMm, y: region.center.y + s.offsetYMm },
    ex: { x: Math.cos(r), y: Math.sin(r) },
    ey: { x: -Math.sin(r), y: Math.cos(r) },
    hw: w / 2,
    hh: h / 2,
    knob: Math.min(15, Math.max(2, 0.15 * Math.max(w, h))),
  };
}

const frameAt = (f: DesignFrame, u: number, v: number): P2 => ({
  x: f.c.x + f.ex.x * u + f.ey.x * v,
  y: f.c.y + f.ex.y * u + f.ey.y * v,
});

const CORNER_GRIPS: [Grip, number, number][] = [
  ['nw', -1, 1],
  ['ne', 1, 1],
  ['se', 1, -1],
  ['sw', -1, -1],
];

function frameGrips(f: DesignFrame): { grip: Grip; p: P2 }[] {
  return [
    ...CORNER_GRIPS.map(([grip, u, v]) => ({ grip, p: frameAt(f, u * f.hw, v * f.hh) })),
    { grip: 'rotate' as Grip, p: frameAt(f, 0, f.hh + f.knob) },
  ];
}

/** Which grip (or the inside, for moving) is under surface point `p`; `tol` in mm. */
function hitFrame(f: DesignFrame, p: P2, tol: number): Grip | null {
  let best: Grip | null = null;
  let bestD = tol;
  for (const g of frameGrips(f)) {
    const d = Math.hypot(p.x - g.p.x, p.y - g.p.y);
    if (d <= bestD) {
      bestD = d;
      best = g.grip;
    }
  }
  if (best) return best;
  const dx = p.x - f.c.x;
  const dy = p.y - f.c.y;
  const u = dx * f.ex.x + dy * f.ex.y;
  const v = dx * f.ey.x + dy * f.ey.y;
  return Math.abs(u) <= f.hw && Math.abs(v) <= f.hh ? 'move' : null;
}

interface GripDrag {
  grip: Grip;
  start: P2;
  f: DesignFrame;
  s0: EngraveSettings;
}

const round = (v: number, step: number) => Math.round(v / step) * step;

/** New settings for dragging `d` to `p`: move, scale about the centre (aspect kept) or rotate (Shift: 15° steps). */
function applyGrip(d: GripDrag, p: P2, snap: boolean): Partial<EngraveSettings> {
  const { f, s0, start } = d;
  if (d.grip === 'move') {
    return {
      offsetXMm: round(s0.offsetXMm + p.x - start.x, 0.01),
      offsetYMm: round(s0.offsetYMm + p.y - start.y, 0.01),
    };
  }
  if (d.grip === 'rotate') {
    const a0 = Math.atan2(start.y - f.c.y, start.x - f.c.x);
    const a1 = Math.atan2(p.y - f.c.y, p.x - f.c.x);
    let deg = s0.rotationDeg + ((a1 - a0) * 180) / Math.PI;
    deg = snap ? round(deg, 15) : round(deg, 0.1);
    deg = ((((deg + 180) % 360) + 360) % 360) - 180;
    return { rotationDeg: Math.round(deg * 10) / 10 };
  }
  const d0 = Math.hypot(start.x - f.c.x, start.y - f.c.y);
  const d1 = Math.hypot(p.x - f.c.x, p.y - f.c.y);
  if (d0 < 1e-6) return {};
  const w = Math.max(1, s0.widthMm * (d1 / d0));
  return { widthMm: round(w, snap ? 1 : 0.01) };
}

const GRIP_CURSOR: Record<Grip, string> = {
  move: 'move',
  nw: 'nwse-resize',
  se: 'nwse-resize',
  ne: 'nesw-resize',
  sw: 'nesw-resize',
  rotate: 'grab',
};

/** 2D placement view: the surface outline, design shapes and the design centre. */
function PlacementPreview({
  region,
  design,
  settings,
  onMove,
  onEdit,
}: {
  region: SurfaceRegion;
  design: EngraveDesign | null;
  settings: EngraveSettings;
  onMove: (x: number, y: number) => void;
  onEdit: (patch: Partial<EngraveSettings>) => void;
}) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const dragRef = useRef(false);
  const gripRef = useRef<GripDrag | null>(null);
  const [hoverGrip, setHoverGrip] = useState<Grip | null>(null);
  const frame = useMemo(() => (design ? designFrame(region, design, settings) : null), [region, design, settings]);
  const plan = useMemo(() => (design ? planEngraving(region, design, settings) : null), [region, design, settings]);
  // Frozen while dragging so the view does not rescale under the pointer.
  const [frozenView, setFrozenView] = useState<{ minX: number; minY: number; maxX: number; maxY: number } | null>(null);
  const fitView = useMemo(() => {
    const b = { ...region.bbox };
    for (const sh of plan?.shapes ?? []) {
      for (const q of sh.outer) {
        b.minX = Math.min(b.minX, q.x);
        b.minY = Math.min(b.minY, q.y);
        b.maxX = Math.max(b.maxX, q.x);
        b.maxY = Math.max(b.maxY, q.y);
      }
    }
    const pad = Math.max(b.maxX - b.minX, b.maxY - b.minY) * 0.06 + 0.5;
    return { minX: b.minX - pad, minY: b.minY - pad, maxX: b.maxX + pad, maxY: b.maxY + pad };
  }, [region, plan]);
  const view = frozenView ?? fitView;

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const cssW = canvas.clientWidth || 260;
    const aspect = (view.maxY - view.minY) / (view.maxX - view.minX);
    const cssH = Math.min(320, Math.max(90, cssW * aspect));
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(cssW * dpr);
    canvas.height = Math.round(cssH * dpr);
    canvas.style.height = `${cssH}px`;
    const ctx = canvas.getContext('2d')!;
    const s = Math.min(canvas.width / (view.maxX - view.minX), canvas.height / (view.maxY - view.minY));
    const ox = (canvas.width - (view.maxX - view.minX) * s) / 2;
    const oy = (canvas.height - (view.maxY - view.minY) * s) / 2;
    const X = (x: number) => ox + (x - view.minX) * s;
    const Y = (y: number) => canvas.height - oy - (y - view.minY) * s;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    const path = (loops: { x: number; y: number }[][]) => {
      ctx.beginPath();
      for (const l of loops) {
        l.forEach((q, i) => (i === 0 ? ctx.moveTo(X(q.x), Y(q.y)) : ctx.lineTo(X(q.x), Y(q.y))));
        ctx.closePath();
      }
    };
    for (const poly of region.polygons) {
      path([poly.outer.pts, ...poly.holes.map((h) => h.pts)]);
      ctx.fillStyle = '#2a3a4c';
      ctx.fill('evenodd');
      ctx.strokeStyle = '#8fc3f2';
      ctx.lineWidth = 1.5 * dpr;
      ctx.stroke();
    }
    if (plan) {
      for (const sh of plan.shapes) {
        path([sh.outer, ...sh.holes]);
        ctx.fillStyle = sh.ok ? 'rgba(240, 160, 80, 0.9)' : 'rgba(240, 90, 90, 0.55)';
        ctx.fill('evenodd');
      }
      if (frame) {
        // Hand-edit frame: drag inside to move, corners to resize, the knob to rotate.
        const corners = CORNER_GRIPS.map(([, u, v]) => frameAt(frame, u * frame.hw, v * frame.hh));
        ctx.strokeStyle = 'rgba(125, 211, 252, 0.9)';
        ctx.lineWidth = 1 * dpr;
        ctx.setLineDash([4 * dpr, 3 * dpr]);
        ctx.beginPath();
        corners.forEach((q, i) => (i === 0 ? ctx.moveTo(X(q.x), Y(q.y)) : ctx.lineTo(X(q.x), Y(q.y))));
        ctx.closePath();
        const top = frameAt(frame, 0, frame.hh);
        const knob = frameAt(frame, 0, frame.hh + frame.knob);
        ctx.moveTo(X(top.x), Y(top.y));
        ctx.lineTo(X(knob.x), Y(knob.y));
        ctx.stroke();
        ctx.setLineDash([]);
        ctx.fillStyle = '#e0f2fe';
        ctx.strokeStyle = '#0b0f14';
        for (const q of corners) {
          ctx.beginPath();
          ctx.rect(X(q.x) - 3.5 * dpr, Y(q.y) - 3.5 * dpr, 7 * dpr, 7 * dpr);
          ctx.fill();
          ctx.stroke();
        }
        ctx.beginPath();
        ctx.arc(X(knob.x), Y(knob.y), 4 * dpr, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
      }
      const cx = X(plan.center.x);
      const cy = Y(plan.center.y);
      ctx.strokeStyle = '#fff';
      ctx.lineWidth = 1 * dpr;
      ctx.beginPath();
      ctx.moveTo(cx - 6 * dpr, cy);
      ctx.lineTo(cx + 6 * dpr, cy);
      ctx.moveTo(cx, cy - 6 * dpr);
      ctx.lineTo(cx, cy + 6 * dpr);
      ctx.stroke();
    }
    canvas.dataset.scale = String(s);
    canvas.dataset.ox = String(ox);
    canvas.dataset.oy = String(oy);
  }, [region, plan, view, frame]);

  const toPlane = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current!;
    const rect = canvas.getBoundingClientRect();
    const dpr = canvas.width / rect.width;
    const s = Number(canvas.dataset.scale);
    const ox = Number(canvas.dataset.ox);
    const oy = Number(canvas.dataset.oy);
    const px = (e.clientX - rect.left) * dpr;
    const py = (e.clientY - rect.top) * dpr;
    return { x: (px - ox) / s + view.minX, y: (canvas.height - oy - py) / s + view.minY };
  };
  /** Grip under the pointer, 8 CSS px tolerance. */
  const gripAt = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current;
    if (!canvas || !frame) return null;
    const dpr = canvas.width / canvas.getBoundingClientRect().width;
    return hitFrame(frame, toPlane(e), (8 * dpr) / Number(canvas.dataset.scale));
  };

  return (
    <canvas
      ref={canvasRef}
      className="engrave-placement"
      title="Drag inside the frame to move, a corner to resize, the round knob to rotate (Shift: 15° / 1 mm steps). Click elsewhere to move the centre there."
      style={{ cursor: hoverGrip ? GRIP_CURSOR[hoverGrip] : 'crosshair' }}
      onPointerDown={(e) => {
        if (!design || !frame) return;
        dragRef.current = true;
        setFrozenView(view);
        e.currentTarget.setPointerCapture(e.pointerId);
        const q = toPlane(e);
        const grip = gripAt(e);
        if (grip) {
          gripRef.current = { grip, start: q, f: frame, s0: settings };
          return;
        }
        onMove(q.x, q.y);
      }}
      onPointerMove={(e) => {
        if (!dragRef.current) {
          setHoverGrip(gripAt(e));
          return;
        }
        const q = toPlane(e);
        if (gripRef.current) onEdit(applyGrip(gripRef.current, q, e.shiftKey));
        else onMove(q.x, q.y);
      }}
      onPointerUp={() => {
        dragRef.current = false;
        gripRef.current = null;
        setFrozenView(null);
      }}
    />
  );
}

export default function ModelEngrave() {
  const [model, setModel] = useState<LoadedModel | null>(null);
  const [region, setRegion] = useState<SurfaceRegion | null>(null);
  const [image, setImage] = useState<LoadedImage | null>(null);
  const [designOpts, setDesignOpts] = useState<DesignOptions>(DEFAULT_DESIGN_OPTIONS);
  const [settings, setSettings] = useState<EngraveSettings>(DEFAULT_ENGRAVE_SETTINGS);
  const [clickMode, setClickMode] = useState<ClickMode>('surface');
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState('Open a 3MF model (or the demo box), then click a flat face or round wall.');
  const [resetKey, setResetKey] = useState(0);
  const [wireframe, setWireframe] = useState(false);
  const [dragOver, setDragOver] = useState(false);
  const modelInputRef = useRef<HTMLInputElement | null>(null);
  const imageInputRef = useRef<HTMLInputElement | null>(null);

  const set = useCallback(<K extends keyof EngraveSettings>(key: K, value: EngraveSettings[K]) => {
    setSettings((s) => ({ ...s, [key]: value }));
  }, []);

  const design = useMemo(
    () => (image ? traceDesign(image.data, image.width, image.height, designOpts) : null),
    [image, designOpts],
  );

  // New face or new image: fit the design to the surface, centred.
  const fitKey = `${region?.seed ?? -1}|${image?.url ?? ''}`;
  const lastFit = useRef('');
  useEffect(() => {
    if (!region || !design || lastFit.current === fitKey) return;
    lastFit.current = fitKey;
    setSettings((s) => ({ ...s, widthMm: fitWidth(region, design), offsetXMm: 0, offsetYMm: 0 }));
  }, [fitKey, region, design]);

  // Engrave (debounced) whenever an input changes; the last result stays on
  // screen meanwhile so the view does not flicker.
  const inputs = useMemo(() => ({ model, region, design, settings }), [model, region, design, settings]);
  const [computed, setComputed] = useState<{
    inputs: typeof inputs;
    result: EngraveResult | null;
    error: string | null;
  } | null>(null);
  useEffect(() => {
    const { model: m, region: r, design: d, settings: s } = inputs;
    if (!m || !r || !d) return;
    const timer = window.setTimeout(() => {
      try {
        setComputed({ inputs, result: engraveSurface(m.mesh, r, d, s), error: null });
      } catch (err) {
        setComputed({ inputs, result: null, error: err instanceof Error ? err.message : String(err) });
      }
    }, 140);
    return () => window.clearTimeout(timer);
  }, [inputs]);
  const ready = !!(model && region && design);
  const current =
    ready && computed && computed.inputs.model === model && computed.inputs.region === region ? computed : null;
  const result = current?.result ?? null;
  const engraveError = current?.error ?? null;
  const working = ready && computed?.inputs !== inputs;

  const viewerParts = useMemo<ViewerPart[]>(() => {
    if (!model) return [];
    if (result) {
      return [
        {
          id: 'engraved',
          geometry: displayGeometry(result.mesh, result.tags, [COLOR_MODEL, COLOR_SURFACE_DONE, COLOR_ENGRAVE]),
          color: 0xffffff,
          vertexColors: true,
        },
      ];
    }
    let tags: Uint8Array | null = null;
    if (region) {
      tags = new Uint8Array(model.mesh.indices.length / 3);
      for (const t of region.triangles) tags[t] = TAG_SURFACE;
    }
    return [
      {
        id: 'model',
        geometry: displayGeometry(model.mesh, tags, [COLOR_MODEL, COLOR_SURFACE]),
        color: 0xffffff,
        vertexColors: true,
      },
    ];
  }, [model, region, result]);

  useEffect(() => () => viewerParts.forEach((p) => p.geometry.dispose()), [viewerParts]);

  const ingestMesh = useCallback((name: string, raw: IndexedMesh) => {
    const { mesh, flipped } = orientOutward(raw);
    setModel({ name, mesh, closed: checkClosed(mesh), flipped });
    setRegion(null);
    setClickMode('surface');
    setResetKey((k) => k + 1);
    setStatus(
      `${name}: ${(mesh.indices.length / 3).toLocaleString()} triangles — click a flat face or round wall to engrave.`,
    );
  }, []);

  const openModelFile = useCallback(
    async (file: File) => {
      setBusy(true);
      setStatus(`Loading ${file.name}…`);
      try {
        const loaded = await load3mfFromArrayBuffer(await file.arrayBuffer(), file.name);
        const mesh = meshFromGeometry(loaded.geometry);
        loaded.geometry.dispose();
        ingestMesh(file.name, mesh);
      } catch (err) {
        setStatus(`Load error: ${err instanceof Error ? err.message : String(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [ingestMesh],
  );

  const openImageFile = useCallback(async (file: File) => {
    setBusy(true);
    setStatus(`Loading ${file.name}…`);
    try {
      const img = await loadImageFromFile(file);
      const w0 = img.naturalWidth;
      const h0 = img.naturalHeight;
      const k = Math.min(1, MAX_IMAGE_EDGE / Math.max(w0, h0));
      const w = Math.max(1, Math.round(w0 * k));
      const h = Math.max(1, Math.round(h0 * k));
      const data = imageToRgba(img, w, h);
      const canvas = document.createElement('canvas');
      canvas.width = w;
      canvas.height = h;
      canvas.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray(data), w, h), 0, 0);
      setImage({ name: file.name, url: canvas.toDataURL('image/png'), width: w, height: h, data, scaled: k < 1 });
      setStatus(`${file.name}: ${w0}×${h0} px${k < 1 ? ` (traced at ${w}×${h})` : ''}.`);
    } catch (err) {
      setStatus(`Image error: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setBusy(false);
    }
  }, []);

  const onFiles = useCallback(
    (files: FileList | null) => {
      for (const file of Array.from(files ?? [])) {
        if (/\.3mf$/i.test(file.name)) void openModelFile(file);
        else if (file.type.startsWith('image/') || /\.(png|webp|gif|jpe?g|bmp)$/i.test(file.name))
          void openImageFile(file);
        else setStatus(`${file.name}: open a .3mf model or a PNG image.`);
      }
    },
    [openImageFile, openModelFile],
  );

  const pickSurface = useCallback(
    (ev: SurfaceHitEvent) => {
      if (!model) return;
      const p: Vec3 = [ev.point.x, ev.point.y, ev.point.z];
      if (clickMode === 'place' && region) {
        const { x, y } = region.toSurface(p, region.center.x);
        setSettings((s) => ({
          ...s,
          offsetXMm: Math.round((x - region.center.x) * 100) / 100,
          offsetYMm: Math.round((y - region.center.y) * 100) / 100,
        }));
        return;
      }
      const hint: Vec3 | undefined = ev.normal ? [ev.normal.x, ev.normal.y, ev.normal.z] : undefined;
      const tri = nearestTriangle(model.mesh, p, hint);
      if (region && region.triangles.includes(tri)) return;
      const next = selectSurface(model.mesh, tri);
      if (!next) {
        setStatus('That spot is not part of a flat face or round wall with an outline — pick another face.');
        return;
      }
      setRegion(next);
      const w = next.bbox.maxX - next.bbox.minX;
      const h = next.bbox.maxY - next.bbox.minY;
      if (Math.max(w, h) < 3) {
        setStatus(
          `Only a ${formatNum(w, 1)} × ${formatNum(h, 1)} mm patch here — this surface curves in two directions (only flat faces and round walls can be engraved). Pick another face.`,
        );
        return;
      }
      setStatus(
        `${describeSurface(next)} · ${formatNum(w, 1)} × ${formatNum(h, 1)} mm${next.cylinder ? ' unrolled' : ''} · ${next.triangles.length} triangles${
          design ? '' : ' — now open a PNG design.'
        }`,
      );
    },
    [model, region, clickMode, design],
  );

  const moveDesignTo = useCallback(
    (x: number, y: number) => {
      if (!region) return;
      setSettings((s) => ({
        ...s,
        offsetXMm: Math.round((x - region.center.x) * 100) / 100,
        offsetYMm: Math.round((y - region.center.y) * 100) / 100,
      }));
    },
    [region],
  );

  // Hand editing in 3D: frame + handles drawn on the surface, dragged with the left button.
  const handMode = clickMode === 'place' && !!region && !!design;
  const guides = useMemo<ViewerGuide[]>(() => {
    if (!handMode || !region || !design) return [];
    const f = designFrame(region, design, settings);
    const curved = region.kind === 'cylinder';
    const w3 = (q: P2) => {
      const p = region.toWorld(q.x, q.y, 0);
      return { x: p[0], y: p[1], z: p[2] };
    };
    const edge = (a: P2, b: P2, out: P2[]) => {
      const n = curved ? Math.max(1, Math.ceil(Math.hypot(b.x - a.x, b.y - a.y) / 1)) : 1;
      for (let i = 0; i < n; i++) out.push({ x: a.x + ((b.x - a.x) * i) / n, y: a.y + ((b.y - a.y) * i) / n });
    };
    const corners = CORNER_GRIPS.map(([, u, v]) => frameAt(f, u * f.hw, v * f.hh));
    const outline: P2[] = [];
    for (let i = 0; i < 4; i++) edge(corners[i], corners[(i + 1) % 4], outline);
    const stem: P2[] = [];
    edge(frameAt(f, 0, f.hh), frameAt(f, 0, f.hh + f.knob), stem);
    stem.push(frameAt(f, 0, f.hh + f.knob));
    return [
      { points: outline.map(w3), color: 0x7dd3fc, closed: true },
      { points: stem.map(w3), color: 0x7dd3fc },
      { points: frameGrips(f).map((g) => w3(g.p)), color: 0xe0f2fe, handles: true },
      { points: [w3(f.c)], color: 0xf0a050, handles: true },
    ];
  }, [handMode, region, design, settings]);

  const handDrag = useRef<GripDrag | null>(null);
  const onSurfaceDrag = useCallback(
    (ev: SurfaceDragEvent): boolean | string | void => {
      if (!handMode || !region || !design) return;
      const o: Vec3 = [ev.origin.x, ev.origin.y, ev.origin.z];
      const d: Vec3 = [ev.dir.x, ev.dir.y, ev.dir.z];
      const hit = region.rayHit(o, d, region.center.x + settings.offsetXMm);
      if (ev.phase === 'move' || ev.phase === 'end') {
        const drag = handDrag.current;
        if (drag && hit) {
          const patch = applyGrip(drag, hit.pt, ev.shiftKey);
          setSettings((s) => ({ ...s, ...patch }));
        }
        if (ev.phase === 'end') handDrag.current = null;
        return;
      }
      if (!hit) return;
      const dist = Math.hypot(hit.world[0] - o[0], hit.world[1] - o[1], hit.world[2] - o[2]);
      const f = designFrame(region, design, settings);
      const grip = hitFrame(f, hit.pt, 10 * ev.pixelAngle * dist);
      if (!grip) return;
      if (ev.phase === 'hover') return GRIP_CURSOR[grip];
      handDrag.current = { grip, start: hit.pt, f, s0: settings };
      return true;
    },
    [handMode, region, design, settings],
  );

  const exportModel = () => {
    if (!model || !result) return;
    const base = model.name.replace(/\.3mf$/i, '') || 'model';
    const geo = meshToGeometry(result.mesh);
    try {
      const data = exportGeometriesTo3mf([{ name: `${base} engraved`, geometry: geo }], `${base} engraved`);
      download3mf(data, suggested3mfName(model.name, 'engraved'));
      setStatus(
        `Exported ${suggested3mfName(model.name, 'engraved')} · ${(result.mesh.indices.length / 3).toLocaleString()} triangles.`,
      );
    } finally {
      geo.dispose();
    }
  };

  const onDragOver = (e: DragEvent) => {
    e.preventDefault();
    setDragOver(true);
  };
  const onDrop = (e: DragEvent) => {
    e.preventDefault();
    setDragOver(false);
    onFiles(e.dataTransfer.files);
  };

  const notes = useMemo<Note[]>(() => {
    const out: Note[] = [];
    if (model && model.flipped > 0) {
      out.push({
        kind: 'info',
        text: `${model.flipped} inside-out part${model.flipped === 1 ? ' was' : 's were'} turned outward-facing (the export keeps the fix).`,
      });
    }
    if (model && !model.closed.closed) {
      out.push({
        kind: 'warn',
        text: `The loaded model is not closed (${model.closed.boundaryEdges} open edges, ${model.closed.nonManifoldEdges} non-manifold) — the export keeps those.`,
      });
    }
    if (design?.mode === 'dark')
      out.push({ kind: 'info', text: 'No transparency in the image — dark pixels are engraved.' });
    if (engraveError) out.push({ kind: 'error', text: `Engrave failed: ${engraveError}` });
    if (!result) return out;
    const skipped = result.plan.shapes.filter((s) => !s.ok);
    if (skipped.length) {
      const why = new Set(skipped.map((s) => s.reason));
      out.push({
        kind: 'warn',
        text: `${skipped.length} of ${result.plan.shapes.length} shapes left out (red in the placement view): ${[
          why.has('outside') ? 'over the surface edge' : '',
          why.has('edge') ? 'touching the edge' : '',
          why.has('hole') ? 'over a hole in the surface' : '',
        ]
          .filter(Boolean)
          .join(', ')}.`,
      });
    }
    if (result.shapesEngraved === 0)
      out.push({ kind: 'error', text: 'Nothing is engraved — move or shrink the design onto the surface.' });
    if (result.minFloorMm != null && result.minFloorMm <= 0) {
      out.push({
        kind: 'error',
        text: `The cut breaks through the part (${formatNum(-result.minFloorMm, 2)} mm too deep). Reduce the depth.`,
      });
    } else if (result.minFloorMm != null && result.minFloorMm < 0.8) {
      out.push({
        kind: 'warn',
        text: `Only ${formatNum(result.minFloorMm, 2)} mm of material left under the engraving.`,
      });
    }
    if (result.plan.minEdgeMm != null && result.shapesEngraved > 0 && result.plan.minEdgeMm < 0.8) {
      out.push({
        kind: 'warn',
        text: `Design comes within ${formatNum(result.plan.minEdgeMm, 2)} mm of the surface edge.`,
      });
    }
    if (!result.closed.closed) {
      out.push({
        kind: model?.closed.closed ? 'error' : 'warn',
        text: `Result has ${result.closed.boundaryEdges} open / ${result.closed.nonManifoldEdges} non-manifold edges.`,
      });
    }
    if (result.triangulationFailures > 0)
      out.push({ kind: 'warn', text: `${result.triangulationFailures} outline(s) could not be meshed cleanly.` });
    return out;
  }, [model, design, result, engraveError]);

  const regionSize = region ? { w: region.bbox.maxX - region.bbox.minX, h: region.bbox.maxY - region.bbox.minY } : null;
  const designHeight = design
    ? (settings.widthMm * (design.bbox.maxY + 1 - design.bbox.minY)) / (design.bbox.maxX + 1 - design.bbox.minX)
    : null;

  return (
    <div className="app tool-engrave" onDragOver={onDragOver} onDragLeave={() => setDragOver(false)} onDrop={onDrop}>
      <header className="topbar tool-topbar">
        <div className="brand">
          <span className="brand-mark engrave-mark">EN</span>
          <div>
            <h1>3MF Engrave</h1>
            <p>Pick a flat face or round wall · load a black-on-transparent PNG · cut it in</p>
          </div>
        </div>
        <div className="top-actions">
          <button
            type="button"
            className={model ? '' : 'primary'}
            onClick={() => modelInputRef.current?.click()}
            disabled={busy}
          >
            Open .3mf
          </button>
          <button type="button" onClick={() => ingestMesh('demo-box.3mf', boxMesh(80, 50, 12))} disabled={busy}>
            Demo box
          </button>
          <button type="button" onClick={() => ingestMesh('demo-cup.3mf', cupMesh(70, 80, 3))} disabled={busy}>
            Demo cup
          </button>
          <button
            type="button"
            className={model && region && !image ? 'primary' : ''}
            onClick={() => imageInputRef.current?.click()}
            disabled={busy}
          >
            Open PNG
          </button>
          <button
            type="button"
            className={result?.shapesEngraved ? 'primary' : ''}
            onClick={exportModel}
            disabled={busy || !result || result.shapesEngraved === 0}
          >
            Export .3mf
          </button>
          <input
            ref={modelInputRef}
            type="file"
            accept=".3mf,model/3mf,application/vnd.ms-package.3dmanufacturing-3dmodel+xml"
            hidden
            onChange={(e) => {
              onFiles(e.target.files);
              e.target.value = '';
            }}
          />
          <input
            ref={imageInputRef}
            type="file"
            accept="image/png,image/webp,image/gif,image/jpeg,image/bmp"
            hidden
            onChange={(e) => {
              onFiles(e.target.files);
              e.target.value = '';
            }}
          />
        </div>
      </header>

      <div className="workspace workspace-engrave">
        <aside className="panel left">
          <section>
            <h2>1 · Model</h2>
            {model ? (
              <dl className="kv">
                <dt>File</dt>
                <dd className="mono truncate" title={model.name}>
                  {model.name}
                </dd>
                <dt>Triangles</dt>
                <dd className="mono">{(model.mesh.indices.length / 3).toLocaleString()}</dd>
                <dt>Closed</dt>
                <dd className="mono">
                  {model.closed.closed
                    ? 'yes'
                    : `no (${model.closed.boundaryEdges} open, ${model.closed.nonManifoldEdges} non-manifold)`}
                </dd>
              </dl>
            ) : (
              <>
                <p className="muted tiny">Open a 3MF, drop one on the window, or start with the demo box.</p>
                <div className="row-actions">
                  <button
                    type="button"
                    className="primary"
                    onClick={() => modelInputRef.current?.click()}
                    disabled={busy}
                  >
                    Open .3mf
                  </button>
                  <button type="button" onClick={() => ingestMesh('demo-box.3mf', boxMesh(80, 50, 12))} disabled={busy}>
                    Demo box
                  </button>
                  <button type="button" onClick={() => ingestMesh('demo-cup.3mf', cupMesh(70, 80, 3))} disabled={busy}>
                    Demo cup
                  </button>
                </div>
              </>
            )}
          </section>

          <section>
            <h2>2 · Surface</h2>
            <div className="engrave-modes" role="radiogroup" aria-label="Click in 3D">
              <button
                type="button"
                role="radio"
                aria-checked={clickMode === 'surface'}
                className={clickMode === 'surface' ? 'active' : ''}
                onClick={() => setClickMode('surface')}
                disabled={!model}
              >
                Pick face
              </button>
              <button
                type="button"
                role="radio"
                aria-checked={clickMode === 'place'}
                className={clickMode === 'place' ? 'active' : ''}
                onClick={() => setClickMode('place')}
                disabled={!region}
              >
                Move / resize
              </button>
            </div>
            {region && regionSize ? (
              <dl className="kv">
                <dt>Surface</dt>
                <dd className="mono">{describeSurface(region)}</dd>
                <dt>{region.cylinder ? 'Unrolled' : 'Size'}</dt>
                <dd className="mono">
                  {formatNum(regionSize.w, 2)} × {formatNum(regionSize.h, 2)} mm
                </dd>
                <dt>Area</dt>
                <dd className="mono">{formatNum(region.areaMm2, 1)} mm²</dd>
                <dt>Triangles</dt>
                <dd className="mono">{region.triangles.length.toLocaleString()}</dd>
              </dl>
            ) : (
              <p className="muted tiny">
                {model ? 'Click a flat face or a round wall in the 3D view — it turns blue.' : 'Load a model first.'}
              </p>
            )}
            <p className="muted tiny">
              Right-drag orbits, left-drag pans. Coplanar triangles that touch are taken as one flat face; a round wall
              (cylinder or bore) is taken whole and unrolled, cut open opposite where you click. The image is upright
              when the surface is seen from outside.
            </p>
          </section>

          <section>
            <h2>3 · Design (PNG)</h2>
            {image ? (
              <>
                <div className="engrave-image">
                  <img src={image.url} alt={image.name} />
                </div>
                <p className="muted tiny mono truncate" title={image.name}>
                  {image.name} · {image.width}×{image.height}
                  {image.scaled ? ' (scaled)' : ''} px
                  {design ? ` · ${design.outlines.length} shapes` : ''}
                </p>
              </>
            ) : (
              <p className="muted tiny">Black (or any colour) on transparent. Fully opaque pixels are engraved.</p>
            )}
            <div className="row-actions">
              <button
                type="button"
                className={model && region && !image ? 'primary' : ''}
                onClick={() => imageInputRef.current?.click()}
                disabled={busy}
              >
                Open PNG
              </button>
              <button
                type="button"
                onClick={() => {
                  setImage(demoDesign());
                  setStatus(
                    region
                      ? 'Demo text loaded — adjust depth, profile and placement.'
                      : 'Demo text loaded — now click a flat face or round wall.',
                  );
                }}
                disabled={busy}
              >
                Demo text
              </button>
            </div>
            <label title="Pixels at least this opaque are engraved. 100% = only fully opaque pixels.">
              Min opacity (%)
              <NumberInput
                step={1}
                min={1}
                max={100}
                decimals={0}
                value={Math.round((designOpts.minAlpha / 255) * 100)}
                onChange={(v) =>
                  setDesignOpts((o) => ({ ...o, minAlpha: Math.max(1, Math.min(255, Math.round(v * 2.55))) }))
                }
              />
            </label>
            <label className="check">
              <input
                type="checkbox"
                checked={designOpts.smooth}
                onChange={(e) => setDesignOpts((o) => ({ ...o, smooth: e.target.checked }))}
              />
              Smooth edges (lines, corners, curves)
            </label>
            <label
              className="check"
              title="Follows the soft (anti-aliased) edge of the image at 50 % opacity instead of the pixel steps, fairs the curves (sharp corners stay sharp) and drops points the curve does not need: smooth cut walls, fewer triangles. Strokes come out slightly bolder than with the opacity threshold."
            >
              <input
                type="checkbox"
                checked={designOpts.smooth && !!designOpts.optimize}
                disabled={!designOpts.smooth}
                onChange={(e) => setDesignOpts((o) => ({ ...o, optimize: e.target.checked }))}
              />
              Optimized smoothing
            </label>
            <label className="check">
              <input
                type="checkbox"
                checked={designOpts.invert}
                onChange={(e) => setDesignOpts((o) => ({ ...o, invert: e.target.checked }))}
              />
              Invert (engrave the transparent part)
            </label>
            {image && !design && <p className="warn-inline">No engraved pixels found — check Min opacity / Invert.</p>}
          </section>
        </aside>

        <main className="viewport-wrap">
          <div className={dragOver ? 'viewport-stage engrave-drop' : 'viewport-stage'}>
            <MeshViewer3D
              parts={viewerParts}
              wireframe={wireframe}
              resetKey={resetKey}
              pickEnabled={!busy && !!model}
              surfaceClick
              onSurfaceHit={pickSurface}
              onSurfaceDrag={handMode ? onSurfaceDrag : undefined}
              guides={guides}
              upAxis="z"
            />
            {busy && <div className="viewport-busy">Working…</div>}
            {!model && !busy && (
              <div className="viewport-empty">
                <p>Open a 3MF model to engrave</p>
                <div className="row-actions">
                  <button type="button" className="primary" onClick={() => modelInputRef.current?.click()}>
                    Open .3mf
                  </button>
                  <button type="button" onClick={() => ingestMesh('demo-box.3mf', boxMesh(80, 50, 12))}>
                    Demo box
                  </button>
                  <button type="button" onClick={() => ingestMesh('demo-cup.3mf', cupMesh(70, 80, 3))}>
                    Demo cup
                  </button>
                </div>
              </div>
            )}
            {model && (
              <div
                className={
                  clickMode === 'place' ? 'measure-banner engrave-banner place' : 'measure-banner engrave-banner'
                }
              >
                {clickMode === 'place'
                  ? 'Move / resize — drag inside the frame to move, a corner to resize, the knob to rotate (Shift: 15° / 1 mm steps) · click the surface to move the centre there'
                  : region
                    ? 'Pick face — click another face or round wall to engrave it instead'
                    : 'Pick face — click a flat face or round wall of the model'}
                {working ? ' · engraving…' : ''}
              </div>
            )}
          </div>
          <div className="statusbar">
            <span>{status}</span>
            {result && (
              <span className="mono">
                {(result.mesh.indices.length / 3).toLocaleString()} tris · {formatNum(result.timeMs, 0)} ms
              </span>
            )}
          </div>
        </main>

        <aside className="panel right">
          <section>
            <h2>Engraving</h2>
            <label title="How deep the design is cut into the surface.">
              Depth / thickness (mm)
              <NumberInput
                step={0.1}
                min={0.05}
                max={100}
                value={settings.depthMm}
                onChange={(v) => set('depthMm', v)}
              />
            </label>
            <div className="engrave-profiles" role="radiogroup" aria-label="Edge profile">
              {PROFILES.map((p) => (
                <button
                  key={p.id}
                  type="button"
                  role="radio"
                  aria-checked={settings.profile === p.id}
                  aria-label={p.label}
                  className={settings.profile === p.id ? 'active' : ''}
                  title={p.hint}
                  onClick={() => set('profile', p.id)}
                >
                  <svg viewBox="0 0 40 20" aria-hidden="true">
                    <path d={p.path} fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round" />
                  </svg>
                  {p.label}
                </button>
              ))}
            </div>
            {settings.profile === 'rounded' && (
              <label title="Curve radius as % of the depth. 100% = a quarter round from the surface to the floor; less keeps a straight wall above the curve; more gives a shallow bowl.">
                Curvness (% of depth)
                <NumberInput
                  step={5}
                  min={5}
                  max={400}
                  decimals={0}
                  value={settings.curvePct}
                  onChange={(v) => set('curvePct', v)}
                />
              </label>
            )}
            {settings.profile === 'v' && (
              <label title="Included angle of the V. 90° cuts as wide as deep on each side; narrow strokes get a shallower V.">
                V angle (°)
                <NumberInput
                  step={5}
                  min={10}
                  max={170}
                  decimals={0}
                  value={settings.vAngleDeg}
                  onChange={(v) => set('vAngleDeg', v)}
                />
              </label>
            )}
            {settings.profile !== 'straight' && (
              <label title="Mesh spacing of the curved / V floor. 0 = automatic.">
                Floor detail (mm, 0 = auto)
                <NumberInput
                  step={0.01}
                  min={0}
                  max={2}
                  value={settings.resolutionMm}
                  onChange={(v) => set('resolutionMm', v)}
                />
              </label>
            )}
            {settings.profile !== 'straight' && result && (
              <p className="muted tiny mono">Floor grid {formatNum(result.resolutionMm, 3)} mm</p>
            )}
          </section>

          <section>
            <h2>Size &amp; position</h2>
            {region ? (
              <PlacementPreview
                region={region}
                design={design}
                settings={settings}
                onMove={moveDesignTo}
                onEdit={(patch) => setSettings((s) => ({ ...s, ...patch }))}
              />
            ) : (
              <p className="muted tiny">Pick a surface to place the design.</p>
            )}
            <div className="grid2">
              <label title="Design width on the surface; the height follows the image.">
                Width (mm)
                <NumberInput
                  step={1}
                  min={0.5}
                  max={5000}
                  value={settings.widthMm}
                  onChange={(v) => set('widthMm', v)}
                />
              </label>
              <label title="Follows the image aspect ratio.">
                Height (mm)
                <NumberInput
                  step={1}
                  min={0.5}
                  max={5000}
                  value={designHeight ?? 0}
                  disabled={!design}
                  onChange={(v) => {
                    if (!design || !designHeight) return;
                    set('widthMm', (settings.widthMm * v) / designHeight);
                  }}
                />
              </label>
              <label title="Move right (+) / left (−) from the surface centre.">
                X offset (mm)
                <NumberInput
                  step={0.5}
                  min={-5000}
                  max={5000}
                  value={settings.offsetXMm}
                  onChange={(v) => set('offsetXMm', v)}
                />
              </label>
              <label title="Move up (+) / down (−) from the surface centre.">
                Y offset (mm)
                <NumberInput
                  step={0.5}
                  min={-5000}
                  max={5000}
                  value={settings.offsetYMm}
                  onChange={(v) => set('offsetYMm', v)}
                />
              </label>
              <label>
                Rotation (°)
                <NumberInput
                  step={1}
                  min={-360}
                  max={360}
                  decimals={1}
                  value={settings.rotationDeg}
                  onChange={(v) => set('rotationDeg', v)}
                />
              </label>
              <label className="check engrave-mirror">
                <input type="checkbox" checked={settings.mirror} onChange={(e) => set('mirror', e.target.checked)} />
                Mirror
              </label>
            </div>
            <div className="row-actions">
              <button
                type="button"
                disabled={!region}
                onClick={() => setSettings((s) => ({ ...s, offsetXMm: 0, offsetYMm: 0 }))}
              >
                Center
              </button>
              <button
                type="button"
                disabled={!region || !design}
                onClick={() =>
                  region &&
                  design &&
                  setSettings((s) => ({ ...s, widthMm: fitWidth(region, design, 0.9), offsetXMm: 0, offsetYMm: 0 }))
                }
              >
                Fit
              </button>
              <button
                type="button"
                disabled={!design}
                onClick={() => set('rotationDeg', (((settings.rotationDeg + 90) % 360) + 360) % 360)}
              >
                Rotate 90°
              </button>
            </div>
          </section>

          <section>
            <h2>Result</h2>
            {notes.length > 0 && (
              <ul className="warn-list">
                {notes.map((n, i) => (
                  <li key={i} className={n.kind === 'warn' ? '' : n.kind}>
                    {n.text}
                  </li>
                ))}
              </ul>
            )}
            {result ? (
              <dl className="kv" style={{ marginTop: notes.length ? '0.5rem' : 0 }}>
                <dt>Shapes cut</dt>
                <dd className="mono">
                  {result.shapesEngraved} / {result.plan.shapes.length}
                </dd>
                <dt>Closed mesh</dt>
                <dd className="mono">{result.closed.closed ? 'yes ✓' : 'no'}</dd>
                <dt>Removed</dt>
                <dd className="mono">{formatNum(result.volumeRemovedMm3, 1)} mm³</dd>
                <dt>Left below</dt>
                <dd className="mono">{result.minFloorMm == null ? '—' : `${formatNum(result.minFloorMm, 2)} mm`}</dd>
                <dt>Edge gap</dt>
                <dd className="mono">
                  {result.plan.minEdgeMm == null
                    ? '—'
                    : `${result.plan.minEdgeMm >= 3 ? '≥ ' : ''}${formatNum(result.plan.minEdgeMm, 2)} mm`}
                </dd>
                <dt>Triangles</dt>
                <dd className="mono">{(result.mesh.indices.length / 3).toLocaleString()}</dd>
              </dl>
            ) : (
              <p className="muted tiny">
                {!model ? 'Load a model.' : !region ? 'Pick a face.' : !design ? 'Open a PNG design.' : 'Engraving…'}
              </p>
            )}
            <button
              type="button"
              className="primary wide"
              style={{ marginTop: '0.6rem' }}
              onClick={exportModel}
              disabled={busy || !result || result.shapesEngraved === 0}
            >
              Export engraved .3mf
            </button>
          </section>

          <section>
            <h2>View</h2>
            <label className="check">
              <input type="checkbox" checked={wireframe} onChange={(e) => setWireframe(e.target.checked)} />
              Wireframe
            </label>
            <button type="button" className="wide" onClick={() => setResetKey((k) => k + 1)} disabled={!model}>
              Reset camera
            </button>
          </section>
        </aside>
      </div>
    </div>
  );
}
