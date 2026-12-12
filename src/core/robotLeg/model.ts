/**
 * Quadruped leg (2-DOF pitch–pitch or 3-DOF roll–pitch–pitch) with a choice of
 * knee actuation (docs/robot-leg-calculations.md and
 * docs/Dhorix_Q1_Knee_Actuation_Options_and_Calculations.md):
 *   A direct-drive knee · B offset pushrod five-bar · C coaxial four-bar /
 *   parallelogram · D belt or cable remote drive.
 *
 * Frame: sagittal X forward, Z up, origin at the hip pitch pivot. Pitch angles
 * are measured from straight down (−Z); positive swings backward (−X).
 *   θ2 thigh angle (hip servo), θ3 shin world angle, φ = θ3 − θ2 knee bend,
 *   α knee servo crank angle (same convention).
 * With a true parallelogram (Lc = L1, r2 = r1, knee servo coaxial with the hip)
 * α tracks θ3 one-to-one, exactly as in the spec. Any other geometry is solved
 * as a general linkage, so servo placement and crank sizes can be optimized.
 */
import { SERVO_LIBRARY, resolveServo, type ServoSpec } from '../servos/library.ts';

export type { ServoSpec };
/** Library servos resolved at their highest rated voltage. */
export const SERVOS: ServoSpec[] = SERVO_LIBRARY.map((e) => resolveServo(e));

/**
 * How the knee servo drives the shin:
 *  - linkage: chassis-mounted servo, pushrod four-bar (parallelogram or general)
 *  - bellcrank: chassis-mounted servo, rod → triangular bell crank pivoting on
 *               the thigh → rod → shin lever (six-bar, two four-bar loops)
 *  - belt:    chassis-mounted servo on the hip axis, timing belt along the thigh
 *  - direct:  servo mounted at the knee on the thigh (heavier swinging leg)
 */
export type KneeDrive = 'linkage' | 'bellcrank' | 'belt' | 'direct';

export const KNEE_DRIVES: Record<KneeDrive, { label: string; short: string; note: string }> = {
  linkage: {
    label: 'Pushrod linkage, chassis servo (options B / C)',
    short: 'Pushrod linkage',
    note: 'Servo stays on the chassis; crank → rod → rocker on the shin. Coaxial with the hip it is a four-bar (C), offset it is a five-bar (B). Avoid toggle (D·P_k → 0).',
  },
  bellcrank: {
    label: 'Bell crank on the thigh, two pushrods (B / C variant)',
    short: 'Bell crank',
    note: 'Servo stays on the chassis; crank → upper rod → triangular bell crank pivoting on the thigh → lower rod → shin lever. The bell crank arm lengths set the ratio (k_a ≈ r1·b_out / (b_in·r2)) and its angle routes the rods clear of the thigh. Six-bar: check both transmission angles.',
  },
  belt: {
    label: 'Belt or cable, chassis servo (option D)',
    short: 'Belt / cable',
    note: 'Servo on the hip axis drives the knee through a timing belt or cable. Ratio trades torque for travel; adds tensioning and compliance.',
  },
  direct: {
    label: 'Direct drive, servo at the knee (option A)',
    short: 'Direct at knee',
    note: 'Simplest CAD and control, but the servo mass swings with the leg and raises hip inertia. Support the knee with a bearing, not the spline.',
  },
};

export type ActuationOption = 'A' | 'B' | 'C' | 'D';

export interface Mechanism {
  option: ActuationOption;
  name: string;
  /** Planar mobility M = 3(N − 1) − 2J (null where a belt stage is not a rigid loop). */
  links: number | null;
  joints: number | null;
  mobility: number | null;
  /** Revolute pivots in the leg (backlash sources). */
  pivots: number;
  mapping: string;
}

/** Linear density of a 6 mm GT2 fibreglass belt (g/mm, scales with width). Approximate. */
const BELT_G_PER_MM_6MM = 0.0075;
/** Steel / Dyneema cable with crimps (g/mm). Approximate. */
const CABLE_G_PER_MM = 0.002;
/** Synthesized option B for the comparison: knee servo offset on the chassis (mm) and lever index (°). */
const OPTION_B_OFFSET: Vec2 = [-10, 10];
const OPTION_B_INDEX_DEG = 60;
/** Pushrod with two ball links (g). */
const PUSHROD_MASS_G = 6;
/** Printed bell crank plate with its pivot pin and bearing (g). */
const BELL_CRANK_MASS_G = 5;

export interface LegDesign {
  kneeDrive: KneeDrive;
  thighMm: number; // L1
  shinMm: number; // L2
  crankMm: number; // r1, knee servo horn radius
  leverMm: number; // r2, shin lever tab radius
  couplerMm: number; // Lc, pushrod
  /** Linkage only: lock Lc = L1, r2 = r1 and the knee servo onto the hip axis. */
  parallelogram: boolean;
  /** Option D transmission: toothed timing belt or a cable / capstan. */
  beltKind: 'timing' | 'cable';
  /** Cable: drum radii on the servo (hip axis) and knee (mm); ratio i = knee / servo. */
  servoDrumRadiusMm: number;
  kneeDrumRadiusMm: number;
  /** Belt: teeth on the servo (hip-axis) and knee pulleys; ratio i = knee / servo. */
  servoPulleyTeeth: number;
  kneePulleyTeeth: number;
  beltPitchMm: number;
  beltWidthMm: number;
  /** Allowable working tension from the belt datasheet (N). */
  beltAllowableN: number;
  /** Swinging masses (g) for the leg inertia estimate. */
  thighMassG: number;
  shinMassG: number;
  footMassG: number;
  /** Belt: driven pulley + hub at the knee (g). */
  kneePulleyMassG: number;
  /** γ0: lever indexing so μ = 90° at φ = γ0. */
  crankIndexDeg: number;
  /** Knee servo shaft relative to the hip pivot (ignored when parallelogram). */
  kneeServoXMm: number;
  kneeServoZMm: number;
  /** Lateral Y offset between the thigh plane and the pushrod plane. */
  linkageOffsetMm: number;
  /** Lateral distance from the hip roll (abduction) axis to the leg plane. */
  hipRollOffsetMm: number;
  /** Direction the servo body extends from its shaft, degrees CCW from +X (drawing only). */
  hipServoBodyDeg: number;
  kneeServoBodyDeg: number;
  /**
   * Knee servo side: 'outboard' (opposite the hip servo, on the hip axis for C / D)
   * or 'inboard' on the chassis next to the hip servo. Inboard with a coaxial
   * drive (C, D) puts the crank / servo pulley on a concentric hub around the hip
   * axis (on a bearing), driven by the knee servo through parallel bars (or a
   * 1:1 spur gear pair); the servo can then sit anywhere on a circle around the
   * hip axis.
   */
  kneeServoSide: 'outboard' | 'inboard';
  /** Inboard: knee servo shaft position around the hip axis (° CCW from +X) and the target centre distance (mm). */
  kneeOrbitDeg: number;
  kneeOrbitMm: number;
  /**
   * Inboard transfer from the knee servo to the hub: 'bars' = parallelogram
   * coupling (equal levers on servo and hub, bar length = centre distance,
   * same direction), 'gears' = 1:1 spur pair (reversed), 'plate' = triangle
   * plate on the hip axis carrying the pushrod pin and a link pin, driven by
   * one link from the knee servo horn (pushrod drives; 1:1, same direction).
   */
  kneeLinkKind: 'bars' | 'gears' | 'plate';
  /** Bars: 1 bar, or 2 bars on a double lever, one each side of the line of centres (never across the hip axis). */
  kneeBarCount: 1 | 2;
  /** Bars: lever length on the servo and on the hub (mm). */
  kneeBarArmMm: number;
  /** Inboard gears: spur gear module and face width (mm); teeth = round(centre / module). */
  kneeGearModuleMm: number;
  kneeGearFaceMm: number;
  footDiameterMm: number;
  /** Printed thigh / shin section (solid rectangle): width across the leg and depth in the leg plane (mm). */
  linkSectionWMm: number;
  linkSectionHMm: number;
  /** Pivot pins and the printed contact length that bears on each (mm). */
  pinDiameterMm: number;
  pinContactMm: number;
  /**
   * Bell crank drive: pivot on the thigh at `bellPivotMm` from the hip (and
   * `bellPivotOffsetMm` square to the thigh, + forward), input arm `bellInMm`
   * (upper rod from the servo crank), output arm `bellOutMm` (lower rod to the
   * shin lever), `bellAngleDeg` between the arms, and the two rod lengths.
   */
  bellPivotMm: number;
  bellPivotOffsetMm: number;
  bellInMm: number;
  bellOutMm: number;
  bellAngleDeg: number;
  bellRod1Mm: number;
  bellRod2Mm: number;
  /**
   * Shin lever shape (pushrod and bell crank drives): a single 'tab', or a
   * 'triangle' plate joining the knee pin, the rod pin and a point
   * `kneeLeverWebMm` down the shin (stiffer, same kinematics).
   */
  kneeLeverShape: 'tab' | 'triangle';
  kneeLeverWebMm: number;
}

export interface LegRequirements {
  /** 2 = pitch–pitch (Q1, 8-DOF robot); 3 = roll–pitch–pitch (12-DOF). */
  legDof: 2 | 3;
  massKg: number;
  stanceLegs: number;
  safetyFactor: number;
  hipMinDeg: number;
  hipMaxDeg: number;
  /**
   * Rotation limit of each servo about its centre (total °, 120 = ±60°). The
   * hip span must fit the hip servo; the knee servo is centred on the key
   * postures and poses outside its ±range/2 window are out of reach; the roll
   * span (3-DOF) must fit the roll servo.
   */
  hipServoRangeDeg: number;
  kneeServoRangeDeg: number;
  rollServoRangeDeg: number;
  kneeBendMinDeg: number;
  kneeBendMaxDeg: number;
  rollMinDeg: number;
  rollMaxDeg: number;
  /** Abduction held while the leg carries load (sizes the roll servo). */
  rollStanceDeg: number;
  tallHeightMm: number;
  walkHeightMm: number;
  strideMm: number;
  /** Stride centre offset in X (+ forward). */
  strideCenterMm: number;
  crouchHeightMm: number;
  crouchXMm: number;
  muMinDeg: number;
  muMaxDeg: number;
  /** IK reach margin from the straight / folded singularities. */
  reachMarginMm: number;
  /** 0 = no limit. */
  maxLegLengthMm: number;
  /** Time to swing the leg from push-off to touchdown (s), for the dynamic hip torque. */
  swingTimeS: number;
  /** Foot lift at mid-swing (mm). */
  stepHeightMm: number;
  /** Mechanism efficiencies η (0–1]: measured or conservative. */
  etaDirect: number;
  etaLinkage: number;
  etaBelt: number;
  /** 1:1 spur gear pair of an inboard knee servo. */
  etaGear: number;
  /** Structure: required SF_struct = allowable / predicted, printed-material allowables (MPa). */
  structSafetyFactor: number;
  allowableStressMPa: number;
  allowableBearingMPa: number;
  /** Battery and average electrical power for a runtime estimate. */
  batteryVoltageV: number;
  batteryCapacityAh: number;
  batteryUsableFraction: number;
  averagePowerW: number;
  /** 'doc' = spec §7 (F·|X| hip, F·L2·sinθ3 / sin μ knee); 'linkage' = exact virtual work. */
  sizing: 'doc' | 'linkage';
}

