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
  kneeTransfer,
  plateAngleDeg,
  theta3FromServos,
  migrateRequirements,
} from '../src/core/robotLeg/model.ts';
import { optimizeLeg, DEFAULT_RANGES } from '../src/core/robotLeg/optimize.ts';
import { buildLegSheets } from '../src/core/robotLeg/sheets.ts';
import { sheetToPdf, sheetToSvg } from '../src/core/drawing/sheet.ts';
import {
  DEFAULT_ENVIRONMENT,
  DEFAULT_OBJECTIVES,
  OBJECTIVES,
  PRIORITIES,
  SIM_INPUTS,
  buildSimRequest,
  inputValue,
  combineRounds,
  nextRoundVariables,
  patchesFor,
  romFailures,
  type SimAssessment,
  type SimResult,
} from '../src/core/robotLeg/legSim.ts';
import { buildSimSheet } from '../src/core/robotLeg/simSheet.ts';
import { INPUT_TAGS, shownTag } from '../src/core/robotLeg/inputTags.ts';
import { fusionParameters } from '../src/core/robotLeg/fusion.ts';
import { buildLeg3D } from '../src/core/robotLeg/leg3d.ts';
import { gaitServoTable, gaitTableCsv, gaitTablesHeader, gaitTablesJson } from '../src/core/robotLeg/gaitExport.ts';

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
// Spec baseline (§4.3): hip ±35°, no servo-range window. The app defaults are ±60° servos (tested below).
const req = { ...DEFAULT_REQUIREMENTS, hipMinDeg: -35, hipMaxDeg: 35, hipServoRangeDeg: 360, kneeServoRangeDeg: 360, rollServoRangeDeg: 360 };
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
  const byDrive = Object.fromEntries(compareDrives(leg, req, servo).map((c) => [c.drive, c.analysis]));
  const [lk, bt, dr] = [byDrive.linkage, byDrive.belt, byDrive.direct];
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


test('leg assembly sheet numbers every drawn input and lists it in the INPUT KEY', () => {
  const designs = {
    pushrod: { ...leg, parallelogram: false },
    parallelogram: { ...leg, parallelogram: true },
    belt: { ...leg, kneeDrive: 'belt' as const },
    direct: { ...leg, kneeDrive: 'direct' as const },
    bars: { ...leg, kneeServoSide: 'inboard' as const, kneeLinkKind: 'bars' as const },
    gears: { ...leg, kneeServoSide: 'inboard' as const, kneeLinkKind: 'gears' as const },
    bellcrank: { ...leg, kneeDrive: 'bellcrank' as const },
    plate: { ...leg, kneeServoSide: 'inboard' as const, kneeLinkKind: 'plate' as const },
    bellPlate: { ...leg, kneeDrive: 'bellcrank' as const, kneeServoSide: 'inboard' as const, kneeLinkKind: 'plate' as const },
    bellTriangle: { ...leg, kneeDrive: 'bellcrank' as const, kneeLeverShape: 'triangle' as const, bellOutMm: 28 },
    triangle: { ...leg, kneeLeverShape: 'triangle' as const },
  };
  for (const [name, design] of Object.entries(designs)) {
    for (const legDof of [2, 3] as const) {
      const a = analyzeLeg(design, { ...req, legDof }, servo);
      const sheet = buildLegSheets(a, { paper: 'A3', title: name })[0];
      const balloons = sheet.prims.filter((p) => p.kind === 'circle' && p.fill === '#ffffff' && Math.abs(p.r - 2.3) < 1e-9);
      const numbers = balloons.map((c) => {
        if (c.kind !== 'circle') throw new Error();
        const t = sheet.prims.find((p) => p.kind === 'text' && Math.hypot(p.at[0] - c.c[0], p.at[1] - c.c[1] - 0.85) < 1e-6);
        assert.ok(t && t.kind === 'text', `${name}: balloon without a number`);
        return Number(t.text);
      });
      const expected = INPUT_TAGS.filter((t) => t.applies(a)).map((t) => t.n);
      assert.deepEqual([...new Set(numbers)].sort((x, y) => x - y), expected, `${name} ${legDof}-DOF balloons`);
      for (const c of balloons) {
        if (c.kind !== 'circle') continue;
        assert.ok(c.c[0] > 12 && c.c[0] < 408 && c.c[1] > 12 && c.c[1] < 285, `${name}: balloon off the drawing area at ${c.c}`);
      }
      const text = sheet.prims.flatMap((p) => (p.kind === 'text' ? [p.text] : []));
      assert.ok(text.some((x) => x.startsWith('INPUT KEY')), `${name}: no key table`);
      for (const n of expected) {
        const t = INPUT_TAGS[n - 1];
        assert.ok(text.includes(t.label) && text.includes(t.value(a)), `${name}: key row ${n} ${t.label}`);
        for (const f of t.fields) assert.equal(shownTag(a, f), n);
      }
    }
  }
  // Fields with no balloon on the sheet get no number in the left panel.
  assert.equal(shownTag(analyzeLeg(leg, req, servo), 'massKg'), undefined);
  assert.equal(shownTag(analyzeLeg(leg, { ...req, legDof: 2 }, servo), 'hipRollOffsetMm'), undefined);
});

