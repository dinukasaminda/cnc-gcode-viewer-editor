import * as THREE from 'three';
import type { ImageRegion, SegmentedImage } from './imageRegions';
import { traceMaskOutlines, type OutlineOptions, type Pt } from './maskContour';

export interface PixelBox {
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
  widthPx: number;
  heightPx: number;
}

export const MM_PER_CM = 10;
export const MM_PER_INCH = 25.4;

export interface ExtrudeSettings {
  /** Physical left-to-right size of the 3D solid (yellow ruler) in mm */
  widthMm: number;
  /**
   * Source-image pixels per centimetre. When set, XY size comes from the bitmap;
   * `widthMm` is ignored. Print thickness (Z) is always millimetres.
   */
  pxPerCm?: number | null;
  /** Optional base plate height (0 = none). Uses lightest bg color. */
  baseHeightMm: number;
  /** Z of the bottom of features (base top). */
  baseEnabled: boolean;
  /** Traced smooth outlines (default). False = pixel blocks. */
  smoothEdges?: boolean;
  /** Outline cleanup tuning for smooth edges (defaults when omitted). */
  outline?: Partial<OutlineOptions>;
  /**
   * Join every part into one body up to the lowest part height; only the
   * part of a taller region above that rises as its own piece.
   */
  sharedBody?: boolean;
}

export const BODY_PART_ID = 'body';

export interface ExtrudedPart {
  id: string;
  name: string;
  hex: string;
  color: number;
  heightMm: number;
  geometry: THREE.BufferGeometry;
  triangleCount: number;
}

function solid(
  mask: Uint8Array,
  w: number,
  h: number,
  x: number,
  y: number,
  bbox?: { minX: number; minY: number; maxX: number; maxY: number }
): boolean {
  if (x < 0 || y < 0 || x >= w || y >= h) return false;
  if (bbox) {
    if (x < bbox.minX || x > bbox.maxX || y < bbox.minY || y > bbox.maxY) return false;
    const mw = bbox.maxX - bbox.minX + 1;
    return mask[(y - bbox.minY) * mw + (x - bbox.minX)] === 1;
  }
  return mask[y * w + x] === 1;
}

/**
 * Greedy mesh extrusion of a binary mask.
 * Image lies on the XY plane (Z up): +X right, +Y up the image, +Z extrude height.
 */
export function extrudeMaskToGeometry(
  mask: Uint8Array,
  width: number,
  height: number,
  pixelMm: number,
  heightMm: number,
  z0 = 0,
  bbox?: { minX: number; minY: number; maxX: number; maxY: number }
): THREE.BufferGeometry {
  const positions: number[] = [];
  const indices: number[] = [];
  let vbase = 0;

  const pushQuad = (
    ax: number,
    ay: number,
    az: number,
    bx: number,
    by: number,
    bz: number,
    cx: number,
    cy: number,
    cz: number,
    dx: number,
    dy: number,
    dz: number
  ) => {
    positions.push(ax, ay, az, bx, by, bz, cx, cy, cz, dx, dy, dz);
    indices.push(vbase, vbase + 1, vbase + 2, vbase, vbase + 2, vbase + 3);
    vbase += 4;
  };

  const z1 = z0 + heightMm;
  // Center the plate on XY origin for nicer framing
  const ox = -(width * pixelMm) / 2;
  const oy = -(height * pixelMm) / 2;
  const y0b = bbox?.minY ?? 0;
  const y1b = bbox?.maxY ?? height - 1;
  const x0b = bbox?.minX ?? 0;
  const x1b = bbox?.maxX ?? width - 1;

  for (let y = y0b; y <= y1b; y++) {
    for (let x = x0b; x <= x1b; x++) {
      if (!solid(mask, width, height, x, y, bbox)) continue;

      // Image row 0 at top → +Y; Z is up
      const x0 = ox + x * pixelMm;
      const x1 = ox + (x + 1) * pixelMm;
      const y0 = oy + (height - 1 - y) * pixelMm;
      const y1 = oy + (height - y) * pixelMm;

      // Top (+Z)
      pushQuad(x0, y0, z1, x1, y0, z1, x1, y1, z1, x0, y1, z1);
      // Bottom (-Z)
      pushQuad(x0, y0, z0, x0, y1, z0, x1, y1, z0, x1, y0, z0);

      // -Y wall
      if (!solid(mask, width, height, x, y + 1, bbox)) {
        pushQuad(x0, y0, z0, x1, y0, z0, x1, y0, z1, x0, y0, z1);
      }
      // +Y wall
      if (!solid(mask, width, height, x, y - 1, bbox)) {
        pushQuad(x0, y1, z0, x0, y1, z1, x1, y1, z1, x1, y1, z0);
      }
      // -X wall
      if (!solid(mask, width, height, x - 1, y, bbox)) {
        pushQuad(x0, y0, z0, x0, y0, z1, x0, y1, z1, x0, y1, z0);
      }
      // +X wall
      if (!solid(mask, width, height, x + 1, y, bbox)) {
        pushQuad(x1, y0, z0, x1, y1, z0, x1, y1, z1, x1, y0, z1);
      }
    }
  }

  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geo.setIndex(indices);
  geo.computeVertexNormals();
  geo.computeBoundingBox();
  geo.computeBoundingSphere();
  return geo;
}

