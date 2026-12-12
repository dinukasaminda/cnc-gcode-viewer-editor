/**
 * 3MF Engrave geometry tests. Run: node scripts/test-engrave.ts
 * Node built-in TypeScript stripping; no extra dependencies.
 */
import assert from 'node:assert/strict';
import { BoxGeometry } from 'three';
import {
  boxMesh,
  checkClosed,
  cupMesh,
  DEFAULT_ENGRAVE_SETTINGS,
  edgeProfile,
  engraveSurface,
  meshFromGeometry,
  meshVolume,
  nearestTriangle,
  orientOutward,
  planEngraving,
  selectPlanarRegion,
  selectSurface,
  traceDesign,
  type EngraveSettings,
  type IndexedMesh,
} from '../src/core/engrave.ts';

let passed = 0;
const test = (name: string, fn: () => void) => {
  try {
    fn();
    passed++;
    console.log(`  ✓ ${name}`);
  } catch (e) {
    console.error(`  ✗ ${name}`);
    throw e;
  }
};
const near = (actual: number, expected: number, tol: number, label = '') =>
  assert.ok(Math.abs(actual - expected) <= tol, `${label} expected ${expected} ± ${tol}, got ${actual}`);

/** Black-on-transparent test image: ring, bar, thin stroke, dot. */
function testImage(w = 240, h = 120): Uint8ClampedArray {
  const rgba = new Uint8ClampedArray(w * h * 4);
  const set = (x: number, y: number, a = 255) => {
    const i = (y * w + x) * 4;
    rgba[i + 3] = a;
  };
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const r = Math.hypot(x - 60, y - 60);
      if (r < 45 && r > 22) set(x, y); // ring (outer + hole)
      if (x >= 120 && x < 220 && y >= 20 && y < 50) set(x, y); // bar
      if (x >= 120 && x < 220 && y >= 70 && y < 74) set(x, y); // thin stroke
      if (Math.hypot(x - 60, y - 60) < 8) set(x, y); // island in the ring hole
      if (r >= 45 && r < 46) set(x, y, 90); // soft edge (not engraved at 255)
    }
  }
  return rgba;
}

const design = traceDesign(testImage(), 240, 120)!;
const box = boxMesh(60, 40, 10);
const topTri = nearestTriangle(box, [0, 0, 10], [0, 0, 1]);
const top = selectPlanarRegion(box, topTri)!;

const settings = (over: Partial<EngraveSettings>): EngraveSettings => ({
  ...DEFAULT_ENGRAVE_SETTINGS,
  widthMm: 48,
  depthMm: 1.2,
  ...over,
});

const expectClosed = (m: IndexedMesh, label: string) => {
  const c = checkClosed(m);
  assert.ok(c.closed, `${label}: boundary ${c.boundaryEdges}, non-manifold ${c.nonManifoldEdges}`);
};

console.log('Surface pick');
test('top of a box is one 60×40 quad', () => {
  assert.equal(top.triangles.length, 2);
  near(top.areaMm2, 2400, 1e-6);
  assert.deepEqual(
    top.normal.map((x) => Math.round(x)),
    [0, 0, 1],
  );
  assert.equal(top.polygons.length, 1);
  assert.equal(top.polygons[0].outer.ids.length, 4);
  near(top.bbox.maxX - top.bbox.minX, 60, 1e-9, 'width');
  near(top.bbox.maxY - top.bbox.minY, 40, 1e-9, 'height');
});
test('top-face axes: u = +X, v = +Y', () => {
  near(top.u[0], 1, 1e-9);
  near(top.v[1], 1, 1e-9);
});
test('front face axes: u = +X, v = +Z (image upright)', () => {
  const front = selectPlanarRegion(box, nearestTriangle(box, [0, -20, 5], [0, -1, 0]))!;
  near(front.normal[1], -1, 1e-9);
  near(front.u[0], 1, 1e-9);
  near(front.v[2], 1, 1e-9);
});
test('subdivided face (collinear boundary vertices) is one region', () => {
  const m = meshFromGeometry(new BoxGeometry(60, 40, 10, 6, 4, 2));
  const r = selectPlanarRegion(m, nearestTriangle(m, [1, 1, 5], [0, 0, 1]))!;
  assert.equal(r.triangles.length, 6 * 4 * 2);
  near(r.areaMm2, 2400, 1e-6);
  assert.equal(r.polygons[0].outer.ids.length, 2 * (6 + 4));
});

