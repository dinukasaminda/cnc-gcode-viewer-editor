/**
 * Robot leg calculations vs docs/robot-leg-calculations.md. Run: node scripts/test-robot-leg.ts
 */
import assert from 'node:assert/strict';
import {
  DEFAULT_LEG,
  DEFAULT_REQUIREMENTS,
  SERVOS,
  analyzeLeg,
  beltGeometry,
  compareDrives,
  compareOptions,
  forwardKinematics,
  inverseKinematics,
  poseFromAngles,
  servoTorques,
  sweepWorkspace,
  theta3FromServos,
} from '../src/core/robotLeg/model.ts';
import { optimizeLeg, DEFAULT_RANGES } from '../src/core/robotLeg/optimize.ts';
import { buildLegSheets } from '../src/core/robotLeg/sheets.ts';
import { sheetToPdf, sheetToSvg } from '../src/core/drawing/sheet.ts';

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
const near = (actual: number | null, expected: number, tol: number, label = '') =>
  assert.ok(actual != null && Math.abs(actual - expected) <= tol, `${label} expected ${expected}, got ${actual}`);

const leg = DEFAULT_LEG;
const req = DEFAULT_REQUIREMENTS;
const servo = SERVOS.find((s) => s.id === 'ds3225')!;

test('§5 posture table: forward kinematics', () => {
  const rows: [number, number, number, number][] = [
    // θ2, θ3, X, Z(height)
    [0, 0, 0, 230],
    [-18, 16.5, 0.2, 219.6],
    [-27, 25, -0.8, 206.8],
    [-35, -5, 73.6, 209.7],
    [-35, 70, -49.7, 131.2],
  ];
  for (const [t2, t3, x, h] of rows) {
    const [fx, fz] = forwardKinematics(leg, t2, t3);
    near(fx, x, 0.35, `X @${t2},${t3}`);
    near(-fz, h, 0.15, `Z @${t2},${t3}`);
  }
});

test('§5 push-off row: spec X is inconsistent with its own FK (Z matches)', () => {
  const [fx, fz] = forwardKinematics(leg, 15, 50);
  near(-fz, 183.4, 0.1, 'Z');
  near(fx, -120.4, 0.1, 'X'); // spec table lists −63.5 mm
});

test('§6.2 inverse kinematics round-trips forward kinematics', () => {
  for (const [x, z] of [[0, -206.8], [73.6, -209.7], [-49.7, -131.2], [30, -180]]) {
    const ik = inverseKinematics(leg, x, z, 0);
    const [fx, fz] = forwardKinematics(leg, ik.theta2, ik.theta3);
    near(fx, x, 1e-6, 'x');
    near(fz, z, 1e-6, 'z');
  }
});

test('§3.3 parallelogram transmission angle μ = 135° − φ', () => {
  for (const phi of [0, 15, 45, 52, 105]) {
    const p = poseFromAngles(leg, -10, -10 + phi);
    near(p.mu, 135 - phi, 1e-6, `μ @φ=${phi}`);
  }
});

test('§3.1 parallelogram: knee servo angle tracks θ3 one-to-one', () => {
  const a = poseFromAngles(leg, -20, 10).alpha!;
  const b = poseFromAngles(leg, 25, 60).alpha!;
  near(b - a, 50, 1e-6, 'Δα');
  near(theta3FromServos(leg, 25, b, 55), 60, 1e-6, 'forward solve');
});

test('§4.3 servo spans: hip 70°, knee 160° (θ3 −20…+140)', () => {
  const s = sweepWorkspace(leg, req);
  near(s.alphaMax - s.alphaMin, 160, 1e-6, 'knee span');
  near(s.theta3Min, -20, 1e-6, 'θ3 min');
  near(s.theta3Max, 140, 1e-6, 'θ3 max');
  near(s.muMin, 30, 1e-6, 'μ min');
  near(s.muMax, 120, 1e-6, 'μ max');
  assert.equal(s.failures, 0);
});

test('§7 torques at nominal walk (doc method): knee 5.62, hip static', () => {
  const pose = poseFromAngles(leg, -27, 25);
  const t = servoTorques(leg, req, pose);
  near(t.knee, 5.62, 0.02, 'knee static kg·cm');
  // §7.2 hip uses |X| at push-off X = 63.5 mm: 1.10 × 6.35 = 6.99
  const push = poseFromAngles(leg, ...(Object.values(inverseKinematics(leg, -63.5, -183.4, 0)).slice(0, 2) as [number, number]));
  near(servoTorques(leg, req, push).hip, 6.99, 0.02, 'hip static kg·cm');
});