/** Baseline prototype from the spec (§2, §4.3, §5, §7). */
export const DEFAULT_LEG: LegDesign = {
  kneeDrive: 'linkage',
  thighMm: 110,
  shinMm: 120,
  crankMm: 25,
  leverMm: 25,
  couplerMm: 110,
  parallelogram: true,
  beltKind: 'timing',
  servoDrumRadiusMm: 8,
  kneeDrumRadiusMm: 12,
  servoPulleyTeeth: 20,
  kneePulleyTeeth: 20,
  beltPitchMm: 2,
  beltWidthMm: 6,
  beltAllowableN: 60,
  thighMassG: 30,
  shinMassG: 25,
  footMassG: 8,
  kneePulleyMassG: 8,
  crankIndexDeg: 45,
  kneeServoXMm: 0,
  kneeServoZMm: 0,
  linkageOffsetMm: 10,
  hipRollOffsetMm: 30,
  hipServoBodyDeg: 90,
  kneeServoBodyDeg: 180,
  kneeServoSide: 'outboard',
  kneeOrbitDeg: 180,
  kneeOrbitMm: 44,
  kneeLinkKind: 'bars',
  kneeBarCount: 2,
  kneeBarArmMm: 24,
  kneeGearModuleMm: 2,
  kneeGearFaceMm: 10,
  footDiameterMm: 20,
  linkSectionWMm: 8,
  linkSectionHMm: 14,
  pinDiameterMm: 3,
  pinContactMm: 6,
  // Bell crank: two parallelograms (rod 1 = pivot distance, b_in = r1; rod 2 =
  // L1 − pivot, b_out = r2) → 1:1 like option C, ready to tune; 160° between
  // the arms keeps both transmission angles inside 30°–150° over the knee range.
  bellPivotMm: 55,
  bellPivotOffsetMm: 0,
  bellInMm: 25,
  bellOutMm: 25,
  bellAngleDeg: 160,
  bellRod1Mm: 55,
  bellRod2Mm: 55,
  kneeLeverShape: 'tab',
  kneeLeverWebMm: 20,
};

/** Drives with a servo crank, pushrod(s) and a lever on the shin. */
export const hasPushrod = (d: Pick<LegDesign, 'kneeDrive'>) => d.kneeDrive === 'linkage' || d.kneeDrive === 'bellcrank';

export const DEFAULT_REQUIREMENTS: LegRequirements = {
  // Q1: 8-DOF robot, hip pitch + knee per leg.
  legDof: 2,
  massKg: 2.2,
  stanceLegs: 2,
  safetyFactor: 2.5,
  // Both servos ±60° about their centre (120° at 1000–2000 µs on most hobby servos).
  hipMinDeg: -60,
  hipMaxDeg: 60,
  hipServoRangeDeg: 120,
  kneeServoRangeDeg: 120,
  rollServoRangeDeg: 120,
  kneeBendMinDeg: 15,
  kneeBendMaxDeg: 105,
  rollMinDeg: -20,
  rollMaxDeg: 20,
  rollStanceDeg: 10,
  tallHeightMm: 219.6,
  walkHeightMm: 206.8,
  // Spec §5 touchdown/push-off are not at walk height; at 206.8 mm the hip
  // limit (−35°) allows ≈ +35 mm forward, so the default stride sits behind.
  strideMm: 100,
  strideCenterMm: -20,
  crouchHeightMm: 131.2,
  crouchXMm: -49.7,
  muMinDeg: 30,
  muMaxDeg: 150,
  reachMarginMm: 5,
  maxLegLengthMm: 0,
  // Swing push-off → apex → touchdown. 0.25 s needs ≈ 550 °/s at the hip,
  // beyond most hobby servos (≈ 460 °/s at 0.13 s/60°).
  swingTimeS: 0.4,
  stepHeightMm: 30,
  // η = 1 keeps the spec §7 baseline; lower them once measured.
  etaDirect: 1,
  etaLinkage: 1,
  etaBelt: 0.95,
  etaGear: 0.95,
  structSafetyFactor: 3,
  // Placeholders for FDM PETG/PLA across layers — replace with your material data.
  allowableStressMPa: 20,
  allowableBearingMPa: 10,
  batteryVoltageV: 7.4,
  batteryCapacityAh: 2.2,
  batteryUsableFraction: 0.8,
  averagePowerW: 25,
  sizing: 'doc',
};

export type Vec2 = [number, number];

const RAD = Math.PI / 180;
const sinD = (d: number) => Math.sin(d * RAD);
const cosD = (d: number) => Math.cos(d * RAD);
/** Unit vector at a pitch angle measured from −Z, positive backward. */
export const dir = (deg: number): Vec2 => [-sinD(deg), -cosD(deg)];
const add = (a: Vec2, b: Vec2): Vec2 => [a[0] + b[0], a[1] + b[1]];
const sub = (a: Vec2, b: Vec2): Vec2 => [a[0] - b[0], a[1] - b[1]];
const scale = (a: Vec2, k: number): Vec2 => [a[0] * k, a[1] * k];
const len = (a: Vec2) => Math.hypot(a[0], a[1]);
const unit = (a: Vec2): Vec2 => {
  const l = len(a);
  return l > 1e-12 ? [a[0] / l, a[1] / l] : [0, 0];
};
/** Pitch angle (from −Z) of a vector. */
const angleOf = (v: Vec2) => Math.atan2(-v[0], -v[1]) / RAD;
/** Unsigned angle between two vectors, 0..180°. */
export const between = (a: Vec2, b: Vec2) => {
  const c = (a[0] * b[0] + a[1] * b[1]) / Math.max(len(a) * len(b), 1e-12);
  return Math.acos(Math.min(1, Math.max(-1, c))) / RAD;
};

/** Geometry actually used (parallelogram lock / belt on the hip axis applied). */
export function effective(d: LegDesign): LegDesign {
  if (d.kneeDrive === 'belt') return { ...d, kneeServoXMm: 0, kneeServoZMm: 0 };
  if (d.kneeDrive !== 'linkage' || !d.parallelogram) return d;
  return { ...d, couplerMm: d.thighMm, leverMm: d.crankMm, kneeServoXMm: 0, kneeServoZMm: 0 };
}

/** Pitch radius of a timing pulley (mm). */
export const pulleyRadius = (teeth: number, pitchMm: number) => (teeth * pitchMm) / (2 * Math.PI);
/** Option D pitch / drum radii (mm): servo (hip axis) and knee. */
export function driveRadii(d: LegDesign): [number, number] {
  return d.beltKind === 'cable'
    ? [Math.max(0.1, d.servoDrumRadiusMm), Math.max(0.1, d.kneeDrumRadiusMm)]
    : [pulleyRadius(Math.max(1, d.servoPulleyTeeth), d.beltPitchMm), pulleyRadius(Math.max(1, d.kneePulleyTeeth), d.beltPitchMm)];
}
/** Belt / cable reduction i = R_knee / R_servo (servo turns i° per 1° of knee bend). */
export const beltRatio = (d: LegDesign) => {
  const [rs, rk] = driveRadii(d);
  return rk / rs;
};

export interface BeltGeometry {
  ratio: number;
  servoRadiusMm: number;
  kneeRadiusMm: number;
  centreMm: number;
  /** Open-belt pitch length for the centre distance, and the nearest whole-tooth loop (0 for cable). */
  lengthMm: number;
  teeth: number;
  massG: number;
  kind: 'timing' | 'cable';
}

export function beltGeometry(d: LegDesign): BeltGeometry {
  const [rs, rk] = driveRadii(d);
  const c = d.thighMm;
  const D1 = 2 * rs;
  const D2 = 2 * rk;
  const length = 2 * c + (Math.PI * (D1 + D2)) / 2 + (D2 - D1) ** 2 / (4 * c);
  const cable = d.beltKind === 'cable';
  const teeth = cable ? 0 : Math.round(length / d.beltPitchMm);
  return {
    ratio: rk / rs,
    servoRadiusMm: rs,
    kneeRadiusMm: rk,
    centreMm: c,
    lengthMm: length,
    teeth,
    massG: cable ? length * CABLE_G_PER_MM : teeth * d.beltPitchMm * BELT_G_PER_MM_6MM * (d.beltWidthMm / 6),
    kind: d.beltKind,
  };
}

const isCoaxial = (d: LegDesign) => Math.hypot(d.kneeServoXMm, d.kneeServoZMm) < 0.05;

export interface KneeTransfer {
  kind: 'bars' | 'gears' | 'plate';
  /** Bars: count (1, or 2 on opposite ends of a double lever), lever length (mm), and the hub
   * lever angle relative to α (pitch convention; set in analyzeLeg so the
   * mid-travel lever is square to the line of centres). */
  bars: 1 | 2;
  armMm: number;
  phaseDeg: number;
  module: number;
  /** Teeth on each gear (1:1). */
  teeth: number;
  /** Actual centre distance m·z = pitch diameter (mm). */
  centreMm: number;
  faceMm: number;
  orbitDeg: number;
  /** Knee servo shaft in leg coordinates (X, Z). */
  servoAt: Vec2;
}

/**
 * Inboard knee servo driving a concentric hub (on a bearing) on the hip axis
 * through parallel bars (servo and hub turn together) or a 1:1 spur gear pair
 * (servo turns opposite to the hub). Null when the knee servo is outboard or
 * the drive has no hub on the hip axis (options A, B).
 */
export function kneeTransfer(design: LegDesign): KneeTransfer | null {
  const d = effective(design);
  if (d.kneeServoSide !== 'inboard') return null;
  if (!(d.kneeDrive === 'belt' || (hasPushrod(d) && isCoaxial(d)))) return null;
  const kind = d.kneeLinkKind === 'gears' ? 'gears' : d.kneeLinkKind === 'plate' && hasPushrod(d) ? 'plate' : 'bars';
  const m = Math.max(0.3, d.kneeGearModuleMm);
  const z = Math.max(8, Math.round(d.kneeOrbitMm / m));
  const c = kind === 'gears' ? m * z : Math.max(1, d.kneeOrbitMm);
  const t = d.kneeOrbitDeg * RAD;
  return {
    kind,
    bars: kind === 'plate' || d.kneeBarCount === 1 ? 1 : 2,
    armMm: Math.max(2, d.kneeBarArmMm),
    phaseDeg: 0,
    module: m,
    teeth: z,
    centreMm: c,
    faceMm: Math.max(1, d.kneeGearFaceMm),
    orbitDeg: d.kneeOrbitDeg,
    servoAt: [c * Math.cos(t), c * Math.sin(t)],
  };
}

