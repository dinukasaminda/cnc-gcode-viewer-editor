/**
 * Gait servo angles for the robot: one cycle of each gait (the same foot paths
 * and leg phases as the Rust gait simulator, crate dpo-leg `gait.rs`), solved
 * with inverse kinematics for all four legs, then turned into servo commands.
 *
 * Per sample and leg: foot target (hip frame) → IK θ2, φ (knee-back branch) →
 * knee servo angle α through the knee drive → command about the calibrated
 * horn centre (as on the calibration sheet) → pulse width:
 *
 *   hip  = θ2 − hip centre,  knee = α − knee centre,  pulse = centre µs + sign · command · k
 *
 * Right-side servos are usually mounted mirrored, so their sign is −1 unless
 * mirroring is turned off. Saved as CSV, JSON and an Arduino / C header.
 */
import { inverseKinematics, poseFromAngles, type LegAnalysis } from './model.ts';
import type { SimMode } from './legSim.ts';

export const GAIT_LEGS = ['LF', 'RF', 'LH', 'RH'] as const;
export type GaitLeg = (typeof GAIT_LEGS)[number];
export type GaitJoint = 'roll' | 'hip' | 'knee';

/** Phase lead of each leg (LF, RF, LH, RH): crawl LH → LF → RH → RF, trot diagonal pairs. */
export const LEG_PHASES: Record<SimMode, [number, number, number, number]> = {
  walk: [0.5, 0, 0.75, 0.25],
  run: [0, 0.5, 0.5, 0],
  stand: [0, 0, 0, 0],
  down: [0, 0, 0, 0],
};

const MODE_INFO: Record<SimMode, { duty: number; strideScale: number; swingScale: number; stepScale: number }> = {
  walk: { duty: 0.75, strideScale: 1, swingScale: 1, stepScale: 1 },
  run: { duty: 0.4, strideScale: 1.4, swingScale: 0.7, stepScale: 1.3 },
  stand: { duty: 1, strideScale: 0, swingScale: 1, stepScale: 0 },
  down: { duty: 1, strideScale: 0, swingScale: 1, stepScale: 0 },
};

export interface FootSample {
  t: number;
  /** Foot in the hip frame (mm): X forward, Z up. */
  foot: [number, number];
  stance: boolean;
}

/** One cycle of one leg's foot path (same as `gait::trajectory` in dpo-leg). */
export function footTrajectory(mode: SimMode, a: LegAnalysis, samples: number): { samples: FootSample[]; dt: number } {
  const r = a.requirements;
  const n = Math.max(24, Math.round(samples));
  if (mode === 'walk' || mode === 'run') {
    const info = MODE_INFO[mode];
    const stride = r.strideMm * info.strideScale;
    const step = r.stepHeightMm * info.stepScale;
    const tSw = Math.max(0.02, r.swingTimeS * info.swingScale);
    const beta = info.duty;
    const cycle = tSw / (1 - beta);
    const h = r.walkHeightMm;
    const c = r.strideCenterMm;
    const out = Array.from({ length: n }, (_, i): FootSample => {
      const p = i / n;
      const t = p * cycle;
      if (p < beta) return { t, foot: [c + stride / 2 - (stride * p) / beta, -h], stance: true };
      const u = (p - beta) / (1 - beta);
      const tau = 2 * Math.PI;
      return {
        t,
        foot: [c - stride / 2 + stride * (u - Math.sin(tau * u) / tau), -h + (step * (1 - Math.cos(tau * u))) / 2],
        stance: false,
      };
    });
    return { samples: out, dt: cycle / n };
  }
  if (mode === 'stand') {
    const period = 2;
    const sway = Math.min(20, Math.max(5, 0.1 * r.strideMm));
    const dt = period / n;
    return {
      samples: Array.from({ length: n }, (_, i) => ({
        t: i * dt,
        foot: [sway * Math.sin((2 * Math.PI * i * dt) / period), -r.tallHeightMm] as [number, number],
        stance: true,
      })),
      dt,
    };
  }
  const period = 3;
  const dt = period / n;
  const dz = r.tallHeightMm - r.crouchHeightMm;
  return {
    samples: Array.from({ length: n }, (_, i) => {
      const s = (1 - Math.cos((2 * Math.PI * i * dt) / period)) / 2;
      return { t: i * dt, foot: [r.crouchXMm * s, -(r.tallHeightMm - dz * s)] as [number, number], stance: true };
    }),
    dt,
  };
}

export interface ServoChannel {
  /** Column / channel name, e.g. LF_hip. */
  name: string;
  leg: GaitLeg;
  joint: GaitJoint;
  /** +1, or −1 for a mirrored (right-side) servo. */
  sign: 1 | -1;
  /** Joint angle at the horn centre (θ2 for the hip, α for the knee, roll angle). */
  centerDeg: number;
  /** Allowed command: ± half the servo's rotation limit. */
  limitDeg: number;
}

