/**
 * Dimensioned drawing sheets for a robot leg design:
 *   1. Assembly — side elevation (nominal walk pose, ROM, ghost postures,
 *      workspace, servo bodies/flanges/holes) + schematic front view.
 *   2. Calculations — parameters, requirements, postures (with k_a / k_h),
 *      checks, μ / α chart, servo data and PWM calibration.
 *   3. Knee actuation options (Q1 doc A–D), decision criteria, k_a / k_h chart,
 *      structure (link bending, pin bearing), swing gravity / speed / power.
 * The knee drive (four-bar, timing belt or direct) changes what is drawn.
 */
import { PAPER, SheetBuilder, type Pt, type Sheet } from '../drawing/sheet.ts';
import { KNEE_DRIVES, compareOptions, dir, poseFromAngles, transmission, type LegAnalysis, type LegPose, type Vec2 } from './model.ts';

export interface SheetOptions {
  paper: 'A3' | 'A4';
  title: string;
  date?: string;
}

const BLUE = '#1f4e8c';
const LINK = '#222222';
const KNEE = '#0b6e8a';
const GHOST = '#9aa4b2';
const OK = '#1d7a36';
const BAD = '#b3261e';

const f1 = (v: number | null | undefined, d = 1) => (v == null || !Number.isFinite(v) ? '—' : v.toFixed(d));
const deg = (v: number | null | undefined, d = 1) => `${f1(v, d)}°`;
const sgn = (v: number, d = 1) => `${v >= 0 ? '+' : ''}${v.toFixed(d)}`;

const SCALES = [1, 1 / 1.5, 1 / 2, 1 / 2.5, 1 / 5, 1 / 10];
const scaleLabel = (s: number) => (s >= 1 ? `${+(s).toFixed(2)}:1` : `1:${+(1 / s).toFixed(2)}`);

/** Paper angle (CCW from +x on paper) of a pitch angle measured from −Z. */
const paperAngle = (pitchDeg: number) => -90 - pitchDeg;

function capsule(b: SheetBuilder, a: Pt, c: Pt, w: number, color = LINK) {
  const dx = c[0] - a[0];
  const dy = c[1] - a[1];
  const base = Math.atan2(dy, dx);
  const pts: Pt[] = [];
  const r = w / 2;
  for (let i = 0; i <= 12; i++) {
    const t = base + Math.PI / 2 + (Math.PI * i) / 12;
    pts.push([c[0] + r * Math.cos(t + Math.PI), c[1] + r * Math.sin(t + Math.PI)]);
  }
  for (let i = 0; i <= 12; i++) {
    const t = base + Math.PI / 2 + (Math.PI * i) / 12;
    pts.push([a[0] + r * Math.cos(t), a[1] + r * Math.sin(t)]);
  }
  b.poly(pts, { closed: true, color, width: 0.5, fill: '#f4f5f7' });
}

function frame(b: SheetBuilder, w: number, h: number) {
  b.rect(5, 5, w - 10, h - 10, { width: 0.7 });
  // Zone ticks
  for (let i = 1; i < 8; i++) {
    const x = 5 + ((w - 10) * i) / 8;
    b.line([x, 5], [x, 8], { width: 0.25 });
    b.line([x, h - 5], [x, h - 8], { width: 0.25 });
  }
}

const SHEET_COUNT = 3;

function titleBlock(b: SheetBuilder, a: LegAnalysis, opts: SheetOptions, sheetNo: number, sheetTitle: string, scale: string) {
  const x = 245;
  const y = 248;
  const w = 170;
  b.rect(x, y, w, 44, { width: 0.6 });
  b.line([x, y + 12], [x + w, y + 12], { width: 0.3 });
  b.line([x, y + 22], [x + w, y + 22], { width: 0.3 });
  b.line([x, y + 33], [x + w, y + 33], { width: 0.3 });
  b.line([x + 85, y + 22], [x + 85, y + 44], { width: 0.3 });
  b.line([x + 128, y + 22], [x + 128, y + 44], { width: 0.3 });
  b.text([x + 3, y + 8.2], opts.title || 'Robot leg', 5, { bold: true });
  b.text([x + w - 3, y + 8.2], 'DHORIX PRINTS', 3.2, { anchor: 'end', bold: true, color: BLUE });
  b.text([x + 3, y + 18.5], sheetTitle, 3.4, { bold: true });
  const label = (cx: number, cy: number, k: string, v: string) => {
    b.text([cx + 2, cy + 3.6], k, 2, { color: '#5a6472' });
    b.text([cx + 2, cy + 8.6], v, 3, { bold: true });
  };
  label(x, y + 22, 'SERVO', a.servo.name);
  label(x + 85, y + 22, 'SCALE', scale);
  label(x + 128, y + 22, 'SHEET', `${sheetNo} / ${SHEET_COUNT}`);
  label(x, y + 33, 'UNITS · ANGLES', 'mm · deg from straight down, + back');
  label(x + 85, y + 33, 'DATE', opts.date ?? new Date().toISOString().slice(0, 10));
  b.text([x + 130, y + 37], 'DESIGN CHECK', 2, { color: '#5a6472' });
  b.text([x + 130, y + 42], a.passed ? 'PASS' : 'FAIL', 3.2, { bold: true, color: a.passed ? OK : BAD });
}

/** Servo top-face outline (seen along its shaft) with tabs and mounting holes. */
function servoOutline(b: SheetBuilder, a: LegAnalysis, shaft: Vec2, bodyDeg: number, toPaper: (p: Vec2) => Pt, color: string, label: string) {
  const s = a.servo;
  const t = (bodyDeg * Math.PI) / 180;
  const u: Vec2 = [Math.cos(t), Math.sin(t)];
  const v: Vec2 = [-u[1], u[0]];
  const at = (along: number, across: number): Pt => toPaper([shaft[0] + u[0] * along + v[0] * across, shaft[1] + u[1] * along + v[1] * across]);
  const near = -s.shaft.fromEndMm;
  const far = s.body.lengthMm - s.shaft.fromEndMm;
  const hw = s.body.widthMm / 2;
  b.poly([at(near, -hw), at(far, -hw), at(far, hw), at(near, hw)], { closed: true, color, width: 0.45, fill: '#eef3f8' });
  const mid = (near + far) / 2;
  if (s.flange.thicknessMm > 0 && s.flange.lengthMm > s.body.lengthMm) {
    const half = s.flange.lengthMm / 2;
    for (const [e0, e1] of [[mid - half, near], [far, mid + half]] as const) {
      b.poly([at(e0, -hw), at(e1, -hw), at(e1, hw), at(e0, hw)], { closed: true, color, width: 0.3, dash: [1.2, 0.8] });
    }
    const hx = s.mountingHoles.pitchXMm / 2;
    const hy = s.mountingHoles.pitchYMm / 2;
    const sc = Math.hypot(...((): [number, number] => { const p0 = toPaper([0, 0]); const p1 = toPaper([1, 0]); return [p1[0] - p0[0], p1[1] - p0[1]]; })());
    for (const ax of [mid - hx, mid + hx]) {
      for (const ay of hy > 0 ? [-hy, hy] : [0]) b.circle(at(ax, ay), (s.mountingHoles.diameterMm / 2) * sc, { color, width: 0.25 });
    }
  }
  if (label) b.text(at(far + 2, 0), label, 2.4, { color, anchor: Math.cos(t) >= -0.2 ? 'start' : 'end' });
}