const wrapDeg = (v: number) => ((((v + 180) % 360) + 360) % 360) - 180;

/** Triangle plate: angle between its pushrod arm (crank r1) and its link arm, 0–180°. */
export const plateAngleDeg = (t: KneeTransfer) => Math.abs(wrapDeg(t.phaseDeg));

/** Bars: line of centres hub → servo as a pitch angle (from −Z, + back). */
export const transferLinePitch = (t: KneeTransfer) => -90 - t.orbitDeg;

/**
 * Bars: lever factor |sin ψ| at hub angle α (ψ = lever angle to the line of
 * centres). The bar centreline passes arm·|sin ψ| from the hip axis and from
 * the knee servo shaft, so ψ → 0 is both the dead point and the bar running
 * into the shafts. Two bars sit on opposite ends of one double lever, so they
 * share the same |sin ψ| and never cross the hip axis.
 */
export function barLeverFactor(t: KneeTransfer, alpha: number): number {
  return Math.abs(Math.sin((alpha + t.phaseDeg - transferLinePitch(t)) * RAD));
}

/** Bar width (mm) and the hub boss radius around the hip shaft (spline + bearing wall). */
export const KNEE_BAR_WIDTH_MM = 5;
export const hubBossRadius = (servo: ServoSpec) => servo.shaft.splineDiameterMm / 2 + 3;

/** Lewis form factor Y for a 20° full-depth spur gear (approximation, z ≥ 8). */
export const lewisY = (teeth: number) => Math.PI * (0.154 - 0.912 / Math.max(8, teeth));

/** Corners of a servo body (incl. tabs) in the leg plane: shaft at `shaft`, body along `bodyDeg` (CCW from +X). */
export function servoFootprint(servo: ServoSpec, shaft: Vec2, bodyDeg: number): Vec2[] {
  const t = bodyDeg * RAD;
  const u: Vec2 = [Math.cos(t), Math.sin(t)];
  const v: Vec2 = [-u[1], u[0]];
  const mid = servo.body.lengthMm / 2 - servo.shaft.fromEndMm;
  const half = Math.max(servo.body.lengthMm, servo.flange.thicknessMm > 0 ? servo.flange.lengthMm : 0) / 2;
  const hw = servo.body.widthMm / 2;
  return [
    [mid - half, -hw],
    [mid + half, -hw],
    [mid + half, hw],
    [mid - half, hw],
  ].map(([al, ac]) => [shaft[0] + u[0] * al + v[0] * ac, shaft[1] + u[1] * al + v[1] * ac] as Vec2);
}

/** Separation of two convex polygons along their edge normals (mm); negative = overlap depth. */
export function polygonGap(a: Vec2[], b: Vec2[]): number {
  let best = -Infinity;
  for (const poly of [a, b]) {
    for (let i = 0; i < poly.length; i++) {
      const p = poly[i];
      const q = poly[(i + 1) % poly.length];
      const n = unit([-(q[1] - p[1]), q[0] - p[0]]);
      const proj = (pts: Vec2[]) => pts.map((x) => x[0] * n[0] + x[1] * n[1]);
      const pa = proj(a);
      const pb = proj(b);
      const gap = Math.max(Math.min(...pb) - Math.max(...pa), Math.min(...pa) - Math.max(...pb));
      best = Math.max(best, gap);
    }
  }
  return best;
}

/** Q1 §1 classification of the knee actuation with its mobility and angle mapping. */
export function mechanismOf(design: LegDesign): Mechanism {
  const m0 = mechanismCore(design);
  const tr = kneeTransfer(design);
  if (!tr) return m0;
  if (tr.kind === 'gears') {
    return { ...m0, name: `${m0.name}, inboard knee servo`, pivots: m0.pivots + 1, mapping: `${m0.mapping} · knee servo via 1:1 gears (reversed)` };
  }
  if (tr.kind === 'plate') {
    return {
      ...m0,
      name: `${m0.name}, inboard knee servo, triangle plate`,
      pivots: m0.pivots + 1 + 2,
      mapping: `${m0.mapping} · knee servo via one link to a triangle plate on the hip axis (1:1, same direction)`,
    };
  }
  return {
    ...m0,
    name: `${m0.name}, inboard knee servo`,
    pivots: m0.pivots + 1 + 2 * tr.bars,
    mapping: `${m0.mapping} · knee servo via ${tr.bars === 2 ? '2 parallel bars, one each side' : 'a parallel bar'} (1:1, same direction)`,
  };
}

function mechanismCore(design: LegDesign): Mechanism {
  const d = effective(design);
  const m = (links: number, joints: number) => 3 * (links - 1) - 2 * joints;
  if (d.kneeDrive === 'direct') {
    return { option: 'A', name: 'Direct-drive knee (knee-mounted servo)', links: 3, joints: 2, mobility: m(3, 2), pivots: 2, mapping: 'α = φ + offset' };
  }
  if (d.kneeDrive === 'belt') {
    return {
      option: 'D',
      name: d.beltKind === 'cable' ? 'Cable / capstan remote knee' : 'Timing-belt remote knee',
      links: null,
      joints: null,
      mobility: null,
      pivots: 2,
      mapping: `α = θ2 + i·φ (i = ${beltRatio(d).toFixed(2)})`,
    };
  }
  if (d.kneeDrive === 'bellcrank') {
    const k = (d.crankMm * d.bellOutMm) / Math.max(1e-6, d.bellInMm * d.leverMm);
    return {
      option: isCoaxial(d) ? 'C' : 'B',
      name: `Bell-crank six-bar (${isCoaxial(d) ? 'coaxial' : 'offset'} servo, two pushrods)`,
      links: 7,
      joints: 8,
      mobility: m(7, 8),
      pivots: 8,
      mapping: `two loop closures, k_a ≈ r1·b_out / (b_in·r2) = ${k.toFixed(2)}`,
    };
  }
  if (isCoaxial(d)) {
    return {
      option: 'C',
      name: d.parallelogram ? 'Coaxial parallelogram four-bar' : 'Coaxial four-bar (relative to thigh)',
      links: 5,
      joints: 5,
      mobility: m(5, 5),
      pivots: 5,
      mapping: d.parallelogram ? 'α = θ3 (1:1)' : 'loop closure, k_a varies with pose',
    };
  }
  return { option: 'B', name: 'Offset pushrod five-bar (S ≠ H)', links: 5, joints: 5, mobility: m(5, 5), pivots: 5, mapping: 'loop closure |B − A| = b, hip-coupled k_h' };
}

export const kneeServoPivot = (d: LegDesign): Vec2 => [effective(d).kneeServoXMm, effective(d).kneeServoZMm];

/** Circle–circle intersection nearest to `guess`; null when the links cannot meet. */
function meet(c0: Vec2, r0: number, c1: Vec2, r1: number, guess: Vec2): Vec2 | null {
  const dv = sub(c1, c0);
  const d = len(dv);
  if (d < 1e-9 || d > r0 + r1 || d < Math.abs(r0 - r1)) return null;
  const a = (r0 * r0 - r1 * r1 + d * d) / (2 * d);
  const h = Math.sqrt(Math.max(0, r0 * r0 - a * a));
  const m = add(c0, scale(dv, a / d));
  const perp: Vec2 = [-dv[1] / d, dv[0] / d];
  const p1 = add(m, scale(perp, h));
  const p2 = sub(m, scale(perp, h));
  return len(sub(p1, guess)) <= len(sub(p2, guess)) ? p1 : p2;
}

export interface LegPose {
  theta2: number;
  theta3: number;
  phi: number;
  /** Knee servo crank angle; null when the linkage cannot assemble. */
  alpha: number | null;
  hip: Vec2;
  knee: Vec2;
  foot: Vec2;
  crankPivot: Vec2;
  crankTip: Vec2 | null;
  leverTip: Vec2;
  /** Transmission angle at the shin lever (coupler vs lever). */
  mu: number | null;
  /** Angle between crank and coupler at the servo. */
  sigma: number | null;
  /** Bell crank drive: pivot, arm tips and the transmission angle at each rocker. */
  bell?: BellPose;
}

export interface BellPose {
  pivot: Vec2;
  inTip: Vec2;
  outTip: Vec2;
  /** Upper rod vs input arm (loop 1) and lower rod vs shin lever (loop 2), °. */
  muIn: number;
  muShin: number;
}

/** Bell crank pivot on the thigh at θ2. */
export function bellPivotAt(d: LegDesign, theta2: number): Vec2 {
  return add(scale(dir(theta2), d.bellPivotMm), scale(dir(theta2 - 90), d.bellPivotOffsetMm));
}

/** The transmission angle further from 90° (the one that limits the drive). */
const worstMu = (a: number, b: number) => (Math.sin(a * RAD) <= Math.sin(b * RAD) ? a : b);

/** Linkage state for a thigh angle θ2 and shin world angle θ3. */
export function poseFromAngles(design: LegDesign, theta2: number, theta3: number): LegPose {
  const d = effective(design);
  const hip: Vec2 = [0, 0];
  const knee = scale(dir(theta2), d.thighMm);
  const foot = add(knee, scale(dir(theta3), d.shinMm));
  if (!hasPushrod(d)) {
    // Belt: servo pulley on the hip axis, α = θ2 + i·φ (open belt, same sense).
    // Direct: servo body on the thigh, horn on the shin, α = φ.
    const phi = theta3 - theta2;
    const alpha = d.kneeDrive === 'belt' ? theta2 + beltRatio(d) * phi : phi;
    const pivot: Vec2 = d.kneeDrive === 'belt' ? hip : knee;
    return { theta2, theta3, phi, alpha, hip, knee, foot, crankPivot: pivot, crankTip: null, leverTip: knee, mu: null, sigma: null };
  }
  const leverTip = add(knee, scale(dir(theta3 - 90 - d.crankIndexDeg), d.leverMm));
  const pivot: Vec2 = [d.kneeServoXMm, d.kneeServoZMm];
  if (d.kneeDrive === 'bellcrank') return bellPose(d, theta2, theta3, hip, knee, foot, leverTip, pivot);
  // Branch: the crank runs roughly parallel to the shin lever (parallelogram-like).
  const guess = add(pivot, scale(unit(sub(leverTip, knee)), d.crankMm));
  const tip = meet(pivot, d.crankMm, leverTip, d.couplerMm, guess);
  const base = { theta2, theta3, phi: theta3 - theta2, hip, knee, foot, crankPivot: pivot, leverTip };
  if (!tip) return { ...base, alpha: null, crankTip: null, mu: null, sigma: null };
  return {
    ...base,
    alpha: angleOf(sub(tip, pivot)),
    crankTip: tip,
    mu: between(sub(leverTip, tip), sub(leverTip, knee)),
    sigma: between(sub(tip, pivot), sub(leverTip, tip)),
  };
}

