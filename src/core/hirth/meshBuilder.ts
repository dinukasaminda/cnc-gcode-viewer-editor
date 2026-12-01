import { sampleAngles, toothZ } from './toothProfile.ts';
import type { HirthParameters, MeshData } from './types.ts';

/**
 * Build the closed coupling solid (one half) as an indexed mesh, Z = 0 … T.
 * Six rings per angular sample + one face-centre vertex per tooth quad:
 * 7K vertices, 14K triangles for K angular samples. Assumes validated input.
 */
export function buildCouplingMesh(p: HirthParameters): MeshData {
  const angles = sampleAngles(p);
  const K = angles.length;
  const rb = (p.boltDiameter + p.boreAllowance) / 2;
  const ri = p.innerToothDiameter / 2;
  const ro = p.outerDiameter / 2;
  const zHub = p.bodyThickness - p.hubRecess;

  const positions = new Float32Array(7 * K * 3);
  // Ring offsets (vertex index base).
  const B0 = 0;
  const O0 = K;
  const OT = 2 * K;
  const IT = 3 * K;
  const IH = 4 * K;
  const BH = 5 * K;
  const MC = 6 * K; // tooth face centres

  const set = (idx: number, x: number, y: number, z: number) => {
    positions[idx * 3] = x;
    positions[idx * 3 + 1] = y;
    positions[idx * 3 + 2] = z;
  };

  for (let j = 0; j < K; j++) {
    const th = angles[j];
    const c = Math.cos(th);
    const s = Math.sin(th);
    const z = toothZ(th, p);
    set(B0 + j, rb * c, rb * s, 0);
    set(O0 + j, ro * c, ro * s, 0);
    set(OT + j, ro * c, ro * s, z);
    set(IT + j, ri * c, ri * s, z);
    set(IH + j, ri * c, ri * s, zHub);
    set(BH + j, rb * c, rb * s, zHub);
  }

  const indices = new Uint32Array(14 * K * 3);
  let t = 0;
  const tri = (a: number, b: number, c: number) => {
    indices[t++] = a;
    indices[t++] = b;
    indices[t++] = c;
  };
  const quad = (a: number, b: number, c: number, d: number) => {
    tri(a, b, c);
    tri(a, c, d);
  };

  for (let j = 0; j < K; j++) {
    const n = (j + 1) % K;
    quad(B0 + j, B0 + n, O0 + n, O0 + j); // bottom (−Z)
    quad(O0 + j, O0 + n, OT + n, OT + j); // outer wall (+r)
    // Tooth surface: four-triangle fan about the quad centre.
    const a = IT + j;
    const b = OT + j;
    const c = OT + n;
    const d = IT + n;
    const m = MC + j;
    for (let k = 0; k < 3; k++) {
      positions[m * 3 + k] =
        (positions[a * 3 + k] + positions[b * 3 + k] + positions[c * 3 + k] + positions[d * 3 + k]) / 4;
    }
    tri(a, b, m);
    tri(b, c, m);
    tri(c, d, m);
    tri(d, a, m);
    quad(IH + j, IT + j, IT + n, IH + n); // inner tooth shoulder (−r)
    quad(BH + j, IH + j, IH + n, BH + n); // recessed hub (+Z)
    quad(B0 + j, BH + j, BH + n, B0 + n); // bore wall (−r)
  }

  return { positions, indices };
}

/** Signed volume (mm³) of a closed, outward-wound mesh. */
export function meshVolume(m: MeshData): number {
  const P = m.positions;
  const I = m.indices;
  let v = 0;
  for (let i = 0; i < I.length; i += 3) {
    const a = I[i] * 3;
    const b = I[i + 1] * 3;
    const c = I[i + 2] * 3;
    v +=
      P[a] * (P[b + 1] * P[c + 2] - P[b + 2] * P[c + 1]) -
      P[a + 1] * (P[b] * P[c + 2] - P[b + 2] * P[c]) +
      P[a + 2] * (P[b] * P[c + 1] - P[b + 1] * P[c]);
  }
  return v / 6;
}

export interface TopologyReport {
  closed: boolean;
  /** Directed edges whose reverse is missing or duplicated. */
  badEdges: number;
  degenerateTriangles: number;
  nonFinite: number;
  unusedVertices: number;
  euler: number;
  vertices: number;
  triangles: number;
  volume: number;
}

/** Topology checks: every undirected edge used exactly twice, once per direction. */
export function checkTopology(m: MeshData): TopologyReport {
  const P = m.positions;
  const I = m.indices;
  const V = P.length / 3;
  const F = I.length / 3;
  let nonFinite = 0;
  for (let i = 0; i < P.length; i++) if (!Number.isFinite(P[i])) nonFinite++;

  const directed = new Map<number, number>();
  const key = (a: number, b: number) => a * V + b;
  const used = new Uint8Array(V);
  let degenerate = 0;
  for (let i = 0; i < I.length; i += 3) {
    const tri = [I[i], I[i + 1], I[i + 2]];
    for (const v of tri) used[v] = 1;
    const [a, b, c] = tri.map((x) => x * 3);
    const ux = P[b] - P[a], uy = P[b + 1] - P[a + 1], uz = P[b + 2] - P[a + 2];
    const vx = P[c] - P[a], vy = P[c + 1] - P[a + 1], vz = P[c + 2] - P[a + 2];
    const cx = uy * vz - uz * vy, cy = uz * vx - ux * vz, cz = ux * vy - uy * vx;
    if (Math.hypot(cx, cy, cz) < 1e-12) degenerate++;
    for (let e = 0; e < 3; e++) {
      const k = key(tri[e], tri[(e + 1) % 3]);
      directed.set(k, (directed.get(k) ?? 0) + 1);
    }
  }
  let bad = 0;
  for (const [k, count] of directed) {
    const a = Math.floor(k / V);
    const b = k % V;
    if (count !== 1 || directed.get(key(b, a)) !== 1) bad++;
  }
  let unused = 0;
  for (let i = 0; i < V; i++) if (!used[i]) unused++;
  const E = directed.size / 2;
  return {
    closed: bad === 0,
    badEdges: bad,
    degenerateTriangles: degenerate,
    nonFinite,
    unusedVertices: unused,
    euler: V - E + F,
    vertices: V,
    triangles: F,
    volume: meshVolume(m),
  };
}
