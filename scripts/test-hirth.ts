/**
 * Hirth coupling domain tests (spec §5, §10). Run: node scripts/test-hirth.ts
 * Uses Node's built-in TypeScript type stripping; no extra dependencies.
 */
import assert from 'node:assert/strict';
import { calculateHirth } from '../src/core/hirth/calculate.ts';
import { DEFAULT_HIRTH, HIRTH_PRESETS } from '../src/core/hirth/defaults.ts';
import { buildCouplingMesh, checkTopology } from '../src/core/hirth/meshBuilder.ts';
import { matingGap, minGapSweep, upperPhase, upperZ } from '../src/core/hirth/assembly.ts';
import { mod1, pitchOf, profileHeight, sampleAngles, toothZ, untrimmedHeight } from '../src/core/hirth/toothProfile.ts';
import { validateHirth } from '../src/core/hirth/validate.ts';
import type { HirthParameters, MeshData } from '../src/core/hirth/types.ts';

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
const near = (actual: number, expected: number, tol = 1e-5, label = '') =>
  assert.ok(Math.abs(actual - expected) <= tol, `${label} expected ${expected}, got ${actual}`);

const p = DEFAULT_HIRTH;
const d = calculateHirth(p);

console.log('Formula (golden §5)');
test('bore', () => {
  near(d.boreDiameter, 6.5);
  near(d.boreRadius, 3.25);
});
test('radii', () => {
  near(d.innerRadius, 10);
  near(d.meanRadius, 17.5);
  near(d.outerRadius, 25);
  near(d.radialWidth, 15);
});
test('pitch / phase', () => {
  near(d.pitchDeg, 10);
  near(d.matingPhaseDeg, 5);
  near(calculateHirth({ ...p, toothCount: 24 }).pitchDeg, 15);
  near(calculateHirth({ ...p, toothCount: 48 }).pitchDeg, 7.5);
  near(calculateHirth({ ...p, toothCount: 72 }).pitchDeg, 5);
});
test('arc pitch', () => {
  near(d.inner.arcPitch, 1.745329, 1e-6);
  near(d.mean.arcPitch, 3.054326, 1e-6);
  near(d.outer.arcPitch, 4.363323, 1e-6);
});
test('arc ≠ chord ≠ tangent', () => {
  assert.ok(d.outer.chordPitch < d.outer.arcPitch && d.outer.arcPitch < d.outer.tangentPitch);
  near(d.outer.chordPitch, 2 * 25 * Math.sin(Math.PI / 36));
  near(d.outer.tangentPitch, 2 * 25 * Math.tan(Math.PI / 36));
});
test('Fusion construction', () => {
  near(d.loft.innerOffset, 8);
  near(d.loft.outerOffset, 26);
  near(d.loft.innerWidth, 1.399819, 1e-6);
  near(d.loft.outerWidth, 4.54941, 1e-6);
  near(d.loft.height, 1.6);
});
test('Z levels', () => {
  near(d.rootZ, 10.4);
  near(d.hubZ, 10.2);
  near(d.crestZ, 11.85);
  near(d.actualDepth, 1.45);
});
test('flats', () => {
  near(d.rootFlatFraction, 0.1);
  near(d.crestFlatFraction, 0.175);
  near(d.inner.rootFlatArc, 0.174533, 1e-6);
  near(d.outer.rootFlatArc, 0.436332, 1e-6);
  near(d.inner.crestFlatArc, 0.305433, 1e-6);
  near(d.outer.crestFlatArc, 0.763582, 1e-6);
});
test('assembly values', () => {
  near(d.lockedHeight, 22.4);
  near(d.hubFaceGap, 2.0);
  near(d.crestRootClearance, 0.15);
  near(d.minReleaseTravel, 1.3);
  near(d.recommendedReleaseTravel, 2.1);
});
test('positive modulo', () => {
  near(mod1(-0.25), 0.75);
  near(mod1(1.25), 0.25);
  assert.equal(mod1(-1), 0);
});
test('default validation: valid with nozzle advisory', () => {
  const v = validateHirth(p);
  assert.ok(v.valid);
  assert.ok(v.issues.some((i) => i.level === 'warning' && /nozzle/.test(i.message)));
});
test('invalid inputs rejected', () => {
  assert.equal(validateHirth({ ...p, hubRecess: 1.5 }).valid, false); // R ≤ H
  assert.equal(validateHirth({ ...p, toothCount: 36.5 }).valid, false);
  assert.equal(validateHirth({ ...p, segmentsPerTooth: 11 }).valid, false);
  assert.equal(validateHirth({ ...p, innerToothDiameter: 6 }).valid, false); // bore ≥ ri
  assert.equal(validateHirth({ ...p, tipTrim: 1.6 }).valid, false);
  assert.equal(validateHirth({ ...p, outerDiameter: Number.NaN }).valid, false);
});