test('inside-out parts are flipped outward, good parts kept', () => {
  const inverted: IndexedMesh = { positions: box.positions, indices: box.indices.slice() };
  for (let t = 0; t < inverted.indices.length; t += 3) {
    const tmp = inverted.indices[t + 1];
    inverted.indices[t + 1] = inverted.indices[t + 2];
    inverted.indices[t + 2] = tmp;
  }
  assert.ok(meshVolume(inverted) < 0);
  const fixed = orientOutward(inverted);
  assert.equal(fixed.flipped, 1);
  near(meshVolume(fixed.mesh), 60 * 40 * 10, 1e-6);
  assert.equal(orientOutward(box).flipped, 0);
  assert.equal(orientOutward(box).mesh, box);
});

console.log('Design');
test('opaque pixels only, ring has a hole', () => {
  assert.equal(design.mode, 'alpha');
  // ring, island, bar, stroke
  assert.equal(design.outlines.length, 4);
  assert.equal(design.outlines.filter((o) => o.holes.length === 1).length, 1);
});
test('placement keeps the aspect ratio', () => {
  const plan = planEngraving(top, design, settings({}));
  near(plan.designWidthMm, 48, 1e-9);
  const bw = design.bbox.maxX + 1 - design.bbox.minX;
  const bh = design.bbox.maxY + 1 - design.bbox.minY;
  near(plan.designHeightMm, (48 * bh) / bw, 1e-9);
  assert.ok(plan.shapes.every((s) => s.ok));
});

console.log('Profiles');
test('straight: full depth at the edge', () => {
  const p = edgeProfile({ depthMm: 2, profile: 'straight', curvePct: 100, vAngleDeg: 90 });
  assert.equal(p.wall, 2);
  assert.equal(p.depthAt(0), 2);
});
test('rounded 100%: quarter round from 0 to full depth', () => {
  const p = edgeProfile({ depthMm: 2, profile: 'rounded', curvePct: 100, vAngleDeg: 90 });
  near(p.depthAt(0), 0, 1e-9);
  near(p.depthAt(2), 2, 1e-9);
  near(p.depthAt(1), Math.sqrt(3), 1e-9);
});
test('rounded 50%: half wall, then radius 1', () => {
  const p = edgeProfile({ depthMm: 2, profile: 'rounded', curvePct: 50, vAngleDeg: 90 });
  near(p.wall, 1, 1e-9);
  near(p.depthAt(1), 2, 1e-9);
});
test('rounded 200%: starts at the surface, flat after dc', () => {
  const p = edgeProfile({ depthMm: 1, profile: 'rounded', curvePct: 200, vAngleDeg: 90 });
  near(p.depthAt(0), 0, 1e-9);
  near(p.depthAt(p.dMax), 1, 1e-9);
  near(p.dMax, Math.sqrt(3), 1e-9);
});
test('V 90°: depth = distance, capped', () => {
  const p = edgeProfile({ depthMm: 1, profile: 'v', curvePct: 100, vAngleDeg: 90 });
  near(p.depthAt(0.4), 0.4, 1e-9);
  near(p.depthAt(3), 1, 1e-9);
});

