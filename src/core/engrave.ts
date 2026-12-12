/**
 * 3MF Engrave core: cut a 2D design (a traced image mask) into one planar
 * surface of a closed triangle mesh.
 *
 * The selected surface (connected coplanar triangles) is removed and rebuilt:
 *  - the top is re-triangulated as "surface minus design" and keeps every
 *    original boundary vertex, so it stays welded to the rest of the mesh;
 *  - each design shape becomes a pocket: optional vertical wall, then a floor
 *    whose depth follows the edge profile (straight / rounded / V-groove).
 * Nothing else in the mesh changes, so a closed input gives a closed output.
 *
 * Plane frame: origin O, outward normal n, in-plane axes u (right) and v (up),
 * u × v = n. 2D points (x, y) are in mm on that plane; depth goes along -n.
 */
import { BufferGeometry, Float32BufferAttribute, ShapeUtils, Uint32BufferAttribute, Vector2 } from 'three';
import { traceMaskOutlines, type MaskOutline, type Pt } from './maskContour.ts';

export type Vec3 = [number, number, number];

export interface IndexedMesh {
  /** xyz per vertex. */
  positions: Float64Array;
  /** 3 vertex ids per triangle (CCW seen from outside). */
  indices: Uint32Array;
}

// ---------------------------------------------------------------- mesh basics

/** Weld a BufferGeometry into a shared-vertex mesh (drops degenerate triangles). */
export function meshFromGeometry(geo: BufferGeometry, weldTolMm = 1e-4): IndexedMesh {
  const pos = geo.getAttribute('position');
  const index = geo.getIndex();
  const q = 1 / weldTolMm;
  const map = new Map<string, number>();
  const positions: number[] = [];
  const remap = new Uint32Array(pos.count);
  for (let i = 0; i < pos.count; i++) {
    const x = pos.getX(i);
    const y = pos.getY(i);
    const z = pos.getZ(i);
    const key = `${Math.round(x * q)},${Math.round(y * q)},${Math.round(z * q)}`;
    let id = map.get(key);
    if (id === undefined) {
      id = positions.length / 3;
      positions.push(x, y, z);
      map.set(key, id);
    }
    remap[i] = id;
  }
  const triVerts = index ? index.count : pos.count;
  const out: number[] = [];
  for (let t = 0; t + 2 < triVerts; t += 3) {
    const a = remap[index ? index.getX(t) : t];
    const b = remap[index ? index.getX(t + 1) : t + 1];
    const c = remap[index ? index.getX(t + 2) : t + 2];
    if (a === b || b === c || a === c) continue;
    out.push(a, b, c);
  }
  return { positions: Float64Array.from(positions), indices: Uint32Array.from(out) };
}

/** Indexed geometry for export (3MF) or smooth display. */
export function meshToGeometry(mesh: IndexedMesh): BufferGeometry {
  const geo = new BufferGeometry();
  geo.setAttribute('position', new Float32BufferAttribute(Float32Array.from(mesh.positions), 3));
  geo.setIndex(new Uint32BufferAttribute(mesh.indices, 1));
  geo.computeVertexNormals();
  geo.computeBoundingBox();
  geo.computeBoundingSphere();
  return geo;
}

/** Flat-shaded, per-triangle coloured geometry; `tags[t]` picks `colors[tag]`. */
export function displayGeometry(mesh: IndexedMesh, tags: Uint8Array | null, colors: number[]): BufferGeometry {
  const triCount = mesh.indices.length / 3;
  const pos = new Float32Array(triCount * 9);
  const col = new Float32Array(triCount * 9);
  const rgb = colors.map((c) =>
    [((c >> 16) & 255) / 255, ((c >> 8) & 255) / 255, (c & 255) / 255].map((v) => v ** 2.2),
  );
  for (let t = 0; t < triCount; t++) {
    const c = rgb[tags ? tags[t] : 0] ?? rgb[0];
    for (let k = 0; k < 3; k++) {
      const v = mesh.indices[t * 3 + k];
      pos[t * 9 + k * 3] = mesh.positions[v * 3];
      pos[t * 9 + k * 3 + 1] = mesh.positions[v * 3 + 1];
      pos[t * 9 + k * 3 + 2] = mesh.positions[v * 3 + 2];
      col[t * 9 + k * 3] = c[0];
      col[t * 9 + k * 3 + 1] = c[1];
      col[t * 9 + k * 3 + 2] = c[2];
    }
  }
  const geo = new BufferGeometry();
  geo.setAttribute('position', new Float32BufferAttribute(pos, 3));
  geo.setAttribute('color', new Float32BufferAttribute(col, 3));
  geo.computeVertexNormals();
  geo.computeBoundingBox();
  geo.computeBoundingSphere();
  return geo;
}

export interface ClosedCheck {
  closed: boolean;
  /** Directed edges with no opposite edge (holes in the surface). */
  boundaryEdges: number;
  /** Edges used more than once in one direction (non-manifold / flipped). */
  nonManifoldEdges: number;
}

export function checkClosed(mesh: IndexedMesh): ClosedCheck {
  const n = mesh.positions.length / 3;
  const counts = new Map<number, number>();
  const idx = mesh.indices;
  for (let t = 0; t < idx.length; t += 3) {
    for (let k = 0; k < 3; k++) {
      const key = idx[t + k] * n + idx[t + ((k + 1) % 3)];
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }
  }
  let boundaryEdges = 0;
  let nonManifoldEdges = 0;
  for (const [key, c] of counts) {
    const a = Math.floor(key / n);
    const b = key - a * n;
    const rev = counts.get(b * n + a) ?? 0;
    if (c > 1) nonManifoldEdges++;
    else if (rev === 0) boundaryEdges++;
  }
  return { closed: boundaryEdges === 0 && nonManifoldEdges === 0, boundaryEdges, nonManifoldEdges };
}

/** Signed volume (mm³) of a closed mesh; positive when outward-facing. */
export function meshVolume(mesh: IndexedMesh): number {
  const p = mesh.positions;
  const idx = mesh.indices;
  let v = 0;
  for (let t = 0; t < idx.length; t += 3) {
    const a = idx[t] * 3;
    const b = idx[t + 1] * 3;
    const c = idx[t + 2] * 3;
    v +=
      p[a] * (p[b + 1] * p[c + 2] - p[b + 2] * p[c + 1]) -
      p[a + 1] * (p[b] * p[c + 2] - p[b + 2] * p[c]) +
      p[a + 2] * (p[b] * p[c + 1] - p[b + 1] * p[c]);
  }
  return v / 6;
}

/**
 * Flip parts that are inside-out (negative signed volume), so "into the
 * surface" really goes into the material. Parts = vertex-connected components.
 */
export function orientOutward(mesh: IndexedMesh): { mesh: IndexedMesh; parts: number; flipped: number } {
  const nV = mesh.positions.length / 3;
  const parent = new Int32Array(nV);
  for (let i = 0; i < nV; i++) parent[i] = i;
  const find = (x: number) => {
    while (parent[x] !== x) {
      parent[x] = parent[parent[x]];
      x = parent[x];
    }
    return x;
  };
  const idx = mesh.indices;
  for (let t = 0; t < idx.length; t += 3) {
    const a = find(idx[t]);
    const b = find(idx[t + 1]);
    const c = find(idx[t + 2]);
    parent[b] = a;
    parent[find(c)] = a;
  }
  const vol = new Map<number, number>();
  const p = mesh.positions;
  for (let t = 0; t < idx.length; t += 3) {
    const a = idx[t] * 3;
    const b = idx[t + 1] * 3;
    const c = idx[t + 2] * 3;
    const v =
      p[a] * (p[b + 1] * p[c + 2] - p[b + 2] * p[c + 1]) -
      p[a + 1] * (p[b] * p[c + 2] - p[b + 2] * p[c]) +
      p[a + 2] * (p[b] * p[c + 1] - p[b + 1] * p[c]);
    const root = find(idx[t]);
    vol.set(root, (vol.get(root) ?? 0) + v);
  }
  const inverted = new Set<number>();
  for (const [root, v] of vol) if (v < 0) inverted.add(root);
  if (inverted.size === 0) return { mesh, parts: vol.size, flipped: 0 };
  const out = Uint32Array.from(idx);
  for (let t = 0; t < out.length; t += 3) {
    if (!inverted.has(find(out[t]))) continue;
    const tmp = out[t + 1];
    out[t + 1] = out[t + 2];
    out[t + 2] = tmp;
  }
  return { mesh: { positions: mesh.positions, indices: out }, parts: vol.size, flipped: inverted.size };
}

function triNormal(mesh: IndexedMesh, t: number): { n: Vec3; area: number } {
  const p = mesh.positions;
  const a = mesh.indices[t * 3] * 3;
  const b = mesh.indices[t * 3 + 1] * 3;
  const c = mesh.indices[t * 3 + 2] * 3;
  const ux = p[b] - p[a];
  const uy = p[b + 1] - p[a + 1];
  const uz = p[b + 2] - p[a + 2];
  const vx = p[c] - p[a];
  const vy = p[c + 1] - p[a + 1];
  const vz = p[c + 2] - p[a + 2];
  const nx = uy * vz - uz * vy;
  const ny = uz * vx - ux * vz;
  const nz = ux * vy - uy * vx;
  const len = Math.hypot(nx, ny, nz);
  if (len < 1e-12) return { n: [0, 0, 0], area: 0 };
  return { n: [nx / len, ny / len, nz / len], area: len / 2 };
}

/** Closest triangle to a point (brute force; one call per click). */
export function nearestTriangle(mesh: IndexedMesh, point: Vec3, normalHint?: Vec3): number {
  const p = mesh.positions;
  const idx = mesh.indices;
  let best = -1;
  let bestD = Infinity;
  for (let t = 0; t < idx.length / 3; t++) {
    const d = pointTriDist2(point, p, idx[t * 3], idx[t * 3 + 1], idx[t * 3 + 2]);
    let score = d;
    if (normalHint && d < bestD + 1e-6) {
      const { n } = triNormal(mesh, t);
      // Break ties on shared edges towards the face that was hit.
      score = d + (1 - (n[0] * normalHint[0] + n[1] * normalHint[1] + n[2] * normalHint[2])) * 1e-7;
    }
    if (score < bestD) {
      bestD = score;
      best = t;
    }
  }
  return best;
}

function pointTriDist2(q: Vec3, p: Float64Array, ia: number, ib: number, ic: number): number {
  // Ericson, Real-Time Collision Detection 5.1.5
  const ax = p[ia * 3],
    ay = p[ia * 3 + 1],
    az = p[ia * 3 + 2];
  const bx = p[ib * 3],
    by = p[ib * 3 + 1],
    bz = p[ib * 3 + 2];
  const cx = p[ic * 3],
    cy = p[ic * 3 + 1],
    cz = p[ic * 3 + 2];
  const abx = bx - ax,
    aby = by - ay,
    abz = bz - az;
  const acx = cx - ax,
    acy = cy - ay,
    acz = cz - az;
  const apx = q[0] - ax,
    apy = q[1] - ay,
    apz = q[2] - az;
  const d1 = abx * apx + aby * apy + abz * apz;
  const d2 = acx * apx + acy * apy + acz * apz;
  const dist2 = (x: number, y: number, z: number) => (q[0] - x) ** 2 + (q[1] - y) ** 2 + (q[2] - z) ** 2;
  if (d1 <= 0 && d2 <= 0) return dist2(ax, ay, az);
  const bpx = q[0] - bx,
    bpy = q[1] - by,
    bpz = q[2] - bz;
  const d3 = abx * bpx + aby * bpy + abz * bpz;
  const d4 = acx * bpx + acy * bpy + acz * bpz;
  if (d3 >= 0 && d4 <= d3) return dist2(bx, by, bz);
  const vc = d1 * d4 - d3 * d2;
  if (vc <= 0 && d1 >= 0 && d3 <= 0) {
    const v = d1 / (d1 - d3);
    return dist2(ax + abx * v, ay + aby * v, az + abz * v);
  }
  const cpx = q[0] - cx,
    cpy = q[1] - cy,
    cpz = q[2] - cz;
  const d5 = abx * cpx + aby * cpy + abz * cpz;
  const d6 = acx * cpx + acy * cpy + acz * cpz;
  if (d6 >= 0 && d5 <= d6) return dist2(cx, cy, cz);
  const vb = d5 * d2 - d1 * d6;
  if (vb <= 0 && d2 >= 0 && d6 <= 0) {
    const w = d2 / (d2 - d6);
    return dist2(ax + acx * w, ay + acy * w, az + acz * w);
  }
  const va = d3 * d6 - d5 * d4;
  if (va <= 0 && d4 - d3 >= 0 && d5 - d6 >= 0) {
    const w = (d4 - d3) / (d4 - d3 + (d5 - d6));
    return dist2(bx + (cx - bx) * w, by + (cy - by) * w, bz + (cz - bz) * w);
  }
  const denom = 1 / (va + vb + vc);
  const v = vb * denom;
  const w = vc * denom;
  return dist2(ax + abx * v + acx * w, ay + aby * v + acy * w, az + abz * v + acz * w);
}

// ---------------------------------------------------------------- 2D helpers

function signedArea(pts: Pt[]): number {
  let a = 0;
  for (let i = 0, j = pts.length - 1; i < pts.length; j = i++) a += pts[j].x * pts[i].y - pts[i].x * pts[j].y;
  return a / 2;
}

function pointInLoop(p: Pt, pts: Pt[]): boolean {
  let inside = false;
  for (let i = 0, j = pts.length - 1; i < pts.length; j = i++) {
    const a = pts[i];
    const b = pts[j];
    if (a.y > p.y !== b.y > p.y && p.x < ((b.x - a.x) * (p.y - a.y)) / (b.y - a.y) + a.x) inside = !inside;
  }
  return inside;
}

