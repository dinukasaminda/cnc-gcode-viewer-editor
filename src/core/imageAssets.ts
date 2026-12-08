/**
 * Image Assets — named crop regions cut from one source image.
 * Regions are stored in normalized coordinates (0…1 of the image size), so a
 * saved layout applies to any image.
 */

export type Rotation = 0 | 90 | 180 | 270;
export type AssetFormat = 'png' | 'jpeg';

export interface CropRegion {
  id: string;
  name: string;
  enabled: boolean;
  /** Normalized left / top / width / height (0…1). */
  x: number;
  y: number;
  w: number;
  h: number;
  rotation: Rotation;
  color: string;
}

export interface ExportSettings {
  format: AssetFormat;
  /** JPEG quality 0.1 … 1. */
  quality: number;
  /** Fill colour behind transparent pixels for JPEG. */
  background: string;
}

export const DEFAULT_EXPORT: ExportSettings = { format: 'png', quality: 0.92, background: '#ffffff' };

const PALETTE = ['#3d9cf0', '#e0a050', '#7fd962', '#f07178', '#c792ea', '#4fd1c5', '#f0b429', '#ff9cce', '#9fb1c6'];

export function regionColor(i: number): string {
  return PALETTE[i % PALETTE.length];
}

let seq = 0;
export function newRegionId(): string {
  seq += 1;
  return `r${Date.now().toString(36)}${seq}`;
}

export const SIDE_NAMES = ['Front', 'Right', 'Back', 'Left', 'Top', 'Bottom'] as const;

export type TemplateId = 'sides-grid' | 'sides-cross' | 'sides-row' | 'empty';

export const TEMPLATES: { id: TemplateId; label: string; hint: string }[] = [
  { id: 'sides-grid', label: '3D sides · grid 3×2', hint: 'Front Right Back / Left Top Bottom' },
  { id: 'sides-cross', label: '3D sides · cube cross', hint: 'Cube net: Top over Front, Bottom under' },
  { id: 'sides-row', label: '3D sides · single row', hint: 'Six equal columns' },
  { id: 'empty', label: 'Empty', hint: 'No regions — draw your own' },
];

/** Cell (col,row) of a cols×rows grid with an inner margin, normalized. */
function cell(col: number, row: number, cols: number, rows: number, pad = 0.03) {
  const cw = 1 / cols;
  const ch = 1 / rows;
  return { x: col * cw + cw * pad, y: row * ch + ch * pad, w: cw * (1 - 2 * pad), h: ch * (1 - 2 * pad) };
}

export function buildTemplate(id: TemplateId): CropRegion[] {
  const mk = (name: string, i: number, r: { x: number; y: number; w: number; h: number }): CropRegion => ({
    id: newRegionId(),
    name,
    enabled: true,
    rotation: 0,
    color: regionColor(i),
    ...r,
  });
  switch (id) {
    case 'sides-grid':
      return SIDE_NAMES.map((n, i) => mk(n, i, cell(i % 3, Math.floor(i / 3), 3, 2)));
    case 'sides-row':
      return SIDE_NAMES.map((n, i) => mk(n, i, cell(i, 0, 6, 1)));
    case 'sides-cross': {
      const pos: Record<(typeof SIDE_NAMES)[number], [number, number]> = {
        Front: [1, 1],
        Right: [2, 1],
        Back: [3, 1],
        Left: [0, 1],
        Top: [1, 0],
        Bottom: [1, 2],
      };
      return SIDE_NAMES.map((n, i) => mk(n, i, cell(pos[n][0], pos[n][1], 4, 3)));
    }
    case 'empty':
      return [];
  }
}

const clamp01 = (v: number) => Math.max(0, Math.min(1, v));

/** Keep a region inside the image and at least `minW`×`minH` (normalized). */
export function clampRegion<T extends Pick<CropRegion, 'x' | 'y' | 'w' | 'h'>>(r: T, minW = 0.002, minH = 0.002): T {
  const w = Math.max(minW, Math.min(1, r.w));
  const h = Math.max(minH, Math.min(1, r.h));
  return { ...r, w, h, x: clamp01(Math.min(r.x, 1 - w)), y: clamp01(Math.min(r.y, 1 - h)) };
}

/** Integer pixel rectangle for an image of natW × natH. */
export function regionPixels(r: Pick<CropRegion, 'x' | 'y' | 'w' | 'h'>, natW: number, natH: number) {
  const x = Math.max(0, Math.min(natW - 1, Math.round(r.x * natW)));
  const y = Math.max(0, Math.min(natH - 1, Math.round(r.y * natH)));
  const w = Math.max(1, Math.min(natW - x, Math.round(r.w * natW)));
  const h = Math.max(1, Math.min(natH - y, Math.round(r.h * natH)));
  return { x, y, w, h };
}