test('exact linkage sizing: parallelogram knee servo torque equals the shin load torque', () => {
  const pose = poseFromAngles(leg, -27, 25);
  const exact = servoTorques(leg, { ...req, sizing: 'linkage' }, pose);
  near(exact.knee, (1.1 * 120 * Math.sin((25 * Math.PI) / 180)) / 10, 0.01, 'knee');
  near(exact.hip, (1.1 * 110 * Math.abs(Math.sin((-27 * Math.PI) / 180))) / 10, 0.01, 'hip');
});

test('baseline analysis passes with a DS3225 and reports calibration', () => {
  const a = analyzeLeg(leg, req, servo);
  const failed = a.checks.filter((c) => c.level === 'fail').map((c) => `${c.label}: ${c.value}`);
  assert.deepEqual(failed, []);
  near(a.calibration.kneeCenterDeg - (a.sweep.alphaMin + a.sweep.alphaMax) / 2, 0, 1e-9);
  near(a.calibration.usPerDeg, 2000 / 180, 1e-9, 'µs/°');
});

test('servo library: TD-8130MG carries the baseline, MG996R does not', () => {
  const td = SERVOS.find((s) => s.id === 'td-8130mg')!;
  near(td.stallKgCm, 32, 1e-9, 'TD-8130MG @8.4 V');
  // Torque is ample, but at 0.22 s/60° it is too slow for a 0.4 s swing.
  const tdA = analyzeLeg(leg, req, td);
  assert.ok(tdA.checks.filter((c) => c.level === 'fail').every((c) => c.id === 'speed'), 'TD-8130MG only fails on speed');
  assert.ok(analyzeLeg(leg, { ...req, swingTimeS: 0.6 }, td).passed, 'TD-8130MG passes with a 0.6 s swing');
  const mg = analyzeLeg(leg, req, SERVOS.find((s) => s.id === 'mg996r-metal')!);
  assert.ok(!mg.passed && mg.checks.some((c) => c.id === 'kneeTorque' && c.level === 'fail'), 'MG996R knee torque fails');
});

test('general linkage: offset knee servo still assembles and is solved consistently', () => {
  const d = { ...leg, parallelogram: false, kneeServoXMm: -15, kneeServoZMm: 10, couplerMm: 112, leverMm: 24 };
  const p = poseFromAngles(d, -27, 25);
  assert.ok(p.alpha != null && p.crankTip != null);
  near(Math.hypot(p.crankTip[0] - p.leverTip[0], p.crankTip[1] - p.leverTip[1]), 112, 1e-6, 'coupler length');
  near(theta3FromServos(d, -27, p.alpha, 24), 25, 1e-6, 'round trip');
});

test('optimizer: stays feasible, deterministic, and does not worsen the score', () => {
  const run = () =>
    optimizeLeg({ design: leg, requirements: req, servo, ranges: DEFAULT_RANGES, objective: 'torque', seed: 7, budget: 600, roundMm: 0.5 });
  const a = run();
  const b = run();
  assert.ok(a.best.passed, 'optimized design passes');
  assert.deepEqual(a.best.design, b.best.design);
  assert.ok(Math.max(a.best.hipRequiredKgCm, a.best.kneeRequiredKgCm) <= Math.max(a.start.hipRequiredKgCm, a.start.kneeRequiredKgCm) + 1e-9);
});

test('belt drive 1:1 on the hip axis behaves like the parallelogram (α tracks θ3)', () => {
  const d = { ...leg, kneeDrive: 'belt' as const };
  const p = poseFromAngles(d, -27, 25);
  near(p.alpha, 25, 1e-9, 'α = θ3');
  near(theta3FromServos(d, -27, 25, 0), 25, 1e-9, 'forward solve');
  const s = sweepWorkspace(d, req);
  near(s.alphaMax - s.alphaMin, 160, 1e-6, 'knee span');
  // Spec §7 knee torque without the 1/sin μ penalty, divided by belt efficiency.
  near(servoTorques(d, req, p).knee, (1.1 * 120 * Math.sin((25 * Math.PI) / 180)) / 10 / 0.95, 1e-6, 'knee kg·cm');
  const exact = servoTorques(d, { ...req, sizing: 'linkage' }, p);
  near(exact.knee, (1.1 * 120 * Math.sin((25 * Math.PI) / 180)) / 10 / 0.95, 0.01, 'virtual work agrees');
});