function segDist2(px: number, py: number, ax: number, ay: number, bx: number, by: number): number {
  const dx = bx - ax;
  const dy = by - ay;
  const l2 = dx * dx + dy * dy;
  let t = l2 > 0 ? ((px - ax) * dx + (py - ay) * dy) / l2 : 0;
  t = t < 0 ? 0 : t > 1 ? 1 : t;
  const ex = ax + dx * t - px;
  const ey = ay + dy * t - py;
  return ex * ex + ey * ey;
}

function orient(ax: number, ay: number, bx: number, by: number, cx: number, cy: number): number {
  return (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
}

function segmentsCross(a: Pt, b: Pt, c: Pt, d: Pt): boolean {
  const o1 = orient(a.x, a.y, b.x, b.y, c.x, c.y);
  const o2 = orient(a.x, a.y, b.x, b.y, d.x, d.y);
  const o3 = orient(c.x, c.y, d.x, d.y, a.x, a.y);
  const o4 = orient(c.x, c.y, d.x, d.y, b.x, b.y);
  return o1 * o2 <= 0 && o3 * o4 <= 0 && !(o1 === 0 && o2 === 0);
}

/** Uniform bucket grid of 2D segments for distance / overlap queries. */
class SegGrid {
  readonly cell: number;
  private readonly buckets = new Map<number, number[]>();
  readonly seg: number[] = [];
  constructor(cell: number) {
    this.cell = Math.max(cell, 1e-4);
  }
  private key(ix: number, iy: number): number {
    return (ix + 1048576) * 2097152 + (iy + 1048576);
  }
  addLoop(pts: Pt[]) {
    for (let i = 0; i < pts.length; i++) {
      const a = pts[i];
      const b = pts[(i + 1) % pts.length];
      this.add(a.x, a.y, b.x, b.y);
    }
  }
  add(ax: number, ay: number, bx: number, by: number) {
    const id = this.seg.length / 4;
    this.seg.push(ax, ay, bx, by);
    const c = this.cell;
    const x0 = Math.floor(Math.min(ax, bx) / c);
    const x1 = Math.floor(Math.max(ax, bx) / c);
    const y0 = Math.floor(Math.min(ay, by) / c);
    const y1 = Math.floor(Math.max(ay, by) / c);
    for (let ix = x0; ix <= x1; ix++) {
      for (let iy = y0; iy <= y1; iy++) {
        const k = this.key(ix, iy);
        const list = this.buckets.get(k);
        if (list) list.push(id);
        else this.buckets.set(k, [id]);
      }
    }
  }
  /** Segment ids whose cells touch the box (may repeat). */
  near(minX: number, minY: number, maxX: number, maxY: number, visit: (id: number) => void) {
    const c = this.cell;
    const x0 = Math.floor(minX / c);
    const x1 = Math.floor(maxX / c);
    const y0 = Math.floor(minY / c);
    const y1 = Math.floor(maxY / c);
    for (let ix = x0; ix <= x1; ix++) {
      for (let iy = y0; iy <= y1; iy++) {
        const list = this.buckets.get(this.key(ix, iy));
        if (list) for (const id of list) visit(id);
      }
    }
  }
  /** Distance to the nearest segment, capped at `maxR`. */
  distance(x: number, y: number, maxR: number): number {
    let best = maxR * maxR;
    const s = this.seg;
    this.near(x - maxR, y - maxR, x + maxR, y + maxR, (id) => {
      const d = segDist2(x, y, s[id * 4], s[id * 4 + 1], s[id * 4 + 2], s[id * 4 + 3]);
      if (d < best) best = d;
    });
    return Math.sqrt(best);
  }
}

// ---------------------------------------------------------------- surface pick

export interface SurfaceLoop {
  /** Mesh vertex ids (region loops) or new ids (design loops). */
  ids: number[];
  pts: Pt[];
}

export interface SurfacePolygon {
  outer: SurfaceLoop;
  holes: SurfaceLoop[];
}

export interface CylinderInfo {
  /** Point on the axis (circle centre) and unit axis direction (image "up"). */
  center: Vec3;
  axis: Vec3;
  radiusMm: number;
  /** true: outside wall (material inside); false: inside wall (bore). */
  convex: boolean;
  /** Angle the selected strip covers around the axis (≤ 360). */
  arcDeg: number;
  heightMm: number;
}

export interface SurfaceRegion {
  kind: 'plane' | 'cylinder';
  seed: number;
  /** Triangle ids of the surface. */
  triangles: Uint32Array;
  /** Outward normal / frame at the picked point (planes: everywhere). */
  normal: Vec3;
  origin: Vec3;
  u: Vec3;
  v: Vec3;
  /** Surface outline in surface coordinates (cylinders: unrolled, mm). */
  polygons: SurfacePolygon[];
  bbox: { minX: number; minY: number; maxX: number; maxY: number };
  center: Pt;
  areaMm2: number;
  /** Surface (x, y) and depth into the material → world point. */
  toWorld: (x: number, y: number, depth: number) => Vec3;
  /** Outward unit normal at surface (x, y). */
  normalAt: (x: number, y: number) => Vec3;
  /** World point → surface (x, y); `nearX` picks the unrolled copy closest to it. */
  toSurface: (p: Vec3, nearX?: number) => Pt;
  /**
   * Where a view ray meets the (ideal) surface, seen from the outside: the
   * plane, or the cylinder side facing the ray. Null if it misses.
   */
  rayHit: (origin: Vec3, dir: Vec3, nearX?: number) => { pt: Pt; world: Vec3 } | null;
  /** Sorted x positions (cylinders: facet lines) new triangles are split at, so they follow the curve. */
  splitXs: number[];
  /** Per split line: an id shared by the lines one full turn apart (cylinders). */
  splitPhase: number[];
  cylinder?: CylinderInfo;
}

export interface RegionOptions {
  /** Max angle between neighbouring triangle normals and the surface normal. */
  angleDeg: number;
  /** Max distance of a vertex from the surface plane. */
  planeTolMm: number;
}

export const DEFAULT_REGION_OPTIONS: RegionOptions = { angleDeg: 1, planeTolMm: 0.02 };

const topoCache = new WeakMap<IndexedMesh, Map<number, number>>();

/** Directed edge (a→b, key a*n+b) → triangle id. */
function edgeMap(mesh: IndexedMesh): Map<number, number> {
  const cached = topoCache.get(mesh);
  if (cached) return cached;
  const n = mesh.positions.length / 3;
  const map = new Map<number, number>();
  const idx = mesh.indices;
  for (let t = 0; t < idx.length / 3; t++) {
    for (let k = 0; k < 3; k++) map.set(idx[t * 3 + k] * n + idx[t * 3 + ((k + 1) % 3)], t);
  }
  topoCache.set(mesh, map);
  return map;
}

function dot(a: Vec3, b: Vec3): number {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

function cross(a: Vec3, b: Vec3): Vec3 {
  return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
}

function normalize(a: Vec3): Vec3 {
  const l = Math.hypot(a[0], a[1], a[2]) || 1;
  return [a[0] / l, a[1] / l, a[2] / l];
}

function vertexOf(mesh: IndexedMesh, vid: number): Vec3 {
  return [mesh.positions[vid * 3], mesh.positions[vid * 3 + 1], mesh.positions[vid * 3 + 2]];
}

/** In-plane axes: v follows world +Z (or ±Y on top / bottom faces), u = v × n. */
export function planeAxes(n: Vec3): { u: Vec3; v: Vec3 } {
  const up: Vec3 = Math.abs(n[2]) > 0.9 ? (n[2] > 0 ? [0, 1, 0] : [0, -1, 0]) : [0, 0, 1];
  const d = dot(up, n);
  const v = normalize([up[0] - n[0] * d, up[1] - n[1] * d, up[2] - n[2] * d]);
  const u = cross(v, n);
  return { u, v };
}

/** Breadth-first flood over shared edges from `seed`, keeping triangles that pass `accept`. */
function floodRegion(mesh: IndexedMesh, seed: number, accept: (t: number) => boolean, limit = Infinity): number[] {
  const idx = mesh.indices;
  const nV = mesh.positions.length / 3;
  const edges = edgeMap(mesh);
  const seen = new Uint8Array(idx.length / 3);
  const tris = [seed];
  seen[seed] = 1;
  for (let qi = 0; qi < tris.length && tris.length < limit; qi++) {
    const t = tris[qi];
    for (let k = 0; k < 3; k++) {
      const nb = edges.get(idx[t * 3 + ((k + 1) % 3)] * nV + idx[t * 3 + k]);
      if (nb === undefined || seen[nb]) continue;
      seen[nb] = 1;
      if (accept(nb)) tris.push(nb);
    }
  }
  return tris;
}

/**
 * Outline loops of a set of triangles laid out in surface coordinates.
 * `corner(t, k)` gives each triangle corner a key (the same mesh vertex may
 * get two keys where an unrolled cylinder is cut open), its mesh id and 2D point.
 */
function traceRegionLoops(
  mesh: IndexedMesh,
  tris: number[],
  corner: (t: number, k: number) => { key: number; pt: Pt },
): SurfacePolygon[] | null {
  const idx = mesh.indices;
  const keyId = new Map<number, number>();
  const keyPt = new Map<number, Pt>();
  const keys: number[] = [];
  let maxKey = 1;
  for (const t of tris) {
    for (let k = 0; k < 3; k++) {
      const c = corner(t, k);
      keys.push(c.key);
      keyId.set(c.key, idx[t * 3 + k]);
      if (!keyPt.has(c.key)) keyPt.set(c.key, c.pt);
      if (c.key + 1 > maxKey) maxKey = c.key + 1;
    }
  }
  const K = maxKey;
  const regionEdges = new Set<number>();
  for (let i = 0; i < tris.length; i++) {
    for (let k = 0; k < 3; k++) regionEdges.add(keys[i * 3 + k] * K + keys[i * 3 + ((k + 1) % 3)]);
  }
  // Boundary = region edges whose opposite edge is not in the region (by key).
  const out = new Map<number, number[]>();
  let boundaryCount = 0;
  for (let i = 0; i < tris.length; i++) {
    for (let k = 0; k < 3; k++) {
      const a = keys[i * 3 + k];
      const b = keys[i * 3 + ((k + 1) % 3)];
      if (regionEdges.has(b * K + a)) continue;
      const list = out.get(a);
      if (list) list.push(b);
      else out.set(a, [b]);
      boundaryCount++;
    }
  }
  if (boundaryCount === 0) return null;

  const loops: SurfaceLoop[] = [];
  for (const [start, list] of out) {
    while (list.length > 0) {
      const ks = [start];
      let prev = start;
      let cur = list.pop()!;
      let guard = boundaryCount + 2;
      while (cur !== start && guard-- > 0) {
        ks.push(cur);
        const cand = out.get(cur);
        if (!cand || cand.length === 0) break;
        let pick = 0;
        if (cand.length > 1) {
          // Pinched vertex: keep the interior on the left — smallest clockwise
          // turn from the edge we came in on.
          const c = keyPt.get(cur)!;
          const back = keyPt.get(prev)!;
          const bx = back.x - c.x;
          const by = back.y - c.y;
          let best = Infinity;
          for (let i = 0; i < cand.length; i++) {
            const w = keyPt.get(cand[i])!;
            const wx = w.x - c.x;
            const wy = w.y - c.y;
            let ccw = Math.atan2(bx * wy - by * wx, bx * wx + by * wy);
            if (ccw < 0) ccw += Math.PI * 2;
            const cw = (Math.PI * 2 - ccw) % (Math.PI * 2);
            if (cw < best) {
              best = cw;
              pick = i;
            }
          }
        }
        const next = cand.splice(pick, 1)[0];
        prev = cur;
        cur = next;
      }
      if (ks.length >= 3) loops.push({ ids: ks.map((q) => keyId.get(q)!), pts: ks.map((q) => keyPt.get(q)!) });
    }
  }
  const polygons = nestSurfaceLoops(loops);
  return polygons.length ? polygons : null;
}

function polygonBounds(polygons: SurfacePolygon[]) {
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const poly of polygons) {
    for (const q of poly.outer.pts) {
      minX = Math.min(minX, q.x);
      minY = Math.min(minY, q.y);
      maxX = Math.max(maxX, q.x);
      maxY = Math.max(maxY, q.y);
    }
  }
  return { minX, minY, maxX, maxY };
}

/** Flood-fill the flat surface around `seedTri` and trace its outline loops. */
export function selectPlanarRegion(
  mesh: IndexedMesh,
  seedTri: number,
  options: Partial<RegionOptions> = {},
): SurfaceRegion | null {
  const o = { ...DEFAULT_REGION_OPTIONS, ...options };
  const triCount = mesh.indices.length / 3;
  if (seedTri < 0 || seedTri >= triCount) return null;
  const seed = triNormal(mesh, seedTri);
  if (seed.area <= 0) return null;
  const n0 = seed.n;
  const p = mesh.positions;
  const idx = mesh.indices;
  const d0 = dot(n0, vertexOf(mesh, idx[seedTri * 3]));
  const cosTol = Math.cos((o.angleDeg * Math.PI) / 180);

  const tris = floodRegion(mesh, seedTri, (t) => {
    const tn = triNormal(mesh, t);
    if (tn.area > 0 && dot(tn.n, n0) < cosTol) return false;
    for (let k = 0; k < 3; k++) {
      const v = idx[t * 3 + k] * 3;
      if (Math.abs(n0[0] * p[v] + n0[1] * p[v + 1] + n0[2] * p[v + 2] - d0) > o.planeTolMm) return false;
    }
    return true;
  });

  // Area-weighted plane through the surface.
  const nSum: Vec3 = [0, 0, 0];
  const cSum: Vec3 = [0, 0, 0];
  let area = 0;
  for (const t of tris) {
    const tn = triNormal(mesh, t);
    if (tn.area <= 0) continue;
    nSum[0] += tn.n[0] * tn.area;
    nSum[1] += tn.n[1] * tn.area;
    nSum[2] += tn.n[2] * tn.area;
    for (let k = 0; k < 3; k++) {
      const v = idx[t * 3 + k] * 3;
      cSum[0] += (p[v] * tn.area) / 3;
      cSum[1] += (p[v + 1] * tn.area) / 3;
      cSum[2] += (p[v + 2] * tn.area) / 3;
    }
    area += tn.area;
  }
  const normal = normalize(nSum);
  const origin: Vec3 = [cSum[0] / area, cSum[1] / area, cSum[2] / area];
  const { u, v } = planeAxes(normal);
  const toSurface = (q: Vec3): Pt => {
    const d: Vec3 = [q[0] - origin[0], q[1] - origin[1], q[2] - origin[2]];
    return { x: dot(d, u), y: dot(d, v) };
  };
  const polygons = traceRegionLoops(mesh, tris, (t, k) => {
    const vid = idx[t * 3 + k];
    return { key: vid, pt: toSurface(vertexOf(mesh, vid)) };
  });
  if (!polygons) return null;
  const bbox = polygonBounds(polygons);
  return {
    kind: 'plane',
    seed: seedTri,
    triangles: Uint32Array.from(tris),
    normal,
    origin,
    u,
    v,
    polygons,
    bbox,
    center: { x: (bbox.minX + bbox.maxX) / 2, y: (bbox.minY + bbox.maxY) / 2 },
    areaMm2: area,
    toWorld: (x, y, depth) => [
      origin[0] + u[0] * x + v[0] * y - normal[0] * depth,
      origin[1] + u[1] * x + v[1] * y - normal[1] * depth,
      origin[2] + u[2] * x + v[2] * y - normal[2] * depth,
    ],
    normalAt: () => normal,
    toSurface,
    rayHit: (o, d) => {
      const den = dot(d, normal);
      if (Math.abs(den) < 1e-12) return null;
      const t = dot([origin[0] - o[0], origin[1] - o[1], origin[2] - o[2]], normal) / den;
      if (t < 0) return null;
      const w: Vec3 = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
      return { pt: toSurface(w), world: w };
    },
    splitXs: [],
    splitPhase: [],
  };
}

/** Smallest-eigenvalue eigenvector of a symmetric 3×3 matrix (power iteration on trace·I − M). */
function smallestEigenvector(m: number[]): Vec3 {
  const tr = m[0] + m[4] + m[8] + 1e-12;
  const a = [tr - m[0], -m[1], -m[2], -m[3], tr - m[4], -m[5], -m[6], -m[7], tr - m[8]];
  let x: Vec3 = normalize([0.31, 0.57, 0.76]);
  for (let i = 0; i < 200; i++) {
    x = normalize([
      a[0] * x[0] + a[1] * x[1] + a[2] * x[2],
      a[3] * x[0] + a[4] * x[1] + a[5] * x[2],
      a[6] * x[0] + a[7] * x[1] + a[8] * x[2],
    ]);
  }
  return x;
}

/** Algebraic (Kåsa) circle fit. */
function fitCircle(pts: [number, number][]): { cx: number; cy: number; r: number } | null {
  let sxx = 0,
    sxy = 0,
    syy = 0,
    sx = 0,
    sy = 0,
    sxz = 0,
    syz = 0,
    sz = 0;
  const n = pts.length;
  if (n < 3) return null;
  for (const [x, y] of pts) {
    const z = x * x + y * y;
    sxx += x * x;
    sxy += x * y;
    syy += y * y;
    sx += x;
    sy += y;
    sxz += x * z;
    syz += y * z;
    sz += z;
  }
  // [sxx sxy sx; sxy syy sy; sx sy n] [D E F]ᵀ = -[sxz syz sz]ᵀ
  const A = [sxx, sxy, sx, sxy, syy, sy, sx, sy, n];
  const b = [-sxz, -syz, -sz];
  const det3 = (m: number[]) =>
    m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6]) + m[2] * (m[3] * m[7] - m[4] * m[6]);
  const det = det3(A);
  if (Math.abs(det) < 1e-18) return null;
  const col = (i: number) => {
    const m = A.slice();
    m[i] = b[0];
    m[3 + i] = b[1];
    m[6 + i] = b[2];
    return det3(m) / det;
  };
  const D = col(0);
  const E = col(1);
  const F = col(2);
  const cx = -D / 2;
  const cy = -E / 2;
  const r2 = cx * cx + cy * cy - F;
  return r2 > 0 ? { cx, cy, r: Math.sqrt(r2) } : null;
}