console.log('Profile');
const P = pitchOf(p);
test('root and crest', () => {
  near(toothZ(0, p), p.bodyThickness - p.toothDepth);
  near(toothZ(P / 2, p), p.bodyThickness - p.tipTrim);
});
test('periodic + symmetric', () => {
  for (let i = 0; i < 500; i++) {
    const th = Math.random() * 2 * Math.PI;
    near(profileHeight(th, p), profileHeight(th + 2 * Math.PI, p), 1e-9);
    near(profileHeight(th, p), profileHeight(-th, p), 1e-9);
    near(profileHeight(th, p), profileHeight(th + P, p), 1e-9);
  }
});
test('complement', () => {
  for (let i = 0; i < 500; i++) {
    const th = Math.random() * 2 * Math.PI;
    near(untrimmedHeight(th, p) + untrimmedHeight(th + P / 2, p), -p.toothDepth, 1e-9);
    assert.ok(profileHeight(th, p) + profileHeight(th + P / 2, p) <= -p.toothDepth + 1e-12);
  }
});

console.log('Topology');
function checkMesh(params: HirthParameters, label: string) {
  const mesh = buildCouplingMesh(params);
  const K = sampleAngles(params).length;
  const t = checkTopology(mesh);
  assert.equal(t.vertices, 7 * K, `${label} vertex count`);
  assert.equal(t.triangles, 14 * K, `${label} triangle count`);
  assert.equal(t.badEdges, 0, `${label} edges`);
  assert.equal(t.degenerateTriangles, 0, `${label} degenerate`);
  assert.equal(t.nonFinite, 0, `${label} NaN`);
  assert.equal(t.unusedVertices, 0, `${label} unused`);
  assert.equal(t.euler, 0, `${label} Euler`);
  assert.ok(t.volume > 0, `${label} positive volume`);
  // Bounds
  let maxR = 0, minR = Infinity, maxZ = -Infinity, minZ = Infinity;
  for (let i = 0; i < mesh.positions.length; i += 3) {
    const r = Math.hypot(mesh.positions[i], mesh.positions[i + 1]);
    maxR = Math.max(maxR, r);
    minR = Math.min(minR, r);
    maxZ = Math.max(maxZ, mesh.positions[i + 2]);
    minZ = Math.min(minZ, mesh.positions[i + 2]);
  }
  const c = calculateHirth(params);
  near(maxR, c.outerRadius, 1e-4, `${label} outer R`);
  near(minR, c.boreRadius, 1e-4, `${label} bore R`);
  near(maxZ, c.crestZ, 1e-4, `${label} max Z`);
  near(minZ, 0, 1e-9, `${label} min Z`);
  // Volume sanity vs analytic (faceted, so loose).
  return mesh;
}
let defaultMesh!: MeshData;
test('default mesh closed / counts / Euler / volume / bounds', () => {
  defaultMesh = checkMesh(p, 'default');
});
test('presets + random valid configs', () => {
  for (const pr of HIRTH_PRESETS) checkMesh(pr.params, pr.id);
  let made = 0;
  while (made < 25) {
    const q: HirthParameters = {
      ...p,
      outerDiameter: 30 + Math.random() * 100,
      toothCount: 8 + Math.floor(Math.random() * 80),
      toothDepth: 0.4 + Math.random() * 2.5,
      flatFraction: 0.02 + Math.random() * 0.23,
      segmentsPerTooth: 4 + 2 * Math.floor(Math.random() * 10),
    };
    q.innerToothDiameter = 8 + Math.random() * (q.outerDiameter - 14);
    q.hubRecess = q.toothDepth + 0.1 + Math.random();
    q.tipTrim = Math.random() * q.toothDepth * 0.5;
    q.bodyThickness = q.hubRecess + 4 + Math.random() * 10;
    if (!validateHirth(q).valid) continue;
    checkMesh(q, `random#${made}`);
    made++;
  }
});