test('belt reduction trades torque for servo travel; loop length is the open-belt formula', () => {
  const d1 = { ...leg, kneeDrive: 'belt' as const };
  const d2 = { ...d1, servoPulleyTeeth: 20, kneePulleyTeeth: 40 };
  const p1 = poseFromAngles(d1, -27, 25);
  const p2 = poseFromAngles(d2, -27, 25);
  near(servoTorques(d2, req, p2).knee! * 2, servoTorques(d1, req, p1).knee!, 1e-9, 'half the knee torque');
  near(p2.alpha, -27 + 2 * 52, 1e-9, 'α = θ2 + i·φ');
  const g = beltGeometry({ ...d1, servoPulleyTeeth: 20, kneePulleyTeeth: 20 });
  near(g.lengthMm, 2 * 110 + Math.PI * ((20 * 2) / Math.PI), 1e-9, 'equal pulleys: 2C + πD');
  assert.equal(g.teeth, Math.round(g.lengthMm / 2));
});

test('direct drive: α = φ, knee travel = bend range, servo mass raises leg inertia', () => {
  const d = { ...leg, kneeDrive: 'direct' as const };
  const p = poseFromAngles(d, -27, 25);
  near(p.alpha, 52, 1e-9, 'α = φ');
  near(theta3FromServos(d, -27, 52, 0), 25, 1e-9, 'forward solve');
  const a = analyzeLeg(d, req, servo);
  near(a.kneeSpanDeg, req.kneeBendMaxDeg - req.kneeBendMinDeg, 1e-6, 'travel');
  const walk = a.postures.find((q) => q.id === 'walk')!;
  near(walk.kneeKgCm!, (1.1 * 120 * Math.sin((walk.pose.theta3 * Math.PI) / 180)) / 10, 1e-6, 'knee kg·cm (no 1/sin μ)');
  const [lk, bt, dr] = compareDrives(leg, req, servo).map((c) => c.analysis);
  assert.ok(dr.inertia.hipKgCm2 > 1.3 * lk.inertia.hipKgCm2, `direct ${dr.inertia.hipKgCm2} vs linkage ${lk.inertia.hipKgCm2}`);
  assert.ok(dr.hipSwingKgCm > lk.hipSwingKgCm && bt.inertia.hipKgCm2 < dr.inertia.hipKgCm2);
  // Servo centroid sits (40/2 − 10) = 10 mm up the thigh from the knee: 60 g · 100² mm² = 6 kg·cm².
  near(dr.inertia.parts.find((q) => q.label === 'Knee servo')!.kgCm2, 6, 1e-9, 'servo inertia');
});

test('drawing sheets render to SVG and a valid vector PDF', () => {
  const sheets = buildLegSheets(analyzeLeg(leg, req, servo), { paper: 'A3', title: 'Test leg' });
  assert.equal(sheets.length, 3);
  const svg = sheetToSvg(sheets[0]);
  assert.ok(svg.startsWith('<svg') && svg.includes('L1'));
  const pdf = new TextDecoder('latin1').decode(sheetToPdf(sheets));
  assert.ok(pdf.startsWith('%PDF-1.4'));
  assert.ok(pdf.includes('/Count 3'));
  assert.ok(pdf.trimEnd().endsWith('%%EOF'));
  const xref = Number(/startxref\n(\d+)/.exec(pdf)![1]);
  assert.equal(pdf.slice(xref, xref + 4), 'xref');
  const beltSvg = buildLegSheets(analyzeLeg({ ...leg, kneeDrive: 'belt' }, req, servo), { paper: 'A4', title: 'Belt' }).map((x) => sheetToSvg(x)).join('');
  assert.ok(beltSvg.includes('BELT') && beltSvg.includes('KNEE ACTUATION OPTIONS') && beltSvg.includes('DECISION CRITERIA'));
  const directSvg = sheetToSvg(buildLegSheets(analyzeLeg({ ...leg, kneeDrive: 'direct' }, req, servo), { paper: 'A3', title: 'Direct' })[0]);
  assert.ok(directSvg.includes('KNEE SERVO (on thigh)'));
});