/**
 * Cylindrical surface (outside or bore) around `seedTri`, unrolled so x runs
 * around the axis (arc length, mm) and y along it. The strip is cut open
 * opposite the picked point.
 */
export function selectCylinderRegion(mesh: IndexedMesh, seedTri: number): SurfaceRegion | null {
  const idx = mesh.indices;
  const triCount = idx.length / 3;
  if (seedTri < 0 || seedTri >= triCount) return null;
  const seed = triNormal(mesh, seedTri);
  if (seed.area <= 0) return null;

  // Smoothly connected neighbourhood (no sharp edges).
  const cosSmooth = Math.cos((35 * Math.PI) / 180);
  const normals = new Map<number, Vec3>();
  const nrm = (t: number) => {
    let n = normals.get(t);
    if (!n) {
      n = triNormal(mesh, t).n;
      normals.set(t, n);
    }
    return n;
  };
  const edges = edgeMap(mesh);
  const nV = mesh.positions.length / 3;
  const smooth: number[] = [seedTri];
  const seenS = new Set<number>([seedTri]);
  for (let qi = 0; qi < smooth.length && smooth.length < 60000; qi++) {
    const t = smooth[qi];
    for (let k = 0; k < 3; k++) {
      const nb = edges.get(idx[t * 3 + ((k + 1) % 3)] * nV + idx[t * 3 + k]);
      if (nb === undefined || seenS.has(nb)) continue;
      seenS.add(nb);
      if (triNormal(mesh, nb).area > 0 && dot(nrm(nb), nrm(t)) >= cosSmooth) smooth.push(nb);
    }
  }
  if (smooth.length < 3) return null;

  // Axis: the direction most smooth-triangle normals are perpendicular to.
  const sinTol = Math.sin((2.5 * Math.PI) / 180);
  const sample = smooth.length > 3000 ? smooth.filter((_, i) => i % Math.ceil(smooth.length / 3000) === 0) : smooth;
  const n0 = seed.n;
  let bestAxis: Vec3 | null = null;
  let bestScore = 0;
  const step = Math.max(1, Math.floor(smooth.length / 400));
  for (let i = 0; i < smooth.length; i += step) {
    const nj = nrm(smooth[i]);
    const c = cross(n0, nj);
    if (Math.hypot(c[0], c[1], c[2]) < Math.sin((4 * Math.PI) / 180)) continue;
    const a = normalize(c);
    let score = 0;
    for (const t of sample) if (Math.abs(dot(nrm(t), a)) < sinTol) score += triNormal(mesh, t).area;
    if (score > bestScore) {
      bestScore = score;
      bestAxis = a;
    }
  }
  if (!bestAxis) return null;
  // Refine with all inliers: least-squares direction ⟂ to their normals.
  const inliers = smooth.filter((t) => Math.abs(dot(nrm(t), bestAxis!)) < sinTol);
  if (inliers.length < 3) return null;
  const M = [0, 0, 0, 0, 0, 0, 0, 0, 0];
  for (const t of inliers) {
    const n = nrm(t);
    const w = triNormal(mesh, t).area;
    for (let r = 0; r < 3; r++) for (let c = 0; c < 3; c++) M[r * 3 + c] += w * n[r] * n[c];
  }
  let axis = smallestEigenvector(M);
  if (Math.abs(dot(axis, bestAxis)) < 0.99) axis = bestAxis;
  // Image "up" follows the axis: towards +Z when the axis is mostly vertical.
  if (Math.abs(axis[2]) >= 0.5 ? axis[2] < 0 : axis[0] + axis[1] < 0) axis = [-axis[0], -axis[1], -axis[2]];
  const e1 = normalize(Math.abs(axis[0]) < 0.9 ? cross(axis, [1, 0, 0]) : cross(axis, [0, 1, 0]));
  const e2 = cross(axis, e1);

  // Circle through the inlier vertices (projected along the axis).
  const vids = new Set<number>();
  for (const t of inliers) for (let k = 0; k < 3; k++) vids.add(idx[t * 3 + k]);
  const proj = [...vids].map((vid): [number, number] => {
    const q = vertexOf(mesh, vid);
    return [dot(q, e1), dot(q, e2)];
  });
  const circle = fitCircle(proj);
  if (!circle) return null;
  const R = circle.r;
  let worst = 0;
  for (const [x, y] of proj) worst = Math.max(worst, Math.abs(Math.hypot(x - circle.cx, y - circle.cy) - R));
  const radTol = Math.max(0.05, R * 0.004);
  if (worst > radTol * 4 || R < 0.5) return null;
  const C: Vec3 = [
    e1[0] * circle.cx + e2[0] * circle.cy,
    e1[1] * circle.cx + e2[1] * circle.cy,
    e1[2] * circle.cx + e2[2] * circle.cy,
  ];
  const radialOf = (q: Vec3) => {
    const d: Vec3 = [q[0] - C[0], q[1] - C[1], q[2] - C[2]];
    const h = dot(d, axis);
    return { h, x: dot(d, e1), y: dot(d, e2) };
  };
  const seedCentroid = triCentroid(mesh, seedTri);
  const sr = radialOf(seedCentroid);
  const convex = dot(n0, [e1[0] * sr.x + e2[0] * sr.y, e1[1] * sr.x + e2[1] * sr.y, e1[2] * sr.x + e2[2] * sr.y]) > 0;
  const sign = convex ? 1 : -1;
  const theta0 = Math.atan2(sr.y, sr.x);

  // The surface: smooth-connected triangles on this cylinder, facing radially.
  const cosFace = Math.cos((25 * Math.PI) / 180);
  const tris = floodRegion(mesh, seedTri, (t) => {
    const tn = triNormal(mesh, t);
    if (tn.area <= 0) return false;
    for (let k = 0; k < 3; k++) {
      const r = radialOf(vertexOf(mesh, idx[t * 3 + k]));
      if (Math.abs(Math.hypot(r.x, r.y) - R) > radTol) return false;
    }
    const c = radialOf(triCentroid(mesh, t));
    const radial: Vec3 = normalize([e1[0] * c.x + e2[0] * c.y, e1[1] * c.x + e2[1] * c.y, e1[2] * c.x + e2[2] * c.y]);
    return dot(tn.n, radial) * sign >= cosFace;
  });
  if (tris.length < 2) return null;

  // Unroll: x = arc length from the picked angle (sign keeps u × v = outward n), y = height.
  const wrap = (a: number) => {
    let w = a;
    while (w > Math.PI) w -= Math.PI * 2;
    while (w <= -Math.PI) w += Math.PI * 2;
    return w;
  };
  const sR = sign * R;
  const toSurface = (q: Vec3, nearX?: number): Pt => {
    const r = radialOf(q);
    let x = sR * wrap(Math.atan2(r.y, r.x) - theta0);
    if (nearX !== undefined) {
      const period = 2 * Math.PI * R;
      while (x - nearX > period / 2) x -= period;
      while (nearX - x > period / 2) x += period;
    }
    return { x, y: r.h };
  };

  // Vertex angles around the axis (facet lines of a faceted wall).
  const ang: [number, number][] = [];
  const tv = new Set<number>();
  for (const t of tris) for (let k = 0; k < 3; k++) tv.add(idx[t * 3 + k]);
  for (const vid of tv) {
    const r = radialOf(vertexOf(mesh, vid));
    ang.push([Math.atan2(r.y, r.x), Math.hypot(r.x, r.y)]);
  }
  ang.sort((a, b) => a[0] - b[0]);
  const sect: [number, number][] = [];
  for (const [a, r] of ang) {
    const last = sect[sect.length - 1];
    if (last && a - last[0] < 1e-5) continue;
    sect.push([a, r]);
  }
  const radialDir = (theta: number): Vec3 => [
    e1[0] * Math.cos(theta) + e2[0] * Math.sin(theta),
    e1[1] * Math.cos(theta) + e2[1] * Math.sin(theta),
    e1[2] * Math.cos(theta) + e2[2] * Math.sin(theta),
  ];
  const period = 2 * Math.PI * R;

  // Locator over the unrolled triangles, so new surface points sit on the
  // model's own facets rather than on the ideal circle.
  const flat = new Float64Array(tris.length * 6);
  let fx0 = Infinity;
  let fx1 = -Infinity;
  let fy0 = Infinity;
  let fy1 = -Infinity;
  tris.forEach((t, i) => {
    const cx = toSurface(triCentroid(mesh, t)).x;
    for (let k = 0; k < 3; k++) {
      const q = toSurface(vertexOf(mesh, idx[t * 3 + k]), cx);
      flat[i * 6 + k * 2] = q.x;
      flat[i * 6 + k * 2 + 1] = q.y;
      fx0 = Math.min(fx0, q.x);
      fx1 = Math.max(fx1, q.x);
      fy0 = Math.min(fy0, q.y);
      fy1 = Math.max(fy1, q.y);
    }
  });
  const cellSize = Math.max(0.5, Math.sqrt(((fx1 - fx0) * (fy1 - fy0)) / Math.max(1, tris.length)) * 2);
  const gw = Math.max(1, Math.ceil((fx1 - fx0) / cellSize));
  const gh = Math.max(1, Math.ceil((fy1 - fy0) / cellSize));
  const cells = new Map<number, number[]>();
  const cellOf = (x: number, y: number) =>
    Math.min(gw - 1, Math.max(0, Math.floor((x - fx0) / cellSize))) +
    Math.min(gh - 1, Math.max(0, Math.floor((y - fy0) / cellSize))) * gw;
  for (let i = 0; i < tris.length; i++) {
    let ax = Infinity;
    let bx = -Infinity;
    let ay = Infinity;
    let by = -Infinity;
    for (let k = 0; k < 3; k++) {
      ax = Math.min(ax, flat[i * 6 + k * 2]);
      bx = Math.max(bx, flat[i * 6 + k * 2]);
      ay = Math.min(ay, flat[i * 6 + k * 2 + 1]);
      by = Math.max(by, flat[i * 6 + k * 2 + 1]);
    }
    const c0 = cellOf(ax, ay);
    const c1 = cellOf(bx, by);
    for (let cy = Math.floor(c0 / gw); cy <= Math.floor(c1 / gw); cy++) {
      for (let cx = c0 % gw; cx <= c1 % gw; cx++) {
        const key = cx + cy * gw;
        const list = cells.get(key);
        if (list) list.push(i);
        else cells.set(key, [i]);
      }
    }
  }
  const surfacePoint = (x: number, y: number): Vec3 | null => {
    for (const xx of [x, x - period, x + period]) {
      if (xx < fx0 - 1e-3 || xx > fx1 + 1e-3) continue;
      const list = cells.get(cellOf(xx, y));
      if (!list) continue;
      let best = -Infinity;
      let bi = -1;
      let bw: Vec3 = [0, 0, 0];
      for (const i of list) {
        const ax = flat[i * 6];
        const ay = flat[i * 6 + 1];
        const v0x = flat[i * 6 + 2] - ax;
        const v0y = flat[i * 6 + 3] - ay;
        const v1x = flat[i * 6 + 4] - ax;
        const v1y = flat[i * 6 + 5] - ay;
        const den = v0x * v1y - v1x * v0y;
        if (Math.abs(den) < 1e-14) continue;
        const px = xx - ax;
        const py = y - ay;
        const b1 = (px * v1y - v1x * py) / den;
        const b2 = (v0x * py - px * v0y) / den;
        const b0 = 1 - b1 - b2;
        const m = Math.min(b0, b1, b2);
        if (m > best) {
          best = m;
          bi = i;
          bw = [b0, b1, b2];
        }
      }
      if (bi >= 0 && best > -1e-3) {
        const t = tris[bi];
        const out: Vec3 = [0, 0, 0];
        for (let k = 0; k < 3; k++) {
          const q = vertexOf(mesh, idx[t * 3 + k]);
          out[0] += q[0] * bw[k];
          out[1] += q[1] * bw[k];
          out[2] += q[2] * bw[k];
        }
        return out;
      }
    }
    return null;
  };
  const toWorld = (x: number, y: number, depth: number): Vec3 => {
    const theta = theta0 + x / sR;
    const rd = radialDir(theta);
    const on = surfacePoint(x, y) ?? [
      C[0] + axis[0] * y + rd[0] * R,
      C[1] + axis[1] * y + rd[1] * R,
      C[2] + axis[2] * y + rd[2] * R,
    ];
    const off = sign * depth;
    return [on[0] - rd[0] * off, on[1] - rd[1] * off, on[2] - rd[2] * off];
  };
  const normalAt = (x: number): Vec3 => {
    const rd = radialDir(theta0 + x / sR);
    return [rd[0] * sign, rd[1] * sign, rd[2] * sign];
  };

  // Each triangle is unrolled next to its own centroid, so the strip opens
  // along mesh edges opposite the pick; a vertex there gets two keys.
  const polygons = traceRegionLoops(mesh, tris, (t, k) => {
    const cx = toSurface(triCentroid(mesh, t)).x;
    const vid = idx[t * 3 + k];
    const pt = toSurface(vertexOf(mesh, vid), cx);
    const base = toSurface(vertexOf(mesh, vid)).x;
    const branch = Math.round((pt.x - base) / period);
    return { key: vid * 3 + (branch === 0 ? 0 : branch > 0 ? 1 : 2), pt };
  });
  if (!polygons) return null;
  const bbox = polygonBounds(polygons);
  let area = 0;
  for (const t of tris) area += triNormal(mesh, t).area;

  // Split lines: the facet angles (so a faceted wall stays exact), thinned,
  // with gaps filled so chords stay within 0.01 mm of the curve. They repeat
  // every full turn so both sides of the seam are cut alike.
  const maxGap = Math.max(0.2, Math.min(2, 2 * R * Math.acos(Math.max(-1, 1 - 0.01 / R))));
  const x0 = bbox.minX;
  const phase = (x: number) => (((x - x0) % period) + period) % period;
  const cand = [...new Set(sect.map(([a]) => phase(sR * wrap(a - theta0))))].sort((a, b) => a - b);
  const baseXs: number[] = [];
  let last = cand.length ? cand[0] : 0;
  const fill = (to: number) => {
    const k = Math.ceil((to - last) / maxGap - 1e-9);
    for (let j = 1; j < k; j++) baseXs.push(last + ((to - last) * j) / k);
  };
  if (cand.length) baseXs.push(cand[0]);
  for (const x of cand.slice(1)) {
    if (x - last < maxGap * 0.5 || cand[0] + period - x < maxGap * 0.5) continue;
    fill(x);
    baseXs.push(x);
    last = x;
  }
  fill((cand.length ? cand[0] : 0) + period);
  const lineList: [number, number][] = [];
  baseXs.forEach((bx, i) => {
    for (let k = -1; k <= 2; k++) {
      const x = x0 + bx + k * period;
      if (x > bbox.minX + 1e-4 && x < bbox.maxX - 1e-4) lineList.push([x, i]);
    }
  });
  lineList.sort((a, b) => a[0] - b[0]);
  const splitXs = lineList.map((l) => l[0]);
  const splitPhase = lineList.map((l) => l[1]);
  const nSeed = normalAt(0);
  const vSeed = axis;
  const uSeed = cross(vSeed, nSeed);
  return {
    kind: 'cylinder',
    seed: seedTri,
    triangles: Uint32Array.from(tris),
    normal: nSeed,
    origin: toWorld(0, sr.h, 0),
    u: uSeed,
    v: vSeed,
    polygons,
    bbox,
    center: { x: (bbox.minX + bbox.maxX) / 2, y: (bbox.minY + bbox.maxY) / 2 },
    areaMm2: area,
    toWorld,
    normalAt,
    toSurface,
    rayHit: (o, d, nearX) => {
      // Solve |(o + t d − C)⊥axis| = R; outside: nearer root, bore: farther one.
      const oc: Vec3 = [o[0] - C[0], o[1] - C[1], o[2] - C[2]];
      const oa = dot(oc, axis);
      const da = dot(d, axis);
      const p0: Vec3 = [oc[0] - axis[0] * oa, oc[1] - axis[1] * oa, oc[2] - axis[2] * oa];
      const d0: Vec3 = [d[0] - axis[0] * da, d[1] - axis[1] * da, d[2] - axis[2] * da];
      const A = dot(d0, d0);
      const B = 2 * dot(p0, d0);
      const Cq = dot(p0, p0) - R * R;
      const disc = B * B - 4 * A * Cq;
      if (A < 1e-12 || disc < 0) return null;
      const sq = Math.sqrt(disc);
      const t = convex ? (-B - sq) / (2 * A) : (-B + sq) / (2 * A);
      if (t < 0) return null;
      const w: Vec3 = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
      return { pt: toSurface(w, nearX), world: w };
    },
    splitXs,
    splitPhase,
    cylinder: {
      center: C,
      axis,
      radiusMm: R,
      convex,
      arcDeg: Math.min(360, ((bbox.maxX - bbox.minX) / R) * (180 / Math.PI)),
      heightMm: bbox.maxY - bbox.minY,
    },
  };
}