test('bell crank drive: two loops, 1:1 by default, arms set the ratio; triangle shin lever', () => {
  const bc = { ...leg, kneeDrive: 'bellcrank' as const };
  const a = analyzeLeg(bc, req, servo);
  assert.ok(a.passed, a.checks.filter((c) => c.level === 'fail').map((c) => `${c.id} ${c.value}`).join('; '));
  assert.equal(a.mechanism.mobility, 2);
  assert.equal(a.mechanism.links, 7);
  assert.ok(a.mechanism.name.startsWith('Bell-crank six-bar'));
  // Default: two parallelograms → k_a = 1, k_h = −1 at every posture (like option C).
  for (const p of a.postures) {
    near(p.ka!, 1, 1e-6, `${p.id} k_a`);
    near(p.kh!, -1, 1e-6, `${p.id} k_h`);
    const back = theta3FromServos(bc, p.pose.theta2, p.pose.alpha!, p.pose.theta3 - 3);
    near(back!, p.pose.theta3, 1e-6, `${p.id} round trip`);
    assert.ok(p.pose.mu === p.pose.bell!.muIn || p.pose.mu === p.pose.bell!.muShin, 'μ is the worse of the two loops');
  }
  // Same knee torque as the parallelogram pushrod, divided by one more linkage η.
  const c = analyzeLeg(leg, { ...req, sizing: 'linkage' }, servo);
  const b2 = analyzeLeg(bc, { ...req, sizing: 'linkage' }, servo);
  near(b2.kneeStaticKgCm, c.kneeStaticKgCm / req.etaLinkage, 1e-6, 'bell crank η_linkage²');
  // A longer output arm raises k_a (more knee per servo degree, more servo torque).
  const fast = analyzeLeg({ ...bc, bellOutMm: 32 }, { ...req, sizing: 'linkage' }, servo);
  const walk = (x: typeof a) => x.postures.find((p) => p.id === 'walk')!;
  assert.ok(walk(fast).ka! > 1.15, `k_a ${walk(fast).ka}`);
  assert.ok(fast.kneeStaticKgCm > b2.kneeStaticKgCm);
  // Rods that cannot reach fail assembly; a pivot off the thigh fails the bell crank check.
  assert.ok(!analyzeLeg({ ...bc, bellRod1Mm: 10 }, req, servo).passed);
  assert.equal(analyzeLeg({ ...bc, bellPivotMm: 150 }, req, servo).checks.find((x) => x.id === 'bellCrank')!.level, 'fail');
  // Inertia counts both rods and the bell crank.
  assert.ok(a.inertia.parts.some((p) => p.label === 'Bell crank') && a.inertia.driveMassG > c.inertia.driveMassG);
  // Fusion and 3D.
  const names = fusionParameters(a).map((p) => p.name);
  for (const n of ['bell_pivot', 'bell_in', 'bell_out', 'bell_angle', 'b1', 'b2']) assert.ok(names.includes(n), n);
  const parts = buildLeg3D(a, 0, 45);
  assert.ok(parts.some((p) => p.label === 'Bell crank, rods & rocker'));
  // Triangle shin lever: same kinematics, its own plate on the sheet, 3D and Fusion.
  const tri = analyzeLeg({ ...leg, kneeLeverShape: 'triangle' }, req, servo);
  near(tri.kneeStaticKgCm, analyzeLeg(leg, req, servo).kneeStaticKgCm, 1e-9, 'same torque');
  assert.ok(fusionParameters(tri).some((p) => p.name === 'knee_plate_web'));
  assert.ok(sheetToSvg(buildLegSheets(tri, { paper: 'A3', title: 't' })[0]).includes('SHIN LEVER PLATE'));
  assert.ok(sheetToSvg(buildLegSheets(a, { paper: 'A3', title: 't' })[0]).includes('BELL CRANK'));
  // The in-app optimizer and the gait simulator can tune the bell crank.
  const r0 = optimizeLeg({ design: { ...bc, bellOutMm: 30, bellRod2Mm: 50 }, requirements: req, servo, ranges: DEFAULT_RANGES, objective: 'torque', seed: 3, budget: 120, roundMm: 0.5 });
  assert.ok(r0.variables.includes('bellOutMm') && r0.variables.includes('bellRod2Mm'));
  assert.ok(r0.best.kneeStaticKgCm <= r0.start.kneeStaticKgCm + 1e-9 || !r0.start.passed);
  assert.ok(SIM_INPUTS.some((i) => i.id === 'bellAngleDeg' && i.applies(bc) && !i.applies(leg)));
});