console.log('Engrave');
const baseVol = meshVolume(box);
for (const profile of ['straight', 'rounded', 'v'] as const) {
  test(`${profile}: closed mesh, material removed, floor thickness`, () => {
    const r = engraveSurface(box, top, design, settings({ profile }));
    expectClosed(r.mesh, profile);
    assert.equal(r.triangulationFailures, 0, 'triangulation');
    assert.equal(r.shapesEngraved, 4);
    const removed = baseVol - meshVolume(r.mesh);
    assert.ok(removed > 0, `removed ${removed}`);
    near(removed, r.volumeRemovedMm3, Math.max(1, r.volumeRemovedMm3 * 0.08), 'volume estimate');
    near(r.minFloorMm!, 10 - 1.2, 1e-6, 'floor');
    // Original box vertices are all still there.
    for (const c of [
      [-30, -20, 0],
      [30, 20, 10],
    ]) {
      let found = false;
      for (let i = 0; i < r.mesh.positions.length; i += 3) {
        if (
          Math.hypot(r.mesh.positions[i] - c[0], r.mesh.positions[i + 1] - c[1], r.mesh.positions[i + 2] - c[2]) < 1e-9
        )
          found = true;
      }
      assert.ok(found, `corner ${c}`);
    }
    console.log(
      `      ${r.mesh.indices.length / 3} tris · removed ${removed.toFixed(1)} mm³ · h ${r.resolutionMm.toFixed(3)} · ${r.timeMs.toFixed(0)} ms`,
    );
  });
}
test('straight volume = area × depth', () => {
  const r = engraveSurface(box, top, design, settings({ profile: 'straight' }));
  near(baseVol - meshVolume(r.mesh), r.volumeRemovedMm3, 1e-6);
});
test('deepest point of a V cut is no deeper than the depth', () => {
  const r = engraveSurface(box, top, design, settings({ profile: 'v', depthMm: 0.8 }));
  let minZ = Infinity;
  for (let i = 2; i < r.mesh.positions.length; i += 3) minZ = Math.min(minZ, r.mesh.positions[i]);
  assert.ok(minZ >= 0 - 1e-9);
  let minTopZ = Infinity;
  for (let i = 2; i < r.mesh.positions.length; i += 3) {
    const z = r.mesh.positions[i];
    if (z > 5) minTopZ = Math.min(minTopZ, z);
  }
  near(minTopZ, 10 - 0.8, 1e-6, 'V floor');
});
test('subdivided box: still closed after engraving', () => {
  const m = meshFromGeometry(new BoxGeometry(60, 40, 10, 6, 4, 2));
  const r0 = selectPlanarRegion(m, nearestTriangle(m, [1, 1, 5], [0, 0, 1]))!;
  for (const profile of ['straight', 'rounded', 'v'] as const) {
    const r = engraveSurface(m, r0, design, settings({ profile, rotationDeg: 17, offsetXMm: 2 }));
    expectClosed(r.mesh, `subdivided ${profile}`);
    assert.equal(r.shapesEngraved, 4);
  }
});
test('side face engraving is closed', () => {
  const front = selectPlanarRegion(box, nearestTriangle(box, [0, -20, 5], [0, -1, 0]))!;
  const r = engraveSurface(box, front, design, settings({ widthMm: 30, depthMm: 2, profile: 'rounded', curvePct: 60 }));
  expectClosed(r.mesh, 'front');
  near(r.minFloorMm!, 40 - 2, 1e-6);
});
test('shapes over the edge are skipped, the rest is still closed', () => {
  const r = engraveSurface(box, top, design, settings({ offsetXMm: 22 }));
  assert.ok(r.shapesSkipped > 0);
  assert.ok(r.shapesEngraved > 0);
  expectClosed(r.mesh, 'partial');
});
test('too deep: floor check goes negative (breaks through)', () => {
  const r = engraveSurface(box, top, design, settings({ depthMm: 12 }));
  assert.ok(r.minFloorMm! < 0);
});
test('mirror + rotation keep the mesh closed', () => {
  const r = engraveSurface(
    box,
    top,
    design,
    settings({ mirror: true, rotationDeg: 90, widthMm: 30, profile: 'v', vAngleDeg: 60 }),
  );
  expectClosed(r.mesh, 'mirror');
});