function triCentroid(mesh: IndexedMesh, t: number): Vec3 {
  const a = vertexOf(mesh, mesh.indices[t * 3]);
  const b = vertexOf(mesh, mesh.indices[t * 3 + 1]);
  const c = vertexOf(mesh, mesh.indices[t * 3 + 2]);
  return [(a[0] + b[0] + c[0]) / 3, (a[1] + b[1] + c[1]) / 3, (a[2] + b[2] + c[2]) / 3];
}

/**
 * The surface under a click: a flat face, or — when the flat patch is only a
 * sliver of a larger curved wall — the cylinder it belongs to.
 */
export function selectSurface(mesh: IndexedMesh, seedTri: number): SurfaceRegion | null {
  const plane = selectPlanarRegion(mesh, seedTri);
  let cyl: SurfaceRegion | null = null;
  try {
    cyl = selectCylinderRegion(mesh, seedTri);
  } catch {
    cyl = null;
  }
  if (!cyl) return plane;
  if (!plane) return cyl;
  return cyl.areaMm2 > plane.areaMm2 * 1.5 ? cyl : plane;
}

/** CCW loops are outers, CW loops are holes of the smallest outer around them. */
function nestSurfaceLoops(loops: SurfaceLoop[]): SurfacePolygon[] {
  const outers: { loop: SurfaceLoop; area: number; holes: SurfaceLoop[] }[] = [];
  const holes: SurfaceLoop[] = [];
  for (const l of loops) {
    const a = signedArea(l.pts);
    if (Math.abs(a) < 1e-9) continue;
    if (a > 0) outers.push({ loop: l, area: a, holes: [] });
    else holes.push(l);
  }
  for (const h of holes) {
    let best: (typeof outers)[number] | null = null;
    for (const o of outers) {
      if ((!best || o.area < best.area) && pointInLoop(h.pts[0], o.loop.pts)) best = o;
    }
    best?.holes.push(h);
  }
  return outers.map((o) => ({ outer: o.loop, holes: o.holes }));
}

// ---------------------------------------------------------------- design

export interface EngraveDesign {
  /** Image size (px). */
  width: number;
  height: number;
  /** Traced outlines in image pixels (y down). */
  outlines: MaskOutline[];
  /** Design pixel bounds (inclusive). */
  bbox: { minX: number; minY: number; maxX: number; maxY: number };
  pixelCount: number;
  /** alpha: opaque pixels are the design; dark: no transparency, dark pixels are. */
  mode: 'alpha' | 'dark';
}

export interface DesignOptions {
  /** Pixels at or above this alpha (0–255) are engraved. */
  minAlpha: number;
  /** Engrave the other pixels instead. */
  invert: boolean;
  /** Smooth staircase edges into lines and curves. */
  smooth: boolean;
  /**
   * Optimized smoothing (on top of `smooth`): evens out curves (corners stay
   * sharp) and drops points the curve does not need — smoother cut walls and
   * fewer triangles.
   */
  optimize: boolean;
}

export const DEFAULT_DESIGN_OPTIONS: DesignOptions = { minAlpha: 255, invert: false, smooth: true, optimize: false };

/** Image RGBA → binary mask → outlines. Returns null when nothing is engraved. */
export function traceDesign(
  rgba: Uint8ClampedArray | Uint8Array,
  width: number,
  height: number,
  options: Partial<DesignOptions> = {},
): EngraveDesign | null {
  const o = { ...DEFAULT_DESIGN_OPTIONS, ...options };
  const count = width * height;
  let transparent = 0;
  for (let i = 0; i < count; i++) if (rgba[i * 4 + 3] < 128) transparent++;
  const mode: EngraveDesign['mode'] = transparent >= count * 0.005 ? 'alpha' : 'dark';
  const mask = new Uint8Array(count);
  let minX = width;
  let minY = height;
  let maxX = -1;
  let maxY = -1;
  let pixelCount = 0;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const i = y * width + x;
      let on: boolean;
      if (mode === 'alpha') on = rgba[i * 4 + 3] >= o.minAlpha;
      else {
        const lum = 0.2126 * rgba[i * 4] + 0.7152 * rgba[i * 4 + 1] + 0.0722 * rgba[i * 4 + 2];
        on = lum < 128;
      }
      if (o.invert) on = !on;
      if (!on) continue;
      mask[i] = 1;
      pixelCount++;
      if (x < minX) minX = x;
      if (x > maxX) maxX = x;
      if (y < minY) minY = y;
      if (y > maxY) maxY = y;
    }
  }
  if (pixelCount === 0) return null;
  const bbox = { minX, minY, maxX, maxY };
  if (o.smooth && o.optimize) {
    const outlines = traceSubpixel(rgba, width, height, mode, o);
    if (outlines.length) return { width, height, outlines, bbox, pixelCount, mode };
  }
  const outlines = traceMaskOutlines(
    mask,
    width,
    height,
    bbox,
    o.smooth ? {} : { smoothPasses: 0, snapCornerPx: 0, jogBandPx: 0, straightenDeg: 0 },
  );
  if (outlines.length === 0) return null;
  return { width, height, outlines, bbox, pixelCount, mode };
}

/**
 * Optimized smoothing: trace the anti-aliased edge itself (the 50 % opacity
 * line, interpolated between pixel centres) instead of the hard pixel mask,
 * then fair it. Hard-edged images get a little more smoothing.
 */