test('inboard knee servo: triangle plate on the hip axis driven by one link', () => {
  const inb = { ...leg, kneeServoSide: 'inboard' as const };
  const plate = analyzeLeg({ ...inb, kneeLinkKind: 'plate' }, req, servo);
  const oneBar = analyzeLeg({ ...inb, kneeLinkKind: 'bars', kneeBarCount: 1 }, req, servo);
  const twoBars = analyzeLeg({ ...inb, kneeLinkKind: 'bars', kneeBarCount: 2 }, req, servo);
  assert.equal(plate.transfer!.kind, 'plate');
  assert.equal(plate.transfer!.bars, 1);
  assert.ok(plate.mechanism.name.endsWith('triangle plate') && plate.mechanism.mapping.includes('one link'));
  // Same 1:1 kinematics and link geometry as one parallel bar; the single link carries twice a bar's force.
  near(plate.kneeRequiredKgCm, oneBar.kneeRequiredKgCm, 1e-9, 'same knee torque');
  near(plate.barPsiMinDeg, oneBar.barPsiMinDeg, 1e-9, 'same ψ');
  near(plate.barForceN, 2 * twoBars.barForceN, 1e-9, 'one link carries it all');
  // The plate angle is the hub phase: link square to the line of centres at mid travel.
  near(plateAngleDeg(plate.transfer!), Math.abs(((plate.transfer!.phaseDeg + 540) % 360) - 180), 1e-9, 'plate angle');
  assert.ok(plate.checks.some((c) => c.id === 'kneeBars' && c.label.includes('triangle plate')));
  // Bigger pins pass the link pin bearing.
  const pinned = (pin: number, t: number) =>
    analyzeLeg({ ...inb, kneeLinkKind: 'plate', pinDiameterMm: pin, pinContactMm: t }, DEFAULT_REQUIREMENTS, servo).checks.find((c) => c.id === 'kneeBars')!.level;
  assert.equal(pinned(3, 6), 'fail');
  assert.equal(pinned(4, 8), 'ok');
  // Belt drive has no pushrod pin for a plate: it falls back to bars.
  assert.equal(kneeTransfer({ ...inb, kneeDrive: 'belt', kneeLinkKind: 'plate' })!.kind, 'bars');
  // Sheet, 3D and Fusion.
  assert.ok(sheetToSvg(buildLegSheets(plate, { paper: 'A3', title: 't' })[0]).includes('TRIANGLE PLATE'));
  assert.ok(buildLeg3D(plate, plate.postures[1].pose.theta2, plate.postures[1].pose.theta3).some((p) => p.label === 'Knee hub & triangle plate'));
  assert.ok(fusionParameters(plate).some((p) => p.name === 'knee_plate_angle'));
});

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

test('inboard knee servo: concentric hub driven by bars (default) or 1:1 gears', () => {
  const inb = { ...leg, kneeServoSide: 'inboard' as const };
  const t = kneeTransfer(inb)!;
  assert.ok(t, 'transfer exists for the parallelogram linkage');
  assert.equal(t.kind, 'bars');
  assert.equal(t.bars, 2);
  near(t.centreMm, 44, 1e-9, 'bar length = centre distance');
  near(t.servoAt[0], -44, 1e-9, 'servo X at 180°');
  assert.equal(kneeTransfer(leg), null, 'outboard has no transfer');
  const out = analyzeLeg(leg, req, servo);
  const a = analyzeLeg(inb, req, servo);
  assert.ok(a.kneeServoGapMm > 2, `clears the hip servo behind it (${a.kneeServoGapMm})`);
  assert.ok(a.mechanism.mapping.includes('same direction'));
  // Opposed bars on a double lever (app defaults, servos ±60°): both share |sin ψ|, centred on the travel so ψ min = 90 − travel/2.
  const r60 = DEFAULT_REQUIREMENTS;
  const b2 = analyzeLeg(inb, r60, servo);
  near(b2.barPsiMinDeg, 90 - (b2.sweep.alphaMax - b2.sweep.alphaMin) / 2, 0.5, 'ψ min = 90 − span/2');
  assert.ok(b2.barPsiMinDeg >= r60.muMinDeg, `ψ ${b2.barPsiMinDeg}`);
  // No bar may pass the hip axis: bar edge stays outside the hub boss over the whole travel.
  assert.ok(b2.barClearMm > 1, `bars clear the hub (${b2.barClearMm})`);
  assert.ok(b2.checks.some((c) => c.id === 'kneeBarClear' && c.level === 'ok'));
  const tt = b2.transfer!;
  for (let i = 0; i <= 40; i++) {
    const alpha = b2.sweep.alphaMin + ((b2.sweep.alphaMax - b2.sweep.alphaMin) * i) / 40;
    const th = ((alpha + tt.phaseDeg) * Math.PI) / 180;
    const u = [-Math.sin(th) * tt.armMm, -Math.cos(th) * tt.armMm];
    for (const sgn of [1, -1]) {
      // Distance from the hip axis (origin) to the bar line through hub tip → servo tip.
      const p0 = [sgn * u[0], sgn * u[1]];
      const dir = [tt.servoAt[0] / tt.centreMm, tt.servoAt[1] / tt.centreMm];
      const dist = Math.abs(p0[0] * dir[1] - p0[1] * dir[0]);
      assert.ok(dist > 8, `bar ${sgn} passes ${dist.toFixed(1)} mm from the hip axis at α ${alpha.toFixed(0)}`);
    }
  }
  // One bar carries twice the force of each of two; short levers hit the hub.
  const one = analyzeLeg({ ...inb, kneeBarCount: 1 }, r60, servo);
  near(one.barForceN, 2 * b2.barForceN, 1e-6, 'two bars share the load');
  const short = analyzeLeg({ ...inb, kneeBarArmMm: 12 }, r60, servo);
  assert.ok(short.barClearMm < 0 && short.checks.some((c) => c.id === 'kneeBarClear' && c.level === 'fail'));
  // Bar force = servo torque / (arm · lever factor); pin bearing p = F / (d·t).
  near(a.barPinMPa, a.barForceN / (leg.pinDiameterMm * leg.pinContactMm), 1e-9, 'bar pin bearing');
  near(a.kneeRequiredKgCm, out.kneeRequiredKgCm / req.etaLinkage, 1e-6, 'bars use η_linkage');
  // Gears: teeth from the module, reversed, η_gear and Lewis SF.
  const g = analyzeLeg({ ...inb, kneeLinkKind: 'gears' }, req, servo);
  assert.equal(g.transfer!.teeth, 22);
  near(g.transfer!.centreMm, 44, 1e-9, 'centre distance m·z');
  near(g.kneeRequiredKgCm, out.kneeRequiredKgCm / req.etaGear, 1e-6, 'knee torque divided by η_gear');
  near(g.gearSF, req.allowableStressMPa / g.gearStressMPa, 1e-9, 'Lewis SF');
  assert.ok(g.mechanism.mapping.includes('reversed'));
  // Straight above the hip the knee servo body hits the hip servo.
  const hit = analyzeLeg({ ...inb, kneeOrbitDeg: 90 }, req, servo);
  assert.ok(hit.kneeServoGapMm < 0 && hit.checks.some((c) => c.id === 'kneeMount' && c.level === 'fail'));
  // Direct drive keeps the servo at the knee.
  assert.equal(kneeTransfer({ ...inb, kneeDrive: 'direct' }), null);
  assert.ok(buildLegSheets(a, { paper: 'A3', title: 't', date: '2026-12-08' }).every((sh) => sheetToSvg(sh).includes('<svg')));
});