test('legs on one baseline (text feet) stay closed for every profile', () => {
  // A comb: top bar with four legs ending on the same pixel row, like "m" / "R".
  const w = 200;
  const h = 100;
  const rgba = new Uint8ClampedArray(w * h * 4);
  for (let y = 10; y < 90; y++) {
    for (let x = 10; x < 190; x++) {
      const bar = y < 35;
      const leg = [10, 60, 110, 160].some((x0) => x >= x0 && x < x0 + 25);
      if (bar || leg) rgba[(y * w + x) * 4 + 3] = 255;
    }
  }
  for (const smooth of [true, false]) {
    const d = traceDesign(rgba, w, h, { smooth })!;
    for (const profile of ['straight', 'rounded', 'v'] as const) {
      for (const rotationDeg of [0, 90, 33]) {
        const r = engraveSurface(box, top, d, settings({ profile, rotationDeg, widthMm: 30 }));
        expectClosed(r.mesh, `comb ${profile} ${rotationDeg} smooth=${smooth}`);
        assert.equal(r.triangulationFailures, 0);
      }
    }
  }
});

console.log('Stress');
/** Blobby random design: soft circles thresholded, with holes and islands. */
function blobImage(seed: number, w = 160, h = 110): Uint8ClampedArray {
  let st = seed;
  const rnd = () => (st = (st * 1664525 + 1013904223) >>> 0) / 4294967296;
  const blobs = Array.from({ length: 9 }, () => ({
    x: rnd() * w,
    y: rnd() * h,
    r: 6 + rnd() * 22,
    s: rnd() < 0.3 ? -1 : 1,
  }));
  const rgba = new Uint8ClampedArray(w * h * 4);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      let f = 0;
      for (const b of blobs) f += (b.s * b.r * b.r) / ((x - b.x) ** 2 + (y - b.y) ** 2 + 1);
      if (f > 1) rgba[(y * w + x) * 4 + 3] = 255;
    }
  }
  return rgba;
}
/** Pixel-aligned rectangles (text-like: shared baselines, exact collinear runs). */
function rectImage(seed: number, w = 160, h = 110): Uint8ClampedArray {
  let st = seed;
  const rnd = () => (st = (st * 1664525 + 1013904223) >>> 0) / 4294967296;
  const rgba = new Uint8ClampedArray(w * h * 4);
  const base = 20 + Math.floor(rnd() * 60);
  for (let k = 0; k < 10; k++) {
    const x0 = Math.floor(rnd() * (w - 20));
    const x1 = x0 + 3 + Math.floor(rnd() * 30);
    const y1 = rnd() < 0.6 ? base : Math.floor(rnd() * h);
    const y0 = Math.max(0, y1 - 3 - Math.floor(rnd() * 40));
    const clear = rnd() < 0.2;
    for (let y = y0; y < Math.min(h, y1); y++) {
      for (let x = x0; x < Math.min(w, x1); x++) rgba[(y * w + x) * 4 + 3] = clear ? 0 : 255;
    }
  }
  return rgba;
}
const surfaceArea = (r: ReturnType<typeof engraveSurface>, n: number[], tag = 1) => {
  let area = 0;
  let flipped = 0;
  const p = r.mesh.positions;
  const idx = r.mesh.indices;
  for (let t = 0; t < r.tags.length; t++) {
    if (r.tags[t] !== tag) continue;
    const [a, b, c] = [idx[t * 3] * 3, idx[t * 3 + 1] * 3, idx[t * 3 + 2] * 3];
    const ux = p[b] - p[a],
      uy = p[b + 1] - p[a + 1],
      uz = p[b + 2] - p[a + 2];
    const vx = p[c] - p[a],
      vy = p[c + 1] - p[a + 1],
      vz = p[c + 2] - p[a + 2];
    const s2 = ((uy * vz - uz * vy) * n[0] + (uz * vx - ux * vz) * n[1] + (ux * vy - uy * vx) * n[2]) / 2;
    if (s2 < -1e-9) flipped++;
    area += s2;
  }
  return { area, flipped };
};
const shapeArea = (pts: { x: number; y: number }[]) => {
  let a = 0;
  for (let i = 0, j = pts.length - 1; i < pts.length; j = i++) a += pts[j].x * pts[i].y - pts[i].x * pts[j].y;
  return Math.abs(a / 2);
};
test('120 random designs × placements × profiles stay closed, no flipped / overlapping top', () => {
  const sub = meshFromGeometry(new BoxGeometry(70, 50, 12, 7, 5, 2));
  const reg = selectPlanarRegion(sub, nearestTriangle(sub, [3, 2, 6], [0, 0, 1]))!;
  let st = 7;
  const rnd = () => (st = (st * 1664525 + 1013904223) >>> 0) / 4294967296;
  for (let k = 0; k < 120; k++) {
    const d = traceDesign(k % 2 ? rectImage(2000 + k) : blobImage(1000 + k), 160, 110, { smooth: k % 4 !== 3 });
    if (!d) continue;
    const profile = (['straight', 'rounded', 'v'] as const)[k % 3];
    const s = settings({
      profile,
      widthMm: 15 + rnd() * 50,
      offsetXMm: (rnd() - 0.5) * 30,
      offsetYMm: (rnd() - 0.5) * 20,
      rotationDeg: rnd() * 360,
      mirror: rnd() < 0.3,
      depthMm: 0.4 + rnd() * 2,
      curvePct: 30 + rnd() * 200,
      vAngleDeg: 50 + rnd() * 80,
    });
    const r = engraveSurface(sub, reg, d, s);
    expectClosed(r.mesh, `random ${k} ${profile}`);
    assert.equal(r.triangulationFailures, 0, `random ${k} failures`);
    const { area, flipped } = surfaceArea(r, reg.normal);
    assert.equal(flipped, 0, `random ${k} flipped`);
    let cut = 0;
    for (const sh of r.plan.shapes) {
      if (!sh.ok) continue;
      cut += shapeArea(sh.outer) - sh.holes.reduce((a, hl) => a + shapeArea(hl), 0);
    }
    near(area, reg.areaMm2 - cut, 1e-6 * reg.areaMm2 + 1e-6, `random ${k} top area`);
    // Pocket floor (walls project to nothing) covers the cut area exactly once.
    const floor = surfaceArea(r, reg.normal, 2);
    assert.equal(floor.flipped, 0, `random ${k} floor flipped`);
    near(floor.area, cut, 1e-6 * reg.areaMm2 + 1e-6, `random ${k} floor area`);
  }
});

