import type { HirthParameters } from './types.ts';

/** Positive modulo into [0, 1). */
export const mod1 = (x: number): number => {
  const r = ((x % 1) + 1) % 1;
  return r === 1 ? 0 : r;
};

export const clamp01 = (x: number): number => Math.max(0, Math.min(1, x));

export const pitchOf = (p: Pick<HirthParameters, 'toothCount'>): number => (2 * Math.PI) / p.toothCount;

/**
 * Untrimmed profile height relative to T (≤ 0). θ=0 is a groove centre (root),
 * θ=P/2 is a tooth centre (crest).
 */
export function untrimmedHeight(theta: number, p: HirthParameters): number {
  const u = mod1(theta / pitchOf(p));
  const q = Math.min(u, 1 - u);
  const a = p.flatFraction / 2;
  const b = 0.5 - p.flatFraction / 2;
  const v = clamp01((q - a) / (b - a));
  return -p.toothDepth + p.toothDepth * v;
}

/** Trimmed profile height relative to T: h(θ) = min(h0(θ), −Ct). */
export function profileHeight(theta: number, p: HirthParameters): number {
  return Math.min(untrimmedHeight(theta, p), -p.tipTrim);
}

/** Absolute top-surface Z of the tooth ring at angle θ. */
export function toothZ(theta: number, p: HirthParameters): number {
  return p.bodyThickness + profileHeight(theta, p);
}

/** Phase (fraction of a pitch) where the sloped flank meets the trimmed crest flat. */
export function qTrimOf(p: HirthParameters): number {
  const a = p.flatFraction / 2;
  const b = 0.5 - p.flatFraction / 2;
  return a + (b - a) * (1 - p.tipTrim / p.toothDepth);
}

/**
 * Normalized phases u∈[0,1) sampled within one pitch. Includes every profile
 * breakpoint and is symmetric under u→−u and u→u+½, so a flipped and
 * half-pitch-rotated copy lands on exactly the same world angles.
 */
export function samplePhases(p: HirthParameters): number[] {
  const M = p.segmentsPerTooth;
  const a = p.flatFraction / 2;
  const b = 0.5 - p.flatFraction / 2;
  const seeds: number[] = [0, a, b, qTrimOf(p), 0.5];
  for (let j = 0; j < M; j++) seeds.push(j / M);
  const raw: number[] = [];
  for (const s of seeds) {
    raw.push(mod1(s), mod1(-s), mod1(s + 0.5), mod1(-s + 0.5));
  }
  raw.sort((x, y) => x - y);
  const tol = 1e-10;
  const out: number[] = [];
  for (const u of raw) {
    if (out.length === 0 || u - out[out.length - 1] > tol) out.push(u);
  }
  // Wraparound: values within tol of 1 duplicate 0.
  while (out.length > 1 && 1 - out[out.length - 1] <= tol) out.pop();
  if (out[0] > tol) out.unshift(0);
  else out[0] = 0;
  return out;
}

/** All sample angles θ over the full revolution (no duplicated 2π). */
export function sampleAngles(p: HirthParameters): Float64Array {
  const phases = samplePhases(p);
  const P = pitchOf(p);
  const N = p.toothCount;
  const out = new Float64Array(N * phases.length);
  let i = 0;
  for (let k = 0; k < N; k++) {
    for (const u of phases) out[i++] = (k + u) * P;
  }
  return out;
}