test('defaults: both servos ±60°; knee servo window limits the reachable joint space', () => {
  const r0 = DEFAULT_REQUIREMENTS;
  assert.equal(r0.hipMinDeg, -60);
  assert.equal(r0.hipMaxDeg, 60);
  assert.equal(r0.hipServoRangeDeg, 120);
  assert.equal(r0.kneeServoRangeDeg, 120);
  assert.equal(r0.rollServoRangeDeg, 120);
  const a = analyzeLeg(leg, r0, servo);
  assert.ok(a.passed, 'default design passes');
  assert.equal(a.hipSpanDeg, 120);
  assert.ok(a.kneeSpanDeg <= 120 + 1e-6, `knee servo travel ${a.kneeSpanDeg}`);
  const [w0, w1] = a.sweep.alphaWindow!;
  near(w1 - w0, 120, 1e-9, 'window width');
  assert.ok(a.sweep.alphaMin >= w0 - 1e-6 && a.sweep.alphaMax <= w1 + 1e-6);
  assert.ok(a.sweep.clipped > 0, 'C: hip ±60 + bend span exceed the knee window');
  for (const p of a.postures) assert.ok(p.pose.alpha! >= w0 - 1e-6 && p.pose.alpha! <= w1 + 1e-6, `${p.id} inside the window`);
  // Direct drive: α = φ, the bend range fits ±60° without clipping.
  const dd = analyzeLeg({ ...leg, kneeDrive: 'direct' }, r0, servo);
  assert.equal(dd.sweep.clipped, 0);
  // A ±45° hip servo fails the 120° hip span; the knee servo is set on its own.
  const small = analyzeLeg(leg, { ...r0, hipServoRangeDeg: 90 }, servo);
  assert.ok(small.checks.some((c) => c.id === 'hipSpan' && c.level === 'fail'));
  assert.equal(small.kneeTravelLimitDeg, 120);
  assert.ok(!small.checks.some((c) => c.id === 'kneeSpan' && c.level === 'fail'));
});

test('per-servo rotation limits: hip, knee and roll windows; old single range migrates', () => {
  const r0 = DEFAULT_REQUIREMENTS;
  const k = analyzeLeg(leg, { ...r0, kneeServoRangeDeg: 90 }, servo);
  assert.equal(k.hipTravelLimitDeg, 120);
  assert.equal(k.kneeTravelLimitDeg, 90);
  const [w0, w1] = k.sweep.alphaWindow!;
  near(w1 - w0, 90, 1e-9, 'knee window follows the knee servo limit');
  const kw = k.servoWindows.knee!;
  near(kw.limitDeg, 90, 1e-9);
  near(kw.centerDeg, (w0 + w1) / 2, 1e-9, 'knee window centre');
  assert.ok(kw.maxDeg >= kw.minDeg);
  const hw = k.servoWindows.hip;
  assert.deepEqual([hw.centerDeg, hw.limitDeg, hw.minDeg, hw.maxDeg], [0, 120, -60, 60]);
  assert.equal(k.servoWindows.roll, null, '2-DOF has no roll servo');
  assert.ok(!k.checks.some((c) => c.id === 'rollSpan'));
  // 3-DOF: roll −20…+20 needs 40° of the roll servo.
  const r3 = { ...r0, legDof: 3 as const };
  assert.ok(analyzeLeg(leg, r3, servo).checks.some((c) => c.id === 'rollSpan' && c.level !== 'fail'));
  const tight = analyzeLeg(leg, { ...r3, rollServoRangeDeg: 30 }, servo);
  assert.equal(tight.rollSpanDeg, 40);
  assert.ok(tight.checks.some((c) => c.id === 'rollSpan' && c.level === 'fail'));
  assert.deepEqual(tight.servoWindows.roll, { centerDeg: 0, limitDeg: 30, minDeg: -20, maxDeg: 20 });
  // Saved before per-servo limits: one range for all three; explicit values win.
  assert.deepEqual(migrateRequirements({ servoRangeDeg: 90 } as Parameters<typeof migrateRequirements>[0]), {
    hipServoRangeDeg: 90,
    kneeServoRangeDeg: 90,
    rollServoRangeDeg: 90,
  });
  assert.equal(migrateRequirements({ servoRangeDeg: 90, kneeServoRangeDeg: 150 } as Parameters<typeof migrateRequirements>[0]).kneeServoRangeDeg, 150);
  // Fusion parameters carry each limit.
  const names = fusionParameters(tight).map((p) => p.name);
  for (const n of ['hip_servo_range', 'knee_servo_range', 'roll_servo_range']) assert.ok(names.includes(n), n);
});