function bellPose(d: LegDesign, theta2: number, theta3: number, hip: Vec2, knee: Vec2, foot: Vec2, leverTip: Vec2, pivot: Vec2): LegPose {
  const base = { theta2, theta3, phi: theta3 - theta2, hip, knee, foot, crankPivot: pivot, leverTip };
  const fail = { ...base, alpha: null, crankTip: null, mu: null, sigma: null };
  const bp = bellPivotAt(d, theta2);
  // Branches like the parallelogram: each arm runs roughly parallel to the lever it drives.
  const out = meet(bp, d.bellOutMm, leverTip, d.bellRod2Mm, add(bp, scale(unit(sub(leverTip, knee)), d.bellOutMm)));
  if (!out) return fail;
  const inTip = add(bp, scale(dir(angleOf(sub(out, bp)) + d.bellAngleDeg), d.bellInMm));
  const tip = meet(pivot, d.crankMm, inTip, d.bellRod1Mm, add(pivot, scale(unit(sub(inTip, bp)), d.crankMm)));
  if (!tip) return fail;
  const muShin = between(sub(leverTip, out), sub(leverTip, knee));
  const muIn = between(sub(inTip, tip), sub(inTip, bp));
  return {
    ...base,
    alpha: angleOf(sub(tip, pivot)),
    crankTip: tip,
    mu: worstMu(muShin, muIn),
    sigma: between(sub(tip, pivot), sub(inTip, tip)),
    bell: { pivot: bp, inTip, outTip: out, muIn, muShin },
  };
}

/** Shin angle reached for servo angles θ2 (hip) and α (knee crank); null if it cannot assemble. */
export function theta3FromServos(design: LegDesign, theta2: number, alpha: number, near: number): number | null {
  const d = effective(design);
  if (d.kneeDrive === 'belt') return theta2 + (alpha - theta2) / beltRatio(d);
  if (d.kneeDrive === 'direct') return theta2 + alpha;
  const pivot: Vec2 = [d.kneeServoXMm, d.kneeServoZMm];
  const tip = add(pivot, scale(dir(alpha), d.crankMm));
  const knee = scale(dir(theta2), d.thighMm);
  if (d.kneeDrive === 'bellcrank') {
    // Branch guesses from the pose at `near`.
    const ref = poseFromAngles(d, theta2, near);
    const bp = bellPivotAt(d, theta2);
    const inTip = meet(bp, d.bellInMm, tip, d.bellRod1Mm, ref.bell?.inTip ?? add(bp, scale(dir(alpha), d.bellInMm)));
    if (!inTip) return null;
    const out = add(bp, scale(dir(angleOf(sub(inTip, bp)) - d.bellAngleDeg), d.bellOutMm));
    const lever = meet(knee, d.leverMm, out, d.bellRod2Mm, ref.leverTip);
    if (!lever) return null;
    return angleOf(sub(lever, knee)) + 90 + d.crankIndexDeg;
  }
  const guess = add(knee, scale(dir(near - 90 - d.crankIndexDeg), d.leverMm));
  const lever = meet(knee, d.leverMm, tip, d.couplerMm, guess);
  if (!lever) return null;
  return angleOf(sub(lever, knee)) + 90 + d.crankIndexDeg;
}

/** Spec §6.2 inverse kinematics (knee-back branch). */
export function inverseKinematics(
  design: LegDesign,
  x: number,
  z: number,
  marginMm = 5
): { theta2: number; theta3: number; phi: number; clamped: boolean } {
  const { thighMm: l1, shinMm: l2 } = design;
  const raw = Math.hypot(x, z);
  const lo = Math.abs(l1 - l2) + marginMm;
  const hi = l1 + l2 - marginMm;
  const dist = Math.min(hi, Math.max(lo, raw));
  const c = (dist * dist - l1 * l1 - l2 * l2) / (2 * l1 * l2);
  const phi = Math.acos(Math.min(1, Math.max(-1, c))) / RAD;
  const theta2 = Math.atan2(-x, -z) / RAD - Math.atan2(l2 * sinD(phi), l1 + l2 * cosD(phi)) / RAD;
  return { theta2, theta3: theta2 + phi, phi, clamped: Math.abs(dist - raw) > 1e-6 };
}

export function forwardKinematics(design: LegDesign, theta2: number, theta3: number): Vec2 {
  return [
    -design.thighMm * sinD(theta2) - design.shinMm * sinD(theta3),
    -design.thighMm * cosD(theta2) - design.shinMm * cosD(theta3),
  ];
}

export interface PostureResult {
  id: string;
  label: string;
  stance: boolean;
  target: Vec2;
  pose: LegPose;
  reachClamped: boolean;
  /** Static servo torques, kg·cm (no safety factor). */
  hipKgCm: number | null;
  kneeKgCm: number | null;
  /** Pushrod force (linkage) or belt tight-side tension (belt), N; null for direct. */
  driveForceN: number | null;
  /** Q1 §5.5 velocity ratios φ̇ = k_h·θ̇2 + k_a·α̇ at this pose. */
  ka: number | null;
  kh: number | null;
  /** Joint torques τ = Jᵀ F (kg·cm, signed). */
  hipJointKgCm: number;
  kneeJointKgCm: number;
}

export function postureTargets(r: LegRequirements): { id: string; label: string; stance: boolean; target: Vec2 }[] {
  return [
    { id: 'tall', label: 'Tall stand', stance: true, target: [0, -r.tallHeightMm] },
    { id: 'walk', label: 'Nominal walk', stance: true, target: [0, -r.walkHeightMm] },
    { id: 'touchdown', label: 'Stride touchdown', stance: true, target: [r.strideCenterMm + r.strideMm / 2, -r.walkHeightMm] },
    { id: 'pushoff', label: 'Push-off', stance: true, target: [r.strideCenterMm - r.strideMm / 2, -r.walkHeightMm] },
    { id: 'swing', label: 'Swing apex', stance: false, target: [r.strideCenterMm, -r.walkHeightMm + r.stepHeightMm] },
    { id: 'crouch', label: 'Rest / crouch', stance: false, target: [r.crouchXMm, -r.crouchHeightMm] },
  ];
}

const legForceKgf = (r: LegRequirements) => r.massKg / Math.max(1, r.stanceLegs);
export const KGF_N = 9.80665;

/** Mechanism efficiency for the knee drive. */
export const kneeEfficiency = (d: LegDesign, r: LegRequirements) =>
  Math.max(
    0.05,
    (d.kneeDrive === 'direct' ? r.etaDirect : d.kneeDrive === 'belt' ? r.etaBelt : d.kneeDrive === 'bellcrank' ? r.etaLinkage ** 2 : r.etaLinkage) *
      transferEfficiency(d, r)
  );

const transferEfficiency = (d: LegDesign, r: LegRequirements) => {
  const t = kneeTransfer(d);
  return !t ? 1 : t.kind === 'gears' ? r.etaGear : r.etaLinkage;
};

/**
 * Q1 §5.5 velocity ratios at a pose: φ̇ = k_h·θ̇2 + k_a·α̇ (our angles; the
 * doc's q_h, q_k flip sign together, so k_a and k_h are unchanged).
 * Direct: k_a = 1, k_h = 0 · parallelogram: k_a = 1, k_h = −1 · belt: ±1/i.
 */
export function transmission(design: LegDesign, theta2: number, theta3: number, alpha: number | null): { ka: number; kh: number } | null {
  if (alpha == null) return null;
  const h = 0.02;
  const t = (t2: number, a: number) => theta3FromServos(design, t2, a, theta3);
  const ap = t(theta2, alpha + h);
  const am = t(theta2, alpha - h);
  const hp = t(theta2 + h, alpha);
  const hm = t(theta2 - h, alpha);
  if (ap == null || am == null || hp == null || hm == null) return null;
  return { ka: (ap - am) / (2 * h), kh: (hp - hm) / (2 * h) - 1 };
}

export interface ServoLoad {
  /** Actuator torques (kg·cm, magnitude, no safety factor). */
  hip: number | null;
  knee: number | null;
  /** Physical joint torques τ = Jᵀ F (kg·cm, signed). */
  hipJoint: number;
  kneeJoint: number;
  ka: number | null;
  kh: number | null;
  /** Pushrod force (linkage) or belt / cable tension (option D), N. */
  driveForceN: number | null;
}

/**
 * Static servo torques for a vertical foot load at a pose (kg·cm).
 * 'doc': spec §7 (F·|X| hip, F·L2·sinθ3 / sin μ knee).
 * 'linkage': Q1 §5.5 — joint torques τ = Jᵀ F, then τ_m,h = τ_h + k_h τ_k and
 * τ_m,k = k_a τ_k / η (hip–knee coupling through the drive).
 */
export function servoTorques(design: LegDesign, r: LegRequirements, pose: LegPose): ServoLoad {
  const f = legForceKgf(r);
  const d = effective(design);
  const eta = kneeEfficiency(d, r);
  // Jᵀ F for an upward foot reaction f: τ_h = −f·x_F, τ_k = f·L2·sin θ3 (kgf·mm).
  const tauH = -f * pose.foot[0];
  const tauK = f * d.shinMm * sinD(pose.theta3);
  const kneeLoad = Math.abs(tauK);
  const tr = transmission(design, pose.theta2, pose.theta3, pose.alpha);
  const base = { hipJoint: tauH / 10, kneeJoint: tauK / 10, ka: tr?.ka ?? null, kh: tr?.kh ?? null };
  let driveForceN: number | null = null;
  let docKnee: number;
  if (d.kneeDrive === 'bellcrank') {
    const b = pose.bell;
    if (!b || pose.alpha == null || !tr) return { ...base, hip: null, knee: null, driveForceN: null };
    // Lower rod from the shin lever; bell crank torque balance gives the upper rod.
    const f2 = kneeLoad / (d.leverMm * Math.max(Math.sin(b.muShin * RAD), 1e-6));
    const outArm = Math.sin(between(sub(b.outTip, b.pivot), sub(pose.leverTip, b.outTip)) * RAD);
    const f1 = (f2 * d.bellOutMm * outArm) / (d.bellInMm * Math.max(Math.sin(b.muIn * RAD), 1e-6));
    driveForceN = Math.max(f1, f2) * KGF_N;
    docKnee = (Math.abs(tr.ka) * kneeLoad) / eta;
  } else if (d.kneeDrive === 'linkage') {
    if (pose.mu == null || pose.alpha == null || pose.sigma == null) return { ...base, hip: null, knee: null, driveForceN: null };
    const sinMu = Math.max(Math.sin(pose.mu * RAD), 1e-6);
    driveForceN = (kneeLoad / (d.leverMm * sinMu)) * KGF_N;
    docKnee = kneeLoad / sinMu / eta;
  } else if (d.kneeDrive === 'belt') {
    const [, rk] = driveRadii(d);
    driveForceN = (kneeLoad / rk) * KGF_N;
    docKnee = kneeLoad / (beltRatio(d) * eta);
  } else {
    docKnee = kneeLoad / eta;
  }
  if (r.sizing === 'doc' || !tr) {
    return { ...base, hip: (f * Math.abs(pose.foot[0])) / 10, knee: docKnee / 10, driveForceN };
  }
  return {
    ...base,
    hip: Math.abs(tauH + tr.kh * tauK) / 10,
    knee: Math.abs(tr.ka * tauK) / eta / 10,
    driveForceN,
  };
}