function legLinks(b: SheetBuilder, a: LegAnalysis, pose: LegPose, toPaper: (p: Vec2) => Pt, s: number, ghost = false) {
  const d = a.effective;
  const color = ghost ? GHOST : LINK;
  if (ghost) {
    b.line(toPaper(pose.hip), toPaper(pose.knee), { color, width: 0.35, dash: [2, 1.2] });
    b.line(toPaper(pose.knee), toPaper(pose.foot), { color, width: 0.35, dash: [2, 1.2] });
    b.circle(toPaper(pose.foot), (d.footDiameterMm / 2) * s, { color, width: 0.25, dash: [1, 1] });
    return;
  }
  capsule(b, toPaper(pose.hip), toPaper(pose.knee), 16 * s, color);
  capsule(b, toPaper(pose.knee), toPaper(pose.foot), 13 * s, color);
  b.circle(toPaper(pose.foot), (d.footDiameterMm / 2) * s, { color, width: 0.5, fill: '#d9dde3' });
  if (d.kneeDrive === 'belt' && a.belt) {
    beltRuns(b, pose.hip, a.belt.servoRadiusMm, pose.knee, a.belt.kneeRadiusMm, toPaper, s);
  } else if (d.kneeDrive === 'linkage') {
    if (pose.crankTip) {
      b.line(toPaper(pose.crankPivot), toPaper(pose.crankTip), { color: KNEE, width: 0.9 });
      b.line(toPaper(pose.crankTip), toPaper(pose.leverTip), { color: KNEE, width: 0.6 });
      b.circle(toPaper(pose.crankTip), 1.1, { color: KNEE, width: 0.35, fill: '#ffffff' });
    }
    b.line(toPaper(pose.knee), toPaper(pose.leverTip), { color: KNEE, width: 0.9 });
    b.circle(toPaper(pose.leverTip), 1.1, { color: KNEE, width: 0.35, fill: '#ffffff' });
  }
  b.centerMark(toPaper(pose.hip), 2.2);
  b.centerMark(toPaper(pose.knee), 1.8);
  if (Math.hypot(pose.crankPivot[0], pose.crankPivot[1]) > 0.5) b.centerMark(toPaper(pose.crankPivot), 1.8, KNEE);
}

/** Timing belt: two pitch circles and the open-belt external tangent runs. */
function beltRuns(b: SheetBuilder, c1: Vec2, r1: number, c2: Vec2, r2: number, toPaper: (p: Vec2) => Pt, s: number) {
  b.circle(toPaper(c1), r1 * s, { color: KNEE, width: 0.45, fill: '#e9f4f7' });
  b.circle(toPaper(c2), r2 * s, { color: KNEE, width: 0.45, fill: '#e9f4f7' });
  const dx = c2[0] - c1[0];
  const dz = c2[1] - c1[1];
  const c = Math.hypot(dx, dz);
  if (c <= Math.abs(r1 - r2)) return;
  const u: Vec2 = [dx / c, dz / c];
  const v: Vec2 = [-u[1], u[0]];
  const cosG = (r1 - r2) / c;
  const sinG = Math.sqrt(Math.max(0, 1 - cosG * cosG));
  for (const sign of [1, -1]) {
    const n: Vec2 = [u[0] * cosG + v[0] * sinG * sign, u[1] * cosG + v[1] * sinG * sign];
    b.line(toPaper([c1[0] + n[0] * r1, c1[1] + n[1] * r1]), toPaper([c2[0] + n[0] * r2, c2[1] + n[1] * r2]), { color: KNEE, width: 0.7 });
  }
}

/** Direction (deg CCW from +X) from the knee back up the thigh, for a knee-mounted servo body. */
const thighBackDeg = (pose: LegPose) => (Math.atan2(pose.hip[1] - pose.knee[1], pose.hip[0] - pose.knee[0]) * 180) / Math.PI;