/**
 * Smooth extrusion: traced outlines (straight edges, sharp corners, curves)
 * extruded to height. Same XY placement as the pixel extrusion.
 */
export function extrudeMaskSmooth(
  mask: Uint8Array,
  width: number,
  height: number,
  bbox: { minX: number; minY: number; maxX: number; maxY: number },
  pixelMm: number,
  heightMm: number,
  z0 = 0,
  outline: Partial<OutlineOptions> = {}
): THREE.BufferGeometry | null {
  const mw = bbox.maxX - bbox.minX + 1;
  const mh = bbox.maxY - bbox.minY + 1;
  const local = mask.length === mw * mh;
  const outlines = local
    ? traceMaskOutlines(mask, mw, mh, { minX: 0, minY: 0, maxX: mw - 1, maxY: mh - 1 }, outline)
    : traceMaskOutlines(mask, width, height, bbox, outline);
  if (outlines.length === 0) return null;
  const ox = -(width * pixelMm) / 2;
  const oy = -(height * pixelMm) / 2;
  const dx = local ? bbox.minX : 0;
  const dy = local ? bbox.minY : 0;
  const toV = (p: Pt) =>
    new THREE.Vector2(ox + (p.x + dx) * pixelMm, oy + (height - (p.y + dy)) * pixelMm);

  const shapes: THREE.Shape[] = [];
  for (const o of outlines) {
    const outer = o.outer.map(toV);
    if (THREE.ShapeUtils.isClockWise(outer)) outer.reverse();
    const shape = new THREE.Shape(outer);
    for (const h of o.holes) {
      const hole = h.map(toV);
      if (!THREE.ShapeUtils.isClockWise(hole)) hole.reverse();
      shape.holes.push(new THREE.Path(hole));
    }
    shapes.push(shape);
  }

  const geo = new THREE.ExtrudeGeometry(shapes, {
    depth: heightMm,
    bevelEnabled: false,
    steps: 1,
    curveSegments: 1,
  });
  geo.deleteAttribute('uv');
  geo.translate(0, 0, z0);
  geo.computeVertexNormals();
  geo.computeBoundingBox();
  geo.computeBoundingSphere();
  const count = geo.getAttribute('position')?.count ?? 0;
  if (count < 3) {
    geo.dispose();
    return null;
  }
  return geo;
}

function triangleCountOf(geo: THREE.BufferGeometry): number {
  const idx = geo.getIndex();
  return Math.floor((idx ? idx.count : (geo.getAttribute('position')?.count ?? 0)) / 3);
}

function hexToNumber(hex: string): number {
  return parseInt(hex.replace('#', ''), 16);
}

/** Tight pixel box of enabled, printable regions (the 3D solid, not image padding). */
export function foregroundPixelBox(seg: SegmentedImage): PixelBox | null {
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const r of seg.regions) {
    if (!r.enabled || r.heightMm <= 0) continue;
    minX = Math.min(minX, r.minX);
    minY = Math.min(minY, r.minY);
    maxX = Math.max(maxX, r.maxX);
    maxY = Math.max(maxY, r.maxY);
  }
  if (!Number.isFinite(minX)) return null;
  return {
    minX,
    minY,
    maxX,
    maxY,
    widthPx: maxX - minX + 1,
    heightPx: maxY - minY + 1,
  };
}