function traceSubpixel(
  rgba: Uint8ClampedArray | Uint8Array,
  width: number,
  height: number,
  mode: EngraveDesign['mode'],
  o: DesignOptions,
): MaskOutline[] {
  // Field (one pixel of zero padding all round) and level: inside = f ≥ level.
  const W = width + 2;
  const H = height + 2;
  const f = new Float32Array(W * H);
  let level = mode === 'alpha' ? Math.min(o.minAlpha - 0.5, 127.5) : 127.5;
  let soft = 0;
  let edge = 0;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const i = (y * width + x) * 4;
      let v = mode === 'alpha' ? rgba[i + 3] : 255 - (0.2126 * rgba[i] + 0.7152 * rgba[i + 1] + 0.0722 * rgba[i + 2]);
      if (v > 8 && v < 247) soft++;
      if (v > 0 && v < 255) edge++;
      if (o.invert) v = 255 - v;
      f[(y + 1) * W + x + 1] = v;
    }
  }
  if (o.invert) {
    level = 255 - level + 1e-3;
    // Outside the image counts as background, which is now "inside": keep it out.
    for (let x = 0; x < W; x++) f[x] = f[(H - 1) * W + x] = -1;
    for (let y = 0; y < H; y++) f[y * W] = f[y * W + W - 1] = -1;
  }
  const sigma = edge > 0 && soft / edge > 0.3 ? 2 : 2.4;

  // Marching squares. Crossing on edge id: horizontal (x,y)-(x+1,y) = 2k,
  // vertical (x,y)-(x,y+1) = 2k+1, k = y*W+x. Segments run from an in→out
  // crossing (clockwise round the cell) to its out→in partner.
  const next = new Map<number, number>();
  const point = new Map<number, Pt>();
  const at = (x: number, y: number) => f[y * W + x];
  const cross = (id: number, x0: number, y0: number, x1: number, y1: number) => {
    if (!point.has(id)) {
      const a = at(x0, y0);
      const b = at(x1, y1);
      const t = Math.min(1, Math.max(0, (level - a) / (b - a)));
      // Back to image pixel coordinates (pixel centres at integer + 0).
      point.set(id, { x: x0 + (x1 - x0) * t - 1, y: y0 + (y1 - y0) * t - 1 });
    }
    return id;
  };
  for (let y = 0; y < H - 1; y++) {
    for (let x = 0; x < W - 1; x++) {
      const c = [at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)];
      const ins = c.map((v) => v >= level);
      if (ins[0] === ins[1] && ins[1] === ins[2] && ins[2] === ins[3]) continue;
      // Clockwise edges (y down): top, right, bottom, left.
      const k = y * W + x;
      const edges: [number, number, number, number, number][] = [
        [2 * k, x, y, x + 1, y],
        [2 * (k + 1) + 1, x + 1, y, x + 1, y + 1],
        [2 * (k + W), x + 1, y + 1, x, y + 1],
        [2 * k + 1, x, y + 1, x, y],
      ];
      const xs: { id: number; out: boolean }[] = [];
      for (let e = 0; e < 4; e++) {
        const a = ins[e];
        const b = ins[(e + 1) % 4];
        if (a === b) continue;
        const [id, ax, ay, bx, by] = edges[e];
        cross(id, ax, ay, bx, by);
        xs.push({ id, out: a });
      }
      const centerIn = (c[0] + c[1] + c[2] + c[3]) / 4 >= level;
      for (let i = 0; i < xs.length; i++) {
        if (!xs[i].out) continue;
        // Partner out→in crossing: the one before (corner pieces) or after
        // (centre inside joins the inside corners) on the clockwise walk.
        const n = xs.length;
        const j = xs.length === 4 && centerIn ? (i + 1) % n : (i - 1 + n) % n;
        next.set(xs[i].id, xs[j].id);
      }
    }
  }
  const loops: Pt[][] = [];
  for (const startId of next.keys()) {
    if (!next.has(startId)) continue;
    const loop: Pt[] = [];
    let id = startId;
    let guard = next.size + 1;
    while (guard-- > 0) {
      const nx = next.get(id);
      if (nx === undefined) break;
      next.delete(id);
      loop.push(point.get(id)!);
      id = nx;
      if (id === startId) break;
    }
    const clean = cleanLoop(loop, 1e-4);
    if (clean.length >= 3 && Math.abs(signedArea(clean)) >= 0.5) loops.push(clean);
  }
  // Nest: outers are the loops whose orientation matches the largest loop.
  if (loops.length === 0) return [];
  const areas = loops.map(signedArea);
  let big = 0;
  for (let i = 1; i < loops.length; i++) if (Math.abs(areas[i]) > Math.abs(areas[big])) big = i;
  const outerSign = Math.sign(areas[big]);
  const outers = loops.map((l, i) => ({ l, a: Math.abs(areas[i]), outer: Math.sign(areas[i]) === outerSign }));
  const result = new Map<Pt[], MaskOutline>();
  for (const e of outers) if (e.outer) result.set(e.l, { outer: e.l, holes: [] });
  for (const e of outers) {
    if (e.outer) continue;
    let best: (typeof outers)[number] | null = null;
    for (const c of outers) {
      if (c.outer && c.a > e.a && (!best || c.a < best.a) && pointInLoop(e.l[0], c.l)) best = c;
    }
    if (best) result.get(best.l)!.holes.push(e.l);
  }
  return [...result.values()].map((ol) => optimizeOutline(ol, sigma));
}

const OPT_SPACING_PX = 0.5;
/** Corners: turn of at least this over ±OPT_CORNER_SPAN_PX stays sharp. */
const OPT_CORNER_DEG = 70;
const OPT_CORNER_SPAN_PX = 3;
const OPT_TOL_PX = 0.05;

function optimizeOutline(ol: MaskOutline, sigma: number): MaskOutline {
  return { outer: optimizeLoop(ol.outer, sigma), holes: ol.holes.map((h) => optimizeLoop(h, sigma)) };
}

/**
 * Fair one closed outline: resample, Gaussian-smooth with the real corners
 * pinned (sharp at a few-pixel scale), then Douglas–Peucker between them.
 * Falls back to the input if the shape would change noticeably.
 */
function optimizeLoop(pts: Pt[], sigma: number): Pt[] {
  const n = pts.length;
  if (n < 4) return pts;
  // 1) Resample evenly.
  const res: Pt[] = [];
  for (let i = 0; i < n; i++) {
    const a = pts[i];
    const b = pts[(i + 1) % n];
    res.push(a);
    const k = Math.floor(Math.hypot(b.x - a.x, b.y - a.y) / OPT_SPACING_PX);
    for (let j = 1; j < k; j++) res.push({ x: a.x + ((b.x - a.x) * j) / k, y: a.y + ((b.y - a.y) * j) / k });
  }
  const m = res.length;
  if (m < 8) return pts;
  // 2) Corners: big turn between the chords ±span, local maximum.
  const span = Math.max(2, Math.round(OPT_CORNER_SPAN_PX / OPT_SPACING_PX));
  const turnAt = new Float64Array(m);
  if (m > span * 4) {
    for (let i = 0; i < m; i++) {
      const a = res[(i - span + m) % m];
      const b = res[i];
      const c = res[(i + span) % m];
      const ax = b.x - a.x;
      const ay = b.y - a.y;
      const bx = c.x - b.x;
      const by = c.y - b.y;
      const la = Math.hypot(ax, ay);
      const lb = Math.hypot(bx, by);
      if (la < 1e-9 || lb < 1e-9) continue;
      turnAt[i] = (Math.acos(Math.max(-1, Math.min(1, (ax * bx + ay * by) / (la * lb)))) * 180) / Math.PI;
    }
  }
  const pin = new Uint8Array(m);
  for (let i = 0; i < m; i++) {
    if (turnAt[i] < OPT_CORNER_DEG) continue;
    let isMax = true;
    for (let d = -span; d <= span && isMax; d++) {
      const j = (i + d + m) % m;
      if (d !== 0 && (turnAt[j] > turnAt[i] || (turnAt[j] === turnAt[i] && d < 0))) isMax = false;
    }
    if (isMax) pin[i] = 1;
  }
  // 3) Gaussian via binomial [1 2 1]/4 passes (variance ½ sample² each).
  const passes = Math.max(1, Math.round(2 * (sigma / OPT_SPACING_PX) ** 2));
  let xs = Float64Array.from(res, (q) => q.x);
  let ys = Float64Array.from(res, (q) => q.y);
  for (let k = 0; k < passes; k++) {
    const nx = new Float64Array(m);
    const ny = new Float64Array(m);
    for (let i = 0; i < m; i++) {
      if (pin[i]) {
        nx[i] = xs[i];
        ny[i] = ys[i];
        continue;
      }
      const a = (i - 1 + m) % m;
      const b = (i + 1) % m;
      nx[i] = (xs[a] + 2 * xs[i] + xs[b]) / 4;
      ny[i] = (ys[a] + 2 * ys[i] + ys[b]) / 4;
    }
    xs = nx;
    ys = ny;
  }
  const sm: Pt[] = [];
  for (let i = 0; i < m; i++) sm.push({ x: xs[i], y: ys[i] });
  // 4) Douglas–Peucker between pins (or between two far-apart points).
  let anchors: number[] = [];
  for (let i = 0; i < m; i++) if (pin[i]) anchors.push(i);
  if (anchors.length < 2) anchors = [0, Math.floor(m / 2)];
  const keep = new Uint8Array(m);
  for (const a of anchors) keep[a] = 1;
  const stack: [number, number][] = anchors.map((a, k) => [a, anchors[(k + 1) % anchors.length]]);
  while (stack.length) {
    const [i0, i1] = stack.pop()!;
    const steps = (i1 - i0 + m) % m || m;
    if (steps < 2) continue;
    const a = sm[i0];
    const b = sm[i1];
    let best = -1;
    let bi = -1;
    for (let s = 1; s < steps; s++) {
      const q = sm[(i0 + s) % m];
      const d = segDist2(q.x, q.y, a.x, a.y, b.x, b.y);
      if (d > best) {
        best = d;
        bi = s;
      }
    }
    if (best > OPT_TOL_PX * OPT_TOL_PX) {
      const mid = (i0 + bi) % m;
      keep[mid] = 1;
      stack.push([i0, mid], [mid, i1]);
    }
  }
  const out: Pt[] = [];
  for (let i = 0; i < m; i++) if (keep[i]) out.push(sm[i]);
  if (out.length < 3) return pts;
  // Guard: same orientation and nearly the same area, else keep the input.
  const a0 = signedArea(pts);
  const a1 = signedArea(out);
  if (Math.sign(a0) !== Math.sign(a1) || Math.abs(a1 - a0) > Math.abs(a0) * 0.08 + 2) return pts;
  return out;
}

// ---------------------------------------------------------------- settings

export type EngraveProfile = 'straight' | 'rounded' | 'v';

export interface EngraveSettings {
  depthMm: number;
  profile: EngraveProfile;
  /** Rounded: radius of the curve as % of the depth (100 = full quarter round). */
  curvePct: number;
  /** V-groove: included angle of the V, degrees. */
  vAngleDeg: number;
  /** Design width on the surface (height follows the image aspect). */
  widthMm: number;
  /** Design centre offset from the surface centre (surface right / up). */
  offsetXMm: number;
  offsetYMm: number;
  rotationDeg: number;
  mirror: boolean;
  /** Floor mesh spacing for rounded / V profiles, mm (0 = auto). */
  resolutionMm: number;
}

export const DEFAULT_ENGRAVE_SETTINGS: EngraveSettings = {
  depthMm: 1,
  profile: 'straight',
  curvePct: 100,
  vAngleDeg: 90,
  widthMm: 40,
  offsetXMm: 0,
  offsetYMm: 0,
  rotationDeg: 0,
  mirror: false,
  resolutionMm: 0,
};

export interface EdgeProfile {
  /** Vertical wall height at the design edge. */
  wall: number;
  /** Distance from the edge after which the floor is flat at full depth. */
  dMax: number;
  depthAt: (d: number) => number;
}

/** Cross-section: depth (mm, ≥ 0) as a function of distance from the design edge. */
export function edgeProfile(s: Pick<EngraveSettings, 'depthMm' | 'profile' | 'curvePct' | 'vAngleDeg'>): EdgeProfile {
  const D = Math.max(1e-3, s.depthMm);
  if (s.profile === 'v') {
    const half = (Math.min(170, Math.max(10, s.vAngleDeg)) * Math.PI) / 360;
    const t = Math.tan(half);
    return { wall: 0, dMax: D * t, depthAt: (d) => Math.min(D, d / t) };
  }
  if (s.profile === 'rounded') {
    const r = (D * Math.min(400, Math.max(5, s.curvePct))) / 100;
    if (r <= D) {
      // Vertical wall, then a quarter round into the floor.
      const wall = D - r;
      return {
        wall,
        dMax: r,
        depthAt: (d) => (d >= r ? D : wall + Math.sqrt(Math.max(0, r * r - (r - d) * (r - d)))),
      };
    }
    // Shallow arc from the surface edge, tangent to the floor.
    const dc = Math.sqrt(2 * r * D - D * D);
    return {
      wall: 0,
      dMax: dc,
      depthAt: (d) => (d >= dc ? D : Math.max(0, D - r + Math.sqrt(Math.max(0, r * r - (dc - d) * (dc - d))))),
    };
  }
  return { wall: D, dMax: 0, depthAt: () => D };
}

// ---------------------------------------------------------------- placement

export interface PlacedShape {
  /** CCW outer, CW holes (surface 2D, mm). */
  outer: Pt[];
  holes: Pt[][];
  ok: boolean;
  /** Why the shape is left out. */
  reason?: 'outside' | 'edge' | 'hole';
}

export interface EngravePlan {
  shapes: PlacedShape[];
  designWidthMm: number;
  designHeightMm: number;
  /** Design centre on the surface (2D). */
  center: Pt;
  /** Closest approach of an engraved shape to the surface outline (capped). */
  minEdgeMm: number | null;
}

const EDGE_PROBE_MM = 3;

function cleanLoop(pts: Pt[], eps: number): Pt[] {
  const out: Pt[] = [];
  for (const q of pts) {
    const last = out[out.length - 1];
    if (last && Math.hypot(q.x - last.x, q.y - last.y) <= eps) continue;
    out.push(q);
  }
  while (out.length > 2 && Math.hypot(out[0].x - out[out.length - 1].x, out[0].y - out[out.length - 1].y) <= eps)
    out.pop();
  return out;
}