test('gait simulation request matches the Rust engine (dpo-leg) field names', () => {
  const servo = SERVOS.find((s) => s.id === 'ds3225') ?? SERVOS[0];
  const a = analyzeLeg(leg, DEFAULT_REQUIREMENTS, servo);
  const settings = {
    mode: 'walk' as const,
    algorithm: 'de' as const,
    budget: 500,
    seed: 3,
    variables: [{ id: 'thighMm', min: 90, max: 130 }],
    objectives: { ...DEFAULT_OBJECTIVES, speed: { on: false, priority: 'medium' as const } },
    environment: DEFAULT_ENVIRONMENT,
  };
  const req = buildSimRequest(a, settings);
  // Mirrors the serde (camelCase) structs in optimizer/crates/dpo-leg.
  const DESIGN = ['kneeDrive', 'thighMm', 'shinMm', 'crankMm', 'leverMm', 'couplerMm', 'crankIndexDeg', 'kneeServoXMm', 'kneeServoZMm', 'parallelogram', 'beltCable', 'beltPitchMm', 'servoPulleyTeeth', 'kneePulleyTeeth', 'servoDrumRadiusMm', 'kneeDrumRadiusMm', 'linkSectionWMm', 'linkSectionHMm', 'pinDiameterMm', 'pinContactMm', 'thighMassG', 'shinMassG', 'footMassG', 'driveMassG', 'etaKnee', 'bell'];
  const BELL = ['pivotMm', 'pivotOffsetMm', 'inMm', 'outMm', 'angleDeg', 'rod1Mm', 'rod2Mm'];
  const GAIT = ['massKg', 'tallHeightMm', 'walkHeightMm', 'crouchHeightMm', 'crouchXMm', 'strideMm', 'strideCenterMm', 'stepHeightMm', 'swingTimeS'];
  const LIMITS = ['safetyFactor', 'structSafetyFactor', 'allowableStressMpa', 'allowableBearingMpa', 'hipMinDeg', 'hipMaxDeg', 'bendMinDeg', 'bendMaxDeg', 'muMinDeg', 'muMaxDeg', 'reachMarginMm', 'hipTravelLimitDeg', 'kneeTravelLimitDeg'];
  const OBJ = ['avoidFalling', 'servoTorque', 'structure', 'roughTerrain', 'power', 'speed', 'weight'];
  const ENV = ['bodyLengthMm', 'bodyWidthMm', 'comOffsetXMm', 'sway', 'stabilityTargetMm', 'stoneMm'];
  assert.deepEqual(Object.keys(req.design).sort(), [...DESIGN].sort());
  assert.deepEqual(Object.keys(req.design.bell as object).sort(), [...BELL].sort());
  assert.deepEqual(Object.keys(req.gait).sort(), [...GAIT].sort());
  assert.deepEqual(Object.keys(req.limits).sort(), [...LIMITS].sort());
  assert.deepEqual(Object.keys(req.objectives).sort(), [...OBJ].sort());
  assert.deepEqual(Object.keys(req.environment).sort(), [...ENV].sort());
  for (const v of [...Object.values(req.design), ...Object.values(req.gait), ...Object.values(req.limits)]) {
    assert.ok(typeof v !== 'number' || Number.isFinite(v), 'finite numbers only');
  }
  // Priorities become weights; an unticked objective is off.
  assert.equal(req.objectives.avoidFalling, PRIORITIES.veryHigh);
  assert.equal(req.objectives.roughTerrain, PRIORITIES.high);
  assert.equal(req.objectives.speed, 0);
  assert.equal(OBJECTIVES.length, 7);
  // Parallelogram: knee servo on the hip axis; travel limit from the analysis.
  assert.equal(req.design.kneeServoXMm, 0);
  assert.equal(req.limits.hipTravelLimitDeg, a.hipTravelLimitDeg);
  assert.equal(req.limits.kneeTravelLimitDeg, a.kneeTravelLimitDeg);
  assert.equal(req.servo.stallKgCm, servo.stallKgCm);
  assert.equal(req.variables[0].integer, false);
  // Every tunable input reads a number from the design or the requirements.
  for (const i of SIM_INPUTS) assert.ok(Number.isFinite(inputValue(leg, DEFAULT_REQUIREMENTS, i.id)), i.id);
});

test('tuned values go back to the right panel fields, rounded to printable precision', () => {
  const p = patchesFor([
    ['thighMm', 121.4567],
    ['servoPulleyTeeth', 23.6],
    ['crankIndexDeg', 41.3],
    ['walkHeightMm', 180.04],
    ['swingTimeS', 0.4567],
    ['notAnInput', 5],
  ]);
  assert.deepEqual(p.design, { thighMm: 121.5, servoPulleyTeeth: 24, crankIndexDeg: 41.5 });
  assert.deepEqual(p.requirements, { walkHeightMm: 180, swingTimeS: 0.46 });
});