function sideView(b: SheetBuilder, a: LegAnalysis, box: { x: number; y: number; w: number; h: number }) {
  const r = a.requirements;
  const d = a.effective;
  const walk = a.postures.find((p) => p.id === 'walk')!.pose;
  const s0 = a.servo;
  // Model-space extents: links, workspace, servo bodies and the ground line.
  const ext = Math.max(s0.flange.lengthMm, s0.body.lengthMm) + 8;
  const xs = [...a.sweep.outline.map((p) => p[0]), -ext, ext, d.kneeServoXMm - ext, d.kneeServoXMm + ext];
  const zs = [...a.sweep.outline.map((p) => p[1]), -r.walkHeightMm - 10, ext, d.kneeServoZMm + ext];
  const [minX, maxX, minZ, maxZ] = [Math.min(...xs) - 25, Math.max(...xs) + 45, Math.min(...zs) - 12, Math.max(...zs) + 6];
  const fit = Math.min(box.w / (maxX - minX), (box.h - 10) / (maxZ - minZ));
  const s = SCALES.find((c) => c <= fit) ?? fit;
  const ox = box.x + (box.w - (maxX - minX) * s) / 2 - minX * s;
  const oy = box.y + 8 + (box.h - 10 - (maxZ - minZ) * s) / 2 + maxZ * s;
  const P = (p: Vec2): Pt => [ox + p[0] * s, oy - p[1] * s];

  b.text([box.x, box.y + 4], 'SIDE ELEVATION — NOMINAL WALK POSE', 3.4, { bold: true });
  b.text([box.x, box.y + 8.5], `Scale ${scaleLabel(s)} · X forward, Z up · hip pitch pivot = origin`, 2.4, { color: '#5a6472' });

  // Ground
  const gz = walk.foot[1];
  const g0 = P([minX + 5, gz]);
  const g1 = P([maxX - 30, gz]);
  b.line(g0, g1, { width: 0.4 });
  for (let x = g0[0]; x < g1[0]; x += 4) b.line([x, g0[1]], [x - 2.5, g0[1] + 2.5], { width: 0.15 });
  b.text([g1[0] + 1, g0[1] + 1], 'GROUND', 2.2, { color: '#5a6472' });

  // Workspace envelope and ghost postures
  b.poly(a.sweep.outline.map(P), { closed: true, color: '#7fb3e6', width: 0.25, dash: [1.5, 1] });
  const last = a.sweep.outline[Math.floor(a.sweep.outline.length * 0.62)];
  b.note(P(last), [P(last)[0] - 14, P(last)[1] + 10], 'Foot workspace (joint limits)', '#3f7fc0');
  for (const id of ['touchdown', 'pushoff', 'crouch']) {
    const p = a.postures.find((q) => q.id === id);
    if (p) {
      legLinks(b, a, p.pose, P, s, true);
      b.text([P(p.pose.foot)[0], P(p.pose.foot)[1] + (d.footDiameterMm / 2) * s + 3.2], p.label, 2.1, { anchor: 'middle', color: GHOST });
    }
  }

  // Servos (hip in the thigh plane, knee in the pushrod / belt plane or on the thigh)
  servoOutline(b, a, [0, 0], d.hipServoBodyDeg, P, BLUE, 'HIP PITCH SERVO');
  if (d.kneeDrive !== 'direct') {
    servoOutline(b, a, [d.kneeServoXMm, d.kneeServoZMm], d.kneeServoBodyDeg, P, KNEE, `KNEE SERVO (+${f1(d.linkageOffsetMm)} mm in Y)`);
  }
  if (s0.horn) b.circle(P([0, 0]), (s0.horn.diameterMm / 2) * s, { color: BLUE, width: 0.25, dash: [1, 0.8] });

  legLinks(b, a, walk, P, s);
  if (d.kneeDrive === 'direct') {
    // Outboard of the thigh, so it is drawn over the links in this view.
    servoOutline(b, a, walk.knee, thighBackDeg(walk), P, KNEE, '');
    const kp = P(walk.knee);
    b.note([kp[0] - 3, kp[1] - 12], [kp[0] - 34, kp[1] - 22], 'KNEE SERVO (on thigh)', KNEE);
  }

  // ROM arcs
  const hipR = d.thighMm * s * 0.42;
  b.arc(P([0, 0]), hipR, paperAngle(r.hipMaxDeg), paperAngle(r.hipMinDeg), { color: '#c46a00', width: 0.3 });
  for (const t of [r.hipMinDeg, r.hipMaxDeg]) {
    const e = P([dir(t)[0] * (hipR / s + 4), dir(t)[1] * (hipR / s + 4)]);
    b.line(P([0, 0]), e, { color: '#c46a00', width: 0.18, dash: [1.5, 1] });
  }
  const hl = P([dir(r.hipMinDeg)[0] * (hipR / s + 9), dir(r.hipMinDeg)[1] * (hipR / s + 9)]);
  b.text(hl, `θ2 ${sgn(r.hipMinDeg, 0)}° … ${sgn(r.hipMaxDeg, 0)}°`, 2.4, { color: '#c46a00', anchor: 'middle' });
  if (Number.isFinite(a.sweep.alphaMin)) {
    // Knee servo travel arc: about its shaft, in world angles (direct: shin angle at the walk θ2).
    const direct = d.kneeDrive === 'direct';
    const kp: Vec2 = direct ? walk.knee : [d.kneeServoXMm, d.kneeServoZMm];
    const radius = d.kneeDrive === 'belt' && a.belt ? a.belt.servoRadiusMm : direct ? 14 : d.crankMm;
    const kr = radius * s + 4;
    const [a0, a1] = direct ? [walk.theta2 + a.sweep.alphaMin, walk.theta2 + a.sweep.alphaMax] : [a.sweep.alphaMin, a.sweep.alphaMax];
    const span = Math.min(359, a1 - a0);
    b.arc(P(kp), kr, paperAngle(a0 + span), paperAngle(a0), { color: KNEE, width: 0.3 });
    const mid = a0 + span / 2;
    const lp = P([kp[0] + dir(mid)[0] * (kr / s + 7), kp[1] + dir(mid)[1] * (kr / s + 7)]);
    b.text(lp, `knee servo ${f1(a.kneeSpanDeg)}°`, 2.3, { color: KNEE, anchor: 'middle' });
  }

  // Dimensions (labels in model mm)
  b.dim(P(walk.hip), P(walk.knee), 9, `L1 = ${f1(d.thighMm)}`);
  b.dim(P(walk.knee), P(walk.foot), 9, `L2 = ${f1(d.shinMm)}`);
  if (walk.crankTip) {
    b.dim(P(walk.crankPivot), P(walk.crankTip), -5, `r1 = ${f1(d.crankMm)}`, { color: KNEE, size: 2.2 });
    b.dim(P(walk.crankTip), P(walk.leverTip), -7, `Lc = ${f1(d.couplerMm)}`, { color: KNEE, size: 2.2 });
  }
  if (d.kneeDrive === 'linkage') b.dim(P(walk.knee), P(walk.leverTip), -5, `r2 = ${f1(d.leverMm)}`, { color: KNEE, size: 2.2 });
  const right = Math.max(...a.sweep.outline.map((p) => p[0])) + 18;
  b.dim(P([right, 0]), P([right, walk.foot[1]]), -6, `H = ${f1(-walk.foot[1])}`);
  b.line(P([0, 0]), P([right + 2, 0]), { width: 0.15, color: BLUE, dash: [2, 0.6, 0.4, 0.6] });
  if (d.kneeDrive === 'linkage' && (Math.abs(d.kneeServoXMm) > 0.05 || Math.abs(d.kneeServoZMm) > 0.05)) {
    b.dim(P([0, 0]), P([d.kneeServoXMm, 0]), 6, `${f1(d.kneeServoXMm)}`, { color: KNEE, size: 2.2 });
    b.dim(P([d.kneeServoXMm, 0]), P([d.kneeServoXMm, d.kneeServoZMm]), 6, `${f1(d.kneeServoZMm)}`, { color: KNEE, size: 2.2 });
  }
  // Labels
  const mid = (p: Vec2, q: Vec2): Vec2 => [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2];
  const th = P(mid(walk.hip, walk.knee));
  b.note(th, [th[0] - 22, th[1] - 6], 'THIGH');
  const sh = P(mid(walk.knee, walk.foot));
  b.note(sh, [sh[0] - 20, sh[1] + 4], 'SHIN');
  b.note(P(walk.foot), [P(walk.foot)[0] + 16, P(walk.foot)[1] - 8], `FOOT ⌀${f1(d.footDiameterMm, 0)}`);
  if (d.kneeDrive === 'linkage' && walk.crankTip) {
    const cp = P(mid(walk.crankTip, walk.leverTip));
    b.note(cp, [cp[0] + 18, cp[1] - 4], d.parallelogram ? 'PUSHROD (parallelogram)' : 'PUSHROD');
  }
  if (d.kneeDrive === 'belt' && a.belt) {
    const bt = a.belt;
    const cp = P(mid(walk.hip, walk.knee));
    b.note(cp, [cp[0] + 24, cp[1] - 2], `BELT ${f1(d.beltPitchMm, 0)} mm pitch × ${f1(d.beltWidthMm, 0)} · ${bt.teeth}T loop`);
    const kp = P(walk.knee);
    b.note([kp[0] + bt.kneeRadiusMm * s * 0.7, kp[1] - bt.kneeRadiusMm * s * 0.7], [kp[0] + 22, kp[1] - 14], `${d.kneePulleyTeeth}T ⌀${f1(bt.kneeRadiusMm * 2)} PD`, KNEE);
    const hp = P(walk.hip);
    b.note([hp[0] + bt.servoRadiusMm * s * 0.7, hp[1] + bt.servoRadiusMm * s * 0.7], [hp[0] + 26, hp[1] + 18], `${d.servoPulleyTeeth}T ⌀${f1(bt.servoRadiusMm * 2)} PD · i = ${f1(bt.ratio, 2)}`, KNEE);
  }
  return s;
}