export interface WorkspaceSweep {
  alphaMin: number;
  alphaMax: number;
  theta3Min: number;
  theta3Max: number;
  muMin: number;
  muMax: number;
  /** Q1 §11 near-singularity sweep: velocity ratio ranges (|k_a| large ⇒ close to toggle). */
  kaMin: number;
  kaMax: number;
  khMin: number;
  khMax: number;
  /** Grid points where the linkage cannot assemble. */
  failures: number;
  samples: number;
  /** Knee servo window (α) the sweep was limited to, or null (no limit). */
  alphaWindow: [number, number] | null;
  /** Grid points outside the knee servo window (out of reach, not failures). */
  clipped: number;
  /** Foot positions along the joint-limit boundary (for the workspace outline). */
  outline: Vec2[];
}

/** Sweeps the hip-swing × knee-bend box for servo spans and transmission angles. */
export function sweepWorkspace(design: LegDesign, r: LegRequirements, steps = 13, alphaWindow: [number, number] | null = null): WorkspaceSweep {
  const inWindow = (alpha: number | null) => alphaWindow == null || alpha == null || (alpha >= alphaWindow[0] - 1e-6 && alpha <= alphaWindow[1] + 1e-6);
  let clipped = 0;
  let alphaMin = Infinity;
  let alphaMax = -Infinity;
  let theta3Min = Infinity;
  let theta3Max = -Infinity;
  let muMin = Infinity;
  let muMax = -Infinity;
  let kaMin = Infinity;
  let kaMax = -Infinity;
  let khMin = Infinity;
  let khMax = -Infinity;
  let failures = 0;
  let samples = 0;
  const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
  for (let i = 0; i <= steps; i++) {
    const t2 = lerp(r.hipMinDeg, r.hipMaxDeg, i / steps);
    for (let j = 0; j <= steps; j++) {
      const phi = lerp(r.kneeBendMinDeg, r.kneeBendMaxDeg, j / steps);
      const pose = poseFromAngles(design, t2, t2 + phi);
      if (!inWindow(pose.alpha)) {
        clipped++;
        continue;
      }
      samples++;
      theta3Min = Math.min(theta3Min, pose.theta3);
      theta3Max = Math.max(theta3Max, pose.theta3);
      if (pose.alpha == null || (hasPushrod(design) && pose.mu == null)) {
        failures++;
        continue;
      }
      alphaMin = Math.min(alphaMin, pose.alpha);
      alphaMax = Math.max(alphaMax, pose.alpha);
      if (pose.mu != null) {
        muMin = Math.min(muMin, pose.mu);
        muMax = Math.max(muMax, pose.mu);
      }
      const tr = transmission(design, pose.theta2, pose.theta3, pose.alpha);
      if (tr) {
        kaMin = Math.min(kaMin, tr.ka);
        kaMax = Math.max(kaMax, tr.ka);
        khMin = Math.min(khMin, tr.kh);
        khMax = Math.max(khMax, tr.kh);
      }
    }
  }
  // Workspace outline: joint-limit rectangle, cut by the knee servo window
  // (α is monotonic in φ at a fixed θ2 for options A, C and D).
  const [h0, h1, k0, k1] = [r.hipMinDeg, r.hipMaxDeg, r.kneeBendMinDeg, r.kneeBendMaxDeg];
  const ok = (t2: number, phi: number) => inWindow(poseFromAngles(design, t2, t2 + phi).alpha);
  const edgeOf = (t2: number, inside: number, outside: number) => {
    let a = inside;
    let b = outside;
    for (let i = 0; i < 24; i++) {
      const m = (a + b) / 2;
      if (ok(t2, m)) a = m;
      else b = m;
    }
    return a;
  };
  const bendRange = (t2: number): [number, number] | null => {
    if (!alphaWindow) return [k0, k1];
    const n = 48;
    let lo = Infinity;
    let hi = -Infinity;
    for (let j = 0; j <= n; j++) {
      const phi = lerp(k0, k1, j / n);
      if (ok(t2, phi)) {
        lo = Math.min(lo, phi);
        hi = Math.max(hi, phi);
      }
    }
    if (!Number.isFinite(lo)) return null;
    const step = (k1 - k0) / n;
    return [lo > k0 ? edgeOf(t2, lo, lo - step) : lo, hi < k1 ? edgeOf(t2, hi, hi + step) : hi];
  };
  const fk = (t2: number, phi: number) => forwardKinematics(effective(design), t2, t2 + phi);
  const n = 24;
  const ranges = Array.from({ length: n + 1 }, (_, i) => {
    const t2 = lerp(h0, h1, i / n);
    return { t2, range: bendRange(t2) };
  }).filter((x): x is { t2: number; range: [number, number] } => x.range != null);
  const outline: Vec2[] = [];
  if (ranges.length) {
    const first = ranges[0];
    const last = ranges[ranges.length - 1];
    for (const x of ranges) outline.push(fk(x.t2, x.range[0]));
    for (let k = 1; k < n; k++) outline.push(fk(last.t2, lerp(last.range[0], last.range[1], k / n)));
    for (const x of [...ranges].reverse()) outline.push(fk(x.t2, x.range[1]));
    for (let k = 1; k < n; k++) outline.push(fk(first.t2, lerp(first.range[1], first.range[0], k / n)));
  }
  return { alphaMin, alphaMax, theta3Min, theta3Max, muMin, muMax, kaMin, kaMax, khMin, khMax, failures, samples, alphaWindow, clipped, outline };
}

export type CheckLevel = 'ok' | 'warn' | 'fail';

export interface LegCheck {
  id: string;
  label: string;
  value: string;
  limit: string;
  level: CheckLevel;
}

export interface GravityLoad {
  /** Gravity joint torques with the leg hanging at the swing apex (kg·cm, signed). */
  hipJointKgCm: number;
  kneeJointKgCm: number;
  /** Mapped to the actuators through k_a / k_h (magnitude). */
  hipKgCm: number;
  kneeKgCm: number;
}

export interface SwingSpeed {
  /** Peak servo speeds for a triangular profile over each half of the swing (°/s). */
  hipDegS: number;
  kneeDegS: number;
  /** Servo no-load speed at the selected voltage (°/s). */
  servoDegS: number;
  /** Peak mechanical power τ·ω in the swing (W). */
  hipPowerW: number;
  kneePowerW: number;
}

export interface StructureResult {
  /** Bending stress σ = 6M / (w h²) for a solid rectangle (MPa), and SF = allowable / σ. */
  thighMomentNmm: number;
  shinMomentNmm: number;
  thighStressMPa: number;
  shinStressMPa: number;
  thighSF: number;
  shinSF: number;
  /** Pin bearing p = F / (d·t) (MPa): knee pin and drive pins (rod / pulley). */
  kneePinN: number;
  kneePinMPa: number;
  drivePinN: number;
  drivePinMPa: number;
  pinSF: number;
}

export interface PowerResult {
  energyWh: number;
  runtimeMin: number;
}

/** One servo's rotation window (servo angle, °) and the part of it the leg uses. */
export interface ServoWindow {
  /** Horn centre (calibrated neutral). */
  centerDeg: number;
  /** Allowed travel: min(rotation limit, safe travel). */
  limitDeg: number;
  /** Travel the leg needs (key postures and the workspace). */
  minDeg: number;
  maxDeg: number;
}

/** Requirements saved before per-servo limits: one range for every servo. */
export function migrateRequirements(saved: Partial<LegRequirements> & { servoRangeDeg?: number }): Partial<LegRequirements> {
  const { servoRangeDeg, ...rest } = saved;
  if (servoRangeDeg == null) return rest;
  return {
    hipServoRangeDeg: servoRangeDeg,
    kneeServoRangeDeg: servoRangeDeg,
    rollServoRangeDeg: servoRangeDeg,
    ...rest,
  };
}

export interface LegAnalysis {
  design: LegDesign;
  effective: LegDesign;
  requirements: LegRequirements;
  servo: ServoSpec;
  legForceKgf: number;
  postures: PostureResult[];
  sweep: WorkspaceSweep;
  hipSpanDeg: number;
  /** Servo travel allowed: min(safe travel, that servo's rotation limit). */
  hipTravelLimitDeg: number;
  kneeTravelLimitDeg: number;
  rollTravelLimitDeg: number;
  kneeSpanDeg: number;
  /** Roll span needed (3-DOF; 0 for 2-DOF). */
  rollSpanDeg: number;
  /** Rotation windows for the 3D view: knee in its servo angle α, roll null for 2-DOF. */
  servoWindows: { hip: ServoWindow; knee: ServoWindow | null; roll: ServoWindow | null };
  hipStaticKgCm: number;
  kneeStaticKgCm: number;
  rollStaticKgCm: number;
  hipRequiredKgCm: number;
  kneeRequiredKgCm: number;
  rollRequiredKgCm: number;
  /** Peak pushrod force / belt tension over stance poses (static, N); 0 for direct drive. */
  driveForceMaxN: number;
  belt: BeltGeometry | null;
  /** Inboard knee servo bars / gear pair (null when outboard / not a hub drive). */
  transfer: KneeTransfer | null;
  /** Bars: worst effective transmission angle over the knee travel (°), bar force (static, N) and bar pin bearing (MPa). */
  barPsiMinDeg: number;
  barForceN: number;
  barPinMPa: number;
  /** Bars: closest bar edge to the hub boss on the hip axis (mm); negative = the bar hits it. */
  barClearMm: number;
  /** Gear tooth force (static, N), Lewis bending stress (MPa) and SF; knee–hip servo body gap (mm). */
  gearToothN: number;
  gearStressMPa: number;
  gearSF: number;
  kneeServoGapMm: number;
  inertia: LegInertia;
  /** Hip torque to swing the unloaded leg push-off → touchdown in swingTimeS (kg·cm). */
  hipSwingKgCm: number;
  mechanism: Mechanism;
  gravity: GravityLoad;
  speed: SwingSpeed;
  structure: StructureResult;
  power: PowerResult;
  checks: LegCheck[];
  passed: boolean;
  calibration: {
    hipCenterDeg: number;
    kneeCenterDeg: number;
    usPerDeg: number;
    hipClampDeg: [number, number];
    kneeClampDeg: [number, number];
    kneeBendClampDeg: [number, number];
  };
}