/** Output size after rotation. */
export function outputSize(r: CropRegion, natW: number, natH: number) {
  const p = regionPixels(r, natW, natH);
  return r.rotation === 90 || r.rotation === 270 ? { w: p.h, h: p.w } : { w: p.w, h: p.h };
}

export function baseName(filename: string): string {
  return filename.replace(/\.[^.]+$/, '') || 'image';
}

/** Filesystem-safe part name (keeps spaces → '_'). */
export function safePart(name: string): string {
  const s = name.trim().replace(/[\\/:*?"<>|]+/g, '-').replace(/\s+/g, '_');
  return s || 'part';
}

export function extensionFor(format: AssetFormat): string {
  return format === 'jpeg' ? 'jpg' : 'png';
}

/** `<original>_<Part>.<ext>`, de-duplicated with -2, -3 … when names repeat. */
export function assetFileNames(original: string, regions: CropRegion[], format: AssetFormat): Map<string, string> {
  const base = baseName(original);
  const ext = extensionFor(format);
  const used = new Map<string, number>();
  const out = new Map<string, string>();
  for (const r of regions) {
    const stem = `${base}_${safePart(r.name)}`;
    const n = (used.get(stem.toLowerCase()) ?? 0) + 1;
    used.set(stem.toLowerCase(), n);
    out.set(r.id, n === 1 ? `${stem}.${ext}` : `${stem}-${n}.${ext}`);
  }
  return out;
}

/** Draw one region (rotated) to a canvas. `maxSide` downsizes for previews. */
export function drawRegion(
  img: CanvasImageSource,
  natW: number,
  natH: number,
  r: CropRegion,
  opts: { maxSide?: number; background?: string } = {}
): HTMLCanvasElement {
  const p = regionPixels(r, natW, natH);
  const rotated = r.rotation === 90 || r.rotation === 270;
  const outW = rotated ? p.h : p.w;
  const outH = rotated ? p.w : p.h;
  const k = opts.maxSide ? Math.min(1, opts.maxSide / Math.max(outW, outH)) : 1;
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(outW * k));
  canvas.height = Math.max(1, Math.round(outH * k));
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new Error('Canvas is not available.');
  if (opts.background) {
    ctx.fillStyle = opts.background;
    ctx.fillRect(0, 0, canvas.width, canvas.height);
  }
  ctx.imageSmoothingQuality = 'high';
  ctx.translate(canvas.width / 2, canvas.height / 2);
  ctx.rotate((r.rotation * Math.PI) / 180);
  ctx.scale(k, k);
  ctx.drawImage(img, p.x, p.y, p.w, p.h, -p.w / 2, -p.h / 2, p.w, p.h);
  return canvas;
}

export function canvasToBlob(canvas: HTMLCanvasElement, s: ExportSettings): Promise<Blob> {
  const type = s.format === 'jpeg' ? 'image/jpeg' : 'image/png';
  return new Promise((resolve, reject) =>
    canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('Image encoding failed.'))), type, s.format === 'jpeg' ? s.quality : undefined)
  );
}

export async function renderRegionBlob(img: CanvasImageSource, natW: number, natH: number, r: CropRegion, s: ExportSettings): Promise<Blob> {
  const canvas = drawRegion(img, natW, natH, r, { background: s.format === 'jpeg' ? s.background : undefined });
  return canvasToBlob(canvas, s);
}

// ---------- persistence of the layout (not the image) ----------

const LAYOUT_KEY = 'dhorix.assets.layout.v1';

export interface SavedLayout {
  regions: CropRegion[];
  settings: ExportSettings;
}

export function loadLayout(): SavedLayout | null {
  try {
    const raw = localStorage.getItem(LAYOUT_KEY);
    if (!raw) return null;
    const v = JSON.parse(raw) as SavedLayout;
    if (!Array.isArray(v.regions)) return null;
    const regions = v.regions
      .filter((r) => r && typeof r.name === 'string' && [r.x, r.y, r.w, r.h].every((n) => typeof n === 'number' && Number.isFinite(n)))
      .map((r, i) => clampRegion({ ...r, id: newRegionId(), rotation: ([0, 90, 180, 270].includes(r.rotation) ? r.rotation : 0) as Rotation, color: r.color || regionColor(i), enabled: r.enabled !== false }));
    const st = v.settings ?? DEFAULT_EXPORT;
    return {
      regions,
      settings: {
        format: st.format === 'jpeg' ? 'jpeg' : 'png',
        quality: typeof st.quality === 'number' ? Math.max(0.1, Math.min(1, st.quality)) : DEFAULT_EXPORT.quality,
        background: typeof st.background === 'string' ? st.background : DEFAULT_EXPORT.background,
      },
    };
  } catch {
    return null;
  }
}

export function saveLayout(l: SavedLayout) {
  try {
    localStorage.setItem(LAYOUT_KEY, JSON.stringify(l));
  } catch {
    /* storage unavailable */
  }
}
