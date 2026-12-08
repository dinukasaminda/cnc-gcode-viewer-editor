/**
 * Servo motor library (src/data/servo-library.json): datasheet dimensions,
 * mounting, horn and torque ratings for designs such as the robot leg.
 * Custom servos follow the same shape so they can be added to the file.
 */
import data from '../../data/servo-library.json' with { type: 'json' };

export interface ServoRating {
  voltageV: number;
  stallKgCm: number;
  speedSecPer60: number;
}

export interface ServoEntry {
  id: string;
  name: string;
  maker: string;
  kind: 'pwm' | 'serial-bus';
  gears: 'metal' | 'plastic';
  voltage: { min: number; max: number };
  ratings: ServoRating[];
  travelDeg: number;
  safeDeg: number;
  pulseUs: { min: number; max: number; center: number };
  massG: number;
  body: { lengthMm: number; widthMm: number; heightMm: number };
  /** lengthMm = tip-to-tip across both mounting tabs; 0 thickness = no tabs. */
  flange: { lengthMm: number; thicknessMm: number; heightFromBaseMm: number };
  mountingHoles: { pitchXMm: number; pitchYMm: number; diameterMm: number };
  shaft: { fromEndMm: number; heightAboveBodyMm: number; spline: string; splineDiameterMm: number };
  horn?: { type: string; diameterMm: number; thicknessMm: number; holeCircleRadiiMm: number[]; holeDiameterMm: number };
  maxStaticRatio: number;
  source: string;
}

export const SERVO_LIBRARY: ServoEntry[] = (data as { servos: ServoEntry[] }).servos;
export const SERVO_LIBRARY_NOTE: string = (data as { note: string }).note;

/** Library entry resolved at one supply voltage (the rating at or below it, else the lowest). */
export interface ServoSpec extends ServoEntry {
  rating: ServoRating;
  stallKgCm: number;
}

export function ratingAt(entry: ServoEntry, voltageV?: number): ServoRating {
  const sorted = [...entry.ratings].sort((a, b) => a.voltageV - b.voltageV);
  if (voltageV == null) return sorted[sorted.length - 1];
  return [...sorted].reverse().find((r) => r.voltageV <= voltageV + 1e-9) ?? sorted[0];
}

export function resolveServo(entry: ServoEntry, voltageV?: number): ServoSpec {
  const rating = ratingAt(entry, voltageV);
  return { ...entry, rating, stallKgCm: rating.stallKgCm };
}

export function findServo(id: string): ServoEntry | undefined {
  return SERVO_LIBRARY.find((s) => s.id === id);
}

/** A blank custom servo seeded from a library entry. */
export function customFrom(entry: ServoEntry): ServoEntry {
  return {
    ...structuredClone(entry),
    id: 'custom',
    name: `Custom (from ${entry.name})`,
    source: 'User-entered dimensions.',
  };
}

/** Library JSON including custom entries, ready to save back into the data file. */
export function libraryJson(extra: ServoEntry[] = []): string {
  const ids = new Set(SERVO_LIBRARY.map((s) => s.id));
  const servos = [...SERVO_LIBRARY, ...extra.filter((s) => !ids.has(s.id))];
  return JSON.stringify({ ...(data as object), servos }, null, 2) + '\n';
}
