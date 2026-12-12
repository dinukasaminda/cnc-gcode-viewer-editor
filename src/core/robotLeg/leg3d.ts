/**
 * Simple 3D assembly of a leg design for the orbit viewer: printed links as
 * boxes with pivot bosses, servo bodies with mounting tabs, the knee drive
 * (crank / rod / rocker, belt or cable with pulleys, or a knee-mounted servo)
 * and the foot. Schematic, not CAD: sizes come from the design and the servo
 * library; brackets and fasteners are not modelled.
 *
 * World axes (viewer, Y up): X forward, Y up, Z outboard. The ground (walk
 * height) sits at Y = 0, so the hip is at Y = walkHeight.
 */
import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import {
  KNEE_BAR_WIDTH_MM,
  dir,
  driveRadii,
  hasPushrod,
  hubBossRadius,
  poseFromAngles,
  type LegAnalysis,
  type LegPose,
  type ServoWindow,
  type Vec2,
} from './model.ts';

export interface LegPart3D {
  id: string;
  label: string;
  color: number;
  geometry: THREE.BufferGeometry;
}

export const LEG_3D_COLORS = {
  link: 0xd9dde3,
  hipServo: 0x1f4e8c,
  kneeServo: 0x0b6e8a,
  drive: 0xc46a00,
  crank: 0xe08a1e,
  bars: 0x7a4fc9,
  foot: 0x3a3f46,
  pin: 0x8a929c,
  chassis: 0xb9c2cc,
  hipLimit: 0x4dabf7,
  kneeLimit: 0x22b8cf,
  rollLimit: 0xcc5de8,
  travelUsed: 0x2f9e44,
  travelOver: 0xe03131,
} as const;

export interface Leg3DOptions {
  /** Draw each servo's rotation limit as an arc, with the travel the leg uses on it. */
  servoLimits?: boolean;
}

/** Pitch angle (dir() convention: 0 = down, +90 = back) of a leg-plane vector. */
const pitchOf = (v: Vec2) => (Math.atan2(-v[0], -v[1]) * 180) / Math.PI;