function frontView(b: SheetBuilder, a: LegAnalysis, box: { x: number; y: number; w: number; h: number }, s: number) {
  const r = a.requirements;
  const d = a.effective;
  const sv = a.servo;
  b.text([box.x, box.y + 4], 'FRONT VIEW (schematic)', 3.4, { bold: true });
  b.text([box.x, box.y + 8.5], `Scale ${scaleLabel(s)} · Y outboard, Z up`, 2.4, { color: '#5a6472' });
  const ox = box.x + 18;
  const yLeg = d.hipRollOffsetMm;
  const yRod = yLeg + d.linkageOffsetMm;
  // Z extent of each servo body as placed in the side view.
  const zSpan = (bodyDeg: number, pivotZ: number) => {
    const t = (bodyDeg * Math.PI) / 180;
    const ends = [-sv.shaft.fromEndMm, sv.body.lengthMm - sv.shaft.fromEndMm].flatMap((al) =>
      [-sv.body.widthMm / 2, sv.body.widthMm / 2].map((ac) => pivotZ + Math.sin(t) * al + Math.cos(t) * ac)
    );
    return [Math.min(...ends), Math.max(...ends)];
  };
  const [hz0, hz1] = zSpan(d.hipServoBodyDeg, 0);
  const walk = a.postures.find((p) => p.id === 'walk')!.pose;
  const direct = d.kneeDrive === 'direct';
  const [kz0, kz1] = direct ? zSpan(thighBackDeg(walk), walk.knee[1]) : zSpan(d.kneeServoBodyDeg, d.kneeServoZMm);
  const top = Math.max(hz1, kz1) + 8;
  // Leave room for the top dimension chain under the view subtitle.
  const oy = box.y + 24 + top * s;
  const P = (y: number, z: number): Pt => [ox + y * s, oy - z * s];
  const H = sv.body.heightMm;
  // Hip servo body inboard of the thigh plane, knee servo outboard of the pushrod plane.
  b.poly([P(yLeg - H, hz0), P(yLeg, hz0), P(yLeg, hz1), P(yLeg - H, hz1)], { closed: true, color: BLUE, width: 0.45, fill: '#eef3f8' });
  b.text(P(yLeg - H / 2, hz1 + 3), 'HIP', 2.3, { anchor: 'middle', color: BLUE });
  b.poly([P(yRod, kz0), P(yRod + H, kz0), P(yRod + H, kz1), P(yRod, kz1)], { closed: true, color: KNEE, width: 0.45, fill: '#e9f4f7' });
  b.text(P(yRod + H / 2, kz1 + 3), 'KNEE', 2.3, { anchor: 'middle', color: KNEE });
  // Roll axis and chassis side
  b.centerMark(P(0, 0), 2);
  b.text([P(0, 0)[0] - 3, P(0, 0)[1] - 4], r.legDof === 3 ? 'ROLL AXIS' : 'BODY SIDE (no roll, 2-DOF leg)', 2.1, { anchor: 'end' });
  // Leg (thigh + shin overlap in this view) at walk height, and the pushrod
  const footZ = -r.walkHeightMm;
  capsule(b, P(yLeg, 0), P(yLeg, footZ), Math.max(4, d.linkSectionWMm) * s);
  b.circle(P(yLeg, footZ), (d.footDiameterMm / 2) * s, { width: 0.5, fill: '#d9dde3' });
  if (!direct) b.line(P(yRod, 0), P(yRod, walk.knee[1]), { color: KNEE, width: d.kneeDrive === 'belt' ? 1.2 : 0.6 });
  // Roll range ghost (3-DOF legs only)
  for (const t of r.legDof === 3 ? [r.rollMinDeg, r.rollMaxDeg] : []) {
    const rad = (t * Math.PI) / 180;
    const fy = yLeg * Math.cos(rad) + -footZ * Math.sin(rad);
    const fz = yLeg * Math.sin(rad) + footZ * Math.cos(rad);
    b.line(P(yLeg * Math.cos(rad), yLeg * Math.sin(rad)), P(fy, fz), { color: GHOST, width: 0.3, dash: [2, 1.2] });
  }
  const rr = r.walkHeightMm * s * 0.35;
  if (r.legDof === 3) b.arc(P(0, 0), rr, -90 - r.rollMaxDeg, -90 - r.rollMinDeg, { color: '#c46a00', width: 0.3 });
  if (r.legDof === 3) b.text([P(0, 0)[0], P(0, 0)[1] + rr + 4], `θ1 ${sgn(r.rollMinDeg, 0)}° … ${sgn(r.rollMaxDeg, 0)}°`, 2.3, { anchor: 'middle', color: '#c46a00' });
  // Dimensions
  b.dim(P(0, top), P(yLeg, top), 4, `${f1(d.hipRollOffsetMm)}`);
  b.dim(P(yLeg, top), P(yRod, top), 4, `${direct ? 's' : 'd'} = ${f1(d.linkageOffsetMm)}`, { size: 2.2 });
  b.dim(P(yRod, kz0 - 4), P(yRod + H, kz0 - 4), -4, `${f1(H)}`, { color: KNEE, size: 2.2 });
}

function notes(b: SheetBuilder, a: LegAnalysis) {
  const x = 15;
  let y = 252;
  b.text([x, y], 'NOTES', 3, { bold: true });
  const lines = [
    `1. Servo ${a.servo.name}: body ${f1(a.servo.body.lengthMm)} × ${f1(a.servo.body.widthMm)} × ${f1(a.servo.body.heightMm)} mm, tabs ${f1(a.servo.flange.lengthMm)} mm, holes ⌀${f1(a.servo.mountingHoles.diameterMm)} at ${f1(a.servo.mountingHoles.pitchXMm)} × ${f1(a.servo.mountingHoles.pitchYMm)} mm.`,
    `2. Required torque (×${f1(a.requirements.safetyFactor)}): hip ${f1(a.hipRequiredKgCm, 2)}, knee ${f1(a.kneeRequiredKgCm, 2)}, ${a.requirements.legDof === 3 ? `roll ${f1(a.rollRequiredKgCm, 2)} ` : ''}kg·cm vs ${f1(a.servo.stallKgCm)} kg·cm stall.`,
    `3. Servo travel: hip ${f1(a.hipSpanDeg)}°, knee ${f1(a.kneeSpanDeg)}° (safe ${a.servo.safeDeg}°).${a.effective.kneeDrive === 'linkage' ? ` Transmission angle μ ${f1(a.sweep.muMin)}°–${f1(a.sweep.muMax)}°.` : ''} Swinging leg ${f1(a.inertia.massG, 0)} g, I = ${f1(a.inertia.hipKgCm2, 2)} kg·cm² about the hip.`,
    `4. Knee drive: ${KNEE_DRIVES[a.effective.kneeDrive].short}. ${
      a.effective.kneeDrive === 'linkage'
        ? 'Pushrod ball joints at crank and lever tips.'
        : a.effective.kneeDrive === 'belt'
          ? 'Timing belt on the hip axis; tension with an idler on the slack run.'
          : 'Servo bolted to the thigh, horn on the shin.'
    } Dimensions are pivot centre-to-centre; verify servo dimensions with calipers.`,
    `5. Quasi-static estimate (${a.requirements.sizing === 'doc' ? 'spec §7 method' : 'linkage virtual work'}); impacts covered by the safety factor only.`,
  ];
  for (const l of lines) {
    y += 6.2;
    b.text([x, y], l, 2.35);
  }
}

function assemblySheet(a: LegAnalysis, opts: SheetOptions): Sheet {
  const [w, h] = PAPER.A3;
  const b = new SheetBuilder();
  frame(b, w, h);
  const s = sideView(b, a, { x: 15, y: 12, w: 255, h: 228 });
  b.line([280, 14], [280, 240], { width: 0.2, color: '#c9cfd8' });
  frontView(b, a, { x: 288, y: 12, w: 125, h: 228 }, s);
  notes(b, a);
  titleBlock(b, a, opts, 1, 'LEG ASSEMBLY — SIDE & FRONT', scaleLabel(s));
  return { title: 'Leg assembly', widthMm: w, heightMm: h, prims: b.prims };
}