const fmt = (v: number, d = 1) => (Number.isFinite(v) ? v.toFixed(d) : '—');

export interface LegInertia {
  /** Swinging mass (g) and moment of inertia about the hip pitch axis (kg·cm²) at the walk pose. */
  massG: number;
  hipKgCm2: number;
  /** Mass of the knee drive that swings with the leg (g). */
  driveMassG: number;
  parts: { label: string; massG: number; kgCm2: number }[];
}

/**
 * Leg inertia about the hip pitch axis. A chassis-mounted knee servo does not
 * swing; a direct-drive servo sits at the knee and dominates the far end.
 */
export function legInertia(design: LegDesign, servo: ServoSpec, pose: LegPose): LegInertia {
  const d = effective(design);
  const parts: LegInertia['parts'] = [];
  const r2 = (p: Vec2) => p[0] * p[0] + p[1] * p[1];
  const mid = (a: Vec2, b: Vec2): Vec2 => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
  // g·mm² → kg·cm²: ×1e-3 (g→kg) ×1e-2 (mm²→cm²)
  const push = (label: string, g: number, gmm2: number) => parts.push({ label, massG: g, kgCm2: gmm2 * 1e-5 });
  push('Thigh', d.thighMassG, (d.thighMassG * d.thighMm ** 2) / 3);
  push('Shin', d.shinMassG, d.shinMassG * (d.shinMm ** 2 / 12 + r2(mid(pose.knee, pose.foot))));
  push('Foot', d.footMassG, d.footMassG * r2(pose.foot));
  let driveMass = 0;
  if (d.kneeDrive === 'bellcrank') {
    const b = pose.bell;
    const bp = b?.pivot ?? bellPivotAt(d, pose.theta2);
    driveMass = 2 * PUSHROD_MASS_G + BELL_CRANK_MASS_G;
    push('Upper rod', PUSHROD_MASS_G, PUSHROD_MASS_G * (d.bellRod1Mm ** 2 / 12 + r2(mid(pose.crankTip ?? pose.hip, b?.inTip ?? bp))));
    push('Bell crank', BELL_CRANK_MASS_G, BELL_CRANK_MASS_G * r2(bp));
    push('Lower rod', PUSHROD_MASS_G, PUSHROD_MASS_G * (d.bellRod2Mm ** 2 / 12 + r2(mid(b?.outTip ?? bp, pose.leverTip))));
  } else if (d.kneeDrive === 'linkage') {
    const a = pose.crankTip ?? pose.hip;
    driveMass = PUSHROD_MASS_G;
    push('Pushrod', PUSHROD_MASS_G, PUSHROD_MASS_G * (d.couplerMm ** 2 / 12 + r2(mid(a, pose.leverTip))));
  } else if (d.kneeDrive === 'belt') {
    const b = beltGeometry(d);
    driveMass = b.massG + d.kneePulleyMassG;
    push('Belt', b.massG, (b.massG * d.thighMm ** 2) / 3);
    push('Knee pulley', d.kneePulleyMassG, d.kneePulleyMassG * r2(pose.knee));
  } else {
    // Servo body extends from the knee back up the thigh; its centroid sits
    // (length/2 − shaft offset) from the shaft.
    const back = servo.body.lengthMm / 2 - servo.shaft.fromEndMm;
    const at = d.thighMm - back;
    driveMass = servo.massG;
    push('Knee servo', servo.massG, servo.massG * at * at);
  }
  return {
    massG: parts.reduce((m, p) => m + p.massG, 0),
    hipKgCm2: parts.reduce((m, p) => m + p.kgCm2, 0),
    driveMassG: driveMass,
    parts,
  };
}

/** Peak pushrod force / belt tension over stance poses (N); 0 for direct drive. */
function driveForceMax(eff: LegDesign, stance: PostureResult[]): number {
  return eff.kneeDrive === 'direct' ? 0 : Math.max(0, ...stance.map((p) => p.driveForceN ?? Infinity));
}

/**
 * Q1 §4.3 gravity torques with the leg hanging (swing): the hip carries every
 * swinging mass, the knee only the parts below it (shin, foot). Mapped to the
 * actuators with τ_m,h = τ_h + k_h τ_k and τ_m,k = k_a τ_k / η.
 */
export function gravityLoad(design: LegDesign, r: LegRequirements, servo: ServoSpec, pose: LegPose): GravityLoad {
  const d = effective(design);
  const midX = (a: Vec2, b: Vec2) => (a[0] + b[0]) / 2;
  // Σ m·x of the hanging masses (g·mm); x is the horizontal lever arm about each joint.
  let hip = d.thighMassG * midX(pose.hip, pose.knee) + d.shinMassG * midX(pose.knee, pose.foot) + d.footMassG * pose.foot[0];
  const knee = d.shinMassG * (midX(pose.knee, pose.foot) - pose.knee[0]) + d.footMassG * (pose.foot[0] - pose.knee[0]);
  if (d.kneeDrive === 'direct') {
    const back = servo.body.lengthMm / 2 - servo.shaft.fromEndMm;
    hip += servo.massG * dir(pose.theta2)[0] * (d.thighMm - back);
  } else if (d.kneeDrive === 'belt') {
    hip += d.kneePulleyMassG * pose.knee[0] + beltGeometry(d).massG * midX(pose.hip, pose.knee);
  } else if (pose.bell && pose.crankTip) {
    const b = pose.bell;
    hip += PUSHROD_MASS_G * (midX(pose.crankTip, b.inTip) + midX(b.outTip, pose.leverTip)) + BELL_CRANK_MASS_G * b.pivot[0];
  } else if (pose.crankTip) {
    hip += PUSHROD_MASS_G * midX(pose.crankTip, pose.leverTip);
  }
  // g·mm → kg·cm; sign follows τ = Jᵀ F (a mass forward of the joint pulls it forward).
  const hipJ = -hip * 1e-4;
  const kneeJ = -knee * 1e-4;
  const tr = transmission(design, pose.theta2, pose.theta3, pose.alpha);
  const ka = tr?.ka ?? 1;
  const kh = tr?.kh ?? 0;
  return {
    hipJointKgCm: hipJ,
    kneeJointKgCm: kneeJ,
    hipKgCm: Math.abs(hipJ + kh * kneeJ),
    kneeKgCm: Math.abs(ka * kneeJ) / kneeEfficiency(d, r),
  };
}

/** Q1 §8 link bending and pin bearing pressure from the stance loads. */
export function structureOf(d: LegDesign, r: LegRequirements, stance: PostureResult[], driveN: number): StructureResult {
  const toNmm = (kgcm: number) => kgcm * KGF_N * 10;
  const thighM = toNmm(Math.max(0, ...stance.map((p) => Math.abs(p.hipJointKgCm))));
  const shinM = toNmm(Math.max(0, ...stance.map((p) => Math.abs(p.kneeJointKgCm))));
  const w = Math.max(0.1, d.linkSectionWMm);
  const h = Math.max(0.1, d.linkSectionHMm);
  const sigma = (m: number) => (6 * m) / (w * h * h);
  const pinA = Math.max(0.01, d.pinDiameterMm * d.pinContactMm);
  const drivePinN = Number.isFinite(driveN) ? driveN : 0;
  // Worst case: foot reaction and drive force in line on the knee pin.
  const kneePinN = legForceKgf(r) * KGF_N + drivePinN;
  const ts = sigma(thighM);
  const ss = sigma(shinM);
  const kp = kneePinN / pinA;
  const dp = drivePinN / pinA;
  const sf = (allow: number, v: number) => (v > 1e-9 ? allow / v : Infinity);
  return {
    thighMomentNmm: thighM,
    shinMomentNmm: shinM,
    thighStressMPa: ts,
    shinStressMPa: ss,
    thighSF: sf(r.allowableStressMPa, ts),
    shinSF: sf(r.allowableStressMPa, ss),
    kneePinN,
    kneePinMPa: kp,
    drivePinN,
    drivePinMPa: dp,
    pinSF: sf(r.allowableBearingMPa, Math.max(kp, dp)),
  };
}