/** Place the design on the surface and flag shapes that do not fit inside it. */
export function planEngraving(region: SurfaceRegion, design: EngraveDesign, s: EngraveSettings): EngravePlan {
  const bw = design.bbox.maxX + 1 - design.bbox.minX;
  const bh = design.bbox.maxY + 1 - design.bbox.minY;
  const scale = Math.max(1e-6, s.widthMm) / bw;
  const cx = (design.bbox.minX + design.bbox.maxX + 1) / 2;
  const cy = (design.bbox.minY + design.bbox.maxY + 1) / 2;
  const rot = (s.rotationDeg * Math.PI) / 180;
  const cos = Math.cos(rot);
  const sin = Math.sin(rot);
  const center = { x: region.center.x + s.offsetXMm, y: region.center.y + s.offsetYMm };
  const mx = s.mirror ? -1 : 1;
  const map = (q: Pt): Pt => {
    const lx = (q.x - cx) * scale * mx;
    const ly = -(q.y - cy) * scale;
    return { x: center.x + lx * cos - ly * sin, y: center.y + lx * sin + ly * cos };
  };
  const eps = Math.max(1e-5, scale * 1e-3);
  const orientLoop = (pts: Pt[], ccw: boolean) => {
    const loop = cleanLoop(pts.map(map), eps);
    const a = signedArea(loop);
    if (a > 0 !== ccw) loop.reverse();
    return loop;
  };

  // Surface outline segments for overlap / edge-distance checks.
  const diag = Math.hypot(region.bbox.maxX - region.bbox.minX, region.bbox.maxY - region.bbox.minY);
  const grid = new SegGrid(Math.max(EDGE_PROBE_MM, diag / 64));
  for (const poly of region.polygons) {
    grid.addLoop(poly.outer.pts);
    for (const h of poly.holes) grid.addLoop(h.pts);
  }
  const touchTol = Math.max(0.02, s.depthMm * 0.02);
  let minEdge = Infinity;

  const shapes: PlacedShape[] = [];
  for (const ol of design.outlines) {
    const outer = orientLoop(ol.outer, true);
    if (outer.length < 3) continue;
    const holes = ol.holes.map((h) => orientLoop(h, false)).filter((h) => h.length >= 3);
    const shape: PlacedShape = { outer, holes, ok: true };
    shapes.push(shape);

    // 1) No crossing / touching of the surface outline.
    let edgeD = Infinity;
    let crosses = false;
    const segs = grid.seg;
    for (const loop of [outer, ...holes]) {
      for (let i = 0; i < loop.length && !crosses; i++) {
        const a = loop[i];
        const b = loop[(i + 1) % loop.length];
        const r = EDGE_PROBE_MM;
        grid.near(
          Math.min(a.x, b.x) - r,
          Math.min(a.y, b.y) - r,
          Math.max(a.x, b.x) + r,
          Math.max(a.y, b.y) + r,
          (id) => {
            if (crosses) return;
            const c = { x: segs[id * 4], y: segs[id * 4 + 1] };
            const d = { x: segs[id * 4 + 2], y: segs[id * 4 + 3] };
            if (segmentsCross(a, b, c, d)) {
              crosses = true;
              return;
            }
            const dd = Math.sqrt(
              Math.min(
                segDist2(a.x, a.y, c.x, c.y, d.x, d.y),
                segDist2(c.x, c.y, a.x, a.y, b.x, b.y),
                segDist2(d.x, d.y, a.x, a.y, b.x, b.y),
              ),
            );
            if (dd < edgeD) edgeD = dd;
          },
        );
      }
    }
    if (crosses) {
      shape.ok = false;
      shape.reason = 'outside';
      continue;
    }
    // 2) Inside a surface polygon (not in one of its holes).
    const probe = outer[0];
    const poly = region.polygons.find(
      (pg) => pointInLoop(probe, pg.outer.pts) && !pg.holes.some((h) => pointInLoop(probe, h.pts)),
    );
    if (!poly) {
      shape.ok = false;
      shape.reason = 'outside';
      continue;
    }
    if (edgeD < touchTol) {
      shape.ok = false;
      shape.reason = 'edge';
      continue;
    }
    // 3) A through-hole of the surface may sit in a design hole, not in the cut.
    const swallowsHole = poly.holes.some((h) => {
      const q = h.pts[0];
      return pointInLoop(q, outer) && !holes.some((dh) => pointInLoop(q, dh));
    });
    if (swallowsHole) {
      shape.ok = false;
      shape.reason = 'hole';
      continue;
    }
    if (edgeD < minEdge) minEdge = edgeD;
  }

  return {
    shapes,
    designWidthMm: s.widthMm,
    designHeightMm: (s.widthMm * bh) / bw,
    center,
    minEdgeMm: shapes.some((sh) => sh.ok) ? Math.min(minEdge, EDGE_PROBE_MM) : null,
  };
}

// ---------------------------------------------------------------- triangulation

interface TriLoop {
  ids: number[];
  pts: Pt[];
}

/**
 * Earcut one polygon with holes and keep every input vertex: earcut drops
 * collinear points (and we drop near-collinear ones on purpose), which would
 * leave T-junctions against the walls / the rest of the mesh, so those points
 * are fanned back into the triangle whose edge they sit on.
 */
function triangulatePolygon(outer: TriLoop, holes: TriLoop[], out: number[]): number {
  const loops = [outer, ...holes];
  const pts: Pt[] = [];
  const ids: number[] = [];
  const ranges: [number, number][] = [];
  for (const l of loops) {
    ranges.push([pts.length, l.pts.length]);
    for (let i = 0; i < l.pts.length; i++) {
      pts.push(l.pts[i]);
      ids.push(l.ids[i]);
    }
  }
  // Near-collinear points (resampled straight edges) make earcut cut sliver
  // "ears" on the wrong side; leave them out and fan them back in below.
  const kept: number[][] = ranges.map(([start, len]) => {
    const keep: number[] = [];
    for (let k = 0; k < len; k++) {
      const a = pts[start + ((k + len - 1) % len)];
      const b = pts[start + k];
      const c = pts[start + ((k + 1) % len)];
      const abx = b.x - a.x;
      const aby = b.y - a.y;
      const bcx = c.x - b.x;
      const bcy = c.y - b.y;
      const cr = Math.abs(abx * bcy - aby * bcx);
      const dt = abx * bcx + aby * bcy;
      if (dt > 0 && cr <= 1e-7 * Math.hypot(abx, aby) * Math.hypot(bcx, bcy)) continue;
      keep.push(start + k);
    }
    return keep.length >= 3 ? keep : Array.from({ length: len }, (_, k) => start + k);
  });
  const local = kept.flat();
  const contour = kept[0].map((i) => new Vector2(pts[i].x, pts[i].y));
  const holeV = kept.slice(1).map((l) => l.map((i) => new Vector2(pts[i].x, pts[i].y)));
  const faces = ShapeUtils.triangulateShape(contour, holeV);
  const tris: (number[] | null)[] = faces.map((f) => [local[f[0]], local[f[1]], local[f[2]]]);

  const failures = repairTJunctions(pts, ranges, tris);
  // Earcut (and the fans above) wind every triangle the same way; decide the
  // flip once from the total area so near-zero slivers are never flipped alone.
  let total = 0;
  for (const t of tris) {
    if (!t) continue;
    const a = pts[t[0]];
    const b = pts[t[1]];
    const c = pts[t[2]];
    total += orient(a.x, a.y, b.x, b.y, c.x, c.y);
  }
  const flip = total < 0;
  for (const t of tris) {
    if (!t) continue;
    if (flip) out.push(ids[t[0]], ids[t[2]], ids[t[1]]);
    else out.push(ids[t[0]], ids[t[1]], ids[t[2]]);
  }
  return failures;
}

/**
 * Every polygon edge must be a triangle edge. A triangle edge that is used once
 * but is not a polygon edge has boundary points lying on it (collinear points
 * earcut skipped or merged): split that triangle into a fan through them.
 * Returns the number of boundary points that could not be placed.
 */
function repairTJunctions(pts: Pt[], ranges: [number, number][], tris: (number[] | null)[]): number {
  const n = pts.length;
  const ekey = (a: number, b: number) => (a < b ? a * n + b : b * n + a);
  const polyEdges = new Set<number>();
  for (const [start, len] of ranges) {
    for (let k = 0; k < len; k++) polyEdges.add(ekey(start + k, start + ((k + 1) % len)));
  }

  // Point buckets for "which boundary points lie on this segment".
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const q of pts) {
    minX = Math.min(minX, q.x);
    minY = Math.min(minY, q.y);
    maxX = Math.max(maxX, q.x);
    maxY = Math.max(maxY, q.y);
  }
  const span = Math.max(maxX - minX, maxY - minY, 1e-9);
  const cell = span / Math.max(1, Math.min(512, Math.sqrt(n) * 2));
  const buckets = new Map<number, number[]>();
  const bkey = (ix: number, iy: number) => ix * 4096 + iy;
  const cellOf = (v: number, lo: number) => Math.floor((v - lo) / cell);
  for (let i = 0; i < n; i++) {
    const k = bkey(cellOf(pts[i].x, minX), cellOf(pts[i].y, minY));
    const list = buckets.get(k);
    if (list) list.push(i);
    else buckets.set(k, [i]);
  }
  const onSegment = (p: number, q: number): number[] => {
    const a = pts[p];
    const b = pts[q];
    const dx = b.x - a.x;
    const dy = b.y - a.y;
    const l2 = dx * dx + dy * dy;
    const tol = Math.sqrt(l2) * 1e-7 + span * 1e-12;
    const found: { i: number; t: number }[] = [];
    for (let ix = cellOf(Math.min(a.x, b.x), minX); ix <= cellOf(Math.max(a.x, b.x), minX); ix++) {
      for (let iy = cellOf(Math.min(a.y, b.y), minY); iy <= cellOf(Math.max(a.y, b.y), minY); iy++) {
        for (const i of buckets.get(bkey(ix, iy)) ?? []) {
          if (i === p || i === q) continue;
          const c = pts[i];
          const t = ((c.x - a.x) * dx + (c.y - a.y) * dy) / l2;
          if (t <= 1e-9 || t >= 1 - 1e-9) continue;
          if (Math.abs(dx * (c.y - a.y) - dy * (c.x - a.x)) / Math.sqrt(l2) > tol) continue;
          found.push({ i, t });
        }
      }
    }
    found.sort((u, v) => u.t - v.t);
    return found.map((f) => f.i);
  };

  const edgeTris = new Map<number, number[]>();
  const addTri = (ti: number) => {
    const t = tris[ti]!;
    for (let k = 0; k < 3; k++) {
      const key = ekey(t[k], t[(k + 1) % 3]);
      const list = edgeTris.get(key);
      if (list) list.push(ti);
      else edgeTris.set(key, [ti]);
    }
  };
  for (let ti = 0; ti < tris.length; ti++) if (tris[ti]) addTri(ti);
  const liveTris = (key: number) => (edgeTris.get(key) ?? []).filter((ti) => tris[ti] !== null);

  const queue: number[] = [];
  for (let ti = 0; ti < tris.length; ti++) queue.push(ti);
  // Each split adds at most (points on the edge + 1) triangles.
  let guard = (tris.length + n) * 8 + 1000;
  while (queue.length > 0 && guard-- > 0) {
    const ti = queue.pop()!;
    const t = tris[ti];
    if (!t) continue;
    for (let k = 0; k < 3; k++) {
      const p = t[k];
      const q = t[(k + 1) % 3];
      const key = ekey(p, q);
      if (polyEdges.has(key) || liveTris(key).length !== 1) continue;
      const run = onSegment(p, q);
      if (run.length === 0) continue;
      const r = t[(k + 2) % 3];
      const chain = [p, ...run, q];
      tris[ti] = null;
      for (let j = 0; j + 1 < chain.length; j++) {
        tris.push([chain[j], chain[j + 1], r]);
        addTri(tris.length - 1);
        queue.push(tris.length - 1);
      }
      break;
    }
  }

  const used = new Uint8Array(n);
  for (const t of tris) if (t) for (const i of t) used[i] = 1;
  let missing = 0;
  for (let i = 0; i < n; i++) if (!used[i]) missing++;
  return missing;
}

/** Nest loops (outers CCW, holes CW, non-crossing) and triangulate each polygon. */
function triangulateNested(outers: TriLoop[], holes: TriLoop[], out: number[]): number {
  const areas = outers.map((o) => signedArea(o.pts));
  const holesOf: TriLoop[][] = outers.map(() => []);
  let failures = 0;
  for (const h of holes) {
    let best = -1;
    for (let i = 0; i < outers.length; i++) {
      if ((best < 0 || areas[i] < areas[best]) && pointInLoop(h.pts[0], outers[i].pts)) best = i;
    }
    if (best >= 0) holesOf[best].push(h);
    else failures++;
  }
  for (let i = 0; i < outers.length; i++) failures += triangulatePolygon(outers[i], holesOf[i], out);
  return failures;
}

function reversed(l: TriLoop): TriLoop {
  return { ids: [...l.ids].reverse(), pts: [...l.pts].reverse() };
}

/** Split long edges so curved / V floors interpolate depth evenly near the edge. */
function resampleLoop(pts: Pt[], maxSeg: number): Pt[] {
  if (!(maxSeg > 0)) return pts;
  const out: Pt[] = [];
  for (let i = 0; i < pts.length; i++) {
    const a = pts[i];
    const b = pts[(i + 1) % pts.length];
    out.push(a);
    const len = Math.hypot(b.x - a.x, b.y - a.y);
    const k = Math.ceil(len / maxSeg);
    for (let j = 1; j < k; j++) out.push({ x: a.x + ((b.x - a.x) * j) / k, y: a.y + ((b.y - a.y) * j) / k });
  }
  return out;
}

// ---------------------------------------------------------------- engrave

export const TAG_MODEL = 0;
export const TAG_SURFACE = 1;
export const TAG_ENGRAVE = 2;

export interface EngraveResult {
  mesh: IndexedMesh;
  /** Per triangle: TAG_MODEL, TAG_SURFACE or TAG_ENGRAVE. */
  tags: Uint8Array;
  plan: EngravePlan;
  shapesEngraved: number;
  shapesSkipped: number;
  /** Least material left under the engraving along -normal (null = not hit). */
  minFloorMm: number | null;
  closed: ClosedCheck;
  /** Triangulation steps that could not keep every vertex. */
  triangulationFailures: number;
  /** Floor mesh spacing used (rounded / V), mm. */
  resolutionMm: number;
  volumeRemovedMm3: number;
  timeMs: number;
}