function muChart(b: SheetBuilder, a: LegAnalysis, x: number, y: number, w: number, h: number) {
  const r = a.requirements;
  const linkage = a.effective.kneeDrive === 'linkage';
  // Linkage: transmission angle μ. Belt / direct: knee servo angle α (no toggle position).
  const value = (p: LegPose) => (linkage ? p.mu : p.alpha);
  b.text([x, y - 3], linkage ? 'TRANSMISSION ANGLE μ vs KNEE BEND φ' : 'KNEE SERVO ANGLE α vs KNEE BEND φ', 2.8, { bold: true });
  b.rect(x, y, w, h, { width: 0.3 });
  const [p0, p1] = [Math.min(0, r.kneeBendMinDeg), Math.max(120, r.kneeBendMaxDeg)];
  const [v0, v1] = linkage ? [0, 180] : [Math.floor(Math.min(0, a.sweep.alphaMin) / 30) * 30, Math.ceil(Math.max(180, a.sweep.alphaMax) / 30) * 30];
  const X = (phi: number) => x + ((phi - p0) / (p1 - p0)) * w;
  const Y = (mu: number) => y + h - ((mu - v0) / (v1 - v0)) * h;
  for (let mu = v0; mu <= v1; mu += 30) {
    b.line([x, Y(mu)], [x + w, Y(mu)], { width: 0.1, color: '#d5dae1' });
    b.text([x - 1.5, Y(mu) + 0.9], `${mu}`, 2, { anchor: 'end', color: '#5a6472' });
  }
  for (let phi = Math.ceil(p0 / 15) * 15; phi <= p1; phi += 15) {
    b.line([X(phi), y], [X(phi), y + h], { width: 0.1, color: '#d5dae1' });
    b.text([X(phi), y + h + 3.5], `${phi}`, 2, { anchor: 'middle', color: '#5a6472' });
  }
  b.text([x + w / 2, y + h + 7.5], 'φ knee bend (°)', 2.2, { anchor: 'middle' });
  b.text([x - 7, y + h / 2], linkage ? 'μ (°)' : 'α (°)', 2.2, { anchor: 'middle', rotate: 90 });
  if (linkage) {
    b.rect(X(r.kneeBendMinDeg), Y(r.muMaxDeg), X(r.kneeBendMaxDeg) - X(r.kneeBendMinDeg), Y(r.muMinDeg) - Y(r.muMaxDeg), {
      width: 0.2,
      color: OK,
      dash: [1.5, 1],
    });
  }
  const colors = ['#c46a00', BLUE, KNEE];
  [r.hipMinDeg, (r.hipMinDeg + r.hipMaxDeg) / 2, r.hipMaxDeg].forEach((t2, i) => {
    const pts: Pt[] = [];
    for (let phi = p0; phi <= p1 + 1e-9; phi += 2) {
      const mu = value(poseFromAngles(a.design, t2, t2 + phi));
      if (mu != null) pts.push([X(phi), Y(mu)]);
    }
    if (pts.length > 1) b.poly(pts, { color: colors[i], width: 0.45 });
    b.line([x + w - 36, y + 4 + i * 4], [x + w - 30, y + 4 + i * 4], { color: colors[i], width: 0.6 });
    b.text([x + w - 29, y + 4.9 + i * 4], `θ2 = ${sgn(t2, 0)}°`, 2.1);
  });
}

/** Six drive-specific rows for the parameter table. */
function driveRows(a: LegAnalysis): string[][] {
  const d = a.effective;
  if (d.kneeDrive === 'belt' && a.belt) {
    const bt = a.belt;
    return [
      ['Pulleys servo : knee', `${d.servoPulleyTeeth}T : ${d.kneePulleyTeeth}T (i = ${f1(bt.ratio, 2)})`],
      ['Pitch diameters', `⌀${f1(bt.servoRadiusMm * 2)} / ⌀${f1(bt.kneeRadiusMm * 2)} mm`],
      ['Belt', `${f1(d.beltPitchMm, 0)} mm pitch × ${f1(d.beltWidthMm, 0)} mm`],
      ['Belt loop · centres', `${bt.teeth}T (${f1(bt.lengthMm)} mm) · C ${f1(bt.centreMm)} mm`],
      ['Belt allowable · peak', `${f1(d.beltAllowableN, 0)} N · ${f1(a.driveForceMaxN * a.requirements.safetyFactor, 0)} N ×SF`],
      ['Belt plane offset', `${f1(d.linkageOffsetMm)} mm`],
    ];
  }
  if (d.kneeDrive === 'direct') {
    return [
      ['Knee servo', 'On thigh at the knee axis'],
      ['Servo α', 'α = φ (relative knee bend)'],
      ['Servo plane offset', `${f1(d.linkageOffsetMm)} mm`],
      ['Swinging servo mass', `${f1(a.servo.massG, 0)} g at the knee`],
      ['Leg mass (swinging)', `${f1(a.inertia.massG, 0)} g`],
      ['Hip inertia (walk)', `${f1(a.inertia.hipKgCm2, 2)} kg·cm²`],
    ];
  }
  return [
    ['Crank r1', `${f1(d.crankMm)} mm`],
    ['Lever r2', `${f1(d.leverMm)} mm`],
    ['Pushrod Lc', `${f1(d.couplerMm)} mm`],
    ['Crank index γ0', deg(d.crankIndexDeg)],
    ['Knee servo X, Z', `${f1(d.kneeServoXMm)}, ${f1(d.kneeServoZMm)} mm`],
    ['Pushrod plane offset', `${f1(d.linkageOffsetMm)} mm`],
  ];
}