export function analyzeLeg(design: LegDesign, r: LegRequirements, servo: ServoSpec): LegAnalysis {
  const eff = effective(design);
  const postures: PostureResult[] = postureTargets(r).map((p) => {
    const ik = inverseKinematics(eff, p.target[0], p.target[1], r.reachMarginMm);
    const pose = poseFromAngles(design, ik.theta2, ik.theta3);
    const t = servoTorques(design, r, pose);
    return {
      ...p,
      pose,
      reachClamped: ik.clamped,
      hipKgCm: t.hip,
      kneeKgCm: t.knee,
      driveForceN: t.driveForceN,
      ka: t.ka,
      kh: t.kh,
      hipJointKgCm: t.hipJoint,
      kneeJointKgCm: t.kneeJoint,
    };
  });
  // Knee servo window: ±(servo range, capped by its safe travel)/2 about the centre of the key postures.
  const postureAlphas = postures.map((p) => p.pose.alpha).filter((v): v is number => v != null && Number.isFinite(v));
  const postureAlphaSpan = postureAlphas.length ? Math.max(...postureAlphas) - Math.min(...postureAlphas) : 0;
  const alphaCentre = postureAlphas.length ? (Math.max(...postureAlphas) + Math.min(...postureAlphas)) / 2 : 0;
  const limitOf = (range: number) => Math.min(servo.safeDeg, Math.max(10, range));
  const hipLimit = limitOf(r.hipServoRangeDeg);
  const travelLimit = limitOf(r.kneeServoRangeDeg);
  const rollLimit = limitOf(r.rollServoRangeDeg);
  const sweep = sweepWorkspace(design, r, 13, postureAlphas.length ? [alphaCentre - travelLimit / 2, alphaCentre + travelLimit / 2] : null);
  const stance = postures.filter((p) => p.stance);
  const maxOf = (vals: (number | null)[]) => vals.reduce<number>((m, v) => (v == null ? Infinity : Math.max(m, v)), 0);
  const hipStatic = maxOf(stance.map((p) => p.hipKgCm));
  const kneeStatic = maxOf(stance.map((p) => p.kneeKgCm));
  const f = legForceKgf(r);
  // Abduction under load: foot sits sideways of the roll axis at walk height.
  const rollLoaded = [Math.max(r.rollMinDeg, -r.rollStanceDeg), 0, Math.min(r.rollMaxDeg, r.rollStanceDeg)];
  const rollArm = Math.max(...rollLoaded.map((t) => Math.abs(design.hipRollOffsetMm * cosD(t) + r.walkHeightMm * sinD(t))));
  const rollStatic = r.legDof === 2 ? 0 : (f * rollArm) / 10;
  const sf = r.safetyFactor;
  const hipSpan = r.hipMaxDeg - r.hipMinDeg;
  const rollSpan = r.legDof === 3 ? r.rollMaxDeg - r.rollMinDeg : 0;
  const kneeSpan = Math.max(sweep.alphaMax - sweep.alphaMin, postureAlphaSpan);
  const driveForceMaxN = driveForceMax(eff, stance);
  const belt = eff.kneeDrive === 'belt' ? beltGeometry(eff) : null;
  const transfer0 = kneeTransfer(design);
  // Bars: square the hub lever to the line of centres at mid knee travel.
  const transfer: KneeTransfer | null =
    transfer0 && transfer0.kind !== 'gears'
      ? { ...transfer0, phaseDeg: wrapDeg(transferLinePitch(transfer0) + 90 - (sweep.alphaMin + sweep.alphaMax) / 2) }
      : transfer0;
  let barFactorMin = 1;
  if (transfer && transfer.kind !== 'gears' && Number.isFinite(sweep.alphaMin) && Number.isFinite(sweep.alphaMax)) {
    for (let i = 0; i <= 90; i++) barFactorMin = Math.min(barFactorMin, barLeverFactor(transfer, sweep.alphaMin + ((sweep.alphaMax - sweep.alphaMin) * i) / 90));
  }
  const linked = !!transfer && transfer.kind !== 'gears';
  const barPsiMinDeg = linked ? Math.asin(Math.min(1, barFactorMin)) / RAD : 90;
  // Force per bar: the bars share the servo torque.
  const barForceN = linked && transfer ? (kneeStatic * KGF_N * 10) / (transfer.armMm * Math.max(1e-3, barFactorMin) * transfer.bars) : 0;
  const barPinMPa = barForceN / Math.max(1e-6, eff.pinDiameterMm * eff.pinContactMm);
  // Closest approach of a bar edge to the hub boss on the hip axis (and the servo boss).
  const barClearMm =
    linked && transfer ? transfer.armMm * barFactorMin - Math.max(hubBossRadius(servo), 4.5) - KNEE_BAR_WIDTH_MM / 2 : Infinity;
  // Hub torque = knee servo torque × η_gear; tooth force at the pitch radius.
  const gearToothN = transfer?.kind === 'gears' ? (kneeStatic * r.etaGear * KGF_N * 10) / (transfer.centreMm / 2) : 0;
  const gearStressMPa = transfer?.kind === 'gears' ? gearToothN / (transfer.faceMm * transfer.module * lewisY(transfer.teeth)) : 0;
  const gearSF = gearStressMPa > 1e-9 ? r.allowableStressMPa / gearStressMPa : Infinity;
  const kneeServoGapMm = transfer
    ? polygonGap(servoFootprint(servo, [0, 0], eff.hipServoBodyDeg), servoFootprint(servo, transfer.servoAt, eff.kneeServoBodyDeg))
    : Infinity;
  const walkPose = postures.find((p) => p.id === 'walk')!.pose;
  const inertia = legInertia(design, servo, walkPose);
  // Swing push-off → touchdown with a triangular velocity profile: peak θ̈ = 4Δθ / T².
  const td = postures.find((p) => p.id === 'touchdown')!.pose.theta2;
  const po = postures.find((p) => p.id === 'pushoff')!.pose.theta2;
  const accel = (4 * Math.abs(td - po) * RAD) / Math.max(0.01, r.swingTimeS) ** 2;
  const hipSwing = (inertia.hipKgCm2 * 1e-4 * accel) / (KGF_N / 100); // N·m → kg·cm
  const mechanism = mechanismOf(design);
  const swingPost = postures.find((p) => p.id === 'swing')!;
  const gravity = gravityLoad(design, r, servo, swingPost.pose);
  // Swing push-off → apex → touchdown, each half in T/2 with a triangular
  // velocity profile: peak ω = 2Δ / (T/2) = 4Δ / T.
  const poPose = postures.find((p) => p.id === 'pushoff')!.pose;
  const tdPose = postures.find((p) => p.id === 'touchdown')!.pose;
  const T = Math.max(0.01, r.swingTimeS);
  const halfPeak = (a: number | null, b: number | null, c: number | null) =>
    a == null || b == null || c == null ? Infinity : (4 * Math.max(Math.abs(b - a), Math.abs(c - b))) / T;
  const hipDegS = halfPeak(poPose.theta2, swingPost.pose.theta2, tdPose.theta2);
  const kneeDegS = halfPeak(poPose.alpha, swingPost.pose.alpha, tdPose.alpha);
  const servoDegS = 60 / Math.max(0.01, servo.rating.speedSecPer60);
  const nm = (kgcm: number) => (kgcm * KGF_N) / 100;
  const speed: SwingSpeed = {
    hipDegS,
    kneeDegS,
    servoDegS,
    hipPowerW: nm(hipSwing + gravity.hipKgCm) * hipDegS * RAD,
    kneePowerW: nm(gravity.kneeKgCm) * kneeDegS * RAD,
  };
  const structure = structureOf(eff, r, stance, driveForceMaxN);
  const energyWh = r.batteryVoltageV * r.batteryCapacityAh * r.batteryUsableFraction;
  const power: PowerResult = { energyWh, runtimeMin: (energyWh / Math.max(0.1, r.averagePowerW)) * 60 };

  const checks: LegCheck[] = [];
  const add = (id: string, label: string, value: string, limit: string, level: CheckLevel) =>
    checks.push({ id, label, value, limit, level });
  const lvl = (ok: boolean, warn = false): CheckLevel => (ok ? (warn ? 'warn' : 'ok') : 'fail');

  add('linkage', hasPushrod(eff) ? 'Linkage assembles over the ROM' : 'Knee drive covers the ROM', `${sweep.samples - sweep.failures}/${sweep.samples} poses`, 'all', lvl(sweep.failures === 0));
  const travelText = (range: number, limit: number) =>
    `≤ ${fmt(limit, 0)}° (${range < servo.safeDeg ? `±${fmt(range / 2, 0)}° limit` : `${servo.safeDeg}° safe`})`;
  add('hipSpan', 'Hip servo travel', `${fmt(hipSpan)}°`, travelText(r.hipServoRangeDeg, hipLimit), lvl(hipSpan <= hipLimit + 1e-6));
  add(
    'kneeSpan',
    'Knee servo travel',
    `${fmt(kneeSpan)}°${sweep.clipped ? ' (window-limited)' : ''}`,
    travelText(r.kneeServoRangeDeg, travelLimit),
    lvl(Number.isFinite(kneeSpan) && kneeSpan <= travelLimit + 1e-6, !sweep.clipped && kneeSpan > travelLimit - 5)
  );
  if (r.legDof === 3) add('rollSpan', 'Roll servo travel', `${fmt(rollSpan)}°`, travelText(r.rollServoRangeDeg, rollLimit), lvl(rollSpan <= rollLimit + 1e-6));
  if (hasPushrod(eff)) {
    add(
      'mu',
      eff.kneeDrive === 'bellcrank' ? 'Transmission angles μ (both rods, worst)' : 'Transmission angle μ',
      `${fmt(sweep.muMin)}°–${fmt(sweep.muMax)}°`,
      `${r.muMinDeg}°–${r.muMaxDeg}°`,
      lvl(sweep.failures === 0 && sweep.muMin >= r.muMinDeg - 1e-6 && sweep.muMax <= r.muMaxDeg + 1e-6)
    );
  }
  for (const p of postures) {
    const inHip = p.pose.theta2 >= r.hipMinDeg - 1e-6 && p.pose.theta2 <= r.hipMaxDeg + 1e-6;
    const inKnee = p.pose.phi >= r.kneeBendMinDeg - 1e-6 && p.pose.phi <= r.kneeBendMaxDeg + 1e-6;
    add(
      `pose-${p.id}`,
      `${p.label} reachable`,
      `θ2 ${fmt(p.pose.theta2)}°, φ ${fmt(p.pose.phi)}°`,
      p.reachClamped ? 'out of reach' : 'within joint limits',
      lvl(!p.reachClamped && inHip && inKnee && p.pose.alpha != null)
    );
  }
  const torque = (id: string, label: string, stat: number) => {
    const req = stat * sf;
    const ratio = stat / servo.stallKgCm;
    add(
      id,
      label,
      `${fmt(req, 2)} kg·cm (static ${fmt(ratio * 100, 0)}%)`,
      `≤ ${servo.stallKgCm} stall, ≤ ${fmt(servo.maxStaticRatio * 100, 0)}% static`,
      lvl(req <= servo.stallKgCm && ratio <= servo.maxStaticRatio, req > servo.stallKgCm * 0.85)
    );
  };
  torque('hipTorque', 'Hip pitch torque × SF', hipStatic);
  torque('kneeTorque', 'Knee torque × SF', kneeStatic);
  if (r.legDof === 3) torque('rollTorque', 'Hip roll torque × SF', rollStatic);
  if (belt) {
    const tension = driveForceMaxN * sf;
    add(
      'beltTension',
      'Belt tension × SF',
      `${fmt(tension, 0)} N (${fmt(belt.ratio, 2)}:1, ${eff.kneePulleyTeeth}T knee pulley)`,
      `≤ ${fmt(eff.beltAllowableN, 0)} N allowable`,
      lvl(tension <= eff.beltAllowableN, tension > eff.beltAllowableN * 0.85)
    );
    add('beltLoop', 'Belt loop', `${belt.teeth}T · ${fmt(belt.teeth * eff.beltPitchMm, 0)} mm`, `C = ${fmt(belt.centreMm)} mm; idler for tension`, 'ok');
  }
  if (transfer) {
    add(
      'kneeMount',
      'Inboard knee servo clears the hip servo',
      kneeServoGapMm >= 0 ? `gap ${fmt(kneeServoGapMm)} mm` : `overlap ${fmt(-kneeServoGapMm)} mm`,
      `≥ 2 mm (at ${fmt(transfer.orbitDeg, 0)}°, ${fmt(transfer.centreMm)} mm)`,
      kneeServoGapMm < 0 ? 'fail' : kneeServoGapMm < 2 ? 'warn' : 'ok'
    );
    if (transfer.kind === 'gears') {
      add(
        'kneeGear',
        'Knee gear tooth bending (Lewis)',
        `${fmt(gearStressMPa)} MPa · F_t ${fmt(gearToothN, 0)} N (SF ${fmt(gearSF)})`,
        `SF ≥ ${r.structSafetyFactor} · m ${transfer.module} z ${transfer.teeth} b ${transfer.faceMm}`,
        lvl(gearSF >= r.structSafetyFactor)
      );
    } else {
      const pinSF = r.allowableBearingMPa / Math.max(1e-9, barPinMPa);
      add(
        'kneeBars',
        transfer.kind === 'plate' ? 'Knee servo link to the triangle plate' : `Knee servo bars (${transfer.bars === 2 ? '2, one each side' : '1 bar'})`,
        `ψ min ${fmt(barPsiMinDeg)}° · F ${fmt(barForceN, 0)} N/bar · pin ${fmt(barPinMPa)} MPa`,
        `ψ ≥ ${r.muMinDeg}° · pin SF ≥ ${r.structSafetyFactor}`,
        lvl(barPsiMinDeg >= r.muMinDeg - 1e-6 && pinSF >= r.structSafetyFactor)
      );
      add(
        'kneeBarClear',
        transfer.kind === 'plate' ? 'Link clears the hip axis and servo shaft' : 'Bars clear the hip axis and servo shaft',
        barClearMm >= 0 ? `${fmt(barClearMm)} mm` : `HIT ${fmt(-barClearMm)} mm`,
        `≥ 1 mm past the ⌀${fmt(2 * hubBossRadius(servo))} hub (lever ${fmt(transfer.armMm)} · sin ψ)`,
        barClearMm < 0 ? 'fail' : barClearMm < 1 ? 'warn' : 'ok'
      );
    }
  }
  add(
    'swing',
    'Hip swing torque (dynamic)',
    `${fmt(hipSwing, 2)} kg·cm · I ${fmt(inertia.hipKgCm2, 2)} kg·cm²`,
    `≤ ${fmt(servo.stallKgCm * servo.maxStaticRatio, 1)} (swing in ${r.swingTimeS} s)`,
    hipSwing <= servo.stallKgCm * servo.maxStaticRatio ? 'ok' : 'warn'
  );
  if (hasPushrod(eff)) {
    const kaPeak = Math.max(Math.abs(sweep.kaMin), Math.abs(sweep.kaMax));
    add(
      'singularity',
      'Near-singularity sweep k_a',
      `${fmt(sweep.kaMin, 2)} … ${fmt(sweep.kaMax, 2)} (k_h ${fmt(sweep.khMin, 2)} … ${fmt(sweep.khMax, 2)})`,
      '|k_a| ≤ 2, away from toggle',
      Number.isFinite(kaPeak) && kaPeak <= 2 ? 'ok' : 'warn'
    );
  }
  add(
    'gravity',
    'Swing-apex gravity × SF (hip / knee)',
    `${fmt(gravity.hipKgCm * sf, 2)} / ${fmt(gravity.kneeKgCm * sf, 2)} kg·cm`,
    `≤ ${fmt(servo.stallKgCm * servo.maxStaticRatio, 1)} kg·cm`,
    lvl(Math.max(gravity.hipKgCm, gravity.kneeKgCm) * sf <= servo.stallKgCm * servo.maxStaticRatio)
  );
  const vmax = Math.max(hipDegS, kneeDegS);
  add(
    'speed',
    'Swing servo speed (hip / knee)',
    `${fmt(hipDegS, 0)} / ${fmt(kneeDegS, 0)} °/s`,
    `≤ ${fmt(servoDegS, 0)} °/s no-load (${servo.rating.speedSecPer60} s/60°)`,
    !Number.isFinite(vmax) || vmax > servoDegS ? 'fail' : vmax > servoDegS * 0.8 ? 'warn' : 'ok'
  );
  const sfS = r.structSafetyFactor;
  add(
    'structure',
    'Link bending σ = 6M / (w·h²)',
    `thigh ${fmt(structure.thighStressMPa)} · shin ${fmt(structure.shinStressMPa)} MPa (SF ${fmt(Math.min(structure.thighSF, structure.shinSF))})`,
    `SF ≥ ${sfS} at ${r.allowableStressMPa} MPa`,
    lvl(Math.min(structure.thighSF, structure.shinSF) >= sfS)
  );
  add(
    'pins',
    'Pin bearing p = F / (d·t)',
    `knee ${fmt(structure.kneePinMPa)} · drive ${fmt(structure.drivePinMPa)} MPa (SF ${fmt(structure.pinSF)})`,
    `SF ≥ ${sfS} at ${r.allowableBearingMPa} MPa`,
    lvl(structure.pinSF >= sfS)
  );
  add('runtime', 'Battery runtime estimate', `${fmt(power.runtimeMin, 0)} min (${fmt(power.energyWh)} Wh usable)`, `at ${r.averagePowerW} W average`, 'ok');
  if (r.maxLegLengthMm > 0) {
    const total = eff.thighMm + eff.shinMm;
    add('length', 'Leg length L1 + L2', `${fmt(total)} mm`, `≤ ${r.maxLegLengthMm} mm`, lvl(total <= r.maxLegLengthMm));
  }
  if (eff.kneeDrive === 'bellcrank') {
    const lo = Math.max(eff.pinDiameterMm * 2, 8);
    const inside = eff.bellPivotMm >= lo && eff.bellPivotMm <= eff.thighMm - lo;
    const bendIn = Math.min(eff.bellAngleDeg, 360 - eff.bellAngleDeg);
    add(
      'bellCrank',
      'Bell crank pivot on the thigh',
      `${fmt(eff.bellPivotMm)} mm from the hip · arms ${fmt(eff.bellInMm)} / ${fmt(eff.bellOutMm)} mm at ${fmt(eff.bellAngleDeg, 0)}°`,
      `${fmt(lo, 0)}–${fmt(eff.thighMm - lo, 0)} mm, arm angle 30°–180°`,
      !inside ? 'fail' : bendIn < 30 ? 'warn' : 'ok'
    );
  }
  if (eff.kneeDrive !== 'direct' && eff.linkageOffsetMm < 6) {
    add('offset', `${eff.kneeDrive === 'belt' ? 'Belt' : 'Pushrod'} plane offset`, `${fmt(eff.linkageOffsetMm)} mm`, '≥ 6 mm to clear the thigh', 'warn');
  }

  const usPerDeg = (servo.pulseUs.max - servo.pulseUs.min) / servo.travelDeg;
  return {
    design,
    effective: eff,
    requirements: r,
    servo,
    legForceKgf: f,
    postures,
    sweep,
    hipSpanDeg: hipSpan,
    hipTravelLimitDeg: hipLimit,
    kneeTravelLimitDeg: travelLimit,
    rollTravelLimitDeg: rollLimit,
    kneeSpanDeg: kneeSpan,
    rollSpanDeg: rollSpan,
    servoWindows: {
      hip: { centerDeg: (r.hipMinDeg + r.hipMaxDeg) / 2, limitDeg: hipLimit, minDeg: r.hipMinDeg, maxDeg: r.hipMaxDeg },
      knee: postureAlphas.length
        ? {
            centerDeg: alphaCentre,
            limitDeg: travelLimit,
            minDeg: Math.min(...postureAlphas, Number.isFinite(sweep.alphaMin) ? sweep.alphaMin : Infinity),
            maxDeg: Math.max(...postureAlphas, Number.isFinite(sweep.alphaMax) ? sweep.alphaMax : -Infinity),
          }
        : null,
      roll: r.legDof === 3 ? { centerDeg: (r.rollMinDeg + r.rollMaxDeg) / 2, limitDeg: rollLimit, minDeg: r.rollMinDeg, maxDeg: r.rollMaxDeg } : null,
    },
    hipStaticKgCm: hipStatic,
    kneeStaticKgCm: kneeStatic,
    rollStaticKgCm: rollStatic,
    hipRequiredKgCm: hipStatic * sf,
    kneeRequiredKgCm: kneeStatic * sf,
    rollRequiredKgCm: rollStatic * sf,
    driveForceMaxN,
    belt,
    transfer,
    barPsiMinDeg,
    barForceN,
    barPinMPa,
    barClearMm,
    gearToothN,
    gearStressMPa,
    gearSF,
    kneeServoGapMm,
    inertia,
    hipSwingKgCm: hipSwing,
    mechanism,
    gravity,
    speed,
    structure,
    power,
    checks,
    passed: checks.every((c) => c.level !== 'fail'),
    calibration: {
      hipCenterDeg: (r.hipMinDeg + r.hipMaxDeg) / 2,
      kneeCenterDeg: (sweep.alphaMin + sweep.alphaMax) / 2,
      usPerDeg,
      hipClampDeg: [r.hipMinDeg, r.hipMaxDeg],
      kneeClampDeg: [sweep.theta3Min, sweep.theta3Max],
      kneeBendClampDeg: [r.kneeBendMinDeg, r.kneeBendMaxDeg],
    },
  };
}