// ---------------------------------------------------------------- round walls

/** Like a CAD export of a pot: rings of different vertex counts and phases, so
 * the wall triangles run at odd angles (no clean vertical facet lines). */
function irregularTube(R: number, r: number, h: number): IndexedMesh {
  const pos: number[] = [];
  const idx: number[] = [];
  const ring = (rad: number, z: number, n: number, phase: number) => {
    const ids: number[] = [];
    for (let i = 0; i < n; i++) {
      const a = ((i + phase) / n) * Math.PI * 2;
      ids.push(pos.length / 3);
      pos.push(rad * Math.cos(a), rad * Math.sin(a), z);
    }
    return ids;
  };
  const angle = (id: number) => {
    const a = Math.atan2(pos[id * 3 + 1], pos[id * 3]);
    return a < 0 ? a + Math.PI * 2 : a;
  };
  /** Band between two rings (lower → upper, both counter-clockwise), facing `out`. */
  const band = (lo: number[], up: number[], out: boolean) => {
    const sortRing = (ring: number[]) => [...ring].sort((a, b) => angle(a) - angle(b));
    const a = sortRing(lo);
    const b = sortRing(up);
    let i = 0;
    let j = 0;
    const push = (x: number, y: number, z: number) => (out ? idx.push(x, y, z) : idx.push(x, z, y));
    while (i < a.length || j < b.length) {
      const na = i < a.length ? angle(a[(i + 1) % a.length]) + (i + 1 >= a.length ? Math.PI * 2 : 0) : Infinity;
      const nb = j < b.length ? angle(b[(j + 1) % b.length]) + (j + 1 >= b.length ? Math.PI * 2 : 0) : Infinity;
      if (na <= nb) {
        push(a[i % a.length], a[(i + 1) % a.length], b[j % b.length]);
        i++;
      } else {
        push(a[i % a.length], b[(j + 1) % b.length], b[j % b.length]);
        j++;
      }
    }
  };
  const o0 = ring(R, 0, 111, 0.37);
  const o1 = ring(R, h * 0.45, 97, 0.11);
  const o2 = ring(R, h, 128, 0);
  const i0 = ring(r, 3, 101, 0.5);
  const i1 = ring(r, h, 128, 0.25);
  band(o0, o1, true);
  band(o1, o2, true);
  band(i0, i1, false);
  band(i1, o2, false); // rim: from the bore ring up/out to the outer ring
  const disc = (ringIds: number[], z: number, up: boolean) => {
    const c = pos.length / 3;
    pos.push(0, 0, z);
    const sorted = [...ringIds].sort((a, b) => angle(a) - angle(b));
    for (let k = 0; k < sorted.length; k++) {
      const x = sorted[k];
      const y = sorted[(k + 1) % sorted.length];
      if (up) idx.push(c, x, y);
      else idx.push(c, y, x);
    }
  };
  disc(o0, 0, false);
  disc(i0, 3, true);
  return orientOutward({ positions: Float64Array.from(pos), indices: Uint32Array.from(idx) }).mesh;
}