test('simulation sheet draws the optimized inputs (A3 and A4)', () => {
  const sample = (k: number, stance: boolean) => ({
    t: k * 0.02,
    foot: [k * 2 - 20, -200] as [number, number],
    knee: [20, -100] as [number, number],
    stance,
    loadKgf: stance ? 1 : 0,
    theta2: 0,
    phi: 40,
    alpha: 10,
    hipKgCm: 3,
    kneeKgCm: 4,
    hipDegS: 100,
    kneeDegS: 80,
    hipMargin: 1.5 + k * 0.01,
    kneeMargin: 1.2,
    linkMargin: 3,
    pinMargin: 2,
  });
  const assessment = (margin: number): SimAssessment => ({
    report: {
      mode: 'walk',
      dt: 0.02,
      samples: Array.from({ length: 24 }, (_, k) => sample(k, k < 18)),
      violations: { reachMm: 0, jointDeg: 0, muDeg: 0, travelDeg: 0, assembly: 0 },
      minHipMargin: margin,
      minKneeMargin: 1.2,
      minLinkMargin: 3,
      minPinMargin: 2,
      peakHipKgCm: 3,
      peakKneeKgCm: 4,
      peakHipDegS: 100,
      peakKneeDegS: 80,
      hipTravelDeg: 30,
      kneeTravelDeg: 20,
      peakLinkMpa: 5,
      peakPinMpa: 4,
      linkMassG: 50,
      avgPowerW: 0.8,
      speedMmS: 80,
      passed: margin >= 1,
    },
    stability: { staticMarginMm: 6, diagonalOffsetMm: null, flightFraction: 0, minFeet: 3 },
    rough: { stoneMm: 15, minMargin: 1.1, violations: 0, stepClearanceMm: 15, passed: true },
  });
  const result: SimResult = {
    progress: {
      evaluations: 300,
      budget: 300,
      iteration: 10,
      bestCost: 0.8,
      initialCost: 12,
      best: [['thighMm', 118.26], ['strideCenterMm', -4.4]],
      bestPassed: true,
      minHipMargin: 1.5,
      minKneeMargin: 1.2,
      minLinkMargin: 3,
      minPinMargin: 2,
      stabilityMm: 6,
      avgPowerW: 0.8,
      speedMmS: 80,
      linkMassG: 50,
      history: [[30, 12], [120, 3], [300, 0.8]],
    },
    initial: assessment(0.8),
    optimized: assessment(1.5),
    mode: 'walk',
    algorithm: 'de',
    objectives: { avoidFalling: 10, servoTorque: 10, structure: 10, roughTerrain: 3, power: 0, speed: 1, weight: 0.3 },
    initialValues: [['thighMm', 110], ['strideCenterMm', -20]],
    stopped: true,
  };
  for (const paper of ['A3', 'A4'] as const) {
    const sheet = buildSimSheet({ result, design: leg, requirements: DEFAULT_REQUIREMENTS, servoName: 'DS3225', title: 'Test leg', paper, date: '2026-12-08' });
    assert.equal(sheet.widthMm, paper === 'A3' ? 420 : 297);
    const texts = sheet.prims.flatMap((p) => (p.kind === 'text' ? [p.text] : []));
    for (const t of ['OPTIMIZED INPUT PARAMETERS', 'Thigh L1 (mm)', '118.3', '+8.3', 'Stride centre X (mm)', 'Walk over dirt and small stones', 'PASS', 'Walking · Differential evolution (stopped)']) {
      assert.ok(texts.includes(t), `sheet shows ${t}`);
    }
    assert.ok(texts.includes('off'), 'power objective shown as off');
    // Nothing is drawn off the page.
    for (const p of sheet.prims) {
      const pts = p.kind === 'line' ? [p.a, p.b] : p.kind === 'poly' ? p.pts : p.kind === 'circle' ? [p.c] : [p.at];
      for (const [x, y] of pts) assert.ok(x >= 0 && y >= 0 && x <= sheet.widthMm && y <= sheet.heightMm, `${p.kind} at ${x},${y}`);
    }
    assert.ok(sheetToSvg(sheet).includes('GAIT SIMULATION'));
  }
});