/** The same leg with each knee drive, for the trade-off table. */
function calcSheet(a: LegAnalysis, opts: SheetOptions): Sheet {
  const [w, h] = PAPER.A3;
  const b = new SheetBuilder();
  frame(b, w, h);
  const d = a.effective;
  const r = a.requirements;
  const sv = a.servo;
  b.text([15, 17], 'DESIGN PARAMETERS', 3, { bold: true });
  b.table(15, 20, [52, 38], [
    ['Parameter', 'Value'],
    ['Knee drive', KNEE_DRIVES[d.kneeDrive].short + (d.kneeDrive === 'linkage' ? (d.parallelogram ? ' (parallelogram)' : ' (general)') : '')],
    ['Thigh L1', `${f1(d.thighMm)} mm`],
    ['Shin L2', `${f1(d.shinMm)} mm`],
    ...driveRows(a),
    ['Roll axis → leg plane', `${f1(d.hipRollOffsetMm)} mm`],
    ['Foot ⌀', `${f1(d.footDiameterMm)} mm`],
  ], { header: true });
  b.text([112, 17], 'REQUIREMENTS', 3, { bold: true });
  b.table(112, 20, [54, 42], [
    ['Requirement', 'Value'],
    ['Robot mass', `${f1(r.massKg, 2)} kg`],
    ['Stance legs · force', `${r.stanceLegs} · ${f1(a.legForceKgf, 2)} kgf/leg`],
    ['Safety factor · swing time', `× ${f1(r.safetyFactor, 2)} · ${f1(r.swingTimeS, 2)} s`],
    ['Hip swing θ2', `${sgn(r.hipMinDeg, 0)}° … ${sgn(r.hipMaxDeg, 0)}°`],
    ['Knee bend φ', `${f1(r.kneeBendMinDeg, 0)}° … ${f1(r.kneeBendMaxDeg, 0)}°`],
    r.legDof === 3
      ? ['Hip roll θ1 · loaded', `${sgn(r.rollMinDeg, 0)}° … ${sgn(r.rollMaxDeg, 0)}° · ±${f1(r.rollStanceDeg, 0)}°`]
      : ['Leg DOF', '2 (pitch–pitch, no roll)'],
    ['Tall / walk / crouch', `${f1(r.tallHeightMm)} / ${f1(r.walkHeightMm)} / ${f1(r.crouchHeightMm)}`],
    ['Stride · centre', `${f1(r.strideMm)} · ${sgn(r.strideCenterMm)} mm`],
    ['μ window', d.kneeDrive === 'linkage' ? `${r.muMinDeg}° … ${r.muMaxDeg}°` : 'n/a (no linkage)'],
    ['Max leg length', r.maxLegLengthMm > 0 ? `${f1(r.maxLegLengthMm)} mm` : 'no limit'],
    ['Torque sizing', r.sizing === 'doc' ? 'Spec §7 (conservative)' : 'Exact virtual work'],
  ], { header: true });
  b.text([215, 17], 'SERVO (LIBRARY)', 3, { bold: true });
  b.table(215, 20, [44, 151], [
    ['Field', sv.name],
    ['Maker · type', `${sv.maker} · ${sv.kind} · ${sv.gears} gears`],
    ['Rating', `${f1(sv.rating.stallKgCm, 1)} kg·cm @ ${f1(sv.rating.voltageV, 1)} V · ${f1(sv.rating.speedSecPer60, 2)} s/60°`],
    ['Travel · safe', `${sv.travelDeg}° · ${sv.safeDeg}° · pulses ${sv.pulseUs.min}–${sv.pulseUs.max} µs`],
    ['Body L × W × H', `${f1(sv.body.lengthMm)} × ${f1(sv.body.widthMm)} × ${f1(sv.body.heightMm)} mm · ${f1(sv.massG, 0)} g`],
    ['Mounting tabs', sv.flange.thicknessMm > 0 ? `${f1(sv.flange.lengthMm)} mm long, ${f1(sv.flange.thicknessMm)} thick, ${f1(sv.flange.heightFromBaseMm)} above base` : 'none (threaded body)'],
    ['Holes', `⌀${f1(sv.mountingHoles.diameterMm)} at ${f1(sv.mountingHoles.pitchXMm)} × ${f1(sv.mountingHoles.pitchYMm)} mm`],
    ['Shaft', `${f1(sv.shaft.fromEndMm)} mm from end · ${sv.shaft.spline} ⌀${f1(sv.shaft.splineDiameterMm)} · +${f1(sv.shaft.heightAboveBodyMm)} mm`],
    ['Horn', sv.horn ? `${sv.horn.type} ⌀${f1(sv.horn.diameterMm)} × ${f1(sv.horn.thicknessMm)} mm` : '—'],
  ], { header: true });

  b.text([15, 87], 'KEY POSTURES', 3, { bold: true });
  b.table(15, 90, [30, 16, 16, 14, 14, 14, 16, 13, 14, 14, 20, 20, 18], [
    ['Posture', 'Foot X', 'Height', 'θ2', 'φ', 'θ3', 'α knee', 'μ', 'k_a', 'k_h', 'Hip kg·cm', 'Knee kg·cm', d.kneeDrive === 'belt' ? (d.beltKind === 'cable' ? 'Cable N' : 'Belt N') : d.kneeDrive === 'linkage' ? 'Rod N' : '—'],
    ...a.postures.map((p) => [
      p.label + (p.stance ? '' : ' *'),
      f1(p.target[0]),
      f1(-p.target[1]),
      f1(p.pose.theta2),
      f1(p.pose.phi),
      f1(p.pose.theta3),
      f1(p.pose.alpha),
      f1(p.pose.mu),
      f1(p.ka, 2),
      f1(p.kh, 2),
      f1(p.hipKgCm, 2),
      f1(p.kneeKgCm, 2),
      f1(p.driveForceN, 0),
    ]),
  ], { header: true, rowH: 4.3 });
  b.text([15, 124], '* not a stance pose — chassis rests on belly pads; excluded from torque sizing. Torques are static (no safety factor).', 2.1, { color: '#5a6472' });

  b.text([15, 133], 'DESIGN CHECKS', 3, { bold: true });
  b.table(15, 136, [62, 70, 74, 20], [
    ['Check', 'Value', 'Limit', 'Result'],
    ...a.checks.map((c) => [c.label, c.value, c.limit, c.level === 'ok' ? 'OK' : c.level === 'warn' ? 'CHECK' : 'FAIL']),
  ], { header: true, size: 2.3, rowH: Math.min(4.75, 104 / (a.checks.length + 1)) });

  muChart(b, a, 262, 96, 140, 70);

  const cal = a.calibration;
  let y = 188;
  b.text([255, y], 'SERVO CALIBRATION (50 Hz PWM)', 3, { bold: true });
  const lines = [
    `Pulse per degree k = ${f1(cal.usPerDeg, 3)} µs/° (${sv.pulseUs.min}–${sv.pulseUs.max} µs over ${sv.travelDeg}°).`,
    `Hip: pulse = ${sv.pulseUs.center} + (θ2 ${cal.hipCenterDeg >= 0 ? '−' : '+'} ${f1(Math.abs(cal.hipCenterDeg))}°) · k  → horn centred at θ2 = ${f1(cal.hipCenterDeg)}°.`,
    `Knee: pulse = ${sv.pulseUs.center} + (α ${cal.kneeCenterDeg >= 0 ? '−' : '+'} ${f1(Math.abs(cal.kneeCenterDeg))}°) · k  → horn centred at α = ${f1(cal.kneeCenterDeg)}°.`,
    d.kneeDrive === 'belt'
      ? `Belt i = ${f1(a.belt?.ratio ?? 1, 2)}: α = θ2 + i·(θ3 − θ2)${(a.belt?.ratio ?? 1) === 1 ? ', i.e. α tracks θ3 1:1' : ''}.`
      : d.kneeDrive === 'direct'
        ? 'Direct: α = θ3 − θ2 (servo rides on the thigh), so the knee pulse depends on φ only.'
        : d.parallelogram
          ? `Parallelogram: α tracks θ3 1:1, so centre the knee horn at θ3 = ${f1((cal.kneeClampDeg[0] + cal.kneeClampDeg[1]) / 2)}°.`
          : 'General linkage: convert θ3 → α with the linkage solve before writing pulses.',
    `Clamps: ${f1(cal.hipClampDeg[0])}° ≤ θ2 ≤ ${f1(cal.hipClampDeg[1])}°,  ${f1(cal.kneeClampDeg[0])}° ≤ θ3 ≤ ${f1(cal.kneeClampDeg[1])}°,`,
    `            ${f1(cal.kneeBendClampDeg[0])}° ≤ θ3 − θ2 ≤ ${f1(cal.kneeBendClampDeg[1])}°${d.kneeDrive === 'linkage' ? ' (keeps the pushrod out of toggle)' : ''}.`,
    'Mirrored (left / right) legs: reverse the servo sign and offsets; verify positive directions before load.',
    `IK: D = √(X²+Z²) clamped to [|L1−L2|+${f1(r.reachMarginMm, 0)}, L1+L2−${f1(r.reachMarginMm, 0)}]; φ = acos((D²−L1²−L2²)/(2·L1·L2)).`,
  ];
  for (const l of lines) {
    y += 6;
    b.text([255, y], l, 2.3);
  }
  titleBlock(b, a, opts, 2, 'CALCULATIONS & SERVO SETUP', '—');
  return { title: 'Calculations', widthMm: w, heightMm: h, prims: b.prims };
}