/** Removed volume of a pocket of `area` (unrolled) and `depth` in a round wall of radius R. */
const roundPocket = (area: number, depth: number, R: number, convex: boolean) =>
  area * depth * (convex ? 1 - depth / (2 * R) : 1 + depth / (2 * R));

const square = (() => {
  const w = 40;
  const rgba = new Uint8ClampedArray(w * w * 4);
  for (let y = 10; y < 30; y++) for (let x = 10; x < 30; x++) rgba[(y * w + x) * 4 + 3] = 255;
  return traceDesign(rgba, w, w)!;
})();

const cup = cupMesh(70, 80, 3);
const cupOut = selectSurface(cup, nearestTriangle(cup, [35, 0, 40], [1, 0, 0]))!;
const cupIn = selectSurface(cup, nearestTriangle(cup, [-32, 0, 40], [1, 0, 0]))!;

test('cup: the outside wall is picked whole as a round surface', () => {
  assert.equal(cupOut.kind, 'cylinder');
  const c = cupOut.cylinder!;
  near(c.radiusMm, 35, 1e-6, 'radius');
  assert.ok(c.convex);
  near(c.arcDeg, 360, 1e-6, 'arc');
  near(c.heightMm, 80, 1e-6, 'height');
  assert.equal(cupOut.triangles.length, 96 * 2);
  assert.deepEqual(
    cupOut.cylinder!.axis.map((x) => Math.round(x * 1e9) / 1e9),
    [0, 0, 1],
  );
});

test('cup: bore is round (concave), rim and bottom stay flat', () => {
  assert.equal(cupIn.kind, 'cylinder');
  near(cupIn.cylinder!.radiusMm, 32, 1e-6, 'bore radius');
  assert.ok(!cupIn.cylinder!.convex);
  const rim = selectSurface(cup, nearestTriangle(cup, [33.5, 0, 80], [0, 0, 1]))!;
  assert.equal(rim.kind, 'plane');
  assert.equal(selectSurface(cup, nearestTriangle(cup, [0, 0, 0], [0, 0, -1]))!.kind, 'plane');
  assert.equal(selectSurface(box, topTri)!.kind, 'plane');
});

test('cup: image up = +Z, unrolled x runs around the wall', () => {
  const p = cupOut.toWorld(0, 40, 0);
  near(Math.hypot(p[0], p[1]), 35 * Math.cos(Math.PI / 96), 0.02, 'on the wall');
  near(p[2], 40, 1e-9, 'height');
  const q = cupOut.toWorld(10, 40, 0);
  // Picked at +X, seen from outside (looking along −X with +Z up), right is +Y.
  near(cupOut.normalAt(0, 40)[0], 1, 1e-3, 'normal at the pick');
  assert.ok(q[1] - p[1] > 9, 'x goes right (+Y)');
  const back = cupOut.toSurface(q, 0);
  near(back.x, 10, 0.05, 'round trip x');
  near(back.y, 40, 1e-9, 'round trip y');
});