test('auto re-optimize: range-of-motion / collapse failures add inputs and rounds combine', () => {
  const report = (o: Partial<SimAssessment['report']> = {}): SimAssessment['report'] => ({
    mode: 'walk', dt: 0.02, samples: [],
    violations: { reachMm: 0, jointDeg: 0, muDeg: 0, travelDeg: 0, assembly: 0 },
    minHipMargin: 1.4, minKneeMargin: 1.3, minLinkMargin: 3, minPinMargin: 2,
    peakHipKgCm: 3, peakKneeKgCm: 4, peakHipDegS: 100, peakKneeDegS: 80, hipTravelDeg: 30, kneeTravelDeg: 20,
    peakLinkMpa: 5, peakPinMpa: 4, linkMassG: 50, avgPowerW: 0.8, speedMmS: 80, passed: true, ...o,
  });
  const as = (o: Partial<SimAssessment['report']> = {}, stab = 6): SimAssessment => ({
    report: report(o),
    stability: { staticMarginMm: stab, diagonalOffsetMm: null, flightFraction: 0, minFeet: 3 },
    rough: { stoneMm: 15, minMargin: 1.1, violations: 0, stepClearanceMm: 15, passed: true },
  });
  assert.deepEqual(romFailures(as()), []);
  const bad = as({ violations: { reachMm: 3, jointDeg: 0, muDeg: 4, travelDeg: 0, assembly: 0 }, minKneeMargin: 0.7 }, -2);
  assert.deepEqual(romFailures(bad), ['reach', 'mu', 'knee', 'balance']);

  // Linkage: μ failure adds the free linkage inputs, keeps the old ones (re-centred, never narrowed).
  const d = { ...DEFAULT_LEG, kneeDrive: 'linkage' as const, parallelogram: false };
  const prev = [{ id: 'thighMm', min: 100, max: 101 }, { id: 'crankMm', min: 20, max: 22 }];
  const next = nextRoundVariables(['mu', 'reach'], prev, d, DEFAULT_REQUIREMENTS);
  assert.deepEqual(next.added, ['leverMm', 'couplerMm', 'crankIndexDeg', 'kneeServoXMm', 'kneeServoZMm', 'shinMm']);
  const thigh = next.variables.find((v) => v.id === 'thighMm')!;
  assert.ok(thigh.min <= 100 && thigh.max >= 101 && thigh.max - thigh.min > 10, 'thigh range widened around the value');
  // Bell crank inputs only for the bell crank; belt pulleys only for a timing belt.
  assert.ok(!next.added.some((id) => id.startsWith('bell')));
  const belt = nextRoundVariables(['knee'], [], { ...DEFAULT_LEG, kneeDrive: 'belt', beltKind: 'timing' }, DEFAULT_REQUIREMENTS);
  assert.deepEqual(belt.added, ['shinMm', 'servoPulleyTeeth', 'kneePulleyTeeth']);

  // Two rounds → one result: first start, last best, all tuned inputs, history end to end.
  const progress = (best: [string, number][], cost: number, h: [number, number][]) => ({
    evaluations: 100, budget: 100, iteration: 5, bestCost: cost, initialCost: h[0][1], best, bestPassed: false,
    minHipMargin: 1, minKneeMargin: 1, minLinkMargin: 3, minPinMargin: 2, stabilityMm: 6, avgPowerW: 1, speedMmS: 80, linkMassG: 50, history: h,
  });
  const r1: SimResult = {
    progress: progress([['thighMm', 110]], 5, [[0, 20], [100, 5]]), initial: bad, optimized: bad, mode: 'walk', algorithm: 'de',
    objectives: {} as SimResult['objectives'], initialValues: [['thighMm', 105]], stopped: false,
  };
  const r2: SimResult = { ...r1, progress: progress([['thighMm', 112], ['shinMm', 130]], 1, [[0, 5], [100, 1]]), optimized: as(), initialValues: [['thighMm', 110]] };
  const c = combineRounds(r1, [r1, r2], { design: DEFAULT_LEG, requirements: DEFAULT_REQUIREMENTS });
  assert.equal(c.initial, bad);
  assert.equal(c.optimized, r2.optimized);
  assert.deepEqual(c.progress.best, [['thighMm', 112], ['shinMm', 130]]);
  assert.deepEqual(c.initialValues, [['thighMm', 105], ['shinMm', DEFAULT_LEG.shinMm]]);
  assert.deepEqual(c.progress.history, [[0, 20], [100, 5], [100, 5], [200, 1]]);
  assert.equal(c.progress.evaluations, 200);
  assert.equal(c.progress.initialCost, 20);
});

test('3D view: each servo rotation limit drawn as an arc, travel past it in red', () => {
  const ids = (a: ReturnType<typeof analyzeLeg>, opts = {}) => buildLeg3D(a, a.postures[0].pose.theta2, a.postures[0].pose.theta3, opts).map((p) => p.id);
  for (const kneeDrive of ['linkage', 'bellcrank', 'belt', 'direct'] as const) {
    const a = analyzeLeg({ ...leg, kneeDrive }, DEFAULT_REQUIREMENTS, servo);
    const got = ids(a);
    assert.ok(got.includes('hipLimit') && got.includes('kneeLimit') && got.includes('travelUsed'), `${kneeDrive}: ${got.join(',')}`);
    assert.ok(!got.includes('rollLimit'), '2-DOF: no roll arc');
    assert.ok(!ids(a, { servoLimits: false }).some((x) => x.endsWith('Limit') || x.startsWith('travel')), 'toggle hides the arcs');
  }
  for (const k of ['bars', 'gears'] as const) {
    const inb = analyzeLeg({ ...leg, kneeDrive: 'linkage', kneeServoSide: 'inboard', kneeLinkKind: k }, DEFAULT_REQUIREMENTS, servo);
    assert.ok(ids(inb).includes('kneeLimit'), `inboard ${k}`);
  }
  // Hip ±45° cannot cover θ2 −60…+60: the extra travel is red. Window spans ±hipR·sin45 in X about the hip.
  const tight = analyzeLeg(leg, { ...DEFAULT_REQUIREMENTS, hipServoRangeDeg: 90 }, servo);
  const parts = buildLeg3D(tight, 0, 45);
  assert.ok(parts.some((p) => p.id === 'travelOver'));
  const hip = parts.find((p) => p.id === 'hipLimit')!;
  const bb = hip.geometry.boundingBox!;
  const hipR = Math.min(70, Math.max(30, leg.thighMm * 0.5));
  near(bb.max.x, (hipR + 7.5) * Math.sin(Math.PI / 4), 1.5, 'hip arc reach (limit tick)');
  assert.ok(!buildLeg3D(analyzeLeg(leg, DEFAULT_REQUIREMENTS, servo), 0, 45).some((p) => p.id === 'travelOver'), 'defaults fit');
  // 3-DOF: roll arc about the roll axis, inboard of the leg plane.
  const r3 = analyzeLeg(leg, { ...DEFAULT_REQUIREMENTS, legDof: 3 }, servo);
  const roll = buildLeg3D(r3, 0, 45).find((p) => p.id === 'rollLimit')!;
  assert.ok(roll && roll.geometry.boundingBox!.min.z < -leg.hipRollOffsetMm);
});