export function pixelMmForModelWidth(seg: SegmentedImage, widthMm: number): number {
  const box = foregroundPixelBox(seg);
  const px = box && box.widthPx > 0 ? box.widthPx : Math.max(1, seg.width);
  return widthMm / px;
}

/** Millimetres per working pixel from source px/cm (accounts for downsample). */
export function pixelMmFromPxPerCm(seg: SegmentedImage, pxPerCm: number): number {
  const ppc = Math.max(1, pxPerCm);
  const scale = seg.downsample > 1e-9 ? seg.downsample : 1;
  return MM_PER_CM / (ppc * scale);
}

export function pixelMmForSettings(seg: SegmentedImage, settings: ExtrudeSettings): number {
  const ppc = settings.pxPerCm;
  if (ppc && ppc > 0) return pixelMmFromPxPerCm(seg, ppc);
  return pixelMmForModelWidth(seg, settings.widthMm);
}

/** Full source bitmap size at the given px/cm — not the 3D body. */
export function sourceImageSizeMm(
  seg: SegmentedImage,
  pxPerCm: number
): { widthMm: number; heightMm: number; widthCm: number; heightCm: number } {
  const mmPerPx = MM_PER_CM / Math.max(1, pxPerCm);
  const widthMm = seg.sourceWidth * mmPerPx;
  const heightMm = seg.sourceHeight * mmPerPx;
  return { widthMm, heightMm, widthCm: widthMm / MM_PER_CM, heightCm: heightMm / MM_PER_CM };
}

function makeBasePart(
  width: number,
  height: number,
  pixelMm: number,
  baseHeightMm: number,
  body: PixelBox | null
): ExtrudedPart {
  const bw = (body?.widthPx ?? width) * pixelMm;
  const bd = (body?.heightPx ?? height) * pixelMm;
  const geo = new THREE.BoxGeometry(bw, bd, baseHeightMm);
  const ox = -(width * pixelMm) / 2;
  const oy = -(height * pixelMm) / 2;
  let cx = 0;
  let cy = 0;
  if (body) {
    cx = ox + ((body.minX + body.maxX + 1) / 2) * pixelMm;
    const top = oy + (height - body.minY) * pixelMm;
    const bottom = oy + (height - 1 - body.maxY) * pixelMm;
    cy = (top + bottom) / 2;
  }
  geo.translate(cx, cy, baseHeightMm / 2);
  geo.computeVertexNormals();
  geo.computeBoundingBox();
  geo.computeBoundingSphere();
  return {
    id: 'base',
    name: 'Base',
    hex: '#f2f2f2',
    color: 0xf2f2f2,
    heightMm: baseHeightMm,
    geometry: geo,
    triangleCount: Math.floor((geo.getIndex()?.count ?? 0) / 3),
  };
}

function fitPartsToModelWidth(parts: ExtrudedPart[], widthMm: number) {
  const box = partsBoundingMm(parts);
  if (!box || box.widthMm < 1e-8) return;
  const s = widthMm / box.widthMm;
  if (Math.abs(s - 1) < 1e-5) return;
  const cx = (box.minX + box.maxX) / 2;
  const cy = (box.minY + box.maxY) / 2;
  for (const p of parts) {
    p.geometry.translate(-cx, -cy, 0);
    p.geometry.scale(s, s, 1);
    p.geometry.translate(cx, cy, 0);
    p.geometry.computeVertexNormals();
    p.geometry.computeBoundingBox();
    p.geometry.computeBoundingSphere();
  }
}

/** Smooth outline extrusion, falling back to pixel blocks. `mask` is packed to `box`. */
function extrudePacked(
  mask: Uint8Array,
  box: { minX: number; minY: number; maxX: number; maxY: number },
  width: number,
  height: number,
  settings: ExtrudeSettings,
  pixelMm: number,
  depthMm: number,
  z0: number
): THREE.BufferGeometry | null {
  let geo: THREE.BufferGeometry | null = null;
  if (settings.smoothEdges !== false) {
    try {
      geo = extrudeMaskSmooth(mask, width, height, box, pixelMm, depthMm, z0, settings.outline);
    } catch {
      geo = null;
    }
  }
  if (!geo) {
    const area = (box.maxX - box.minX + 1) * (box.maxY - box.minY + 1);
    if (area <= 400_000) {
      geo = extrudeMaskToGeometry(mask, width, height, pixelMm, depthMm, z0, box);
    }
  }
  if (!geo || triangleCountOf(geo) < 1) {
    geo?.dispose();
    return null;
  }
  return geo;
}