for (const [label, region, R] of [
  ['outside', cupOut, 35],
  ['bore', cupIn, 32],
] as const) {
  test(`cup ${label}: every profile is closed, straight volume matches the curved pocket`, () => {
    for (const profile of ['straight', 'rounded', 'v'] as const) {
      const r = engraveSurface(cup, region, square, settings({ profile, widthMm: 30, depthMm: 1.5 }));
      expectClosed(r.mesh, `cup ${label} ${profile}`);
      assert.equal(r.shapesEngraved, 1);
      assert.equal(r.triangulationFailures, 0);
      if (profile === 'straight') {
        const area = r.volumeRemovedMm3 / 1.5;
        const removed = meshVolume(cup) - meshVolume(r.mesh);
        near(removed, roundPocket(area, 1.5, R, region.cylinder!.convex), 0.004 * removed, `${label} volume`);
        near(r.minFloorMm!, 1.5, 0.02, `${label} floor`);
      }
    }
  });
}

test('cup: pocket points sit at the depth below the wall', () => {
  const r = engraveSurface(cup, cupOut, square, settings({ widthMm: 30, depthMm: 1.2 }));
  let deepest = Infinity;
  for (let i = 0; i < r.mesh.positions.length; i += 3) {
    const z = r.mesh.positions[i + 2];
    if (z < 1 || z > 79) continue;
    const rad = Math.hypot(r.mesh.positions[i], r.mesh.positions[i + 1]);
    if (rad > 33) deepest = Math.min(deepest, rad);
  }
  near(deepest, 35 * Math.cos(Math.PI / 96) - 1.2, 0.02, 'floor radius');
});

test('irregular round wall (CAD-style pot): one pick, closed, right volume', () => {
  const pot = irregularTube(47.5, 43.5, 120);
  expectClosed(pot, 'pot input');
  const wall = selectSurface(pot, nearestTriangle(pot, [47.5, 0, 90], [1, 0, 0]))!;
  assert.equal(wall.kind, 'cylinder');
  near(wall.cylinder!.radiusMm, 47.5, 0.01, 'pot radius');
  near(wall.cylinder!.arcDeg, 360, 1e-6, 'pot arc');
  const before = meshVolume(pot);
  for (const profile of ['straight', 'rounded', 'v'] as const) {
    for (const offsetXMm of [0, 60, -110]) {
      const r = engraveSurface(pot, wall, design, settings({ profile, widthMm: 70, depthMm: 0.8, offsetXMm }));
      expectClosed(r.mesh, `pot ${profile} ${offsetXMm}`);
      assert.equal(r.triangulationFailures, 0);
      assert.ok(r.shapesEngraved >= 3, `pot ${profile} shapes`);
      if (profile === 'straight') {
        const removed = before - meshVolume(r.mesh);
        const area = r.volumeRemovedMm3 / 0.8;
        // Rebuilding the irregular wall may shift it by microns: allow 0.5 % + 0.01 mm over the wall.
        near(
          removed,
          roundPocket(area, 0.8, 47.5, true),
          removed * 0.005 + 0.01 * wall.areaMm2,
          `pot volume ${offsetXMm}`,
        );
        near(r.minFloorMm!, 4 - 0.8, 0.03, 'pot floor');
      }
    }
  }
});

// ---------------------------------------------------------------- optimized smoothing

/** Anti-aliased disc (alpha = coverage) and a hard-edged square. */
function softShapes(w = 200, h = 120): Uint8ClampedArray {
  const rgba = new Uint8ClampedArray(w * h * 4);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      let cover = 0;
      for (let sy = 0; sy < 4; sy++) {
        for (let sx = 0; sx < 4; sx++) {
          if (Math.hypot(x + (sx + 0.5) / 4 - 0.5 - 60, y + (sy + 0.5) / 4 - 0.5 - 60) < 40) cover++;
        }
      }
      let a = (cover / 16) * 255;
      if (x >= 120 && x < 180 && y >= 30 && y < 90) a = 255;
      rgba[(y * w + x) * 4 + 3] = Math.round(a);
    }
  }
  return rgba;
}