console.log(`\n${passed} robot leg tests passed`);

test('Q1 options A–D: mechanism names, mobility and transmission ratios', () => {
  const opts = compareOptions(leg, req, servo);
  assert.deepEqual(opts.map((o) => o.option), ['A', 'B', 'C', 'D']);
  const by = Object.fromEntries(opts.map((o) => [o.option, o]));
  assert.ok(by.C.current, 'baseline parallelogram is option C');
  assert.equal(by.A.mechanism.mobility, 2);
  assert.equal(by.C.mechanism.mobility, 2);
  // Direct: k_a = 1, k_h = 0. Parallelogram / belt 1:1: k_a = 1, k_h = −1.
  near(by.A.analysis.sweep.kaMin, 1, 1e-6, 'A k_a');
  near(by.A.analysis.sweep.khMax, 0, 1e-6, 'A k_h');
  near(by.C.analysis.sweep.khMin, -1, 1e-6, 'C k_h');
  near(by.D.analysis.sweep.kaMax, 1, 1e-6, 'D k_a');
  // Offset five-bar: k_a, k_h vary with pose, and the synthesized variant assembles.
  assert.ok(by.B.analysis.sweep.kaMax - by.B.analysis.sweep.kaMin > 0.3, 'B k_a varies');
  assert.equal(by.B.analysis.sweep.failures, 0);
  // Belt 2:1 halves k_a; cable uses drum radii.
  const belt2 = analyzeLeg({ ...leg, kneeDrive: 'belt', kneePulleyTeeth: 40 }, req, servo);
  near(belt2.sweep.kaMax, 0.5, 1e-6, 'belt k_a');
  const cable = analyzeLeg({ ...leg, kneeDrive: 'belt', beltKind: 'cable', servoDrumRadiusMm: 8, kneeDrumRadiusMm: 12 }, req, servo);
  near(cable.sweep.kaMax, 8 / 12, 1e-6, 'cable k_a');
  assert.match(cable.mechanism.name, /Cable/);
});

test('Q1 coupling: linkage sizing maps joint torques through k_a, k_h', () => {
  const pose = poseFromAngles(leg, -27, 25);
  const t = servoTorques(leg, { ...req, sizing: 'linkage' }, pose);
  near(t.ka!, 1, 1e-6, 'k_a');
  near(t.kh!, -1, 1e-6, 'k_h');
  // τ_m,h = τ_h + k_h τ_k for the parallelogram
  near(t.hip!, Math.abs(t.hipJoint - t.kneeJoint), 1e-9, 'hip actuator');
  near(t.knee!, Math.abs(t.kneeJoint), 1e-9, 'knee actuator');
});

test('Q1 §4.3 / §8: gravity, speed, structure and runtime', () => {
  const a = analyzeLeg(leg, req, servo);
  // Hanging leg: knee gravity torque uses only the shin + foot.
  const p = a.postures.find((x) => x.id === 'swing')!.pose;
  const kneeG = (25 * ((p.knee[0] + p.foot[0]) / 2 - p.knee[0]) + 8 * (p.foot[0] - p.knee[0])) * 1e-4;
  near(Math.abs(a.gravity.kneeJointKgCm), Math.abs(kneeG), 1e-9, 'knee gravity');
  // Halving the swing time doubles the peak speed.
  const fast = analyzeLeg(leg, { ...req, swingTimeS: req.swingTimeS / 2 }, servo);
  near(fast.speed.hipDegS, a.speed.hipDegS * 2, 1e-6, 'speed scales 1/T');
  // σ = 6M / (w h²)
  near(a.structure.thighStressMPa, (6 * a.structure.thighMomentNmm) / (8 * 14 * 14), 1e-9, 'σ thigh');
  near(a.power.runtimeMin, ((7.4 * 2.2 * 0.8) / 25) * 60, 1e-9, 'runtime');
  // 2-DOF legs drop the roll check.
  const dof2 = analyzeLeg(leg, { ...req, legDof: 2 }, servo);
  assert.ok(!dof2.checks.some((c) => c.id === 'rollTorque'));
  assert.equal(dof2.rollRequiredKgCm, 0);
});