/** Height of the joined body: the lowest enabled part (0 = no body). */
export function sharedBodyHeightMm(seg: SegmentedImage): number {
  let min = Infinity;
  for (const r of seg.regions) {
    if (r.enabled && r.heightMm > 0) min = Math.min(min, r.heightMm);
  }
  return Number.isFinite(min) ? min : 0;
}

/** One solid under every enabled part, up to `bodyMm` — no seams between parts. */
function makeBodyPart(seg: SegmentedImage, settings: ExtrudeSettings, pixelMm: number, bodyMm: number): ExtrudedPart | null {
  const box = foregroundPixelBox(seg);
  if (!box || bodyMm <= 0) return null;
  const mw = box.widthPx;
  const mask = new Uint8Array(mw * box.heightPx);
  let largest: ImageRegion | null = null;
  for (const r of seg.regions) {
    if (!r.enabled || r.heightMm <= 0) continue;
    if (!largest || r.pixelCount > largest.pixelCount) largest = r;
    const rw = r.maxX - r.minX + 1;
    for (let y = r.minY; y <= r.maxY; y++) {
      const src = (y - r.minY) * rw;
      const dst = (y - box.minY) * mw - box.minX;
      for (let x = r.minX; x <= r.maxX; x++) if (r.mask[src + x - r.minX]) mask[dst + x] = 1;
    }
  }
  const z0 = settings.baseEnabled && settings.baseHeightMm > 0 ? settings.baseHeightMm : 0;
  const geo = extrudePacked(mask, box, seg.width, seg.height, settings, pixelMm, bodyMm, z0);
  if (!geo) return null;
  const printHex = largest?.printHex || '#000000';
  return {
    id: BODY_PART_ID,
    name: 'Body',
    hex: printHex,
    color: hexToNumber(printHex),
    heightMm: bodyMm,
    geometry: geo,
    triangleCount: triangleCountOf(geo),
  };
}

export function extrudeOneRegion(
  r: ImageRegion,
  width: number,
  height: number,
  settings: ExtrudeSettings,
  pixelMm: number,
  /** Joined body height below this part; only the rest is extruded. */
  bodyMm = 0
): ExtrudedPart | null {
  if (!r.enabled || r.heightMm <= 0) return null;
  const rise = r.heightMm - bodyMm;
  if (rise <= 1e-6) return null;
  const z0 = (settings.baseEnabled && settings.baseHeightMm > 0 ? settings.baseHeightMm : 0) + bodyMm;
  const geo = extrudePacked(r.mask, r, width, height, settings, pixelMm, rise, z0);
  if (!geo) return null;
  const printHex = r.printHex || '#000000';
  return {
    id: r.id,
    name: r.name,
    hex: printHex,
    color: hexToNumber(printHex),
    heightMm: r.heightMm,
    geometry: geo,
    triangleCount: triangleCountOf(geo),
  };
}

export function buildExtrudedParts(
  segmented: SegmentedImage,
  settings: ExtrudeSettings
): ExtrudedPart[] {
  const { width, height, regions } = segmented;
  const body = foregroundPixelBox(segmented);
  const pixelMm = pixelMmForSettings(segmented, settings);
  const parts: ExtrudedPart[] = [];

  if (settings.baseEnabled && settings.baseHeightMm > 0) {
    parts.push(makeBasePart(width, height, pixelMm, settings.baseHeightMm, body));
  }

  const bodyMm = settings.sharedBody ? sharedBodyHeightMm(segmented) : 0;
  if (bodyMm > 0) {
    const bodyPart = makeBodyPart(segmented, settings, pixelMm, bodyMm);
    if (bodyPart) parts.push(bodyPart);
  }

  for (const r of regions) {
    const part = extrudeOneRegion(r, width, height, settings, pixelMm, bodyMm);
    if (part) parts.push(part);
  }

  if (!settings.pxPerCm) {
    fitPartsToModelWidth(parts, settings.widthMm);
  }
  return parts;
}