/** The same leg analysed with each knee drive (other settings unchanged). */
export function compareDrives(design: LegDesign, r: LegRequirements, servo: ServoSpec): { drive: KneeDrive; analysis: LegAnalysis }[] {
  return (Object.keys(KNEE_DRIVES) as KneeDrive[]).map((drive) => ({
    drive,
    analysis: drive === design.kneeDrive ? analyzeLeg(design, r, servo) : analyzeLeg({ ...design, kneeDrive: drive }, r, servo),
  }));
}

export interface OptionResult {
  option: ActuationOption;
  mechanism: Mechanism;
  design: LegDesign;
  analysis: LegAnalysis;
  /** True when this option is the current design (not a synthesized variant). */
  current: boolean;
}

/**
 * Q1 options A–D for the same leg: the current design where it already is one,
 * otherwise a synthesized variant (B: knee servo offset on the chassis, rod
 * Lc = |K − S| at the walk pose; C: parallelogram; D: belt / cable; A: direct).
 */
export function compareOptions(design: LegDesign, r: LegRequirements, servo: ServoSpec): OptionResult[] {
  const cur = mechanismOf(design).option;
  const variant = (o: ActuationOption): LegDesign => {
    if (o === cur) return design;
    if (o === 'A') return { ...design, kneeDrive: 'direct' };
    if (o === 'C') return { ...design, kneeDrive: 'linkage', parallelogram: true };
    if (o === 'D') return { ...design, kneeDrive: 'belt' };
    const walk = inverseKinematics(design, 0, -r.walkHeightMm, r.reachMarginMm);
    const knee = scale(dir(walk.theta2), design.thighMm);
    return {
      ...design,
      kneeDrive: 'linkage',
      parallelogram: false,
      kneeServoXMm: OPTION_B_OFFSET[0],
      kneeServoZMm: OPTION_B_OFFSET[1],
      leverMm: design.crankMm,
      crankIndexDeg: OPTION_B_INDEX_DEG,
      couplerMm: Math.round(len(sub(knee, OPTION_B_OFFSET)) * 10) / 10,
    };
  };
  return (['A', 'B', 'C', 'D'] as ActuationOption[]).map((option) => {
    const d = variant(option);
    return { option, mechanism: mechanismOf(d), design: d, analysis: analyzeLeg(d, r, servo), current: option === cur };
  });
}
