/**
 * Fusion 360 user parameters for a leg design, named as in
 * docs/Dhorix_Q1_Knee_Actuation_Options_and_Calculations.md §9.
 *
 * Angles follow the Q1 doc convention (X forward, Z up, angles from +X, CCW):
 *   q_h = −90° − θ2,  q_k = −φ,  servo crank from +X = −90° − α,  δ = 90° + γ0.
 * Pure numbers (teeth, ratios, η, SF) use an empty unit.
 */
import { KGF_N, plateAngleDeg, type LegAnalysis } from './model.ts';

export interface FusionParameter {
  name: string;
  unit: string;
  expression: string;
  comment: string;
}

const n = (v: number, d = 3) => (Number.isFinite(v) ? String(+v.toFixed(d)) : '0');

export function fusionParameters(a: LegAnalysis): FusionParameter[] {
  const d = a.effective;
  const r = a.requirements;
  const sv = a.servo;
  const out: FusionParameter[] = [];
  const p = (name: string, unit: string, value: number | string, comment: string) =>
    out.push({ name, unit, expression: typeof value === 'number' ? (unit ? `${n(value)} ${unit}` : n(value)) : value, comment });

  // Leg, body and actuator
  p('L_1', 'mm', d.thighMm, 'Hip-to-knee distance');
  p('L_2', 'mm', d.shinMm, 'Knee-to-foot distance');
  p('hip_servo_range', 'deg', r.hipServoRangeDeg, 'Hip servo rotation limit about its centre (±half)');
  p('knee_servo_range', 'deg', r.kneeServoRangeDeg, 'Knee servo rotation limit about its centre (±half)');
  if (r.legDof === 3) p('roll_servo_range', 'deg', r.rollServoRangeDeg, 'Roll servo rotation limit about its centre (±half)');
  p('q_h_min', 'deg', -90 - r.hipMaxDeg, 'Hip angle limit from +X (designer θ2 max)');
  p('q_h_max', 'deg', -90 - r.hipMinDeg, 'Hip angle limit from +X (designer θ2 min)');
  p('q_k_min', 'deg', -r.kneeBendMaxDeg, 'Knee angle relative to thigh (designer φ max, knee-back)');
  p('q_k_max', 'deg', -r.kneeBendMinDeg, 'Knee angle relative to thigh (designer φ min)');
  p('servo_case_X', 'mm', sv.body.lengthMm, `${sv.name} body length (measure the purchased part)`);
  p('servo_case_Y', 'mm', sv.body.widthMm, 'Servo body width');
  p('servo_case_Z', 'mm', sv.body.heightMm, 'Servo body height');
  p('servo_flange_length', 'mm', sv.flange.lengthMm, 'Tip-to-tip across the mounting tabs');
  p('servo_flange_thickness', 'mm', sv.flange.thicknessMm, 'Mounting tab thickness');
  p('servo_flange_height', 'mm', sv.flange.heightFromBaseMm, 'Tab underside above the servo base');
  p('servo_mount_spacing_X', 'mm', sv.mountingHoles.pitchXMm, 'Mounting hole pitch along the body');
  p('servo_mount_spacing_Y', 'mm', sv.mountingHoles.pitchYMm, 'Mounting hole pitch across the body');
  p('servo_mount_hole', 'mm', sv.mountingHoles.diameterMm, 'Mounting hole diameter');
  p('servo_shaft_from_end', 'mm', sv.shaft.fromEndMm, 'Output shaft centre from the body end');
  p('servo_horn_radius', 'mm', sv.horn ? sv.horn.diameterMm / 2 : d.crankMm, 'Usable horn radius');
  p('link_section_W', 'mm', d.linkSectionWMm, 'Thigh / shin section width (across the leg)');
  p('link_section_H', 'mm', d.linkSectionHMm, 'Thigh / shin section depth (in the leg plane)');
  p('foot_diameter', 'mm', d.footDiameterMm, 'Foot contact diameter');
  p('hip_roll_offset', 'mm', d.hipRollOffsetMm, 'Roll axis to leg plane (3-DOF legs)');

  // Remote knee drive
  if (d.kneeDrive === 'linkage') {
    p('s_x', 'mm', d.kneeServoXMm, 'Knee servo pivot X relative to the hip (option B; 0 for C)');
    p('s_z', 'mm', d.kneeServoZMm, 'Knee servo pivot Z relative to the hip');
    p('a', 'mm', d.crankMm, 'Input crank length');
    p('b', 'mm', d.parallelogram ? 'L_1' : d.couplerMm, 'Connecting rod hole-centre distance');
    p('r', 'mm', d.parallelogram ? 'a' : d.leverMm, 'Knee rocker length');
    p('delta', 'deg', 90 + d.crankIndexDeg, 'Rocker-to-shin angular offset (90° + γ0)');
  } else if (d.kneeDrive === 'bellcrank') {
    p('s_x', 'mm', d.kneeServoXMm, 'Knee servo pivot X relative to the hip');
    p('s_z', 'mm', d.kneeServoZMm, 'Knee servo pivot Z relative to the hip');
    p('a', 'mm', d.crankMm, 'Input crank length');
    p('bell_pivot', 'mm', d.bellPivotMm, 'Bell crank pivot from the hip, along the thigh');
    p('bell_pivot_offset', 'mm', d.bellPivotOffsetMm, 'Bell crank pivot square to the thigh (+ forward)');
    p('bell_in', 'mm', d.bellInMm, 'Bell crank input arm (upper rod)');
    p('bell_out', 'mm', d.bellOutMm, 'Bell crank output arm (lower rod)');
    p('bell_angle', 'deg', d.bellAngleDeg, 'Angle from the output arm to the input arm');
    p('b1', 'mm', d.bellRod1Mm, 'Upper rod hole-centre distance (crank → bell crank)');
    p('b2', 'mm', d.bellRod2Mm, 'Lower rod hole-centre distance (bell crank → shin lever)');
    p('r', 'mm', d.leverMm, 'Knee rocker length');
    p('delta', 'deg', 90 + d.crankIndexDeg, 'Rocker-to-shin angular offset (90° + γ0)');
  } else if (d.kneeDrive === 'belt' && a.belt) {
    if (d.beltKind === 'cable') {
      p('drum_servo_radius', 'mm', d.servoDrumRadiusMm, 'Cable drum radius on the hip axis');
      p('drum_knee_radius', 'mm', d.kneeDrumRadiusMm, 'Cable drum radius at the knee');
    } else {
      p('belt_pitch', 'mm', d.beltPitchMm, 'Timing belt pitch');
      p('belt_width', 'mm', d.beltWidthMm, 'Timing belt width');
      p('pulley_servo_teeth', '', d.servoPulleyTeeth, 'Servo (hip-axis) pulley teeth');
      p('pulley_knee_teeth', '', d.kneePulleyTeeth, 'Knee pulley teeth');
      p('pulley_servo_PD', 'mm', 'pulley_servo_teeth * belt_pitch / PI', 'Servo pulley pitch diameter');
      p('pulley_knee_PD', 'mm', 'pulley_knee_teeth * belt_pitch / PI', 'Knee pulley pitch diameter');
      p('belt_loop_teeth', '', a.belt.teeth, 'Closed belt loop length in teeth');
    }
    p('belt_center', 'mm', 'L_1', 'Pulley centre distance (hip axis to knee)');
    p('drive_ratio', '', a.belt.ratio, 'i = R_knee / R_servo');
  }
  p('knee_servo_inboard', '', d.kneeServoSide === 'inboard' ? 1 : 0, '1 = knee servo on the chassis side next to the hip servo');
  if (a.transfer) {
    const t = a.transfer;
    if (t.kind === 'gears') {
      p('knee_gear_module', 'mm', t.module, 'Spur gear module (1:1 pair, 20° pressure angle)');
      p('knee_gear_teeth', '', t.teeth, 'Teeth on each gear');
      p('knee_gear_face', 'mm', t.faceMm, 'Gear face width');
      p('knee_gear_center', 'mm', 'knee_gear_module * knee_gear_teeth', 'Hip axis to knee servo shaft');
    } else {
      if (t.kind === 'plate') {
        p('knee_plate', '', 1, 'Triangle plate on the hip-axis hub: pushrod pin at a, link pin at knee_bar_lever');
        p('knee_plate_angle', 'deg', plateAngleDeg(t), 'Angle between the plate pushrod arm and its link arm');
      }
      p('knee_bar_count', '', t.bars, t.kind === 'plate' ? 'One link from the knee servo horn to the triangle plate' : 'Parallel bars (2 = double lever, one bar each side of the line of centres)');
      p('knee_bar_lever', 'mm', t.armMm, 'Lever length on the knee servo and on the hub (equal)');
      p('knee_gear_center', 'mm', t.centreMm, 'Hip axis to knee servo shaft = bar hole-centre length');
      p('knee_bar_length', 'mm', 'knee_gear_center', 'Bar hole-centre distance (parallelogram)');
      p('knee_bar_phase', 'deg', -t.phaseDeg, 'Hub lever angle relative to the knee crank (Q1 convention)');
    }
    p('knee_servo_orbit', 'deg', t.orbitDeg, 'Knee servo position around the hip axis (from +X, CCW)');
    p('knee_servo_x', 'mm', 'knee_gear_center * cos(knee_servo_orbit)', 'Knee servo shaft X from the hip');
    p('knee_servo_z', 'mm', 'knee_gear_center * sin(knee_servo_orbit)', 'Knee servo shaft Z from the hip');
  }
  p('alpha_min', 'deg', -90 - a.sweep.alphaMax, 'Knee servo output rotation (from +X)');
  p('alpha_max', 'deg', -90 - a.sweep.alphaMin, 'Knee servo output rotation (from +X)');
  p('pivot_pin_diameter', 'mm', d.pinDiameterMm, 'Pivot pin diameter');
  p('pivot_pin_contact', 'mm', d.pinContactMm, 'Printed bearing length per pin');
  if ((d.kneeDrive === 'linkage' || d.kneeDrive === 'bellcrank') && d.kneeLeverShape === 'triangle') {
    p('knee_plate_web', 'mm', d.kneeLeverWebMm, 'Triangle shin lever: third corner down the shin from the knee pin');
  }
  p('rod_offset', 'mm', d.linkageOffsetMm, 'Lateral spacing from thigh to rod / belt / knee servo');

  // Mass, torque and performance
  p('m_servo', 'g', sv.massG, 'Servo mass');
  p('m_thigh', 'g', d.thighMassG, 'Thigh mass');
  p('m_shin', 'g', d.shinMassG, 'Shin mass');
  p('m_foot', 'g', d.footMassG, 'Foot mass');
  p('F_foot_required', 'N', a.legForceKgf * KGF_N, 'Static foot reaction per stance leg');
  p('step_height', 'mm', r.stepHeightMm, 'Foot lift at the swing apex');
  p('stride_length', 'mm', r.strideMm, 'Stride length at walk height');
  p('swing_time', 's', r.swingTimeS, 'Push-off → touchdown');
  p('servo_tau_peak', '', sv.stallKgCm, 'Stall torque, kg·cm (not continuous)');
  p('servo_tau_cont', '', sv.stallKgCm * sv.maxStaticRatio, 'Static design limit, kg·cm');
  p('servo_omega_max', '', 60 / sv.rating.speedSecPer60, 'No-load speed, deg/s');
  p('eta_direct', '', r.etaDirect, 'Direct-drive efficiency');
  p('eta_linkage', '', r.etaLinkage, 'Linkage efficiency');
  p('eta_belt', '', r.etaBelt, 'Belt / cable efficiency');
  p('SF_torque', '', r.safetyFactor, 'Torque safety factor');
  p('SF_structure', '', r.structSafetyFactor, 'Structural safety factor');
  p('battery_voltage', '', r.batteryVoltageV, 'V');
  p('battery_capacity', '', r.batteryCapacityAh, 'Ah');
  p('P_average', '', r.averagePowerW, 'Average electrical power, W');
  return out;
}

const csvCell = (s: string) => (/[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s);

/** CSV for Fusion 360 parameter import add-ins: Name, Unit, Expression, Comment. */
export function fusionParametersCsv(a: LegAnalysis): string {
  const rows = fusionParameters(a).map((p) => [p.name, p.unit, p.expression, p.comment].map(csvCell).join(','));
  return ['Name,Unit,Expression,Comment', ...rows].join('\n') + '\n';
}

export function fusionParametersJson(a: LegAnalysis, title: string): string {
  return (
    JSON.stringify(
      {
        title,
        convention: 'Q1 doc §2: X forward, Z up, angles from +X CCW. q_h = −90 − θ2, q_k = −φ, delta = 90 + γ0.',
        knee: { option: a.mechanism.option, mechanism: a.mechanism.name, mapping: a.mechanism.mapping },
        parameters: fusionParameters(a),
      },
      null,
      2
    ) + '\n'
  );
}