/** Keep unchanged meshes; drop removed holes; rebuild only punched parts. */
export function syncExtrudedParts(
  prev: ExtrudedPart[],
  segmented: SegmentedImage,
  settings: ExtrudeSettings,
  removedIds: string[],
  changedIds: string[]
): ExtrudedPart[] {
  // The joined body depends on every part — rebuild it all.
  if (settings.sharedBody) {
    disposeExtruded(prev);
    return buildExtrudedParts(segmented, settings);
  }
  const drop = new Set([...removedIds, ...changedIds]);
  const keepBase = settings.baseEnabled && settings.baseHeightMm > 0;
  const alive = new Set(segmented.regions.filter((r) => r.enabled && r.heightMm > 0).map((r) => r.id));
  const next: ExtrudedPart[] = [];
  let hasBase = false;

  for (const p of prev) {
    if (p.id === 'base') {
      if (keepBase) {
        next.push(p);
        hasBase = true;
      } else {
        p.geometry.dispose();
      }
      continue;
    }
    if (drop.has(p.id) || !alive.has(p.id)) {
      p.geometry.dispose();
      continue;
    }
    next.push(p);
  }

  const pixelMm = pixelMmForSettings(segmented, settings);

  if (keepBase && !hasBase) {
    next.push(
      makeBasePart(
        segmented.width,
        segmented.height,
        pixelMm,
        settings.baseHeightMm,
        foregroundPixelBox(segmented)
      )
    );
  }

  const have = new Set(next.map((p) => p.id));
  for (const r of segmented.regions) {
    if (!alive.has(r.id) || have.has(r.id)) continue;
    const part = extrudeOneRegion(r, segmented.width, segmented.height, settings, pixelMm);
    if (part) next.push(part);
  }
  return next;
}

export function modelSizeMm(
  segmented: SegmentedImage,
  widthMm: number,
  pxPerCm?: number | null
): { widthMm: number; heightMm: number; depthMm: number; pixelMm: number } {
  const pixelMm = pixelMmForSettings(segmented, { widthMm, pxPerCm, baseHeightMm: 0, baseEnabled: false });
  const body = foregroundPixelBox(segmented);
  const bodyW = (body?.widthPx ?? segmented.width) * pixelMm;
  return {
    widthMm: pxPerCm && pxPerCm > 0 ? bodyW : widthMm,
    heightMm: (body?.heightPx ?? segmented.height) * pixelMm,
    depthMm: pixelMm,
    pixelMm,
  };
}

/** Axis-aligned bounds of the extruded solids in mm (the 3D body, not the source image). */
export function partsBoundingMm(parts: ExtrudedPart[]): {
  minX: number;
  minY: number;
  minZ: number;
  maxX: number;
  maxY: number;
  maxZ: number;
  widthMm: number;
  depthMm: number;
  heightMm: number;
} | null {
  let minX = Infinity;
  let minY = Infinity;
  let minZ = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  let maxZ = -Infinity;
  for (const p of parts) {
    if (!p.geometry.boundingBox) p.geometry.computeBoundingBox();
    const b = p.geometry.boundingBox;
    if (!b || b.isEmpty()) continue;
    minX = Math.min(minX, b.min.x);
    minY = Math.min(minY, b.min.y);
    minZ = Math.min(minZ, b.min.z);
    maxX = Math.max(maxX, b.max.x);
    maxY = Math.max(maxY, b.max.y);
    maxZ = Math.max(maxZ, b.max.z);
  }
  if (!Number.isFinite(minX)) return null;
  return {
    minX,
    minY,
    minZ,
    maxX,
    maxY,
    maxZ,
    widthMm: maxX - minX,
    depthMm: maxY - minY,
    heightMm: maxZ - minZ,
  };
}

export function disposeExtruded(parts: ExtrudedPart[]) {
  for (const p of parts) p.geometry.dispose();
}

export function updateRegion(
  regions: ImageRegion[],
  id: string,
  patch: Partial<Pick<ImageRegion, 'heightMm' | 'enabled' | 'name' | 'printHex' | 'printHexCustom'>>
): ImageRegion[] {
  return regions.map((r) => (r.id === id ? { ...r, ...patch } : r));
}