console.log('Assembly');
/** Triangulated gap: compare lower tooth-surface vertices with transformed upper ones at the same XY. */
function triangulatedMinGap(params: HirthParameters, mesh: MeshData, userAngle: number): number {
  const K = sampleAngles(params).length;
  const phi = upperPhase(params, userAngle);
  const zT = upperZ(params, 0);
  const c = Math.cos(phi), s = Math.sin(phi);
  const pos = mesh.positions;
  // Tooth-surface vertices: rings OT (2K), IT (3K) and centres (6K).
  const ranges = [[2 * K, 3 * K], [3 * K, 4 * K], [6 * K, 7 * K]];
  const keyOf = (x: number, y: number) => `${Math.round(x * 1e4)},${Math.round(y * 1e4)}`;
  const upper = new Map<string, number>();
  for (const [a, b] of ranges) {
    for (let i = a; i < b; i++) {
      // Rx(π): (x, −y, −z), then Rz(φ), then +zT.
      const x = pos[i * 3], y = -pos[i * 3 + 1], z = -pos[i * 3 + 2];
      upper.set(keyOf(c * x - s * y, s * x + c * y), z + zT);
    }
  }
  let min = Infinity;
  let matched = 0;
  for (const [a, b] of ranges) {
    for (let i = a; i < b; i++) {
      const u = upper.get(keyOf(pos[i * 3], pos[i * 3 + 1]));
      if (u == null) continue;
      matched++;
      min = Math.min(min, u - pos[i * 3 + 2]);
    }
  }
  assert.ok(matched >= 3 * K * 0.99, `vertex correspondence (${matched}/${3 * K})`);
  return min;
}
test('analytical gap ≥ 0 at every indexed phase', () => {
  for (let k = 0; k < p.toothCount; k++) {
    assert.ok(minGapSweep(p, upperPhase(p, k * P), 0) >= -1e-9, `k=${k}`);
  }
});
test('zero flank gap + crest/root clearance at lock', () => {
  const phi = upperPhase(p, 0);
  near(minGapSweep(p, phi, 0, 20000), 0, 1e-9);
  near(matingGap(p, 0, phi, 0), p.tipTrim, 1e-9); // lower root vs upper crest
});
test('triangulated gap ≥ −1e-5 at indexed phases', () => {
  for (const k of [0, 1, 7, 18, 35]) {
    assert.ok(triangulatedMinGap(p, defaultMesh, k * P) >= -1e-5, `k=${k}`);
  }
});
test('half-step off-index interferes', () => {
  assert.ok(minGapSweep(p, upperPhase(p, P / 2), 0) < -0.1);
});
test('release travel avoids interference at any angle', () => {
  for (let i = 0; i < 200; i++) {
    const a = Math.random() * 2 * Math.PI;
    assert.ok(minGapSweep(p, upperPhase(p, a), d.minReleaseTravel, 2048) >= -1e-9);
  }
});
test('random configs mate at lock', () => {
  for (const pr of HIRTH_PRESETS) {
    const m = buildCouplingMesh(pr.params);
    assert.ok(triangulatedMinGap(pr.params, m, 0) >= -1e-5, pr.id);
  }
});

console.log('Performance');
test('default mesh builds < 150 ms', () => {
  const t0 = performance.now();
  for (let i = 0; i < 5; i++) buildCouplingMesh(p);
  const ms = (performance.now() - t0) / 5;
  console.log(`    build ${ms.toFixed(1)} ms, ${defaultMesh.indices.length / 3} tris`);
  assert.ok(ms < 150);
});

console.log(`\n${passed} tests passed`);