function toPaper(sheet: Sheet, paper: 'A3' | 'A4'): Sheet {
  if (paper === 'A3') return sheet;
  const k = PAPER.A4[0] / PAPER.A3[0];
  const S = (p: Pt): Pt => [p[0] * k, p[1] * k];
  return {
    ...sheet,
    widthMm: PAPER.A4[0],
    heightMm: PAPER.A4[1],
    prims: sheet.prims.map((p) => {
      switch (p.kind) {
        case 'line':
          return { ...p, a: S(p.a), b: S(p.b), width: (p.width ?? 0.35) * k, dash: p.dash?.map((v) => v * k) };
        case 'poly':
          return { ...p, pts: p.pts.map(S), width: (p.width ?? 0.35) * k, dash: p.dash?.map((v) => v * k) };
        case 'circle':
          return { ...p, c: S(p.c), r: p.r * k, width: (p.width ?? 0.35) * k, dash: p.dash?.map((v) => v * k) };
        case 'text':
          return { ...p, at: S(p.at), size: p.size * k };
      }
    }),
  };
}

/** k_a (solid) and k_h (dashed) vs knee bend at three hip angles. */
function kChart(b: SheetBuilder, a: LegAnalysis, x: number, y: number, w: number, h: number) {
  const r = a.requirements;
  b.text([x, y - 3], 'VELOCITY RATIOS  φ̇ = k_h·θ̇2 + k_a·α̇  vs KNEE BEND φ', 2.8, { bold: true });
  b.rect(x, y, w, h, { width: 0.3 });
  const [p0, p1] = [r.kneeBendMinDeg, r.kneeBendMaxDeg];
  const hips = [r.hipMinDeg, (r.hipMinDeg + r.hipMaxDeg) / 2, r.hipMaxDeg];
  const curves = hips.map((t2) => {
    const ka: Pt[] = [];
    const kh: Pt[] = [];
    for (let phi = p0; phi <= p1 + 1e-9; phi += 2) {
      const pose = poseFromAngles(a.design, t2, t2 + phi);
      const tr = transmission(a.design, t2, t2 + phi, pose.alpha);
      if (tr) {
        ka.push([phi, tr.ka]);
        kh.push([phi, tr.kh]);
      }
    }
    return { ka, kh };
  });
  const vals = curves.flatMap((c) => [...c.ka, ...c.kh].map((p) => p[1]));
  const v0 = Math.floor(Math.min(-1, ...vals) * 2) / 2;
  const v1 = Math.ceil(Math.max(1, ...vals) * 2) / 2;
  const X = (phi: number) => x + ((phi - p0) / Math.max(1e-9, p1 - p0)) * w;
  const Y = (v: number) => y + h - ((v - v0) / Math.max(1e-9, v1 - v0)) * h;
  const step = v1 - v0 > 4 ? 1 : 0.5;
  for (let v = v0; v <= v1 + 1e-9; v += step) {
    b.line([x, Y(v)], [x + w, Y(v)], { width: v === 0 ? 0.25 : 0.1, color: v === 0 ? GHOST : '#d5dae1' });
    b.text([x - 1.5, Y(v) + 0.9], v.toFixed(1), 2, { anchor: 'end', color: '#5a6472' });
  }
  for (let phi = Math.ceil(p0 / 15) * 15; phi <= p1; phi += 15) {
    b.line([X(phi), y], [X(phi), y + h], { width: 0.1, color: '#d5dae1' });
    b.text([X(phi), y + h + 3.5], `${phi}`, 2, { anchor: 'middle', color: '#5a6472' });
  }
  b.text([x + w / 2, y + h + 7.5], 'φ knee bend (°)', 2.2, { anchor: 'middle' });
  const colors = ['#c46a00', BLUE, KNEE];
  curves.forEach((c, i) => {
    const map = (pts: Pt[]) => pts.map(([phi, v]) => [X(phi), Y(v)] as Pt);
    if (c.ka.length > 1) b.poly(map(c.ka), { color: colors[i], width: 0.45 });
    if (c.kh.length > 1) b.poly(map(c.kh), { color: colors[i], width: 0.35, dash: [1.4, 0.9] });
    b.line([x + w - 36, y + 4 + i * 4], [x + w - 30, y + 4 + i * 4], { color: colors[i], width: 0.6 });
    b.text([x + w - 29, y + 4.9 + i * 4], `θ2 = ${sgn(hips[i], 0)}°`, 2.1);
  });
  b.text([x + 2, y + 4.9], 'solid k_a · dashed k_h', 2.1, { color: '#5a6472' });
}

const OPTION_CRITERIA: string[][] = [
  ['Criterion', 'A — servo at knee', 'B — offset pushrod', 'C — coaxial 4-bar', 'D — belt / cable'],
  ['Moving distal mass', 'Higher', 'Lower', 'Lower', 'Lower (belt + pulley)'],
  ['CAD simplicity', 'Easiest', 'More complex', 'Medium; coaxial packaging', 'Medium; tensioner'],
  ['Control math', 'Simple (α = φ)', 'Coupled, nonlinear', 'Simplest if parallelogram', 'Linear (ratio i)'],
  ['Backlash sources', 'Fewest joints', 'More pivots', 'More pivots', 'Belt stretch / cable creep'],
  ['Servo accessibility', 'Knee exposed', 'Near chassis', 'Near hip', 'Near hip'],
  ['Best reason to choose', 'Rapid V1 validation', 'Low inertia, flexible layout', 'Low inertia, clear mapping', 'Low inertia, ratio freedom'],
];