const MAX_GRID_CELLS = 320_000;

function autoResolution(plan: EngravePlan, profile: EdgeProfile, s: EngraveSettings): number {
  if (s.resolutionMm > 0) return Math.max(0.02, s.resolutionMm);
  let h = Math.min(profile.dMax / 4, Math.max(plan.designWidthMm, plan.designHeightMm) / 400);
  h = Math.min(1, Math.max(0.04, h));
  let area = 0;
  for (const sh of plan.shapes) if (sh.ok) area += Math.abs(signedArea(sh.outer));
  if (area / (h * h) > MAX_GRID_CELLS) h = Math.sqrt(area / MAX_GRID_CELLS);
  return h;
}

/** Cut the design into the surface. The input mesh is not modified. */
export function engraveSurface(
  mesh: IndexedMesh,
  region: SurfaceRegion,
  design: EngraveDesign,
  settings: EngraveSettings,
): EngraveResult {
  const t0 = typeof performance !== 'undefined' ? performance.now() : Date.now();
  const plan = planEngraving(region, design, settings);
  const profile = edgeProfile(settings);
  const curved = settings.profile !== 'straight';
  const h = curved ? autoResolution(plan, profile, settings) : 0;
  const lines = region.splitXs;
  const split = lines.length > 0;

  const positions: number[] = Array.from(mesh.positions);
  const base = positions.length / 3;
  // Surface coordinates (x, y, depth) of every new vertex, for splitting.
  const coords: number[] = [];
  const addVertex = (x: number, y: number, depth: number) => {
    const id = positions.length / 3;
    const w = region.toWorld(x, y, depth);
    positions.push(w[0], w[1], w[2]);
    coords.push(x, y, depth);
    return id;
  };
  // Curved surfaces: outline vertices get stand-ins with their unrolled
  // coordinates (a seam vertex has two); they map back to the mesh vertex.
  // Outline edges crossed by a split line get a vertex there; the model
  // triangle on the other side of the edge is split to match.
  const aliasOf = new Map<number, number>();
  const edgeSplits = new Map<number, number[]>();
  const shared = new Map<string, number>();
  const nV0 = base;
  const aliasLoop = (l: SurfaceLoop): TriLoop => {
    if (!split) return l;
    const ids: number[] = [];
    const pts: Pt[] = [];
    const n = l.ids.length;
    for (let i = 0; i < n; i++) {
      const va = l.ids[i];
      const vb = l.ids[(i + 1) % n];
      const a = l.pts[i];
      const b = l.pts[(i + 1) % n];
      const id = positions.length / 3;
      positions.push(mesh.positions[va * 3], mesh.positions[va * 3 + 1], mesh.positions[va * 3 + 2]);
      coords.push(a.x, a.y, 0);
      aliasOf.set(id, va);
      ids.push(id);
      pts.push(a);
      const lo = Math.min(a.x, b.x);
      const hi = Math.max(a.x, b.x);
      if (hi - lo < 1e-6) continue;
      const hit: number[] = [];
      for (let li = lowerBound(lines, lo + 1e-6); li < lines.length && lines[li] < hi - 1e-6; li++) hit.push(li);
      if (b.x < a.x) hit.reverse();
      const inserted: number[] = [];
      for (const li of hit) {
        const x = lines[li];
        const t = (x - a.x) / (b.x - a.x);
        // One mesh vertex per (edge, line phase); each loop copy gets a stand-in.
        const key = `${Math.min(va, vb)}|${Math.max(va, vb)}|${region.splitPhase[li]}`;
        let canon = shared.get(key);
        if (canon === undefined) {
          canon = positions.length / 3;
          for (let k = 0; k < 3; k++) {
            positions.push(mesh.positions[va * 3 + k] + (mesh.positions[vb * 3 + k] - mesh.positions[va * 3 + k]) * t);
          }
          coords.push(x, a.y + (b.y - a.y) * t, 0);
          shared.set(key, canon);
        }
        const nid = positions.length / 3;
        positions.push(positions[canon * 3], positions[canon * 3 + 1], positions[canon * 3 + 2]);
        const q = { x, y: a.y + (b.y - a.y) * t };
        coords.push(q.x, q.y, 0);
        aliasOf.set(nid, canon);
        ids.push(nid);
        pts.push(q);
        inserted.push(canon);
      }
      if (inserted.length) edgeSplits.set(va * nV0 + vb, inserted);
    }
    return { pts, ids };
  };

  const triCount = mesh.indices.length / 3;
  const drop = new Uint8Array(triCount);
  for (const t of region.triangles) drop[t] = 1;
  const tris: number[] = [];
  const tags: number[] = [];
  const emit = (list: number[], tag: number) => {
    for (let i = 0; i < list.length; i++) tris.push(list[i]);
    for (let i = 0; i < list.length / 3; i++) tags.push(tag);
  };

  let failures = 0;
  const topOuters: TriLoop[] = [];
  const topHoles: TriLoop[] = [];
  for (const poly of region.polygons) {
    topOuters.push(aliasLoop(poly.outer));
    for (const hl of poly.holes) topHoles.push(aliasLoop(hl));
  }

  // Keep everything except the surface being rebuilt.
  for (let t = 0; t < triCount; t++) {
    if (drop[t]) continue;
    const c = [mesh.indices[t * 3], mesh.indices[t * 3 + 1], mesh.indices[t * 3 + 2]];
    if (edgeSplits.size === 0) {
      tris.push(c[0], c[1], c[2]);
      tags.push(TAG_MODEL);
      continue;
    }
    // Points inserted on an edge b→a of this triangle (stored as a→b).
    const ring: number[] = [];
    let splitEdges = 0;
    let apex = 0;
    for (let k = 0; k < 3; k++) {
      const a = c[k];
      const b = c[(k + 1) % 3];
      ring.push(a);
      const ins = edgeSplits.get(b * nV0 + a);
      if (!ins) continue;
      splitEdges++;
      apex = (k + 2) % 3;
      for (let i = ins.length - 1; i >= 0; i--) ring.push(ins[i]);
    }
    if (splitEdges === 0) {
      tris.push(c[0], c[1], c[2]);
      tags.push(TAG_MODEL);
      continue;
    }
    let hub = c[apex];
    if (splitEdges > 1) {
      hub = positions.length / 3;
      for (let k = 0; k < 3; k++)
        positions.push((positions[c[0] * 3 + k] + positions[c[1] * 3 + k] + positions[c[2] * 3 + k]) / 3);
      coords.push(0, 0, 0);
    }
    for (let i = 0; i < ring.length; i++) {
      const a = ring[i];
      const b = ring[(i + 1) % ring.length];
      if (a === hub || b === hub) continue;
      tris.push(hub, a, b);
      tags.push(TAG_MODEL);
    }
  }

  const engraved = plan.shapes.filter((s) => s.ok);
  const cut: number[] = [];
  let volume = 0;

  for (const shape of engraved) {
    const maxSeg = curved ? h * 1.5 : 0;
    const loops2d = [shape.outer, ...shape.holes].map((l) => insertLineCrossings(resampleLoop(l, maxSeg), lines));
    const top: TriLoop[] = loops2d.map((pts) => ({ pts, ids: pts.map((q) => addVertex(q.x, q.y, 0)) }));
    // Surface keeps the design holes (islands) and loses the design area.
    topHoles.push(reversed(top[0]));
    for (let i = 1; i < top.length; i++) topOuters.push(reversed(top[i]));

    let rim = top;
    if (profile.wall > 1e-6) {
      rim = loops2d.map((pts) => ({ pts, ids: pts.map((q) => addVertex(q.x, q.y, profile.wall)) }));
      for (let li = 0; li < top.length; li++) {
        const tp = top[li].ids;
        const bt = rim[li].ids;
        for (let i = 0; i < tp.length; i++) {
          const j = (i + 1) % tp.length;
          cut.push(tp[i], tp[j], bt[j], tp[i], bt[j], bt[i]);
        }
      }
    }

    if (!curved) {
      failures += triangulatePolygon(rim[0], rim.slice(1), cut);
      volume +=
        (Math.abs(signedArea(loops2d[0])) - loops2d.slice(1).reduce((a, l) => a + Math.abs(signedArea(l)), 0)) *
        settings.depthMm;
      continue;
    }

    const floor = buildCurvedFloor(loops2d, rim, h, profile, addVertex, cut);
    failures += floor.failures;
    volume += floor.volume;
  }

  let topTris: number[] = [];
  failures += triangulateNested(topOuters, topHoles, topTris);
  let cutTris = cut;
  if (split) {
    const cache = new Map<string, number>();
    const xyd = (id: number) => (id - base) * 3;
    topTris = splitByLines(topTris, coords, xyd, lines, addVertex, cache);
    cutTris = splitByLines(cut, coords, xyd, lines, addVertex, cache);
    for (const list of [topTris, cutTris]) {
      for (let i = 0; i < list.length; i++) list[i] = aliasOf.get(list[i]) ?? list[i];
    }
  }
  emit(topTris, TAG_SURFACE);
  emit(cutTris, TAG_ENGRAVE);

  const out = compactMesh(positions, tris);
  const minFloor = engraved.length ? floorThickness(mesh, region, engraved, settings.depthMm) : null;
  const t1 = typeof performance !== 'undefined' ? performance.now() : Date.now();
  return {
    mesh: out,
    tags: Uint8Array.from(tags),
    plan,
    shapesEngraved: engraved.length,
    shapesSkipped: plan.shapes.length - engraved.length,
    minFloorMm: minFloor,
    closed: checkClosed(out),
    triangulationFailures: failures,
    resolutionMm: h,
    volumeRemovedMm3: volume,
    timeMs: t1 - t0,
  };
}

/**
 * Rounded / V floor: a grid of cells clear of the edge carries the depth
 * field; the thin band between the design outline and the grid is earcut.
 */
function buildCurvedFloor(
  loops2d: Pt[][],
  rim: TriLoop[],
  h: number,
  profile: EdgeProfile,
  addVertex: (x: number, y: number, depth: number) => number,
  out: number[],
): { failures: number; volume: number } {
  const dField = new SegGrid(Math.max(profile.dMax, h));
  for (const l of loops2d) dField.addLoop(l);
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const q of loops2d[0]) {
    minX = Math.min(minX, q.x);
    minY = Math.min(minY, q.y);
    maxX = Math.max(maxX, q.x);
    maxY = Math.max(maxY, q.y);
  }
  const gx0 = Math.floor(minX / h) * h;
  const gy0 = Math.floor(minY / h) * h;
  const nx = Math.max(1, Math.ceil((maxX - gx0) / h));
  const ny = Math.max(1, Math.ceil((maxY - gy0) / h));
  const occ = new Uint8Array(nx * ny);
  const clear = h * 0.75;

  // Scanline inside test for cell centres, then edge clearance.
  const xs: number[] = [];
  for (let j = 0; j < ny; j++) {
    const y = gy0 + (j + 0.5) * h;
    xs.length = 0;
    for (const l of loops2d) {
      for (let i = 0, k = l.length - 1; i < l.length; k = i++) {
        const a = l[k];
        const b = l[i];
        if (a.y > y !== b.y > y) xs.push(a.x + ((y - a.y) * (b.x - a.x)) / (b.y - a.y));
      }
    }
    xs.sort((p, q) => p - q);
    let c = 0;
    for (let i = 0; i < nx; i++) {
      const x = gx0 + (i + 0.5) * h;
      while (c < xs.length && xs[c] <= x) c++;
      if (c % 2 === 1 && dField.distance(x, y, clear) >= clear) occ[j * nx + i] = 1;
    }
  }

  // No diagonal-only contacts, so every grid vertex has ≤ 1 outgoing boundary edge.
  const at = (i: number, j: number) => (i >= 0 && j >= 0 && i < nx && j < ny ? occ[j * nx + i] : 0);
  for (let changed = true; changed;) {
    changed = false;
    for (let j = 0; j <= ny; j++) {
      for (let i = 0; i <= nx; i++) {
        const bl = at(i - 1, j - 1);
        const br = at(i, j - 1);
        const tl = at(i - 1, j);
        const tr = at(i, j);
        if (bl && tr && !br && !tl) {
          occ[j * nx + i] = 0;
          changed = true;
        } else if (br && tl && !bl && !tr) {
          occ[j * nx + i - 1] = 0;
          changed = true;
        }
      }
    }
  }

  const W = nx + 1;
  const vid = new Int32Array(W * (ny + 1)).fill(-1);
  const depthOf = new Float64Array(W * (ny + 1));
  const vertex = (gi: number, gj: number) => {
    const k = gj * W + gi;
    if (vid[k] < 0) {
      const x = gx0 + gi * h;
      const y = gy0 + gj * h;
      const d = profile.depthAt(dField.distance(x, y, profile.dMax + h));
      depthOf[k] = d;
      vid[k] = addVertex(x, y, d);
    }
    return vid[k];
  };

  let volume = 0;
  const next = new Int32Array(W * (ny + 1)).fill(-1);
  for (let j = 0; j < ny; j++) {
    for (let i = 0; i < nx; i++) {
      if (!occ[j * nx + i]) continue;
      const a = vertex(i, j);
      const b = vertex(i + 1, j);
      const c = vertex(i + 1, j + 1);
      const d = vertex(i, j + 1);
      out.push(a, b, c, a, c, d);
      volume +=
        ((depthOf[j * W + i] + depthOf[j * W + i + 1] + depthOf[(j + 1) * W + i + 1] + depthOf[(j + 1) * W + i]) / 4) *
        h *
        h;
      // Boundary edges, occupied side on the left.
      if (!at(i, j - 1)) next[j * W + i] = j * W + i + 1;
      if (!at(i + 1, j)) next[j * W + i + 1] = (j + 1) * W + i + 1;
      if (!at(i, j + 1)) next[(j + 1) * W + i + 1] = (j + 1) * W + i;
      if (!at(i - 1, j)) next[(j + 1) * W + i] = j * W + i;
    }
  }

  // Band polygons: design outline minus the cell union.
  const outers: TriLoop[] = [rim[0]];
  const holes: TriLoop[] = rim.slice(1);
  for (let k = 0; k < next.length; k++) {
    if (next[k] < 0) continue;
    const ids: number[] = [];
    const pts: Pt[] = [];
    let cur = k;
    while (next[cur] >= 0) {
      const gi = cur % W;
      const gj = (cur - gi) / W;
      ids.push(vid[cur]);
      pts.push({ x: gx0 + gi * h, y: gy0 + gj * h });
      const nxt = next[cur];
      next[cur] = -1;
      cur = nxt;
    }
    if (ids.length < 3) continue;
    const loop = { ids, pts };
    // Cell-union outline (CCW) is a hole of the band; a hole in the union is an outer.
    if (signedArea(pts) > 0) holes.push(reversed(loop));
    else outers.push(reversed(loop));
  }
  const band: number[] = [];
  const failures = triangulateNested(outers, holes, band);
  for (const x of band) out.push(x);
  // Band volume ≈ its area at the mean edge depth (small next to the grid).
  let bandArea = Math.abs(signedArea(loops2d[0]));
  for (let i = 1; i < loops2d.length; i++) bandArea -= Math.abs(signedArea(loops2d[i]));
  let cellArea = 0;
  for (let i = 0; i < occ.length; i++) cellArea += occ[i];
  bandArea -= cellArea * h * h;
  volume += Math.max(0, bandArea) * (profile.wall + profile.depthAt(h * 0.75)) * 0.5;
  return { failures, volume };
}