export interface GaitRow {
  t: number;
  /** Phase of the cycle, 0…1 (of leg LF's clock). */
  phase: number;
  stance: boolean[];
  /** Per leg: foot target and joint angles. */
  legs: { foot: [number, number]; theta2: number; phi: number; alpha: number }[];
  /** Per channel: servo command about its horn centre (°, after the mirror sign) and pulse (µs). */
  deg: number[];
  us: number[];
}

export interface GaitServoTable {
  mode: SimMode;
  dt: number;
  cycleS: number;
  phases: number[];
  channels: ServoChannel[];
  rows: GaitRow[];
  usPerDeg: number;
  pulseUs: { min: number; max: number; center: number };
  /** Samples (per leg) where a foot target was out of reach, the knee drive could not reach the pose, or a servo ran past its limit / pulse range. */
  warnings: { reach: number; drive: number; limit: number; pulse: number };
}

export interface GaitExportOptions {
  samples?: number;
  /** Right-side servos mounted mirrored: their commands change sign (default true). */
  mirrorRight?: boolean;
}

/** IK servo table for one gait cycle of all four legs. */
export function gaitServoTable(a: LegAnalysis, mode: SimMode, opts: GaitExportOptions = {}): GaitServoTable {
  const mirror = opts.mirrorRight ?? true;
  const { samples, dt } = footTrajectory(mode, a, opts.samples ?? 96);
  const n = samples.length;
  const r = a.requirements;
  const cal = a.calibration;
  const sv = a.servo;
  const phases = LEG_PHASES[mode];
  const roll = r.legDof === 3;
  const channels: ServoChannel[] = GAIT_LEGS.flatMap((leg) => {
    const sign: 1 | -1 = mirror && leg.startsWith('R') ? -1 : 1;
    const list: ServoChannel[] = [];
    if (roll) list.push({ name: `${leg}_roll`, leg, joint: 'roll', sign, centerDeg: 0, limitDeg: a.rollTravelLimitDeg / 2 });
    list.push({ name: `${leg}_hip`, leg, joint: 'hip', sign, centerDeg: cal.hipCenterDeg, limitDeg: a.hipTravelLimitDeg / 2 });
    list.push({ name: `${leg}_knee`, leg, joint: 'knee', sign, centerDeg: cal.kneeCenterDeg, limitDeg: a.kneeTravelLimitDeg / 2 });
    return list;
  });
  const warnings = { reach: 0, drive: 0, limit: 0, pulse: 0 };
  // Solve one leg's cycle once; each leg reads it at its own phase lead.
  let lastAlpha = cal.kneeCenterDeg;
  const solved = samples.map((s) => {
    const ik = inverseKinematics(a.design, s.foot[0], s.foot[1], r.reachMarginMm);
    const pose = poseFromAngles(a.design, ik.theta2, ik.theta3);
    const ok = pose.alpha != null && Number.isFinite(pose.alpha);
    if (ok) lastAlpha = pose.alpha!;
    return { s, theta2: ik.theta2, phi: ik.phi, alpha: ok ? pose.alpha! : lastAlpha, clamped: ik.clamped, driveFail: !ok };
  });
  const lead = phases.map((p) => Math.round(p * n));
  const { min, max, center } = sv.pulseUs;
  const rows: GaitRow[] = samples.map((s, i) => {
    const legs = lead.map((k) => solved[(i + k) % n]);
    for (const l of legs) {
      if (l.clamped) warnings.reach++;
      if (l.driveFail) warnings.drive++;
    }
    const deg: number[] = [];
    const us: number[] = [];
    for (const ch of channels) {
      const l = legs[GAIT_LEGS.indexOf(ch.leg)];
      const joint = ch.joint === 'hip' ? l.theta2 : ch.joint === 'knee' ? l.alpha : 0;
      const cmd = joint - ch.centerDeg;
      if (Math.abs(cmd) > ch.limitDeg + 1e-6) warnings.limit++;
      const raw = center + ch.sign * cmd * cal.usPerDeg;
      if (raw < min - 1e-6 || raw > max + 1e-6) warnings.pulse++;
      deg.push(ch.sign * cmd);
      us.push(Math.round(Math.min(max, Math.max(min, raw))));
    }
    return {
      t: s.t,
      phase: i / n,
      stance: legs.map((l) => l.s.stance),
      legs: legs.map((l) => ({ foot: l.s.foot, theta2: l.theta2, phi: l.phi, alpha: l.alpha })),
      deg,
      us,
    };
  });
  return { mode, dt, cycleS: dt * n, phases: [...phases], channels, rows, usPerDeg: cal.usPerDeg, pulseUs: { min, max, center }, warnings };
}

const r2 = (v: number) => Math.round(v * 100) / 100;