function optionsSheet(a: LegAnalysis, opts: SheetOptions): Sheet {
  const [w, h] = PAPER.A3;
  const b = new SheetBuilder();
  frame(b, w, h);
  const r = a.requirements;
  const sf = r.safetyFactor;
  const options = compareOptions(a.design, r, a.servo);
  b.text([15, 17], 'KNEE ACTUATION OPTIONS (Q1 §1 / §8) — same leg, servo and requirements', 3, { bold: true });
  b.table(15, 20, [10, 58, 13, 9, 60, 24, 16, 16, 20, 22, 26], [
    ['Opt', 'Mechanism', 'Pivots', 'M', 'Angle mapping', 'Knee kg·cm ×SF', 'Travel', 'Swing g', 'I kg·cm²', 'Hip/knee °/s', 'Result'],
    ...options.map(({ option, mechanism: m, analysis: c, current }) => [
      option + (current ? ' ◄' : ''),
      m.name,
      String(m.pivots),
      m.mobility == null ? '—' : String(m.mobility),
      m.mapping,
      f1(c.kneeRequiredKgCm, 2),
      `${f1(c.kneeSpanDeg, 0)}°`,
      f1(c.inertia.massG, 0),
      f1(c.inertia.hipKgCm2, 2),
      `${f1(c.speed.hipDegS, 0)} / ${f1(c.speed.kneeDegS, 0)}`,
      c.passed ? 'PASS' : `${c.checks.filter((k) => k.level === 'fail').length} FAIL`,
    ]),
  ], { header: true });
  const bVar = options.find((o) => o.option === 'B')!;
  b.text(
    [15, 49],
    `◄ current design. Other rows are variants of it${bVar.current ? '' : ` (B: knee servo at X ${sgn(bVar.design.kneeServoXMm, 0)}, Z ${sgn(bVar.design.kneeServoZMm, 0)} mm, γ0 ${f1(bVar.design.crankIndexDeg, 0)}°, Lc = |K − S| = ${f1(bVar.design.couplerMm)} mm at walk)`}. M = 3(N − 1) − 2J; belt / cable is not a rigid loop.`,
    2.1,
    { color: '#5a6472' }
  );

  b.text([15, 60], 'DECISION CRITERIA (Q1 §12 — confirm with measured margins)', 3, { bold: true });
  b.table(15, 63, [34, 38, 42, 44, 44], OPTION_CRITERIA, { header: true, size: 2.3, rowH: 4.4 });
  const order = [
    'Prototype order: A first to establish joint angles, loads and foot path; then B to keep the knee servo',
    'on the chassis with free pivot placement, or C for a coaxial, predictable parallelogram mapping.',
    'Choose only after measuring torque / thermal margin, singularity distance, inertia, clearance and robustness.',
  ];
  order.forEach((l, i) => b.text([15, 100 + i * 4.6], l, 2.3));

  kChart(b, a, 240, 63, 165, 50);

  // Structure (Q1 §8)
  const st = a.structure;
  const d = a.effective;
  const sfS = r.structSafetyFactor;
  const res = (v: number) => (v >= sfS ? 'OK' : 'FAIL');
  b.text([15, 128], 'STRUCTURE (Q1 §8) — static stance loads, solid rectangular section', 3, { bold: true });
  b.table(15, 131, [30, 30, 44, 24, 26, 16, 16], [
    ['Item', 'Load', 'Section / pin', 'Stress MPa', 'Allowable', 'SF', 'Result'],
    ['Thigh bending', `M ${f1(st.thighMomentNmm, 0)} N·mm`, `${f1(d.linkSectionWMm)} × ${f1(d.linkSectionHMm)} mm`, f1(st.thighStressMPa, 2), `${f1(r.allowableStressMPa)} MPa`, f1(st.thighSF), res(st.thighSF)],
    ['Shin bending', `M ${f1(st.shinMomentNmm, 0)} N·mm`, `${f1(d.linkSectionWMm)} × ${f1(d.linkSectionHMm)} mm`, f1(st.shinStressMPa, 2), `${f1(r.allowableStressMPa)} MPa`, f1(st.shinSF), res(st.shinSF)],
    ['Knee pin bearing', `F ${f1(st.kneePinN, 1)} N`, `⌀${f1(d.pinDiameterMm)} × ${f1(d.pinContactMm)} mm`, f1(st.kneePinMPa, 2), `${f1(r.allowableBearingMPa)} MPa`, f1(st.pinSF), res(st.pinSF)],
    [d.kneeDrive === 'linkage' ? 'Rod pin bearing' : d.kneeDrive === 'belt' ? 'Pulley pin bearing' : 'Drive pin', `F ${f1(st.drivePinN, 1)} N`, `⌀${f1(d.pinDiameterMm)} × ${f1(d.pinContactMm)} mm`, f1(st.drivePinMPa, 2), `${f1(r.allowableBearingMPa)} MPa`, '', ''],
  ], { header: true });
  b.text([15, 159], `σ = 6M / (w·h²), p = F / (d·t); required SF_struct ≥ ${f1(sfS)}. Allowables are placeholders for printed parts across layers.`, 2.1, { color: '#5a6472' });

  // Swing, gravity, speed, power (Q1 §4.3, §8)
  const g = a.gravity;
  const sp = a.speed;
  const pw = a.power;
  b.text([210, 128], 'SWING, GRAVITY & POWER (Q1 §4.3 / §8)', 3, { bold: true });
  b.table(210, 131, [62, 30, 30, 58], [
    ['Quantity', 'Hip', 'Knee', 'Limit / note'],
    ['Gravity joint torque (apex)', `${f1(g.hipJointKgCm, 2)} kg·cm`, `${f1(g.kneeJointKgCm, 2)} kg·cm`, 'knee: shin + foot only'],
    ['Gravity at servo ×SF', f1(g.hipKgCm * sf, 2), f1(g.kneeKgCm * sf, 2), `≤ ${f1(a.servo.stallKgCm * a.servo.maxStaticRatio, 1)} kg·cm`],
    ['Inertial swing torque', f1(a.hipSwingKgCm, 2), '—', `I ${f1(a.inertia.hipKgCm2, 2)} kg·cm²`],
    ['Peak servo speed', `${f1(sp.hipDegS, 0)} °/s`, `${f1(sp.kneeDegS, 0)} °/s`, `≤ ${f1(sp.servoDegS, 0)} °/s no-load`],
    ['Peak mechanical power τ·ω', `${f1(sp.hipPowerW, 2)} W`, `${f1(sp.kneePowerW, 2)} W`, 'swing only; not electrical'],
    ['Swing time · step height', `${f1(r.swingTimeS, 2)} s`, `${f1(r.stepHeightMm, 0)} mm`, 'push-off → apex → touchdown'],
    ['Battery energy · runtime', `${f1(pw.energyWh, 1)} Wh`, `${f1(pw.runtimeMin, 0)} min`, `${f1(r.batteryVoltageV, 1)} V · ${f1(r.batteryCapacityAh, 2)} Ah · ${f1(r.averagePowerW, 0)} W`],
  ], { header: true });

  let y = 180;
  b.text([15, y], 'NOTES', 3, { bold: true });
  const lines = [
    `1. Current knee actuation: option ${a.mechanism.option}, ${a.mechanism.name}; ${a.mechanism.mapping}.`,
    '2. Transmission: φ̇ = k_h·θ̇2 + k_a·α̇ → τ_m,h = τ_h + k_h·τ_k, τ_m,k = k_a·τ_k / η. Joint torques τ = Jᵀ F from the foot reaction.',
    `3. Efficiencies η: direct ${f1(r.etaDirect, 2)}, linkage ${f1(r.etaLinkage, 2)}, belt / cable ${f1(r.etaBelt, 2)}. Replace with measured values.`,
    '4. Speeds use a triangular velocity profile on each half of the swing: ω_peak = 4Δ / T. Servo speed drops under load.',
    '5. Near-singularity: keep |k_a| bounded (μ away from 0° / 180°) across the full sweep — Q1 §11 critical test for B / C.',
    '6. Mirrored legs: reverse servo signs and horn offsets; validate positive directions in simulation before load.',
    '7. Quasi-static design aid. Dynamic gait, contact and full multibody M(q) effects need simulation (MuJoCo) and testing.',
  ];
  for (const l of lines) {
    y += 6;
    b.text([15, y], l, 2.3);
  }
  titleBlock(b, a, opts, 3, 'KNEE ACTUATION OPTIONS & STRUCTURE', '—');
  return { title: 'Options & structure', widthMm: w, heightMm: h, prims: b.prims };
}

export function buildLegSheets(a: LegAnalysis, opts: SheetOptions): Sheet[] {
  const sheets = [assemblySheet(a, opts), calcSheet(a, opts), optionsSheet(a, opts)];
  if (opts.paper === 'A4') {
    // A4 is A3 scaled by 1/√2: rescale and restate the view scale.
    const k = PAPER.A4[0] / PAPER.A3[0];
    return sheets.map((s, i) => (i === 0 ? restateScale(toPaper(s, 'A4'), k) : toPaper(s, 'A4')));
  }
  return sheets;
}

/** After an A4 rescale, rewrite "Scale 1:n" labels to the true paper scale. */
function restateScale(sheet: Sheet, k: number): Sheet {
  const fix = (text: string) =>
    text.replace(/(\d+(?:\.\d+)?):(\d+(?:\.\d+)?)/g, (m, a: string, b: string) => {
      const s = (Number(a) / Number(b)) * k;
      return Number.isFinite(s) && s > 0 ? scaleLabel(s) : m;
    });
  return {
    ...sheet,
    prims: sheet.prims.map((p) => (p.kind === 'text' && (p.text.startsWith('Scale ') || /^\d+(\.\d+)?:\d/.test(p.text)) ? { ...p, text: fix(p.text) } : p)),
  };
}


