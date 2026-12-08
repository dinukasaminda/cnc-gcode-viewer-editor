/**
 * Fusion 360 user parameters for a leg design, named as in
 * docs/Dhorix_Q1_Knee_Actuation_Options_and_Calculations.md §9.
 *
 * Angles follow the Q1 doc convention (X forward, Z up, angles from +X, CCW):
 *   q_h = −90° − θ2,  q_k = −φ,  servo crank from +X = −90° − α,  δ = 90° + γ0.
 * Pure numbers (teeth, ratios, η, SF) use an empty unit.
 */
import { KGF_N, type LegAnalysis } from './model.ts';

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
  p('alpha_min', 'deg', -90 - a.sweep.alphaMax, 'Knee servo output rotation (from +X)');
  p('alpha_max', 'deg', -90 - a.sweep.alphaMin, 'Knee servo output rotation (from +X)');
  p('pivot_pin_diameter', 'mm', d.pinDiameterMm, 'Pivot pin diameter');
  p('pivot_pin_contact', 'mm', d.pinContactMm, 'Printed bearing length per pin');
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