export function gaitTableCsv(t: GaitServoTable): string {
  const head = [
    't_s',
    'phase',
    ...GAIT_LEGS.map((l) => `${l}_stance`),
    ...GAIT_LEGS.flatMap((l) => [`${l}_x_mm`, `${l}_z_mm`, `${l}_theta2_deg`, `${l}_phi_deg`, `${l}_alpha_deg`]),
    ...t.channels.map((c) => `${c.name}_cmd_deg`),
    ...t.channels.map((c) => `${c.name}_us`),
  ];
  const lines = t.rows.map((row) =>
    [
      row.t.toFixed(4),
      row.phase.toFixed(4),
      ...row.stance.map((s) => (s ? 1 : 0)),
      ...row.legs.flatMap((l) => [r2(l.foot[0]), r2(l.foot[1]), r2(l.theta2), r2(l.phi), r2(l.alpha)]),
      ...row.deg.map(r2),
      ...row.us,
    ].join(',')
  );
  return [head.join(','), ...lines].join('\n') + '\n';
}

export function gaitTablesJson(tables: GaitServoTable[], meta: { title: string; servoName: string }): string {
  const t0 = tables[0];
  return JSON.stringify(
    {
      title: meta.title,
      servo: meta.servoName,
      note: 'Servo command = joint angle − horn centre (× −1 for mirrored right-side servos). pulse = centre + command · usPerDeg. Legs LF, RF, LH, RH; leg phase leads as in the gait simulator.',
      usPerDeg: t0?.usPerDeg,
      pulseUs: t0?.pulseUs,
      channels: t0?.channels,
      gaits: tables.map((t) => ({
        mode: t.mode,
        dtS: t.dt,
        cycleS: t.cycleS,
        phases: t.phases,
        warnings: t.warnings,
        rows: t.rows.map((r) => ({
          t: Math.round(r.t * 1e4) / 1e4,
          stance: r.stance,
          legs: r.legs.map((l) => ({ x: r2(l.foot[0]), z: r2(l.foot[1]), theta2: r2(l.theta2), phi: r2(l.phi), alpha: r2(l.alpha) })),
          cmdDeg: r.deg.map(r2),
          us: r.us,
        })),
      })),
    },
    null,
    2
  );
}

const cName = (s: string) => s.toUpperCase().replace(/[^A-Z0-9]+/g, '_');

/** Arduino / C header: pulse (µs) and command (centi-degrees) tables per gait, one row per step. */
export function gaitTablesHeader(tables: GaitServoTable[], meta: { title: string; servoName: string }): string {
  const t0 = tables[0];
  if (!t0) return '';
  const k = t0.channels.length;
  const out: string[] = [
    `// Gait servo tables — ${meta.title} · ${meta.servoName}`,
    '// Generated by Dhorix Prints (Quadruped Leg): inverse kinematics of one gait cycle per mode.',
    `// Channels (${k}): ${t0.channels.map((c) => c.name).join(', ')}`,
    `// Pulse = ${t0.pulseUs.center} µs + command · ${t0.usPerDeg.toFixed(3)} µs/° (clamped to ${t0.pulseUs.min}–${t0.pulseUs.max} µs).`,
    '// Command = joint angle − horn centre; right-side servos are mirrored (× −1) when that option is on.',
    `// Horn centres: ${t0.channels
      .filter((c) => c.leg === 'LF')
      .map((c) => `${c.joint} ${c.centerDeg.toFixed(1)}°`)
      .join(', ')} (see the calibration sheet).`,
    '// Play back: every GAIT_<MODE>_DT_US microseconds write row i to the servos, i = (i + 1) % GAIT_<MODE>_STEPS.',
    '#pragma once',
    '#include <stdint.h>',
    '#if defined(__AVR__)',
    '#include <avr/pgmspace.h>',
    '#endif',
    '#ifndef PROGMEM',
    '#define PROGMEM',
    '#endif',
    '',
    `#define GAIT_SERVOS ${k}`,
    ...t0.channels.map((c, i) => `#define GAIT_CH_${cName(c.name)} ${i}`),
    '',
  ];
  for (const t of tables) {
    const m = cName(t.mode);
    const n = t.rows.length;
    const w = t.warnings;
    out.push(
      `// ${t.mode}: ${n} steps, ${(t.cycleS * 1000).toFixed(0)} ms per cycle, leg phases LF ${t.phases[0]} RF ${t.phases[1]} LH ${t.phases[2]} RH ${t.phases[3]}.`
    );
    if (w.reach || w.drive || w.limit || w.pulse)
      out.push(`// WARNING: out of reach ${w.reach}, knee drive cannot reach ${w.drive}, past servo limit ${w.limit}, pulse clamped ${w.pulse} (leg-samples).`);
    out.push(`#define GAIT_${m}_STEPS ${n}`, `#define GAIT_${m}_DT_US ${Math.round(t.dt * 1e6)}UL`);
    out.push(`static const uint16_t GAIT_${m}_US[GAIT_${m}_STEPS][GAIT_SERVOS] PROGMEM = {`);
    for (const r of t.rows) out.push(`  {${r.us.join(', ')}},`);
    out.push('};');
    out.push(`static const int16_t GAIT_${m}_CDEG[GAIT_${m}_STEPS][GAIT_SERVOS] PROGMEM = {`);
    for (const r of t.rows) out.push(`  {${r.deg.map((d) => Math.round(d * 100)).join(', ')}},`);
    out.push('};', '');
  }
  return out.join('\n');
}
