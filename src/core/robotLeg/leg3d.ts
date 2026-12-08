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
import { driveRadii, poseFromAngles, type LegAnalysis, type LegPose, type Vec2 } from './model.ts';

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
  foot: 0x3a3f46,
  pin: 0x8a929c,
  chassis: 0xb9c2cc,
} as const;

/** Builds the leg at a pose (θ2 hip pitch, θ3 shin world angle). */
export function buildLeg3D(a: LegAnalysis, theta2: number, theta3: number): LegPart3D[] {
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
  // Inboard: gear plane behind the drive plane, both servo faces behind that on the chassis.
  const gearZ = tr ? driveZ - 4 - tr.faceMm / 2 : driveZ;
  const faceIn = tr ? gearZ - tr.faceMm / 2 - 1 : driveZ - 4;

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
    if (tr) {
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

  if (d.kneeDrive === 'linkage' && pose.crankTip) {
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
    add('drive', 'Rod & rocker', LEG_3D_COLORS.drive, bar(pose.knee, pose.leverTip, rockerZ, 6, 3));
    add('drive', 'Rod & rocker', LEG_3D_COLORS.drive, rod(at(pose.crankTip, rodZ), at(pose.leverTip, rodZ), 1.6));
    add('pins', 'Pins', LEG_3D_COLORS.pin, disc(pose.crankTip, rodZ, pin / 2 + 0.6, 7.5, 12));
    add('pins', 'Pins', LEG_3D_COLORS.pin, disc(pose.leverTip, rodZ, pin / 2 + 0.6, 7.5, 12));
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