test('gait servo angles: IK for four legs with phase leads, mirrored right side, exports', () => {
  const a = analyzeLeg(leg, DEFAULT_REQUIREMENTS, servo);
  const walk = gaitServoTable(a, 'walk', { samples: 48 });
  assert.equal(walk.rows.length, 48);
  assert.deepEqual(walk.channels.map((c) => c.name), ['LF_hip', 'LF_knee', 'RF_hip', 'RF_knee', 'LH_hip', 'LH_knee', 'RH_hip', 'RH_knee']);
  assert.deepEqual(walk.warnings, { reach: 0, drive: 0, limit: 0, pulse: 0 });
  near(walk.cycleS, DEFAULT_REQUIREMENTS.swingTimeS / 0.25, 1e-9, 'crawl cycle = swing / (1 − duty)');
  for (const row of walk.rows) {
    // Crawl: exactly one foot in the air at a time.
    assert.equal(row.stance.filter(Boolean).length, 3);
    row.legs.forEach((l, k) => {
      const fk = forwardKinematics(leg, l.theta2, l.theta2 + l.phi);
      near(fk[0], l.foot[0], 1e-6, 'FK x');
      near(fk[1], l.foot[1], 1e-6, 'FK z');
      // Knee servo angle through the drive at that pose.
      near(poseFromAngles(leg, l.theta2, l.theta2 + l.phi).alpha!, l.alpha, 1e-9);
      const [hip, knee] = [walk.channels[2 * k], walk.channels[2 * k + 1]];
      near(row.deg[2 * k], hip.sign * (l.theta2 - a.calibration.hipCenterDeg), 1e-9);
      near(row.deg[2 * k + 1], knee.sign * (l.alpha - a.calibration.kneeCenterDeg), 1e-9);
      near(row.us[2 * k], Math.round(servo.pulseUs.center + row.deg[2 * k] * a.calibration.usPerDeg), 0);
    });
  }
  // Phase leads: LF is half a cycle ahead of RF; right side mirrored.
  const n = walk.rows.length;
  near(walk.rows[0].legs[0].theta2, walk.rows[n / 2].legs[1].theta2, 1e-9);
  assert.deepEqual([walk.channels[0].sign, walk.channels[2].sign], [1, -1]);
  const plain = gaitServoTable(a, 'walk', { samples: 48, mirrorRight: false });
  near(plain.rows[5].deg[2], -walk.rows[5].deg[2], 1e-9);
  // Trot: diagonal pairs move together.
  const trot = gaitServoTable(a, 'run', { samples: 48, mirrorRight: false });
  for (const row of trot.rows) {
    assert.deepEqual(row.deg.slice(0, 2), row.deg.slice(6, 8));
    assert.deepEqual(row.deg.slice(2, 4), row.deg.slice(4, 6));
  }
  // 3-DOF: 12 channels, roll held at centre.
  const t3 = gaitServoTable(analyzeLeg(leg, { ...DEFAULT_REQUIREMENTS, legDof: 3 }, servo), 'stand', { samples: 24 });
  assert.equal(t3.channels.length, 12);
  assert.ok(t3.rows.every((r) => r.deg[0] === 0 && r.us[0] === servo.pulseUs.center));
  // Exports.
  const csv = gaitTableCsv(walk).trim().split('\n');
  assert.equal(csv.length, 49);
  assert.equal(csv[1].split(',').length, csv[0].split(',').length);
  const h = gaitTablesHeader([walk, trot], { title: 'Leg', servoName: servo.name });
  assert.ok(h.includes('static const uint16_t GAIT_WALK_US[GAIT_WALK_STEPS][GAIT_SERVOS] PROGMEM'));
  assert.ok(h.includes('#define GAIT_RUN_STEPS 48') && h.includes('#define GAIT_CH_RH_KNEE 7'));
  assert.equal(h.split('\n').filter((l) => /^ {2}\{-?\d/.test(l)).length, 2 * 2 * 48, 'one pulse and one command row per step per gait');
  const json = JSON.parse(gaitTablesJson([walk], { title: 'Leg', servoName: servo.name }));
  assert.equal(json.gaits[0].rows.length, 48);
  assert.equal(json.channels.length, 8);
});

console.log(`\n${passed} robot leg tests passed`);