/** Builds the leg at a pose (θ2 hip pitch, θ3 shin world angle). */
export function buildLeg3D(a: LegAnalysis, theta2: number, theta3: number, opts: Leg3DOptions = {}): LegPart3D[] {
  const d = a.effective;
  const sv = a.servo;
  const pose: LegPose = poseFromAngles(a.design, theta2, theta3);
  const ground = a.requirements.walkHeightMm;
  const at = (p: Vec2, z: number) => new THREE.Vector3(p[0], p[1] + ground, z);

  const W = Math.max(2, d.linkSectionWMm);
  const H = Math.max(2, d.linkSectionHMm);
  const pin = Math.max(1, d.pinDiameterMm);
  const thighZ = 0;
  // Knee drive on the chassis side (inboard) or the far side (outboard).
  const inboard = d.kneeServoSide === 'inboard' && d.kneeDrive !== 'direct';
  const ds = inboard ? -1 : 1;
  const tr = a.transfer;
  const shinZ = inboard ? W + 1.5 : -(W + 1.5);
  const driveZ = ds * Math.max(d.linkageOffsetMm, W / 2 + 3);
  // Inboard: gear (or bar) plane behind the drive plane, both servo faces behind that on the chassis.
  const bars = tr?.kind === 'bars';
  const gearZ = tr ? (bars ? driveZ - 4 : driveZ - 4 - tr.faceMm / 2) : driveZ;
  // Bars: one double lever plane, bars just inboard of it (both bars on opposite sides of the line of centres).
  const faceIn = tr ? (bars ? gearZ - 5 : gearZ - tr.faceMm / 2 - 1) : driveZ - 4;

  const groups = new Map<string, { label: string; color: number; geos: THREE.BufferGeometry[] }>();
  const add = (id: string, label: string, color: number, g: THREE.BufferGeometry) => {
    const e = groups.get(id) ?? { label, color, geos: [] };
    e.geos.push(g.index ? g.toNonIndexed() : g);
    groups.set(id, e);
  };

  /** Box spanning a→b in the leg plane at lateral z: `depth` in-plane, `thick` along Z. */
  const bar = (p: Vec2, q: Vec2, z: number, depth: number, thick: number) => {
    const a3 = at(p, z);
    const b3 = at(q, z);
    const len = a3.distanceTo(b3);
    const g = new THREE.BoxGeometry(Math.max(len, 0.01), depth, thick);
    g.rotateZ(Math.atan2(b3.y - a3.y, b3.x - a3.x));
    g.translate((a3.x + b3.x) / 2, (a3.y + b3.y) / 2, z);
    return g;
  };
  /** Cylinder along Z centred on a point in the leg plane. */
  const disc = (p: Vec2, z: number, r: number, thick: number, seg = 28) => {
    const g = new THREE.CylinderGeometry(r, r, thick, seg);
    g.rotateX(Math.PI / 2);
    const c = at(p, z);
    g.translate(c.x, c.y, z);
    return g;
  };
  /** Flat plate through leg-plane corners (rounded by pin bosses elsewhere), `thick` along Z. */
  const prism = (pts: Vec2[], z: number, thick: number) => {
    const shape = new THREE.Shape(pts.map((p) => new THREE.Vector2(p[0], p[1] + ground)));
    const g = new THREE.ExtrudeGeometry(shape, { depth: thick, bevelEnabled: false });
    g.translate(0, 0, z - thick / 2);
    return g;
  };
  /** Spur gear (pitch radius m·z / 2) along Z at a point, rotated by `rot` rad. */
  const gear = (p: Vec2, z: number, teeth: number, module: number, face: number, rot: number) => {
    const rp = (module * teeth) / 2;
    const ra = rp + module;
    const rf = Math.max(1, rp - 1.25 * module);
    const pitch = (2 * Math.PI) / teeth;
    const shape = new THREE.Shape();
    const pt = (r: number, ang: number) => [r * Math.cos(ang + rot), r * Math.sin(ang + rot)] as const;
    for (let i = 0; i < teeth; i++) {
      const a0 = i * pitch;
      const seq: [number, number][] = [
        [rf, a0],
        [rf, a0 + 0.2 * pitch],
        [ra, a0 + 0.35 * pitch],
        [ra, a0 + 0.55 * pitch],
        [rf, a0 + 0.7 * pitch],
      ];
      seq.forEach(([r, ang], k) => {
        const [x, y] = pt(r, ang);
        if (i === 0 && k === 0) shape.moveTo(x, y);
        else shape.lineTo(x, y);
      });
    }
    shape.closePath();
    const bore = new THREE.Path();
    bore.absarc(0, 0, Math.min(rf * 0.5, 4), 0, Math.PI * 2, true);
    shape.holes.push(bore);
    const g = new THREE.ExtrudeGeometry(shape, { depth: face, bevelEnabled: false, curveSegments: 12 });
    const c = at(p, z);
    g.translate(c.x, c.y, z - face / 2);
    return g;
  };
  /** Rod (cylinder) between two 3D points. */
  const rod = (p: THREE.Vector3, q: THREE.Vector3, r: number) => {
    const len = p.distanceTo(q);
    const g = new THREE.CylinderGeometry(r, r, Math.max(len, 0.01), 14);
    const dir = q.clone().sub(p).normalize();
    g.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 1, 0), dir));
    g.translate((p.x + q.x) / 2, (p.y + q.y) / 2, (p.z + q.z) / 2);
    return g;
  };
  /**
   * Servo body: shaft at `shaft` (leg plane), body extending along `bodyDeg`
   * (CCW from +X in the X–Z plane), output face at `faceZ`, body going `side`
   * (±1) along Z by its height. Includes the mounting tabs and the spline.
   */
  const servo = (id: string, label: string, color: number, shaft: Vec2, bodyDeg: number, faceZ: number, side: 1 | -1) => {
    const t = (bodyDeg * Math.PI) / 180;
    const L = sv.body.lengthMm;
    const Wd = sv.body.widthMm;
    const Ht = sv.body.heightMm;
    const along = L / 2 - sv.shaft.fromEndMm;
    const c: Vec2 = [shaft[0] + Math.cos(t) * along, shaft[1] + Math.sin(t) * along];
    const body = new THREE.BoxGeometry(L, Wd, Ht);
    body.rotateZ(t);
    const bc = at(c, faceZ + (side * Ht) / 2);
    body.translate(bc.x, bc.y, bc.z);
    add(id, label, color, body);
    if (sv.flange.thicknessMm > 0) {
      const tab = new THREE.BoxGeometry(sv.flange.lengthMm, Wd, sv.flange.thicknessMm);
      tab.rotateZ(t);
      // Tabs measured from the base (the face away from the output shaft).
      const tz = faceZ + side * (Ht - sv.flange.heightFromBaseMm - sv.flange.thicknessMm / 2);
      const tc = at(c, tz);
      tab.translate(tc.x, tc.y, tc.z);
      add(id, label, color, tab);
    }
    add(id, label, color, disc(shaft, faceZ - (side * sv.shaft.heightAboveBodyMm) / 2, sv.shaft.splineDiameterMm / 2, sv.shaft.heightAboveBodyMm, 18));
  };

  // Chassis side plate behind the hip servo (reference only).
  const hipFace = inboard ? faceIn : thighZ - W / 2 - 1;
  const plate = new THREE.BoxGeometry(150, 60, 3);
  plate.translate(-10, ground + 12, hipFace - sv.body.heightMm - 3);
  add('chassis', 'Chassis plate (reference)', LEG_3D_COLORS.chassis, plate);

  // Hip servo: output face against the thigh, body inboard.
  servo('hipServo', 'Hip servo', LEG_3D_COLORS.hipServo, pose.hip, d.hipServoBodyDeg, hipFace, -1);
  if (inboard) {
    // Hip output extended to the thigh through the concentric knee hub (bearing).
    add('hipServo', 'Hip servo', LEG_3D_COLORS.hipServo, rod(at(pose.hip, hipFace), at(pose.hip, thighZ), sv.shaft.splineDiameterMm / 2 + 0.6));
  }
  /** Knee servo on the chassis side: gear-driven hub (C / D) or offset pivot (B). */
  const inboardKneeServo = (pivot: Vec2) => {
    if (tr && tr.kind !== 'gears') {
      const plateKind = tr.kind === 'plate';
      const label = `Knee servo (inboard, ${plateKind ? 'link to triangle plate' : tr.bars === 2 ? '2 bars' : 'bar'} 1:1)`;
      servo('kneeServo', label, LEG_3D_COLORS.kneeServo, tr.servoAt, d.kneeServoBodyDeg, faceIn, -1);
      // Double lever on the hub and on the servo: tips 180° apart, one bar each side
      // of the line of centres, so no bar ever passes the hip axis or the servo shaft.
      const t = (((pose.alpha ?? 0) + tr.phaseDeg) * Math.PI) / 180;
      const u: Vec2 = [-Math.sin(t) * tr.armMm, -Math.cos(t) * tr.armMm];
      const ends: Vec2[] = tr.bars === 2 ? [u, [-u[0], -u[1]]] : [u];
      const hubR = hubBossRadius(sv);
      const tipsOf = (c: Vec2) => ends.map((v) => [c[0] + v[0], c[1] + v[1]] as Vec2);
      const hubTips = tipsOf(pose.hip);
      const servoTips = tipsOf(tr.servoAt);
      for (let k = 0; k < ends.length; k++) {
        if (plateKind && pose.crankTip) {
          // Triangle plate on the hip axis: hub, link pin and pushrod pin in one part.
          add('crank', 'Knee hub & triangle plate', LEG_3D_COLORS.crank, prism([pose.hip, hubTips[k], pose.crankTip], gearZ, 3));
          add('crank', 'Knee hub & triangle plate', LEG_3D_COLORS.crank, disc(pose.crankTip, (gearZ + driveZ) / 2, 3, Math.abs(driveZ - gearZ) + 3));
        } else {
          add('crank', 'Knee hub & levers', LEG_3D_COLORS.crank, bar(pose.hip, hubTips[k], gearZ, 6, 3));
        }
        add('kneeServo', label, LEG_3D_COLORS.kneeServo, bar(tr.servoAt, servoTips[k], gearZ, 6, 3));
        add('kneeBars', plateKind ? 'Knee servo link' : 'Knee servo bars', LEG_3D_COLORS.bars, bar(hubTips[k], servoTips[k], gearZ - 2.75, KNEE_BAR_WIDTH_MM, 2.5));
        add('pins', 'Pins', LEG_3D_COLORS.pin, disc(hubTips[k], gearZ - 1.4, pin / 2 + 0.6, 6, 12));
        add('pins', 'Pins', LEG_3D_COLORS.pin, disc(servoTips[k], gearZ - 1.4, pin / 2 + 0.6, 6, 12));
      }
      add('crank', 'Knee hub & levers', LEG_3D_COLORS.crank, disc(pose.hip, gearZ, hubR, 3));
      add('kneeServo', label, LEG_3D_COLORS.kneeServo, disc(tr.servoAt, gearZ, 4.5, 3));
      // Hub (bearing on the hip axis) from the lever plane to the drive plane.
      add('crank', 'Knee hub & levers', LEG_3D_COLORS.crank, rod(at(pose.hip, gearZ), at(pose.hip, driveZ), hubR));
    } else if (tr) {
      const label = 'Knee servo (inboard, gear 1:1)';
      servo('kneeServo', label, LEG_3D_COLORS.kneeServo, tr.servoAt, d.kneeServoBodyDeg, faceIn, -1);
      const hubRot = ((-90 - (pose.alpha ?? 0)) * Math.PI) / 180;
      const orbit = (tr.orbitDeg * Math.PI) / 180;
      const pitch = (2 * Math.PI) / tr.teeth;
      add('crank', 'Knee hub gear', LEG_3D_COLORS.crank, gear(pose.hip, gearZ, tr.teeth, tr.module, tr.faceMm, hubRot));
      add('kneeServo', label, LEG_3D_COLORS.kneeServo, gear(tr.servoAt, gearZ, tr.teeth, tr.module, tr.faceMm, 2 * orbit + Math.PI - hubRot - 0.4 * pitch));
      // Hub tube from the gear to the drive plane.
      add('crank', 'Knee hub gear', LEG_3D_COLORS.crank, rod(at(pose.hip, gearZ), at(pose.hip, driveZ), 5));
    } else {
      servo('kneeServo', 'Knee servo (inboard)', LEG_3D_COLORS.kneeServo, pivot, d.kneeServoBodyDeg, faceIn, -1);
    }
  };

  // Thigh and shin with pivot bosses.
  add('thigh', 'Thigh', LEG_3D_COLORS.link, bar(pose.hip, pose.knee, thighZ, H, W));
  add('thigh', 'Thigh', LEG_3D_COLORS.link, disc(pose.hip, thighZ, H / 2 + 1, W));
  add('thigh', 'Thigh', LEG_3D_COLORS.link, disc(pose.knee, thighZ, H / 2 + 1, W));
  add('shin', 'Shin', LEG_3D_COLORS.link, bar(pose.knee, pose.foot, shinZ, H * 0.9, W));
  add('shin', 'Shin', LEG_3D_COLORS.link, disc(pose.knee, shinZ, H / 2 + 1, W));
  const foot = new THREE.SphereGeometry(Math.max(2, d.footDiameterMm / 2), 24, 16);
  const fc = at(pose.foot, shinZ);
  foot.translate(fc.x, fc.y, fc.z);
  add('foot', 'Foot', LEG_3D_COLORS.foot, foot);
  // Knee pin through thigh and shin.
  add('pins', 'Pins', LEG_3D_COLORS.pin, disc(pose.knee, (thighZ + shinZ) / 2, pin / 2, W * 2 + 4, 12));

  if (hasPushrod(d) && pose.crankTip) {
    const pivot = pose.crankPivot;
    const crankZ = driveZ;
    // Outboard: knee servo beyond the drive plane, output face towards the leg.
    if (inboard) inboardKneeServo(pivot);
    else servo('kneeServo', 'Knee servo', LEG_3D_COLORS.kneeServo, pivot, d.kneeServoBodyDeg, crankZ + 3 + sv.shaft.heightAboveBodyMm, 1);
    add('crank', 'Knee crank', LEG_3D_COLORS.crank, bar(pivot, pose.crankTip, crankZ, 6, 3));
    add('crank', 'Knee crank', LEG_3D_COLORS.crank, disc(pivot, crankZ, 5, 3));
    // Rocker fixed to the shin, in the drive plane (next to the leg).
    const rockerZ = crankZ - ds * 3.5;
    const rodZ = crankZ - ds * 1.75;
    const b = pose.bell;
    const driveLabel = b ? 'Bell crank, rods & rocker' : 'Rod & rocker';
    if (d.kneeLeverShape === 'triangle') {
      const web: Vec2 = [pose.knee[0] + dir(pose.theta3)[0] * d.kneeLeverWebMm, pose.knee[1] + dir(pose.theta3)[1] * d.kneeLeverWebMm];
      add('drive', driveLabel, LEG_3D_COLORS.drive, prism([pose.knee, pose.leverTip, web], rockerZ, 3));
      add('drive', driveLabel, LEG_3D_COLORS.drive, disc(web, rockerZ, 3, 3));
    } else {
      add('drive', driveLabel, LEG_3D_COLORS.drive, bar(pose.knee, pose.leverTip, rockerZ, 6, 3));
    }
    if (b) {
      // Bell crank on a pin through the thigh: triangle plate, upper and lower rods.
      add('drive', driveLabel, LEG_3D_COLORS.drive, prism([b.pivot, b.inTip, b.outTip], rockerZ, 3));
      for (const p of [b.pivot, b.inTip, b.outTip]) add('drive', driveLabel, LEG_3D_COLORS.drive, disc(p, rockerZ, 3.5, 3));
      add('pins', 'Pins', LEG_3D_COLORS.pin, disc(b.pivot, (thighZ + rockerZ) / 2, pin / 2, Math.abs(rockerZ - thighZ) + W, 12));
      add('drive', driveLabel, LEG_3D_COLORS.drive, rod(at(pose.crankTip, rodZ), at(b.inTip, rodZ), 1.6));
      add('drive', driveLabel, LEG_3D_COLORS.drive, rod(at(b.outTip, rodZ), at(pose.leverTip, rodZ), 1.6));
      for (const p of [pose.crankTip, b.inTip, b.outTip, pose.leverTip]) add('pins', 'Pins', LEG_3D_COLORS.pin, disc(p, rodZ, pin / 2 + 0.6, 7.5, 12));
    } else {
      add('drive', driveLabel, LEG_3D_COLORS.drive, rod(at(pose.crankTip, rodZ), at(pose.leverTip, rodZ), 1.6));
      add('pins', 'Pins', LEG_3D_COLORS.pin, disc(pose.crankTip, rodZ, pin / 2 + 0.6, 7.5, 12));
      add('pins', 'Pins', LEG_3D_COLORS.pin, disc(pose.leverTip, rodZ, pin / 2 + 0.6, 7.5, 12));
    }
  } else if (d.kneeDrive === 'belt') {
    const [rs, rk] = driveRadii(d);
    const bw = d.beltKind === 'cable' ? 1.2 : Math.max(2, d.beltWidthMm);
    if (inboard) inboardKneeServo(pose.hip);
    else servo('kneeServo', 'Knee servo (hip axis)', LEG_3D_COLORS.kneeServo, pose.hip, d.kneeServoBodyDeg, driveZ + bw / 2 + 2 + sv.shaft.heightAboveBodyMm, 1);
    add('crank', d.beltKind === 'cable' ? 'Servo drum' : 'Servo pulley', LEG_3D_COLORS.crank, disc(pose.hip, driveZ, rs, bw + 2));
    add('drive', d.beltKind === 'cable' ? 'Knee drum' : 'Knee pulley', LEG_3D_COLORS.drive, disc(pose.knee, driveZ, rk, bw + 2));
    // Open-belt external tangents.
    const c1 = pose.hip;
    const c2 = pose.knee;
    const dx = c2[0] - c1[0];
    const dz = c2[1] - c1[1];
    const c = Math.hypot(dx, dz);
    if (c > Math.abs(rs - rk)) {
      const u: Vec2 = [dx / c, dz / c];
      const v: Vec2 = [-u[1], u[0]];
      const cosG = (rs - rk) / c;
      const sinG = Math.sqrt(Math.max(0, 1 - cosG * cosG));
      for (const sign of [1, -1]) {
        const n: Vec2 = [u[0] * cosG + v[0] * sinG * sign, u[1] * cosG + v[1] * sinG * sign];
        const p: Vec2 = [c1[0] + n[0] * (rs + 0.6), c1[1] + n[1] * (rs + 0.6)];
        const q: Vec2 = [c2[0] + n[0] * (rk + 0.6), c2[1] + n[1] * (rk + 0.6)];
        add('belt', d.beltKind === 'cable' ? 'Cable' : 'Belt', 0x2b2b2b, bar(p, q, driveZ, 1.2, bw));
      }
    }
    // Belt wrap on each pulley (thin ring).
    for (const [p, r] of [[c1, rs], [c2, rk]] as [Vec2, number][]) {
      const ring = new THREE.TorusGeometry(r + 0.6, 0.6, 6, 40);
      const cc = at(p, driveZ);
      ring.translate(cc.x, cc.y, cc.z);
      add('belt', d.beltKind === 'cable' ? 'Cable' : 'Belt', 0x2b2b2b, ring);
    }
  } else if (d.kneeDrive === 'direct') {
    // Servo on the thigh at the knee, body back up the thigh, horn on the shin.
    const back = (Math.atan2(pose.hip[1] - pose.knee[1], pose.hip[0] - pose.knee[0]) * 180) / Math.PI;
    servo('kneeServo', 'Knee servo (on thigh)', LEG_3D_COLORS.kneeServo, pose.knee, back, thighZ + W / 2 + 1 + sv.shaft.heightAboveBodyMm, 1);
  }

  if (opts.servoLimits !== false) servoLimitArcs();

  /** Tube along an arc about c in a plane: `pt(deg, r)` gives the 3D point at an angle. */
  function arcTube(pt: (deg: number, r: number) => THREE.Vector3, r: number, a0: number, a1: number, tube: number) {
    const n = Math.max(6, Math.ceil(Math.abs(a1 - a0) / 3));
    const pts = Array.from({ length: n + 1 }, (_, i) => pt(a0 + ((a1 - a0) * i) / n, r));
    return new THREE.TubeGeometry(new THREE.CatmullRomCurve3(pts), n * 2, tube, 6, false);
  }
  /**
   * One servo: its allowed window (thin arc with end ticks) and the travel the
   * leg needs (thick arc, red past the limit). `map` turns a servo angle into
   * the drawing angle used by `pt`.
   */
  function servoArc(id: string, name: string, color: number, pt: (deg: number, r: number) => THREE.Vector3, r: number, w: ServoWindow, map: (deg: number) => number) {
    const lo = w.centerDeg - w.limitDeg / 2;
    const hi = w.centerDeg + w.limitDeg / 2;
    const label = `${name} servo limit ±${(w.limitDeg / 2).toFixed(0)}° (uses ${(w.maxDeg - w.minDeg).toFixed(0)}°)`;
    // Limit arc inside, used travel just outside it, so both stay visible.
    const ru = r + 3.5;
    add(id, label, color, arcTube(pt, r, map(lo), map(hi), 1.1));
    for (const e of [lo, hi]) add(id, label, color, rod(pt(map(e), r - 5), pt(map(e), ru + 4), 1.1));
    // Horn centre (servo neutral).
    add(id, label, color, rod(pt(map(w.centerDeg), r - 3), pt(map(w.centerDeg), r + 1.5), 0.8));
    const inLo = Math.max(lo, w.minDeg);
    const inHi = Math.min(hi, w.maxDeg);
    if (inHi > inLo) add('travelUsed', 'Servo travel used', LEG_3D_COLORS.travelUsed, arcTube(pt, ru, map(inLo), map(inHi), 1.4));
    const over: [number, number][] = [];
    if (w.minDeg < lo - 0.05) over.push([w.minDeg, Math.min(lo, w.maxDeg)]);
    if (w.maxDeg > hi + 0.05) over.push([Math.max(hi, w.minDeg), w.maxDeg]);
    for (const [o0, o1] of over) add('travelOver', 'Travel past a servo limit', LEG_3D_COLORS.travelOver, arcTube(pt, ru, map(o0), map(o1), 1.6));
  }
  function servoLimitArcs() {
    const sw = a.servoWindows;
    const inPlane = (c: Vec2, z: number) => (deg: number, r: number) => {
      const v = dir(deg);
      return at([c[0] + v[0] * r, c[1] + v[1] * r], z);
    };
    const id = (deg: number) => deg;
    // Hip: θ2 is the thigh direction, servo on the chassis at the hip axis.
    const hipR = Math.min(70, Math.max(30, d.thighMm * 0.5));
    servoArc('hipLimit', 'Hip', LEG_3D_COLORS.hipLimit, inPlane(pose.hip, thighZ + W / 2 + 1.5), hipR, sw.hip, id);
    // Knee: the servo angle α in the frame of the part it turns.
    const kw = sw.knee;
    if (kw) {
      const kz = (tr ? gearZ : driveZ) + ds * 2;
      let knee: { c: Vec2; r: number; map: (deg: number) => number; z: number } | null = null;
      if (tr && tr.kind !== 'gears') knee = { c: tr.servoAt, r: tr.armMm + 6, map: (x) => x + tr.phaseDeg, z: kz };
      else if (tr) {
        // Servo gear turns the other way to the hub; centre of the window points away from the hip.
        const away = pitchOf([tr.servoAt[0] - pose.hip[0], tr.servoAt[1] - pose.hip[1]]);
        knee = { c: tr.servoAt, r: tr.centreMm / 2 + tr.module + 5, map: (x) => away + kw.centerDeg - x, z: kz };
      } else if (d.kneeDrive === 'direct') knee = { c: pose.knee, r: 18, map: (x) => pose.theta2 + x, z: thighZ + W / 2 + 1.5 };
      else if (d.kneeDrive === 'belt') knee = { c: pose.hip, r: driveRadii(d)[0] + 8, map: id, z: kz };
      else if (hasPushrod(d)) knee = { c: pose.crankPivot, r: d.crankMm + 6, map: id, z: kz };
      if (knee) servoArc('kneeLimit', 'Knee', LEG_3D_COLORS.kneeLimit, inPlane(knee.c, knee.z), knee.r, kw, knee.map);
    }
    // Roll (3-DOF): about an X axis inboard of the leg plane, 0 = leg straight down, + = foot outboard.
    const rw = sw.roll;
    if (rw) {
      const axisZ = -d.hipRollOffsetMm;
      const hip3 = at(pose.hip, 0);
      const pt = (deg: number, r: number) => {
        const t = (deg * Math.PI) / 180;
        return new THREE.Vector3(hip3.x, hip3.y - r * Math.cos(t), axisZ + r * Math.sin(t));
      };
      servoArc('rollLimit', 'Roll', LEG_3D_COLORS.rollLimit, pt, Math.min(45, Math.max(22, d.hipRollOffsetMm + 15)), rw, id);
      add('rollLimit', 'Roll axis', LEG_3D_COLORS.rollLimit, rod(new THREE.Vector3(hip3.x - 25, hip3.y, axisZ), new THREE.Vector3(hip3.x + 25, hip3.y, axisZ), 0.8));
    }
  }

  return [...groups.entries()].map(([id, e]) => ({
    id,
    label: e.label,
    color: e.color,
    geometry: (() => {
      const g = mergeGeometries(e.geos, false) ?? e.geos[0];
      g.computeBoundingBox();
      return g;
    })(),
  }));
}
