import { pitchOf, profileHeight } from './toothProfile.ts';
import type { HirthParameters } from './types.ts';

/** Absolute world rotation of the upper half about Z for a relative user angle. */
export function upperPhase(p: HirthParameters, userAngleRad: number): number {
  return pitchOf(p) / 2 + userAngleRad;
}

/** Z position of the upper half's local origin (after the 180° flip about X). */
export function upperZ(p: HirthParameters, lift: number): number {
  return 2 * p.bodyThickness - p.toothDepth + lift;
}

/**
 * Axial gap between the mating tooth surfaces at world angle θ, for the upper
 * half rotated by absolute phase φ and lifted by `lift`:
 * gap = lift − H − h(θ) − h(φ − θ).
 */
export function matingGap(p: HirthParameters, theta: number, phi: number, lift: number): number {
  return lift - p.toothDepth - profileHeight(theta, p) - profileHeight(phi - theta, p);
}

/** Nearest valid index k for a relative angle (k may be any integer). */
export function nearestIndex(p: HirthParameters, userAngleRad: number): number {
  return Math.round(userAngleRad / pitchOf(p));
}

/** k normalized into 0 … N−1 for display. */
export function normalizeIndex(p: HirthParameters, k: number): number {
  const N = p.toothCount;
  return ((k % N) + N) % N;
}

/** True when `userAngleRad` is an indexed position within tolerance. */
export function isIndexed(p: HirthParameters, userAngleRad: number, tol = 1e-6): boolean {
  const P = pitchOf(p);
  const k = Math.round(userAngleRad / P);
  return Math.abs(userAngleRad - k * P) <= tol;
}

/** Minimum mating gap over a dense sweep of angles (negative = interference). */
export function minGapSweep(p: HirthParameters, phi: number, lift: number, samples = 4096): number {
  let min = Infinity;
  for (let i = 0; i < samples; i++) {
    const th = (i / samples) * 2 * Math.PI;
    min = Math.min(min, matingGap(p, th, phi, lift));
  }
  return min;
}