test('optimized smoothing: round edge is round, corners stay sharp, fewer points', () => {
  const img = softShapes();
  const std = traceDesign(img, 200, 120)!;
  const opt = traceDesign(img, 200, 120, { optimize: true })!;
  assert.equal(opt.outlines.length, 2);
  const disc = (d: typeof std) => d.outlines.find((o) => o.outer.some((q) => q.x < 100))!.outer;
  const radial = (pts: { x: number; y: number }[]) => {
    const r = pts.map((q) => Math.hypot(q.x - 60, q.y - 60));
    const mean = r.reduce((a, b) => a + b, 0) / r.length;
    return { mean, dev: Math.max(...r.map((x) => Math.abs(x - mean))) };
  };
  const o = radial(disc(opt));
  near(o.mean, 40, 0.3, 'disc radius (50 % edge)');
  assert.ok(o.dev < 0.25, `disc stays round (max deviation ${o.dev})`);
  assert.ok(o.dev < radial(disc(std)).dev, 'rounder than the standard trace');
  const sq = opt.outlines.find((ol) => ol.outer.some((q) => q.x > 150))!.outer;
  for (const [cx, cy] of [
    [119.5, 29.5],
    [179.5, 29.5],
    [179.5, 89.5],
    [119.5, 89.5],
  ]) {
    const d = Math.min(...sq.map((q) => Math.hypot(q.x - cx, q.y - cy)));
    assert.ok(d < 0.75, `square corner (${cx}, ${cy}) kept sharp: ${d}`);
  }
  const count = (d: typeof std) => d.outlines.reduce((a, ol) => a + ol.outer.length, 0);
  assert.ok(count(opt) < count(std) * 1.5, 'no point explosion');
});

test('optimized smoothing: designs still engrave closed (flat and round)', () => {
  const ring = traceDesign(testImage(), 240, 120, { optimize: true })!;
  assert.equal(ring.outlines.reduce((a, o) => a + o.holes.length, 0) >= 1, true, 'ring keeps its hole');
  for (const profile of ['straight', 'rounded', 'v'] as const) {
    expectClosed(engraveSurface(box, top, ring, settings({ profile })).mesh, `opt box ${profile}`);
    expectClosed(engraveSurface(cup, cupOut, ring, settings({ profile, widthMm: 60 })).mesh, `opt cup ${profile}`);
  }
  for (let k = 0; k < 30; k++) {
    const d = traceDesign(k % 2 ? blobImage(k) : rectImage(k), 160, 110, { optimize: true });
    if (!d) continue;
    const r = engraveSurface(box, top, d, settings({ profile: k % 3 ? 'straight' : 'rounded', widthMm: 30 }));
    expectClosed(r.mesh, `opt random ${k}`);
    assert.equal(r.triangulationFailures, 0, `opt random ${k} failures`);
  }
});

test('rayHit: view rays land on the face / round wall where the surface point is', () => {
  // Flat top of the box, looking down.
  const flat = top.rayHit([5, -3, 50], [0, 0, -1])!;
  near(flat.world[2], 10, 1e-9, 'top z');
  const back = top.toSurface([5, -3, 10]);
  near(flat.pt.x, back.x, 1e-9, 'flat x');
  near(flat.pt.y, back.y, 1e-9, 'flat y');
  assert.equal(top.rayHit([0, 0, 50], [0, 0, 1]), null, 'pointing away');
  // Cup outside, seen from +X: the near side of the wall.
  const out = cupOut.rayHit([200, 10, 30], [-1, 0, 0])!;
  near(out.world[0], Math.sqrt(35 * 35 - 100), 1e-6, 'outside hit x');
  near(out.pt.y, 30, 1e-9, 'outside height');
  assert.ok(out.pt.x > 0, 'right of the pick when +Y');
  // Bore seen through the opening from above: the far wall faces the camera.
  const bore = cupIn.rayHit([0, 0, 200], [0.2, 0, -1].map((v) => v / Math.hypot(0.2, 1)) as [number, number, number])!;
  near(Math.hypot(bore.world[0], bore.world[1]), 32, 1e-6, 'bore radius');
  assert.ok(bore.world[0] > 0, 'far side of the bore');
  assert.equal(cupOut.rayHit([200, 50, 30], [-1, 0, 0]), null, 'misses the cup');
});

console.log(`\n${passed} engrave tests passed`);