/** Add a point wherever a loop edge crosses one of the (sorted) lines x = L. */
function insertLineCrossings(pts: Pt[], lines: number[]): Pt[] {
  if (lines.length === 0) return pts;
  const out: Pt[] = [];
  for (let i = 0; i < pts.length; i++) {
    const a = pts[i];
    const b = pts[(i + 1) % pts.length];
    out.push(a);
    const lo = Math.min(a.x, b.x);
    const hi = Math.max(a.x, b.x);
    if (hi - lo < 1e-9) continue;
    const xs: number[] = [];
    for (let k = lowerBound(lines, lo + 1e-7); k < lines.length && lines[k] < hi - 1e-7; k++) xs.push(lines[k]);
    if (b.x < a.x) xs.reverse();
    for (const x of xs) {
      const t = (x - a.x) / (b.x - a.x);
      out.push({ x, y: a.y + (b.y - a.y) * t });
    }
  }
  return out;
}

function lowerBound(sorted: number[], x: number): number {
  let lo = 0;
  let hi = sorted.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (sorted[mid] < x) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/**
 * Cut triangles (given in surface coordinates) along the lines x = L so each
 * piece lies between two neighbouring lines. Edge crossings are shared through
 * `cache`, so the result stays watertight.
 */
function splitByLines(
  tris: number[],
  coords: number[],
  at: (id: number) => number,
  lines: number[],
  addVertex: (x: number, y: number, depth: number) => number,
  cache: Map<string, number>,
): number[] {
  const eps = 1e-7;
  const out: number[] = [];
  const xOf = (id: number) => coords[at(id)];
  for (let i = 0; i < tris.length; i += 3) {
    const ids = [tris[i], tris[i + 1], tris[i + 2]];
    const xs = ids.map(xOf);
    const x0 = Math.min(xs[0], xs[1], xs[2]);
    const x1 = Math.max(xs[0], xs[1], xs[2]);
    const first = lowerBound(lines, x0 + eps);
    if (first >= lines.length || lines[first] >= x1 - eps) {
      out.push(ids[0], ids[1], ids[2]);
      continue;
    }
    // Triangle outline with a vertex at every line crossing.
    const poly: { id: number; x: number }[] = [];
    for (let k = 0; k < 3; k++) {
      const p = ids[k];
      const q = ids[(k + 1) % 3];
      const xp = xs[k];
      const xq = xs[(k + 1) % 3];
      poly.push({ id: p, x: xp });
      const lo = Math.min(xp, xq);
      const hi = Math.max(xp, xq);
      if (hi - lo <= 2 * eps) continue;
      const hit: number[] = [];
      for (let li = lowerBound(lines, lo + eps); li < lines.length && lines[li] < hi - eps; li++) hit.push(li);
      if (xq < xp) hit.reverse();
      for (const li of hit) {
        const a = Math.min(p, q);
        const b = Math.max(p, q);
        const key = `${a}|${b}|${li}`;
        let id = cache.get(key);
        if (id === undefined) {
          const pa = at(a);
          const pb = at(b);
          const t = (lines[li] - coords[pa]) / (coords[pb] - coords[pa]);
          id = addVertex(
            lines[li],
            coords[pa + 1] + (coords[pb + 1] - coords[pa + 1]) * t,
            coords[pa + 2] + (coords[pb + 2] - coords[pa + 2]) * t,
          );
          cache.set(key, id);
        }
        poly.push({ id, x: lines[li] });
      }
    }
    // Convex pieces between neighbouring lines, fanned.
    const bounds = [-Infinity];
    for (let li = first; li < lines.length && lines[li] < x1 - eps; li++) bounds.push(lines[li]);
    bounds.push(Infinity);
    for (let j = 0; j + 1 < bounds.length; j++) {
      const piece = poly.filter((q) => q.x >= bounds[j] - eps && q.x <= bounds[j + 1] + eps);
      for (let k = 1; k + 1 < piece.length; k++) out.push(piece[0].id, piece[k].id, piece[k + 1].id);
    }
  }
  return out;
}

function compactMesh(positions: number[], tris: number[]): IndexedMesh {
  const nV = positions.length / 3;
  const map = new Int32Array(nV).fill(-1);
  const pos: number[] = [];
  const idx = new Uint32Array(tris.length);
  for (let i = 0; i < tris.length; i++) {
    const v = tris[i];
    if (map[v] < 0) {
      map[v] = pos.length / 3;
      pos.push(positions[v * 3], positions[v * 3 + 1], positions[v * 3 + 2]);
    }
    idx[i] = map[v];
  }
  return { positions: Float64Array.from(pos), indices: idx };
}

/** Material left under the pocket floor: rays along -normal from the design. */
function floorThickness(mesh: IndexedMesh, region: SurfaceRegion, shapes: PlacedShape[], depth: number): number | null {
  const p = mesh.positions;
  const idx = mesh.indices;
  const period = region.kind === 'cylinder' ? 2 * Math.PI * region.cylinder!.radiusMm : Infinity;
  const inRegion = new Uint8Array(idx.length / 3);
  for (const t of region.triangles) inRegion[t] = 1;

  // Sample points: outline vertices + a coarse interior grid.
  const samples: Pt[] = [];
  let total = 0;
  for (const s of shapes) total += s.outer.length;
  const stride = Math.max(1, Math.floor(total / 300));
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const s of shapes) {
    for (let i = 0; i < s.outer.length; i += stride) samples.push(s.outer[i]);
    for (const q of s.outer) {
      minX = Math.min(minX, q.x);
      minY = Math.min(minY, q.y);
      maxX = Math.max(maxX, q.x);
      maxY = Math.max(maxY, q.y);
    }
  }
  const step = Math.max((maxX - minX) / 20, (maxY - minY) / 20, 1e-3);
  for (let y = minY + step / 2; y < maxY; y += step) {
    for (let x = minX + step / 2; x < maxX; x += step) {
      const q = { x, y };
      if (shapes.some((s) => pointInLoop(q, s.outer) && !s.holes.some((hl) => pointInLoop(q, hl)))) samples.push(q);
    }
  }
  if (samples.length === 0) return null;

  // Bucket triangles by their footprint on the surface plane.
  const cell = Math.max(step, 0.5);
  const buckets = new Map<number, number[]>();
  const key = (ix: number, iy: number) => (ix + 1048576) * 2097152 + (iy + 1048576);
  for (let t = 0; t < idx.length / 3; t++) {
    if (inRegion[t]) continue;
    let tx0 = Infinity;
    let ty0 = Infinity;
    let tx1 = -Infinity;
    let ty1 = -Infinity;
    let near: number | undefined;
    for (let k = 0; k < 3; k++) {
      const vi = idx[t * 3 + k] * 3;
      const { x, y } = region.toSurface([p[vi], p[vi + 1], p[vi + 2]], near);
      near ??= x;
      tx0 = Math.min(tx0, x);
      tx1 = Math.max(tx1, x);
      ty0 = Math.min(ty0, y);
      ty1 = Math.max(ty1, y);
    }
    if (tx1 < minX || tx0 > maxX || ty1 < minY || ty0 > maxY || tx1 - tx0 > period / 4) continue;
    for (let ix = Math.floor(Math.max(tx0, minX) / cell); ix <= Math.floor(Math.min(tx1, maxX) / cell); ix++) {
      for (let iy = Math.floor(Math.max(ty0, minY) / cell); iy <= Math.floor(Math.min(ty1, maxY) / cell); iy++) {
        const k = key(ix, iy);
        const list = buckets.get(k);
        if (list) list.push(t);
        else buckets.set(k, [t]);
      }
    }
  }

  let best = Infinity;
  for (const q of samples) {
    const n = region.normalAt(q.x, q.y);
    const dir: Vec3 = [-n[0], -n[1], -n[2]];
    const ro = region.toWorld(q.x, q.y, 0);
    const list = buckets.get(key(Math.floor(q.x / cell), Math.floor(q.y / cell)));
    if (!list) continue;
    let hit = Infinity;
    for (const t of list) {
      const d = rayTri(ro, dir, p, idx[t * 3], idx[t * 3 + 1], idx[t * 3 + 2]);
      if (d > 1e-6 && d < hit) hit = d;
    }
    if (Number.isFinite(hit)) best = Math.min(best, hit - depth);
  }
  return Number.isFinite(best) ? best : null;
}

function rayTri(o: Vec3, d: Vec3, p: Float64Array, ia: number, ib: number, ic: number): number {
  const ax = p[ia * 3],
    ay = p[ia * 3 + 1],
    az = p[ia * 3 + 2];
  const e1x = p[ib * 3] - ax,
    e1y = p[ib * 3 + 1] - ay,
    e1z = p[ib * 3 + 2] - az;
  const e2x = p[ic * 3] - ax,
    e2y = p[ic * 3 + 1] - ay,
    e2z = p[ic * 3 + 2] - az;
  const px = d[1] * e2z - d[2] * e2y;
  const py = d[2] * e2x - d[0] * e2z;
  const pz = d[0] * e2y - d[1] * e2x;
  const det = e1x * px + e1y * py + e1z * pz;
  if (Math.abs(det) < 1e-12) return -1;
  const inv = 1 / det;
  const tx = o[0] - ax,
    ty = o[1] - ay,
    tz = o[2] - az;
  const uu = (tx * px + ty * py + tz * pz) * inv;
  if (uu < -1e-9 || uu > 1 + 1e-9) return -1;
  const qx = ty * e1z - tz * e1y;
  const qy = tz * e1x - tx * e1z;
  const qz = tx * e1y - ty * e1x;
  const vv = (d[0] * qx + d[1] * qy + d[2] * qz) * inv;
  if (vv < -1e-9 || uu + vv > 1 + 1e-9) return -1;
  return (e2x * qx + e2y * qy + e2z * qz) * inv;
}

/** Plain box mesh (demo model), CCW outward, millimetres. */
export function boxMesh(w: number, d: number, hgt: number): IndexedMesh {
  const x0 = -w / 2;
  const x1 = w / 2;
  const y0 = -d / 2;
  const y1 = d / 2;
  // prettier-ignore
  const positions = Float64Array.from([
    x0, y0, 0, x1, y0, 0, x1, y1, 0, x0, y1, 0,
    x0, y0, hgt, x1, y0, hgt, x1, y1, hgt, x0, y1, hgt,
  ]);
  // prettier-ignore
  const indices = Uint32Array.from([
    0, 2, 1, 0, 3, 2, // bottom
    4, 5, 6, 4, 6, 7, // top
    0, 1, 5, 0, 5, 4, // front (-Y)
    1, 2, 6, 1, 6, 5, // right
    2, 3, 7, 2, 7, 6, // back
    3, 0, 4, 3, 4, 7, // left
  ]);
  return { positions, indices };
}

/** Closed cup: round wall of `segments` facets, open-topped bore with a `wall`-thick floor. */
export function cupMesh(diameter: number, height: number, wall: number, segments = 96): IndexedMesh {
  const R = diameter / 2;
  const r = R - wall;
  const pos: number[] = [];
  const idx: number[] = [];
  const ring = (rad: number, z: number) => {
    const b = pos.length / 3;
    for (let i = 0; i < segments; i++) {
      const a = (i / segments) * Math.PI * 2;
      pos.push(rad * Math.cos(a), rad * Math.sin(a), z);
    }
    return b;
  };
  const center = (z: number) => {
    pos.push(0, 0, z);
    return pos.length / 3 - 1;
  };
  const ob = ring(R, 0);
  const ot = ring(R, height);
  const it = ring(r, height);
  const ib = ring(r, wall);
  const cb = center(0);
  const cf = center(wall);
  for (let i = 0; i < segments; i++) {
    const j = (i + 1) % segments;
    idx.push(ob + i, ob + j, ot + j, ob + i, ot + j, ot + i); // outside
    idx.push(ot + i, ot + j, it + j, ot + i, it + j, it + i); // rim
    idx.push(it + i, it + j, ib + j, it + i, ib + j, ib + i); // bore
    idx.push(ib + i, ib + j, cf); // inner floor
    idx.push(ob + j, ob + i, cb); // bottom
  }
  return { positions: Float64Array.from(pos), indices: Uint32Array.from(idx) };
}
