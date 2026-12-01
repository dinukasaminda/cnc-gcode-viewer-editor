import type { HirthParameters } from './types.ts';

export const DEFAULT_HIRTH: HirthParameters = {
  outerDiameter: 50,
  innerToothDiameter: 20,
  bodyThickness: 12,
  toothCount: 36,
  toothDepth: 1.6,
  boltDiameter: 6,
  boreAllowance: 0.5,
  hubRecess: 1.8,
  flatFraction: 0.1,
  tipTrim: 0.15,
  nozzleDiameter: 0.4,
  segmentsPerTooth: 12,
};

export interface HirthPreset {
  id: string;
  label: string;
  description: string;
  params: HirthParameters;
}

export const HIRTH_PRESETS: HirthPreset[] = [
  {
    id: 'default',
    label: 'General purpose',
    description: 'D50 · Di20 · 36 teeth (10°) · M6',
    params: { ...DEFAULT_HIRTH },
  },
  {
    id: 'coarse',
    label: 'Coarse locking',
    description: '24 teeth — 15° indexing, stronger teeth',
    params: { ...DEFAULT_HIRTH, toothCount: 24 },
  },
  {
    id: 'fine',
    label: 'Fine indexing',
    description: '48 teeth — 7.5° indexing; fine teeth are hard to print',
    params: { ...DEFAULT_HIRTH, toothCount: 48 },
  },
];

/** Metric bolt presets (nominal diameter, mm). */
export const BOLT_PRESETS: { label: string; diameter: number }[] = [
  { label: 'M3', diameter: 3 },
  { label: 'M4', diameter: 4 },
  { label: 'M5', diameter: 5 },
  { label: 'M6', diameter: 6 },
  { label: 'M8', diameter: 8 },
  { label: 'M10', diameter: 10 },
  { label: 'M12', diameter: 12 },
];

/** UI bounds (see spec §3.1). Validation enforces the same bounds. */
export const HIRTH_BOUNDS: Record<
  Exclude<keyof HirthParameters, 'loftInnerOffset' | 'loftOuterOffset'>,
  { min: number; max: number; step: number; integer?: boolean; even?: boolean }
> = {
  outerDiameter: { min: 20, max: 150, step: 0.5 },
  innerToothDiameter: { min: 2, max: 148, step: 0.5 },
  bodyThickness: { min: 3, max: 40, step: 0.5 },
  toothCount: { min: 8, max: 120, step: 1, integer: true },
  toothDepth: { min: 0.3, max: 5, step: 0.05 },
  boltDiameter: { min: 1, max: 30, step: 0.5 },
  boreAllowance: { min: 0, max: 1.5, step: 0.05 },
  hubRecess: { min: 0.3, max: 39, step: 0.05 },
  flatFraction: { min: 0.02, max: 0.25, step: 0.01 },
  tipTrim: { min: 0, max: 5, step: 0.01 },
  nozzleDiameter: { min: 0.2, max: 1.2, step: 0.05 },
  segmentsPerTooth: { min: 4, max: 32, step: 2, integer: true, even: true },
};

/** Hard cap on preview / export triangles. */
export const MAX_TRIANGLES = 600_000;

/** Practical-minimum heuristics (guidance only — not validated safety limits). */
export const MIN_WALL_MM = 3;
