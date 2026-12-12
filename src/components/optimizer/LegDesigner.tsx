/**
 * Robot leg mechanism designer (docs/robot-leg-calculations.md): requirement,
 * geometry and servo placement inputs, live checks, an optimizer dialog and
 * dimensioned drawing export (PDF / PNG / SVG).
 */
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { MeshViewer3D, type PartDragEvent, type ViewerPart } from '../MeshViewer3D';
import { buildLeg3D } from '../../core/robotLeg/leg3d';
import { NumberInput } from '../NumberInput';
import { Dialog } from './OptimizerDialogs';
import { sheetToPdf, sheetToPng, sheetToSvg, type Sheet } from '../../core/drawing/sheet';
import {
  DEFAULT_LEG,
  KNEE_DRIVES,
  bellPivotAt,
  compareOptions,
  plateAngleDeg,
  kneeEfficiency,
  poseFromAngles,
  theta3FromServos,
  type KneeDrive,
  type LegAnalysis,
  type LegDesign,
  type Vec2,
} from '../../core/robotLeg/model';
import {
  DEFAULT_RANGES,
  LEG_VARIABLES,
  OBJECTIVES,
  optimizeLeg,
  type LegObjective,
  type LegOptimizeResult,
  type LegVariable,
  type VariableRange,
} from '../../core/robotLeg/optimize';
import { SERVO_LIBRARY, libraryJson, ratingAt, type ServoEntry } from '../../core/servos/library';
import { saveFile, saveFiles } from '../../core/platform';
import { saveFusionParameters, type LegDesigner } from './useLegDesign';
import { INPUT_TAGS, shownTag } from '../../core/robotLeg/inputTags';
import { gaitServoTable, gaitTableCsv, gaitTablesHeader, gaitTablesJson } from '../../core/robotLeg/gaitExport';
import { SIM_MODES, type SimMode } from '../../core/robotLeg/legSim';

const f = (v: number | null | undefined, d = 1) => (v == null || !Number.isFinite(v) ? '—' : v.toFixed(d));
const slug = (s: string) => s.trim().toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'leg';

function Num({
  label,
  value,
  onChange,
  step = 1,
  min,
  max,
  decimals = 1,
  disabled,
  title,
  tag,
}: {
  label: ReactNode;
  value: number;
  onChange: (v: number) => void;
  step?: number;
  min?: number;
  max?: number;
  decimals?: number;
  disabled?: boolean;
  title?: string;
  /** Balloon number on the Leg assembly sheet. */
  tag?: number;
}) {
  return (
    <label title={title}>
      <Tagged n={tag}>{label}</Tagged>
      <NumberInput value={value} onChange={onChange} step={step} min={min} max={max} decimals={decimals} disabled={disabled} />
    </label>
  );
}

/** Field label with its balloon number from sheet 1 (Leg assembly). */
function Tagged({ n, children }: { n?: number; children: ReactNode }) {
  if (n == null) return <>{children}</>;
  const t = INPUT_TAGS[n - 1];
  return (
    <span className="leg-tagged">
      <span className={`leg-tag leg-tag-${t.group}`} title={`Balloon ${n} on sheet 1 (Leg assembly)`}>
        {n}
      </span>
      {children}
    </span>
  );
}

function Group({ title, children, open = true }: { title: string; children: ReactNode; open?: boolean }) {
  return (
    <details className="leg-group" open={open}>
      <summary>{title}</summary>
      <div className="leg-group-body">{children}</div>
    </details>
  );
}

// ---------------------------------------------------------------- controls

export function LegControls({
  leg,
  onOptimize,
  onExport,
  onEditServo,
}: {
  leg: LegDesigner;
  onOptimize: () => void;
  onExport: () => void;
  onEditServo: () => void;
}) {
  const { state, entry, setDesign, setRequirements, patch, analysis } = leg;
  const d = state.design;
  const r = state.requirements;
  const drive = d.kneeDrive;
  const linkage = drive === 'linkage';
  // Parallelogram lock only applies to the linkage drive.
  const para = linkage && d.parallelogram;
  const belt = drive === 'belt';
  /** Balloon number of this field on sheet 1 (Leg assembly), when drawn. */
  const tg = (field: string) => shownTag(analysis, field);

  const saveLibrary = async () => {
    const extra = state.servoId === 'custom' ? [{ ...state.custom, id: slug(state.custom.name) }] : [];
    await saveFile(libraryJson(extra), 'servo-library.json', 'application/json');
  };

  return (
    <>
      <section>
        <label>
          Design name
          <input type="text" value={state.title} onChange={(e) => patch({ title: e.target.value })} />
        </label>
        <div className="row-actions">
          <button type="button" className="primary" onClick={onOptimize}>
            Optimize leg…
          </button>
          <button type="button" onClick={onExport}>
            Export drawings…
          </button>
          <button type="button" onClick={() => void saveFusionParameters(leg)} title="Q1 doc §9 parameter names, CSV + JSON">
            Fusion 360 parameters…
          </button>
        </div>
      </section>

      <h3 className="leg-panel-heading">Input values</h3>
      <Group title="Requirements">
        <div className="grid2">
          <Num label="Robot mass (kg)" value={r.massKg} min={0.05} step={0.1} decimals={2} onChange={(v) => setRequirements({ massKg: v })} />
          <Num label="Legs in stance" value={r.stanceLegs} min={1} max={4} step={1} decimals={0} onChange={(v) => setRequirements({ stanceLegs: Math.round(v) })} />
          <Num label="Safety factor" value={r.safetyFactor} min={1} step={0.1} decimals={2} onChange={(v) => setRequirements({ safetyFactor: v })} />
          <Num label="Max L1 + L2 (mm, 0 = any)" value={r.maxLegLengthMm} min={0} step={5} onChange={(v) => setRequirements({ maxLegLengthMm: v })} />
          <Num tag={tg('tallHeightMm')} label="Tall stand height" value={r.tallHeightMm} min={10} onChange={(v) => setRequirements({ tallHeightMm: v })} />
          <Num tag={tg('walkHeightMm')} label="Walk height" value={r.walkHeightMm} min={10} onChange={(v) => setRequirements({ walkHeightMm: v })} />
          <Num tag={tg('strideMm')} label="Stride length" value={r.strideMm} min={0} onChange={(v) => setRequirements({ strideMm: v })} />
          <Num tag={tg('strideCenterMm')} label="Stride centre X (+fwd)" value={r.strideCenterMm} onChange={(v) => setRequirements({ strideCenterMm: v })} />
          <Num tag={tg('crouchHeightMm')} label="Crouch height" value={r.crouchHeightMm} min={10} onChange={(v) => setRequirements({ crouchHeightMm: v })} />
          <Num tag={tg('crouchXMm')} label="Crouch foot X" value={r.crouchXMm} onChange={(v) => setRequirements({ crouchXMm: v })} />
          <Num label="Step height (mm)" value={r.stepHeightMm} min={0} onChange={(v) => setRequirements({ stepHeightMm: v })} />
          <Num label="Swing time (s)" value={r.swingTimeS} min={0.05} step={0.05} decimals={2} onChange={(v) => setRequirements({ swingTimeS: v })} />
        </div>
        <label>
          Leg DOF
          <select value={r.legDof} onChange={(e) => setRequirements({ legDof: Number(e.target.value) as 2 | 3 })}>
            <option value={2}>2 · hip pitch + knee (8-DOF robot, Q1)</option>
            <option value={3}>3 · hip roll + pitch + knee (12-DOF robot)</option>
          </select>
        </label>
        <label>
          Torque sizing
          <select value={r.sizing} onChange={(e) => setRequirements({ sizing: e.target.value as 'doc' | 'linkage' })}>
            <option value="doc">Spec §7 method (conservative)</option>
            <option value="linkage">Exact linkage (virtual work)</option>
          </select>
        </label>
      </Group>

      <Group title="Joint limits" open={false}>
        <div className="grid2">
          <Num tag={tg('hipMinDeg')} label="Hip θ2 min (°)" value={r.hipMinDeg} onChange={(v) => setRequirements({ hipMinDeg: v })} />
          <Num tag={tg('hipMaxDeg')} label="Hip θ2 max (°)" value={r.hipMaxDeg} onChange={(v) => setRequirements({ hipMaxDeg: v })} />
          <Num tag={tg('kneeBendMinDeg')} label="Knee bend φ min (°)" value={r.kneeBendMinDeg} onChange={(v) => setRequirements({ kneeBendMinDeg: v })} />
          <Num tag={tg('kneeBendMaxDeg')} label="Knee bend φ max (°)" value={r.kneeBendMaxDeg} onChange={(v) => setRequirements({ kneeBendMaxDeg: v })} />
          {r.legDof === 3 && (
            <>
              <Num label="Roll θ1 min (°)" value={r.rollMinDeg} onChange={(v) => setRequirements({ rollMinDeg: v })} />
              <Num label="Roll θ1 max (°)" value={r.rollMaxDeg} onChange={(v) => setRequirements({ rollMaxDeg: v })} />
              <Num label="Roll under load ±(°)" value={r.rollStanceDeg} min={0} onChange={(v) => setRequirements({ rollStanceDeg: v })} />
            </>
          )}
          <Num label="IK reach margin (mm)" value={r.reachMarginMm} min={0} onChange={(v) => setRequirements({ reachMarginMm: v })} />
          <Num label="μ min (°)" value={r.muMinDeg} min={0} max={90} onChange={(v) => setRequirements({ muMinDeg: v })} />
          <Num label="μ max (°)" value={r.muMaxDeg} min={90} max={180} onChange={(v) => setRequirements({ muMaxDeg: v })} />
        </div>
      </Group>

      <Group title="Knee drive">
        <label>
          Transmission to the knee
          <select value={drive} onChange={(e) => setDesign({ kneeDrive: e.target.value as KneeDrive })}>
            {(Object.keys(KNEE_DRIVES) as KneeDrive[]).map((k) => (
              <option key={k} value={k}>
                {KNEE_DRIVES[k].label}
              </option>
            ))}
          </select>
        </label>
        <p className="muted tiny">{KNEE_DRIVES[drive].note}</p>
        {linkage && (
          <>
            <label className="check">
              <input type="checkbox" checked={d.parallelogram} onChange={(e) => setDesign({ parallelogram: e.target.checked })} />
              Parallelogram (Lc = L1, r2 = r1, knee servo on hip axis)
            </label>
            <div className="grid2">
              <Num tag={tg('crankMm')} label="Crank r1 (mm)" value={d.crankMm} min={3} step={0.5} onChange={(v) => setDesign({ crankMm: v })} />
              {!para && (
                <>
                  <Num tag={tg('leverMm')} label="Lever r2 (mm)" value={d.leverMm} min={3} step={0.5} onChange={(v) => setDesign({ leverMm: v })} />
                  <Num tag={tg('couplerMm')} label="Pushrod Lc (mm)" value={d.couplerMm} min={10} step={0.5} onChange={(v) => setDesign({ couplerMm: v })} />
                </>
              )}
              <Num tag={tg('crankIndexDeg')} label="Crank index γ0 (°)" value={d.crankIndexDeg} min={0} max={90} onChange={(v) => setDesign({ crankIndexDeg: v })} />
            </div>
          </>
        )}
        {drive === 'bellcrank' && (
          <>
            <div className="grid2">
              <Num tag={tg('crankMm')} label="Crank r1 (mm)" value={d.crankMm} min={3} step={0.5} onChange={(v) => setDesign({ crankMm: v })} />
              <Num tag={tg('leverMm')} label="Shin lever r2 (mm)" value={d.leverMm} min={3} step={0.5} onChange={(v) => setDesign({ leverMm: v })} />
              <Num tag={tg('crankIndexDeg')} label="Shin lever index γ0 (°)" value={d.crankIndexDeg} min={0} max={90} onChange={(v) => setDesign({ crankIndexDeg: v })} />
              <Num
                tag={tg('bellPivotMm')}
                label="Pivot along thigh (mm)"
                value={d.bellPivotMm}
                min={5}
                step={1}
                onChange={(v) => setDesign({ bellPivotMm: v })}
                title="Bell crank pivot distance from the hip, along the thigh"
              />
              <Num
                tag={tg('bellPivotOffsetMm')}
                label="Pivot offset (+fwd, mm)"
                value={d.bellPivotOffsetMm}
                step={1}
                onChange={(v) => setDesign({ bellPivotOffsetMm: v })}
                title="Bell crank pivot square to the thigh, + toward the front of the leg"
              />
              <Num
                tag={tg('bellAngleDeg')}
                label="Angle between arms (°)"
                value={d.bellAngleDeg}
                min={10}
                max={350}
                step={5}
                decimals={0}
                onChange={(v) => setDesign({ bellAngleDeg: v })}
                title="Input arm direction measured from the output arm (180° = straight rocker)"
              />
              <Num tag={tg('bellInMm')} label="Input arm b_in (mm)" value={d.bellInMm} min={3} step={0.5} onChange={(v) => setDesign({ bellInMm: v })} title="Arm the upper rod (from the servo crank) pulls" />
              <Num tag={tg('bellOutMm')} label="Output arm b_out (mm)" value={d.bellOutMm} min={3} step={0.5} onChange={(v) => setDesign({ bellOutMm: v })} title="Arm that drives the lower rod to the shin" />
              <Num tag={tg('bellRod1Mm')} label="Upper rod (mm)" value={d.bellRod1Mm} min={5} step={0.5} onChange={(v) => setDesign({ bellRod1Mm: v })} title="Servo crank → bell crank input arm" />
              <Num tag={tg('bellRod2Mm')} label="Lower rod (mm)" value={d.bellRod2Mm} min={5} step={0.5} onChange={(v) => setDesign({ bellRod2Mm: v })} title="Bell crank output arm → shin lever" />
            </div>
            <div className="row-actions">
              <button
                type="button"
                onClick={() => setDesign(bellParallel(d, analysis))}
                title="b_in = r1, b_out = r2 and both rods parallel to their pivots at the walk pose: the knee follows the servo 1:1"
              >
                Set rods for 1:1 (parallel)
              </button>
            </div>
            <p className="muted tiny">
              Ratio k_a ≈ r1·b_out / (b_in·r2) = {((d.crankMm * d.bellOutMm) / Math.max(1e-6, d.bellInMm * d.leverMm)).toFixed(2)} (knee ° per servo °). Change the arms, then
              set the rods so the linkage assembles.
            </p>
          </>
        )}
        {(linkage || drive === 'bellcrank') && (
          <div className="grid2">
            <label>
              <Tagged n={tg('kneeLeverShape')}>Shin lever shape</Tagged>
              <select value={d.kneeLeverShape} onChange={(e) => setDesign({ kneeLeverShape: e.target.value as 'tab' | 'triangle' })}>
                <option value="tab">Single tab</option>
                <option value="triangle">Triangle plate</option>
              </select>
            </label>
            {d.kneeLeverShape === 'triangle' && (
              <Num
                tag={tg('kneeLeverWebMm')}
                label="Plate down the shin (mm)"
                value={d.kneeLeverWebMm}
                min={3}
                step={1}
                onChange={(v) => setDesign({ kneeLeverWebMm: v })}
                title="Third corner of the triangle plate, measured down the shin from the knee pin"
              />
            )}
          </div>
        )}
        {belt && (
          <>
            <label>
              Transmission
              <select value={d.beltKind} onChange={(e) => setDesign({ beltKind: e.target.value as 'timing' | 'cable' })}>
                <option value="timing">Timing belt (toothed pulleys)</option>
                <option value="cable">Cable / capstan (drums)</option>
              </select>
            </label>
            {d.beltKind === 'cable' && (
              <div className="grid2">
                <Num tag={tg('servoDrumRadiusMm')} label="Servo drum radius (mm)" value={d.servoDrumRadiusMm} min={1} step={0.5} onChange={(v) => setDesign({ servoDrumRadiusMm: v })} />
                <Num tag={tg('kneeDrumRadiusMm')} label="Knee drum radius (mm)" value={d.kneeDrumRadiusMm} min={1} step={0.5} onChange={(v) => setDesign({ kneeDrumRadiusMm: v })} />
                <Num label="Allowable tension (N)" value={d.beltAllowableN} min={1} step={5} decimals={0} onChange={(v) => setDesign({ beltAllowableN: v })} title="Working load of the cable and crimps" />
                <Num label="Knee drum mass (g)" value={d.kneePulleyMassG} min={0} decimals={0} onChange={(v) => setDesign({ kneePulleyMassG: v })} />
              </div>
            )}
            {d.beltKind === 'timing' && (
            <div className="grid2">
              <Num tag={tg('servoPulleyTeeth')} label="Servo pulley (teeth)" value={d.servoPulleyTeeth} min={10} max={80} decimals={0} onChange={(v) => setDesign({ servoPulleyTeeth: Math.round(v) })} />
              <Num tag={tg('kneePulleyTeeth')} label="Knee pulley (teeth)" value={d.kneePulleyTeeth} min={10} max={120} decimals={0} onChange={(v) => setDesign({ kneePulleyTeeth: Math.round(v) })} />
              <label>
                <Tagged n={tg('beltPitchMm')}>Belt profile</Tagged>
                <select value={d.beltPitchMm} onChange={(e) => setDesign({ beltPitchMm: Number(e.target.value) })}>
                  <option value={2}>GT2 · 2 mm pitch</option>
                  <option value={3}>HTD 3M · 3 mm pitch</option>
                  <option value={5}>HTD 5M · 5 mm pitch</option>
                </select>
              </label>
              <Num tag={tg('beltWidthMm')} label="Belt width (mm)" value={d.beltWidthMm} min={3} step={1} decimals={0} onChange={(v) => setDesign({ beltWidthMm: v })} />
              <Num
                label="Allowable tension (N)"
                value={d.beltAllowableN}
                min={1}
                step={5}
                decimals={0}
                onChange={(v) => setDesign({ beltAllowableN: v })}
                title="Working tension from the belt datasheet for this width"
              />
              <Num label="Knee pulley mass (g)" value={d.kneePulleyMassG} min={0} decimals={0} onChange={(v) => setDesign({ kneePulleyMassG: v })} />
            </div>
            )}
          </>
        )}
        {drive === 'direct' && (
          <p className="muted tiny">
            The {entry.name} rides on the thigh at the knee: +{entry.massG} g on the swinging leg. Knee servo travel equals the knee bend.
          </p>
        )}
        {drive !== 'direct' && (
          <>
            <label>
              Knee servo mount
              <select value={d.kneeServoSide} onChange={(e) => setDesign({ kneeServoSide: e.target.value as 'outboard' | 'inboard' })}>
                <option value="outboard">Outboard — far side of the leg</option>
                <option value="inboard">Inboard — chassis side, next to the hip servo</option>
              </select>
            </label>
            {d.kneeServoSide === 'inboard' && analysis.transfer && (
              <>
                <div className="grid2">
                  <Num tag={tg('kneeOrbitDeg')}
                    label="Position around hip (°)"
                    value={d.kneeOrbitDeg}
                    step={5}
                    decimals={0}
                    onChange={(v) => setDesign({ kneeOrbitDeg: v })}
                    title="Knee servo shaft angle around the hip axis, CCW from forward (+X). 180° = behind the hip. Drag the servo in the 3D model to move it."
                  />
                  <Num tag={tg('kneeOrbitMm')} label="Centre distance (mm)" value={d.kneeOrbitMm} min={10} step={1} onChange={(v) => setDesign({ kneeOrbitMm: v })} />
                  <label>
                    Servo → hub
                    <select value={analysis.transfer.kind} onChange={(e) => setDesign({ kneeLinkKind: e.target.value as 'bars' | 'gears' | 'plate' })}>
                      <option value="bars">Parallel bars</option>
                      <option value="gears">1:1 gear pair</option>
                      {drive !== 'belt' && <option value="plate">Triangle plate on the hip axis (one link)</option>}
                    </select>
                  </label>
                  {d.kneeLinkKind === 'gears' ? (
                    <>
                      <Num tag={tg('kneeGearModuleMm')} label="Gear module (mm)" value={d.kneeGearModuleMm} min={0.5} step={0.25} decimals={2} onChange={(v) => setDesign({ kneeGearModuleMm: v })} />
                      <Num tag={tg('kneeGearFaceMm')} label="Gear face width (mm)" value={d.kneeGearFaceMm} min={2} step={1} onChange={(v) => setDesign({ kneeGearFaceMm: v })} />
                      <Num label="η gear pair" value={r.etaGear} min={0.05} max={1} step={0.01} decimals={2} onChange={(v) => setRequirements({ etaGear: v })} />
                    </>
                  ) : analysis.transfer.kind === 'plate' ? (
                    <Num
                      tag={tg('kneeBarArmMm')}
                      label="Plate link arm (mm)"
                      value={d.kneeBarArmMm}
                      min={4}
                      step={1}
                      onChange={(v) => setDesign({ kneeBarArmMm: v })}
                      title="Link pin radius on the triangle plate; the knee servo horn has the same radius (parallelogram, 1:1)"
                    />
                  ) : (
                    <>
                      <label>
                        <Tagged n={tg('kneeBarCount')}>Bars</Tagged>
                        <select value={d.kneeBarCount} onChange={(e) => setDesign({ kneeBarCount: Number(e.target.value) === 1 ? 1 : 2 })}>
                          <option value={2}>2 bars, one each side</option>
                          <option value={1}>1 bar</option>
                        </select>
                      </label>
                      <Num tag={tg('kneeBarArmMm')} label="Bar lever (mm)" value={d.kneeBarArmMm} min={4} step={1} onChange={(v) => setDesign({ kneeBarArmMm: v })} title="Lever length on the knee servo and on the hub (equal: parallelogram, 1:1)" />
                    </>
                  )}
                  <Num tag={tg('kneeServoBodyDeg')} label="Knee servo body dir (°)" value={d.kneeServoBodyDeg} step={15} decimals={0} onChange={(v) => setDesign({ kneeServoBodyDeg: v })} />
                </div>
                <p className="muted tiny">
                  The knee crank / pulley turns on a bearing hub around the hip axis; the hip output runs through it to the thigh.{' '}
                  {analysis.transfer.kind === 'gears'
                    ? 'The gear pair reverses the knee servo direction.'
                    : analysis.transfer.kind === 'plate'
                      ? `A triangle plate on the hip-axis hub carries the pushrod pin (crank r1) and a link pin; one link from the knee servo horn turns it 1:1, same direction. The plate angle (${plateAngleDeg(analysis.transfer).toFixed(0)}°) is set so the link is square to the line of centres at mid travel. One link has dead points: keep ψ min ≥ μ min.`
                      : 'Equal levers on the servo and the hub joined by bars of the centre distance form a parallelogram: the hub turns with the servo, 1:1, same direction. With 2 bars the levers are double-ended, one bar each side of the line of centres, so no bar crosses the hip axis; keep the knee servo travel within ±60° so the bars stay clear of the hub.'}{' '}
                  Drag the knee servo in the 3D model to move it around the hip.
                </p>
                <div className="row-actions">
                  <button
                    type="button"
                    onClick={() => setDesign(KNEE_SERVO_HOME)}
                    disabled={d.kneeOrbitDeg === KNEE_SERVO_HOME.kneeOrbitDeg && d.kneeOrbitMm === KNEE_SERVO_HOME.kneeOrbitMm && d.kneeServoBodyDeg === KNEE_SERVO_HOME.kneeServoBodyDeg}
                    title={`Back to ${KNEE_SERVO_HOME.kneeOrbitDeg}° around the hip, ${KNEE_SERVO_HOME.kneeOrbitMm} mm, body ${KNEE_SERVO_HOME.kneeServoBodyDeg}°`}
                  >
                    Reset knee servo position
                  </button>
                </div>
              </>
            )}
            {d.kneeServoSide === 'inboard' && !analysis.transfer && (
              <p className="muted tiny">Offset knee servo (option B) on the chassis side: the crank and rod run between the chassis and the leg.</p>
            )}
          </>
        )}
      </Group>

      <Group title="Leg geometry & mass">
        <div className="grid2">
          <Num tag={tg('thighMm')} label="Thigh L1 (mm)" value={d.thighMm} min={10} step={0.5} onChange={(v) => setDesign({ thighMm: v })} />
          <Num tag={tg('shinMm')} label="Shin L2 (mm)" value={d.shinMm} min={10} step={0.5} onChange={(v) => setDesign({ shinMm: v })} />
          <Num tag={tg('footDiameterMm')} label="Foot ⌀ (mm)" value={d.footDiameterMm} min={1} onChange={(v) => setDesign({ footDiameterMm: v })} />
          <Num label="Thigh mass (g)" value={d.thighMassG} min={0} decimals={0} onChange={(v) => setDesign({ thighMassG: v })} />
          <Num label="Shin mass (g)" value={d.shinMassG} min={0} decimals={0} onChange={(v) => setDesign({ shinMassG: v })} />
          <Num label="Foot mass (g)" value={d.footMassG} min={0} decimals={0} onChange={(v) => setDesign({ footMassG: v })} />
        </div>
      </Group>

      <Group title="Efficiency, structure & power" open={false}>
        <div className="grid2">
          <Num label="η direct" value={r.etaDirect} min={0.05} max={1} step={0.01} decimals={2} onChange={(v) => setRequirements({ etaDirect: v })} />
          <Num label="η linkage" value={r.etaLinkage} min={0.05} max={1} step={0.01} decimals={2} onChange={(v) => setRequirements({ etaLinkage: v })} />
          <Num label="η belt / cable" value={r.etaBelt} min={0.05} max={1} step={0.01} decimals={2} onChange={(v) => setRequirements({ etaBelt: v })} />
          <Num label="Structural SF" value={r.structSafetyFactor} min={1} step={0.5} decimals={1} onChange={(v) => setRequirements({ structSafetyFactor: v })} />
          <Num tag={tg('linkSectionWMm')} label="Link section W (mm)" value={d.linkSectionWMm} min={1} step={0.5} onChange={(v) => setDesign({ linkSectionWMm: v })} title="Across the leg" />
          <Num tag={tg('linkSectionHMm')} label="Link section H (mm)" value={d.linkSectionHMm} min={1} step={0.5} onChange={(v) => setDesign({ linkSectionHMm: v })} title="In the leg plane (bending depth)" />
          <Num tag={tg('pinDiameterMm')} label="Pin ⌀ (mm)" value={d.pinDiameterMm} min={0.5} step={0.5} onChange={(v) => setDesign({ pinDiameterMm: v })} />
          <Num tag={tg('pinContactMm')} label="Pin bearing length (mm)" value={d.pinContactMm} min={0.5} step={0.5} onChange={(v) => setDesign({ pinContactMm: v })} />
          <Num label="Allowable σ (MPa)" value={r.allowableStressMPa} min={0.1} step={1} onChange={(v) => setRequirements({ allowableStressMPa: v })} />
          <Num label="Allowable bearing (MPa)" value={r.allowableBearingMPa} min={0.1} step={1} onChange={(v) => setRequirements({ allowableBearingMPa: v })} />
          <Num label="Battery (V)" value={r.batteryVoltageV} min={1} step={0.1} onChange={(v) => setRequirements({ batteryVoltageV: v })} />
          <Num label="Battery (Ah)" value={r.batteryCapacityAh} min={0.05} step={0.1} decimals={2} onChange={(v) => setRequirements({ batteryCapacityAh: v })} />
          <Num label="Usable fraction" value={r.batteryUsableFraction} min={0.1} max={1} step={0.05} decimals={2} onChange={(v) => setRequirements({ batteryUsableFraction: v })} />
          <Num label="Average power (W)" value={r.averagePowerW} min={0.1} step={1} onChange={(v) => setRequirements({ averagePowerW: v })} />
        </div>
        <p className="muted tiny">Allowables are placeholders for printed parts loaded across layers — use your material data.</p>
      </Group>

      <Group title="Servo & placement">
        <label>
          Servo motor
          <select
            value={state.servoId}
            onChange={(e) => patch({ servoId: e.target.value, voltageV: null })}
          >
            {SERVO_LIBRARY.map((s) => (
              <option key={s.id} value={s.id}>
                {s.name} — {ratingAt(s).stallKgCm} kg·cm
              </option>
            ))}
            <option value="custom">{state.custom.name}</option>
          </select>
        </label>
        <div className="grid2">
          <label title="Sets the rotation limit of every servo (and the hip θ2 limits) to ± the same. Each servo can then be set on its own.">
            <Tagged n={tg('hipServoRangeDeg')}>Servo rotation limits</Tagged>
            <select
              value={
                r.hipServoRangeDeg === r.kneeServoRangeDeg && (r.legDof !== 3 || r.rollServoRangeDeg === r.hipServoRangeDeg) && SERVO_RANGE_PRESETS.includes(r.hipServoRangeDeg / 2)
                  ? String(r.hipServoRangeDeg / 2)
                  : 'custom'
              }
              onChange={(e) => {
                if (e.target.value === 'custom') return;
                const h = Number(e.target.value);
                setRequirements({ hipServoRangeDeg: 2 * h, kneeServoRangeDeg: 2 * h, rollServoRangeDeg: 2 * h, hipMinDeg: -h, hipMaxDeg: h });
              }}
            >
              {SERVO_RANGE_PRESETS.map((h) => (
                <option key={h} value={h}>
                  +{h}° … −{h}°
                </option>
              ))}
              <option value="custom">Per servo</option>
            </select>
          </label>
          <Num tag={tg('hipServoRangeDeg')}
            label="Hip servo ± (°)"
            value={r.hipServoRangeDeg / 2}
            min={5}
            max={180}
            step={5}
            decimals={0}
            onChange={(v) => setRequirements({ hipServoRangeDeg: 2 * v })}
            title="Hip servo rotation limit about its centre; the hip θ2 span must fit (θ2 limits stay as set under Joint limits). Drawn as an arc at the hip in the 3D view."
          />
          <Num tag={tg('kneeServoRangeDeg')}
            label="Knee servo ± (°)"
            value={r.kneeServoRangeDeg / 2}
            min={5}
            max={180}
            step={5}
            decimals={0}
            onChange={(v) => setRequirements({ kneeServoRangeDeg: 2 * v })}
            title="Knee servo rotation limit about its centre (centred on the key postures); poses outside it are out of reach. Drawn as an arc at the knee servo in the 3D view."
          />
          {r.legDof === 3 && (
            <Num tag={tg('rollServoRangeDeg')}
              label="Roll servo ± (°)"
              value={r.rollServoRangeDeg / 2}
              min={5}
              max={180}
              step={5}
              decimals={0}
              onChange={(v) => setRequirements({ rollServoRangeDeg: 2 * v })}
              title="Roll (abduction) servo rotation limit about its centre; the roll min…max span must fit. Drawn as an arc about the roll axis in the 3D view."
            />
          )}
        </div>
        <label>
            Supply voltage
            <select
              value={state.voltageV ?? ''}
              onChange={(e) => patch({ voltageV: e.target.value === '' ? null : Number(e.target.value) })}
            >
              <option value="">Highest rating</option>
              {entry.ratings.map((rt) => (
                <option key={rt.voltageV} value={rt.voltageV}>
                  {rt.voltageV} V · {rt.stallKgCm} kg·cm
                </option>
              ))}
            </select>
          </label>
        <div className="row-actions">
          <button type="button" onClick={onEditServo}>
            {state.servoId === 'custom' ? 'Edit custom servo…' : 'Custom servo…'}
          </button>
          <button type="button" onClick={() => void saveLibrary()} title="Library file incl. your custom servo (src/data/servo-library.json)">
            Save library JSON…
          </button>
        </div>
        <div className="grid2">
          {((linkage && !para) || drive === 'bellcrank') && (
            <>
              <Num tag={tg('kneeServoXMm')} label="Knee servo X (mm)" value={d.kneeServoXMm} step={0.5} onChange={(v) => setDesign({ kneeServoXMm: v })} />
              <Num tag={tg('kneeServoZMm')} label="Knee servo Z (mm)" value={d.kneeServoZMm} step={0.5} onChange={(v) => setDesign({ kneeServoZMm: v })} />
            </>
          )}
          <Num tag={tg('linkageOffsetMm')}
            label={`${linkage || drive === 'bellcrank' ? 'Pushrod' : drive === 'belt' ? 'Belt' : 'Servo'} plane offset`}
            value={d.linkageOffsetMm}
            min={0}
            step={0.5}
            onChange={(v) => setDesign({ linkageOffsetMm: v })}
          />
          {r.legDof === 3 && (
            <Num tag={tg('hipRollOffsetMm')} label="Roll axis → leg (mm)" value={d.hipRollOffsetMm} min={0} step={0.5} onChange={(v) => setDesign({ hipRollOffsetMm: v })} />
          )}
          <Num tag={tg('hipServoBodyDeg')} label="Hip servo body dir (°)" value={d.hipServoBodyDeg} step={15} decimals={0} onChange={(v) => setDesign({ hipServoBodyDeg: v })} title="Direction the servo body extends from its shaft, CCW from +X (drawing)" />
          {drive !== 'direct' && (
            <Num tag={tg('kneeServoBodyDeg')} label="Knee servo body dir (°)" value={d.kneeServoBodyDeg} step={15} decimals={0} onChange={(v) => setDesign({ kneeServoBodyDeg: v })} />
          )}
        </div>
        {para && <p className="muted tiny">Parallelogram puts the knee servo on the hip axis; untick it to place the knee servo freely.</p>}
        {drive === 'belt' && d.kneeServoSide === 'outboard' && <p className="muted tiny">The belt drive keeps the knee servo on the hip axis, outboard of the leg.</p>}
      </Group>

      <h3 className="leg-panel-heading">Derived values</h3>
      <Group title="Calculated from the inputs (read-only)">
        <LegDerived analysis={analysis} entry={entry} />
      </Group>

      <section>
        <button type="button" className="wide" onClick={leg.reset}>
          Reset to spec baseline
        </button>
      </section>
    </>
  );
}

/** Bell crank arms equal to the crank / lever and rods parallel to their pivots at the walk pose (1:1). */
function bellParallel(d: LegDesign, a: LegAnalysis): Pick<LegDesign, 'bellInMm' | 'bellOutMm' | 'bellRod1Mm' | 'bellRod2Mm'> {
  const t2 = a.postures.find((p) => p.id === 'walk')?.pose.theta2 ?? 0;
  const bp = bellPivotAt(d, t2);
  const knee = a.postures.find((p) => p.id === 'walk')?.pose.knee ?? [0, -d.thighMm];
  const r1 = (v: number) => Math.round(v * 10) / 10;
  return {
    bellInMm: d.crankMm,
    bellOutMm: d.leverMm,
    bellRod1Mm: r1(Math.hypot(bp[0] - d.kneeServoXMm, bp[1] - d.kneeServoZMm)),
    bellRod2Mm: r1(Math.hypot(knee[0] - bp[0], knee[1] - bp[1])),
  };
}

/** Values the leg model derives from the inputs (nothing here is editable). */
function LegDerived({ analysis: a, entry }: { analysis: LegAnalysis; entry: ServoEntry }) {
  const d = a.design;
  const e = a.effective;
  const r = a.requirements;
  const mech = a.mechanism;
  const t = a.transfer;
  const belt = a.belt;
  const rows: [string, ReactNode, string?][] = [
    ['Mechanism', `Option ${mech.option} · ${mech.name}`],
    ['Mapping', `${mech.mobility != null ? `M = ${mech.mobility} · ` : ''}${mech.mapping}`],
    ['Leg reach L1 + L2', `${f(d.thighMm + d.shinMm)} mm`],
  ];
  if (d.kneeDrive === 'linkage' && d.parallelogram) {
    rows.push(['Lever r2 (= r1)', `${f(e.leverMm)} mm`], ['Pushrod Lc (= L1)', `${f(e.couplerMm)} mm`], ['Knee servo pivot', 'on the hip axis (0, 0)']);
  }
  if (d.kneeDrive === 'bellcrank') {
    const walk = a.postures.find((p) => p.id === 'walk');
    const b = walk?.pose.bell;
    rows.push(
      ['Knee per servo ° (walk)', walk?.ka != null ? f(walk.ka, 2) : '—'],
      ['μ upper / lower rod (walk)', b ? `${f(b.muIn)}° / ${f(b.muShin)}°` : 'does not assemble', b ? undefined : 'bad'],
      ['Rods for 1:1', `${f(bellParallel(d, a).bellRod1Mm)} / ${f(bellParallel(d, a).bellRod2Mm)} mm`]
    );
  }
  if (belt) {
    rows.push(
      ['Belt ratio i', f(belt.ratio, 2)],
      ['Pitch ⌀ servo / knee', `${f(belt.servoRadiusMm * 2)} / ${f(belt.kneeRadiusMm * 2)} mm`],
      [belt.kind === 'cable' ? 'Cable length' : 'Belt loop', belt.kind === 'cable' ? `${f(belt.lengthMm)} mm` : `${belt.teeth}T (${f(belt.lengthMm)} mm)`]
    );
  }
  if (t) {
    rows.push(
      t.kind === 'gears'
        ? ['Hub gears', `2 × ${t.teeth}T m${t.module} (⌀${f(t.centreMm)} PD)`]
        : t.kind === 'plate'
          ? ['Hub link', `1 link ${f(t.centreMm)} mm, ${f(t.armMm)} mm arm on the plate and the horn`]
          : ['Hub bars', `${t.bars === 2 ? '2 bars' : '1 bar'} ${f(t.centreMm)} mm on ${f(t.armMm)} mm levers`],
      ['Knee servo shaft', `X ${f(t.servoAt[0])}, Z ${f(t.servoAt[1])} mm`],
      ['Gap to hip servo', a.kneeServoGapMm >= 0 ? `${f(a.kneeServoGapMm)} mm` : `OVERLAP ${f(-a.kneeServoGapMm)} mm`, a.kneeServoGapMm < 0 ? 'bad' : undefined]
    );
    if (t.kind === 'plate') rows.push(['Triangle plate', `arms r1 ${f(e.crankMm)} / ${f(t.armMm)} mm at ${f(plateAngleDeg(t), 0)}°`]);
    if (t.kind !== 'gears') {
      rows.push(
        ['Bar ψ min', `${f(a.barPsiMinDeg)}°`, a.barPsiMinDeg < r.muMinDeg ? 'warn' : undefined],
        ['Bar force / pin', `${f(a.barForceN, 0)} N · ${f(a.barPinMPa, 1)} MPa`],
        ['Bars clear hub by', `${f(a.barClearMm)} mm`, a.barClearMm < 0 ? 'bad' : a.barClearMm < 1 ? 'warn' : undefined]
      );
    }
  }
  if (a.sweep.alphaWindow) {
    rows.push(['Knee servo window α', `${f(a.sweep.alphaWindow[0])}° … ${f(a.sweep.alphaWindow[1])}°${a.sweep.clipped > 0 ? ' (clips reach)' : ''}`]);
  }
  rows.push(
    [
      'Servo travel limits hip / knee',
      `${f(a.hipTravelLimitDeg, 0)}° / ${f(a.kneeTravelLimitDeg, 0)}°${entry.safeDeg < Math.max(r.hipServoRangeDeg, r.kneeServoRangeDeg) ? ` (servo safe ${entry.safeDeg}°)` : ''}`,
    ],
    ['Hip θ2 used', `${f(a.hipSpanDeg, 0)}° of ${f(a.hipTravelLimitDeg, 0)}°`, a.hipSpanDeg > a.hipTravelLimitDeg ? 'bad' : undefined],
    ['Knee servo used', `${f(a.kneeSpanDeg, 0)}° of ${f(a.kneeTravelLimitDeg, 0)}°`, a.kneeSpanDeg > a.kneeTravelLimitDeg ? 'bad' : undefined],
    ...(r.legDof === 3
      ? [['Roll servo used', `${f(a.rollSpanDeg, 0)}° of ${f(a.rollTravelLimitDeg, 0)}°`, a.rollSpanDeg > a.rollTravelLimitDeg ? 'bad' : undefined] as (typeof rows)[number]]
      : []),
    ['Foot force / stance leg', `${f(a.legForceKgf, 2)} kgf`],
    ['Hip / knee required × SF', `${f(a.hipRequiredKgCm)} / ${f(a.kneeRequiredKgCm)} kg·cm`, Math.max(a.hipRequiredKgCm, a.kneeRequiredKgCm) > a.servo.stallKgCm ? 'bad' : undefined],
    ['Knee drive η', f(kneeEfficiency(d, r), 2)],
    ['Swinging mass · I hip', `${f(a.inertia.massG, 0)} g · ${f(a.inertia.hipKgCm2, 1)} kg·cm²`],
    ['Servo', `${a.servo.stallKgCm} kg·cm · ${a.servo.rating.speedSecPer60} s/60° @ ${a.servo.rating.voltageV} V`],
    ['Servo body', `${f(entry.body.lengthMm)}×${f(entry.body.widthMm)}×${f(entry.body.heightMm)} mm · tabs ${f(entry.flange.lengthMm)} · ${entry.massG} g`]
  );
  return (
    <dl className="leg-derived">
      {rows.map(([k, v, cls]) => (
        <div key={k} style={{ display: 'contents' }}>
          <dt>{k}</dt>
          <dd className={cls}>{v}</dd>
        </div>
      ))}
    </dl>
  );
}

// ---------------------------------------------------------------- viewport

/** Parts that can be grabbed in the 3D view, and the joint each one turns. */
/** Default inboard knee servo placement (behind the hip), for the reset buttons. */
const KNEE_SERVO_HOME: Pick<LegDesign, 'kneeOrbitDeg' | 'kneeOrbitMm' | 'kneeServoBodyDeg'> = {
  kneeOrbitDeg: DEFAULT_LEG.kneeOrbitDeg,
  kneeOrbitMm: DEFAULT_LEG.kneeOrbitMm,
  kneeServoBodyDeg: DEFAULT_LEG.kneeServoBodyDeg,
};

/** Servo rotation presets: ± degrees about the centre. */
const SERVO_RANGE_PRESETS = [45, 60, 90, 135];

const DRAG_JOINT: Record<string, 'hip' | 'knee' | 'servo'> = {
  thigh: 'hip',
  shin: 'knee',
  foot: 'knee',
  drive: 'knee',
  crank: 'servo',
  kneeServo: 'servo',
};
const DRAG_IDS = Object.keys(DRAG_JOINT);
/** Pitch angle (from −Z, + back) of p seen from c, in leg coordinates. */
const pitchFrom = (c: Vec2, p: Vec2) => (Math.atan2(-(p[0] - c[0]), -(p[1] - c[1])) * 180) / Math.PI;
const wrap180 = (d: number) => ((((d + 180) % 360) + 360) % 360) - 180;
const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/**
 * Orbit / pan / zoom 3D view of the leg at a key posture or a manual pose.
 * Drag the thigh to swing the hip, the shin or foot to bend the knee, and the
 * knee crank / servo pulley to turn the knee servo (solved through the drive).
 */
function LegModel3D({ analysis, onDesign }: { analysis: LegAnalysis; onDesign?: (p: Partial<LegDesign>) => void }) {
  const a = analysis;
  const r = a.requirements;
  const [poseId, setPoseId] = useState('walk');
  const [manual, setManual] = useState<{ hip: number; bend: number }>({ hip: 0, bend: 45 });
  const [fitKey, setFitKey] = useState(0);
  const [wireframe, setWireframe] = useState(false);
  const [servoLimits, setServoLimits] = useState(true);
  const [dragging, setDragging] = useState<string | null>(null);
  const drag = useRef<{
    joint: 'hip' | 'knee' | 'servo' | 'orbit';
    pivot: Vec2;
    start: number;
    hip: number;
    bend: number;
    alpha: number | null;
    orbit: number;
    body: number;
  } | null>(null);
  // Inboard knee servo on a gear-driven hub: dragging it moves it around the hip axis.
  const orbitable = analysis.transfer != null && onDesign != null;
  const posture = a.postures.find((p) => p.id === poseId);
  const theta2 = posture ? posture.pose.theta2 : manual.hip;
  const theta3 = posture ? posture.pose.theta3 : manual.hip + manual.bend;
  const built = useMemo(() => {
    const p = analysis.postures.find((x) => x.id === poseId)?.pose;
    const opts = { servoLimits };
    return p ? buildLeg3D(analysis, p.theta2, p.theta3, opts) : buildLeg3D(analysis, manual.hip, manual.hip + manual.bend, opts);
  }, [analysis, poseId, manual, servoLimits]);
  const parts: ViewerPart[] = useMemo(() => built.map((p) => ({ id: p.id, geometry: p.geometry, color: p.color })), [built]);
  useEffect(() => () => built.forEach((p) => p.geometry.dispose()), [built]);
  const pose = useMemo(() => poseFromAngles(analysis.design, theta2, theta3), [analysis.design, theta2, theta3]);

  const onPartDrag = (ev: PartDragEvent) => {
    // Viewer world: X forward, Y up (ground at walk height) → leg X, Z.
    const at: Vec2 = [ev.point.x, ev.point.y - r.walkHeightMm];
    if (ev.phase === 'start') {
      const base = DRAG_JOINT[ev.partId];
      if (!base) return;
      const joint = ev.partId === 'kneeServo' && orbitable ? 'orbit' : base;
      const pivot: Vec2 = joint === 'hip' || joint === 'orbit' ? pose.hip : joint === 'knee' ? pose.knee : pose.crankPivot;
      drag.current = {
        joint,
        pivot,
        start: pitchFrom(pivot, at),
        hip: theta2,
        bend: theta3 - theta2,
        alpha: pose.alpha,
        orbit: analysis.effective.kneeOrbitDeg,
        body: analysis.effective.kneeServoBodyDeg,
      };
      // Moving the servo mount keeps the current pose; joint drags switch to manual.
      if (joint !== 'orbit') {
        setManual({ hip: theta2, bend: theta3 - theta2 });
        setPoseId('manual');
      }
      setDragging(ev.partId);
      return;
    }
    const g = drag.current;
    if (ev.phase === 'end' || !g) {
      drag.current = null;
      setDragging(null);
      return;
    }
    if (!Number.isFinite(at[0]) || !Number.isFinite(at[1])) return;
    const delta = wrap180(pitchFrom(g.pivot, at) - g.start);
    if (g.joint === 'orbit') {
      // Pitch angles grow clockwise in the X–Z view; orbit / body angles are CCW from +X.
      const turn = Math.round(-delta);
      const norm = (v: number) => ((v % 360) + 360) % 360;
      onDesign?.({ kneeOrbitDeg: norm(g.orbit + turn), kneeServoBodyDeg: norm(g.body + turn) });
      return;
    }
    let hip = g.hip;
    let bend = g.bend;
    if (g.joint === 'hip') hip = clamp(g.hip + delta, r.hipMinDeg, r.hipMaxDeg);
    else if (g.joint === 'knee') bend = clamp(g.bend + delta, r.kneeBendMinDeg, r.kneeBendMaxDeg);
    else {
      if (g.alpha == null) return;
      const t3 = theta3FromServos(analysis.design, g.hip, g.alpha + delta, g.hip + g.bend);
      if (t3 == null) return;
      bend = clamp(t3 - g.hip, r.kneeBendMinDeg, r.kneeBendMaxDeg);
    }
    // Keep the last pose the drive can reach (a linkage cannot pass toggle).
    if (poseFromAngles(analysis.design, hip, hip + bend).alpha == null) return;
    setManual({ hip, bend });
  };

  return (
    <div className="leg-3d">
      <MeshViewer3D
        parts={parts}
        resetKey={fitKey}
        wireframe={wireframe}
        pickEnabled={false}
        className="viewport"
        dragPartIds={DRAG_IDS}
        dragPlaneNormal={[0, 0, 1]}
        onPartDrag={onPartDrag}
      />
      <div className="leg-3d-bar">
        <label>
          Pose
          <select value={poseId} onChange={(e) => setPoseId(e.target.value)}>
            {a.postures.map((p) => (
              <option key={p.id} value={p.id}>
                {p.label}
              </option>
            ))}
            <option value="manual">Manual (drag / sliders)</option>
          </select>
        </label>
        {!posture && (
          <>
            <label title="Hip pitch θ2">
              θ2 {f(manual.hip, 0)}°
              <input
                type="range"
                min={r.hipMinDeg}
                max={r.hipMaxDeg}
                step={1}
                value={manual.hip}
                onChange={(e) => setManual((m) => ({ ...m, hip: Number(e.target.value) }))}
              />
            </label>
            <label title="Knee bend φ">
              φ {f(manual.bend, 0)}°
              <input
                type="range"
                min={r.kneeBendMinDeg}
                max={r.kneeBendMaxDeg}
                step={1}
                value={manual.bend}
                onChange={(e) => setManual((m) => ({ ...m, bend: Number(e.target.value) }))}
              />
            </label>
          </>
        )}
        <label className="check">
          <input type="checkbox" checked={wireframe} onChange={(e) => setWireframe(e.target.checked)} />
          Wireframe
        </label>
        <label className="check" title="Each servo's rotation limit as an arc (ticks at the limits and the horn centre); green = travel the leg uses, red = past the limit">
          <input type="checkbox" checked={servoLimits} onChange={(e) => setServoLimits(e.target.checked)} />
          Servo limits
        </label>
        <button type="button" onClick={() => setFitKey((k) => k + 1)}>
          Fit
        </button>
        {orbitable && (
          <button
            type="button"
            onClick={() => onDesign?.(KNEE_SERVO_HOME)}
            title={`Knee servo back to ${KNEE_SERVO_HOME.kneeOrbitDeg}° around the hip, ${KNEE_SERVO_HOME.kneeOrbitMm} mm`}
          >
            Reset knee servo
          </button>
        )}
      </div>
      <div className="leg-3d-legend">
        {built.map((p) => (
          <span key={p.id} className={dragging === p.id ? 'is-dragging' : undefined}>
            <i style={{ background: `#${p.color.toString(16).padStart(6, '0')}` }} />
            {p.label}
            {DRAG_JOINT[p.id] && <em>⟲</em>}
          </span>
        ))}
        <span className="muted mono">
          θ2 {f(pose.theta2)}° · φ {f(pose.phi)}° · α {f(pose.alpha)}°{pose.mu != null && ` · μ ${f(pose.mu)}°`} · option {a.mechanism.option}
        </span>
        <span className="muted">
          Drag ⟲ parts to move the joints: thigh → hip, shin / foot → knee,{' '}
          {orbitable ? 'knee servo → moves it around the hip axis, hub gear → turns the knee ·' : null} knee servo{a.effective.kneeDrive === 'direct' ? '' : a.effective.kneeDrive === 'belt' ? ' / servo pulley' : ' / crank'} → turns the knee servo ·
          right-drag orbit · left-drag empty space to pan · scroll zoom
        </span>
      </div>
    </div>
  );
}

interface SheetView {
  k: number;
  x: number;
  y: number;
}

/** Zoom a sheet view by `factor` about the panel point (px, py). */
function zoomAt(from: SheetView, factor: number, px: number, py: number): SheetView {
  const k = Math.min(16, Math.max(0.4, from.k * factor));
  const r = k / from.k;
  return { k, x: px - (px - from.x) * r, y: py - (py - from.y) * r };
}

/**
 * Drawing sheet with hand pan (drag) and zoom (wheel, trackpad pinch, two-finger
 * touch pinch, + / − buttons). The SVG is resized rather than CSS-scaled so the
 * vector lines stay sharp at any zoom. Double-click zooms in ×2 at the cursor.
 */
function SheetPanZoom({ svg, aspect }: { svg: string; aspect: number }) {
  const host = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  // null = fit to the panel (follows resizes) until the user zooms or pans.
  const [view, setView] = useState<SheetView | null>(null);
  const [panning, setPanning] = useState(false);
  const pointers = useRef(new Map<number, { x: number; y: number }>());
  const gesture = useRef<{ x: number; y: number; dist: number; view: SheetView } | null>(null);

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setSize({ w: el.clientWidth, h: el.clientHeight }));
    ro.observe(el);
    setSize({ w: el.clientWidth, h: el.clientHeight });
    return () => ro.disconnect();
  }, []);

  const pad = 16;
  const baseW = Math.max(50, Math.min(size.w - 2 * pad, (size.h - 2 * pad) * aspect));
  const baseH = baseW / aspect;
  const fit: SheetView = { k: 1, x: (size.w - baseW) / 2, y: (size.h - baseH) / 2 };
  const v = view ?? fit;
  // Latest view for the native wheel listener.
  const live = useRef(v);
  useEffect(() => {
    live.current = v;
  });

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    // Native, non-passive: the page must not scroll while zooming the sheet.
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const rect = el.getBoundingClientRect();
      const px = e.clientX - rect.left;
      const py = e.clientY - rect.top;
      const cur = live.current;
      const z = zoomAt;
      if (e.ctrlKey) {
        // Trackpad pinch (and ctrl + wheel).
        setView(z(cur, Math.exp(-e.deltaY * 0.01), px, py));
      } else if (e.deltaMode === 0 && Math.abs(e.deltaX) > 0.5) {
        // Two-finger trackpad scroll pans.
        setView({ ...cur, x: cur.x - e.deltaX, y: cur.y - e.deltaY });
      } else {
        const dy = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY;
        setView(z(cur, Math.exp(-dy * 0.0015), px, py));
      }
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  }, []);

  const local = (e: React.PointerEvent) => {
    const rect = host.current!.getBoundingClientRect();
    return { x: e.clientX - rect.left, y: e.clientY - rect.top };
  };
  const startGesture = () => {
    const pts = [...pointers.current.values()];
    const cx = pts.reduce((a, p) => a + p.x, 0) / pts.length;
    const cy = pts.reduce((a, p) => a + p.y, 0) / pts.length;
    const dist = pts.length > 1 ? Math.hypot(pts[0].x - pts[1].x, pts[0].y - pts[1].y) : 0;
    gesture.current = { x: cx, y: cy, dist, view: v };
  };
  const onPointerDown = (e: React.PointerEvent) => {
    if (e.button !== 0 && e.pointerType === 'mouse') return;
    if ((e.target as HTMLElement).closest('.leg-sheet-tools')) return;
    host.current!.setPointerCapture(e.pointerId);
    pointers.current.set(e.pointerId, local(e));
    startGesture();
    setPanning(true);
  };
  const onPointerMove = (e: React.PointerEvent) => {
    if (!pointers.current.has(e.pointerId) || !gesture.current) return;
    pointers.current.set(e.pointerId, local(e));
    const g = gesture.current;
    const pts = [...pointers.current.values()];
    const cx = pts.reduce((a, p) => a + p.x, 0) / pts.length;
    const cy = pts.reduce((a, p) => a + p.y, 0) / pts.length;
    let next: SheetView = { ...g.view, x: g.view.x + cx - g.x, y: g.view.y + cy - g.y };
    if (pts.length > 1 && g.dist > 0) {
      const dist = Math.hypot(pts[0].x - pts[1].x, pts[0].y - pts[1].y);
      next = zoomAt(next, dist / g.dist, cx, cy);
    }
    setView(next);
  };
  const onPointerUp = (e: React.PointerEvent) => {
    pointers.current.delete(e.pointerId);
    if (pointers.current.size) startGesture();
    else {
      gesture.current = null;
      setPanning(false);
    }
  };
  const centre = () => ({ x: size.w / 2, y: size.h / 2 });

  return (
    <div
      ref={host}
      className={`leg-sheet${panning ? ' panning' : ''}`}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerUp}
      onDoubleClick={(e) => {
        const p = local(e as unknown as React.PointerEvent);
        setView(zoomAt(v, 2, p.x, p.y));
      }}
    >
      {size.w > 0 && (
        <div
          className="leg-sheet-page"
          style={{ left: v.x, top: v.y, width: baseW * v.k, height: baseH * v.k }}
          dangerouslySetInnerHTML={{ __html: svg }}
        />
      )}
      <div className="leg-sheet-tools">
        <button type="button" title="Zoom out" onClick={() => setView(zoomAt(v, 1 / 1.25, centre().x, centre().y))}>
          −
        </button>
        <span className="mono tiny">{Math.round(v.k * 100)}%</span>
        <button type="button" title="Zoom in" onClick={() => setView(zoomAt(v, 1.25, centre().x, centre().y))}>
          +
        </button>
        <button type="button" title="Fit the sheet to the panel" onClick={() => setView(null)}>
          Fit
        </button>
      </div>
    </div>
  );
}

export function LegDrawingView({
  sheets,
  analysis,
  index,
  onIndex,
  onDesign,
  simSheet,
}: {
  sheets: Sheet[];
  analysis: LegAnalysis;
  index: number;
  onIndex: (i: number) => void;
  /** Lets the 3D view move the inboard knee servo around the hip axis. */
  onDesign?: (p: Partial<LegDesign>) => void;
  /**
   * Gait simulation sheet (optimized inputs). `undefined` hides the
   * Simulation tab; `null` shows it with a hint to run a simulation.
   */
  simSheet?: Sheet | null;
}) {
  const simIndex = sheets.length + 1;
  const showSim = simSheet !== undefined && index === simIndex;
  const show3d = index === sheets.length || (index > sheets.length && !showSim);
  const sheet = showSim && simSheet ? simSheet : sheets[Math.min(index, sheets.length - 1)];
  const svg = useMemo(() => (show3d || (showSim && !simSheet) ? '' : sheetToSvg(sheet)), [sheet, show3d, showSim, simSheet]);
  return (
    <div className="leg-view">
      <div className="leg-view-tabs" role="tablist" aria-label="Drawing sheets">
        {sheets.map((s, i) => (
          <button
            key={s.title}
            type="button"
            role="tab"
            aria-selected={i === index}
            className={i === index ? 'active' : ''}
            onClick={() => onIndex(i)}
          >
            {i + 1}. {s.title}
          </button>
        ))}
        <button
          type="button"
          role="tab"
          aria-selected={show3d}
          className={show3d ? 'active' : ''}
          onClick={() => onIndex(sheets.length)}
        >
          3D model
        </button>
        {simSheet !== undefined && (
          <button type="button" role="tab" aria-selected={showSim} className={showSim ? 'active' : ''} onClick={() => onIndex(simIndex)}>
            Simulation
          </button>
        )}
        <span className="muted tiny">
          {show3d ? 'orbit · pan · zoom' : `${sheet.widthMm === 420 ? 'A3' : 'A4'} landscape · drag to pan · wheel / pinch to zoom`}
        </span>
      </div>
      {show3d ? (
        <LegModel3D analysis={analysis} onDesign={onDesign} />
      ) : showSim && !simSheet ? (
        <div className="leg-sim-empty">
          <p>
            <strong>No simulation yet.</strong>
          </p>
          <p className="muted">
            Pick Walking, Running, Stand or Down and an algorithm in the right panel, then Run simulation. The optimized input parameters are drawn here as a sheet
            (leg poses, foot path, results, margins and convergence) that you can export with the other drawings.
          </p>
        </div>
      ) : (
        <SheetPanZoom key={showSim ? 'sim' : index} svg={svg} aspect={sheet.widthMm / sheet.heightMm} />
      )}
    </div>
  );
}

// ---------------------------------------------------------------- results

export function LegResults({ analysis, onUse }: { analysis: LegAnalysis; onUse: (design: LegDesign, label: string) => void }) {
  const a = analysis;
  const options = useMemo(() => compareOptions(a.design, a.requirements, a.servo), [a.design, a.requirements, a.servo]);
  const stall = a.servo.stallKgCm;
  const bars: [string, number][] = [
    ['Hip pitch', a.hipRequiredKgCm],
    ['Knee', a.kneeRequiredKgCm],
    ...(a.requirements.legDof === 3 ? [['Hip roll', a.rollRequiredKgCm] as [string, number]] : []),
  ];
  return (
    <>
      <section>
        <h2>
          Leg design check
          <span className={a.passed ? 'opt-badge' : 'opt-badge warn'}>{a.passed ? 'pass' : 'fail'}</span>
        </h2>
        <p className="muted tiny">
          {a.servo.name} at {a.servo.rating.voltageV} V · {stall} kg·cm stall · {f(a.legForceKgf, 2)} kgf per stance leg
        </p>
        <ul className="leg-bars">
          {bars.map(([label, req]) => (
            <li key={label}>
              <span>{label}</span>
              <span className="leg-bar">
                <span className={req > stall ? 'over' : req > stall * 0.85 ? 'near' : ''} style={{ width: `${Math.min(100, (req / stall) * 100)}%` }} />
              </span>
              <span className="mono">{f(req, 1)}</span>
            </li>
          ))}
        </ul>
        <p className="muted tiny">Required torque × safety factor (kg·cm) against stall.</p>
      </section>
      <section>
        <h2>Knee actuation options (Q1 A–D)</h2>
        <div className="opt-table-wrap">
          <table className="opt-table">
            <thead>
              <tr>
                <th>Option</th>
                <th title="Knee servo torque × safety factor">Knee</th>
                <th title="Swinging leg inertia about the hip (kg·cm²)">I hip</th>
                <th title="Hip torque to swing the leg in the set time (kg·cm)">Swing</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {options.map(({ option, mechanism: m, design: od, analysis: c, current }) => (
                <tr key={option} className={current ? 'is-pareto' : undefined} title={`${m.name} · ${m.mapping}\n${KNEE_DRIVES[od.kneeDrive].note}`}>
                  <td>
                    <strong>{option}</strong> {m.name.replace(/ \(.*\)$/, '')}
                    {!c.passed && <span className="opt-badge warn">fail</span>}
                  </td>
                  <td className="mono">{f(c.kneeRequiredKgCm, 1)}</td>
                  <td className="mono">{f(c.inertia.hipKgCm2, 1)}</td>
                  <td className="mono">{f(c.hipSwingKgCm, 2)}</td>
                  <td>
                    {!current && (
                      <button type="button" className="opt-mini" onClick={() => onUse(od, `option ${option}, ${m.name}`)}>
                        Use
                      </button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className="muted tiny">
          Swinging leg {f(a.inertia.massG, 0)} g ({a.inertia.parts.map((p) => `${p.label.toLowerCase()} ${f(p.massG, 0)}`).join(', ')}).
          {a.belt && ` ${a.belt.kind === 'cable' ? 'Cable' : 'Belt'} peak ${f(a.driveForceMaxN, 0)} N static.`}
        </p>
        <p className="muted tiny">
          Swing: hip {f(a.speed.hipDegS, 0)} / knee {f(a.speed.kneeDegS, 0)} °/s of {f(a.speed.servoDegS, 0)} · gravity {f(a.gravity.hipKgCm, 2)} /{' '}
          {f(a.gravity.kneeKgCm, 2)} kg·cm · runtime ≈ {f(a.power.runtimeMin, 0)} min
        </p>
      </section>
      <section>
        <h2>Checks</h2>
        <ul className="leg-checks">
          {a.checks.map((c) => (
            <li key={c.id} className={`is-${c.level}`} title={`Limit: ${c.limit}`}>
              <span className="leg-check-mark">{c.level === 'ok' ? '✓' : c.level === 'warn' ? '!' : '✗'}</span>
              <span>{c.label}</span>
              <span className="mono">{c.value}</span>
            </li>
          ))}
        </ul>
      </section>
      <section>
        <h2>Postures</h2>
        <div className="opt-table-wrap">
          <table className="opt-table">
            <thead>
              <tr>
                <th>Pose</th>
                <th>θ2</th>
                <th>φ</th>
                <th>μ</th>
                <th title="Q1 §5.5 velocity ratios">k_a / k_h</th>
                <th>Hip</th>
                <th>Knee</th>
              </tr>
            </thead>
            <tbody>
              {a.postures.map((p) => (
                <tr key={p.id} className={p.stance ? undefined : 'is-rejected'} title={`Foot X ${f(p.target[0])} · height ${f(-p.target[1])} mm`}>
                  <td>{p.label}</td>
                  <td className="mono">{f(p.pose.theta2)}</td>
                  <td className="mono">{f(p.pose.phi)}</td>
                  <td className="mono">{f(p.pose.mu, 0)}</td>
                  <td className="mono">
                    {f(p.ka, 2)} / {f(p.kh, 2)}
                  </td>
                  <td className="mono">{f(p.hipKgCm, 2)}</td>
                  <td className="mono">{f(p.kneeKgCm, 2)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className="muted tiny">Static kg·cm, no safety factor. Faded rows are not stance poses.</p>
      </section>
      <section>
        <h2>Servo setup</h2>
        <p className="tiny mono">
          k = {f(a.calibration.usPerDeg, 3)} µs/° · hip centre θ2 {f(a.calibration.hipCenterDeg)}° · knee centre α{' '}
          {f(a.calibration.kneeCenterDeg)}°
        </p>
        <p className="tiny mono">
          θ2 {f(a.calibration.hipClampDeg[0])}…{f(a.calibration.hipClampDeg[1])}° · θ3 {f(a.calibration.kneeClampDeg[0])}…
          {f(a.calibration.kneeClampDeg[1])}° · φ {f(a.calibration.kneeBendClampDeg[0])}…{f(a.calibration.kneeBendClampDeg[1])}°
        </p>
      </section>
    </>
  );
}

// ---------------------------------------------------------------- optimize dialog

export function LegOptimizeDialog({
  leg,
  onCancel,
  onApply,
}: {
  leg: LegDesigner;
  onCancel: () => void;
  onApply: (design: LegDesign, summary: string) => void;
}) {
  const design = leg.state.design;
  const para = design.kneeDrive === 'linkage' && design.parallelogram;
  const [ranges, setRanges] = useState<Record<LegVariable, VariableRange>>(() => structuredClone(DEFAULT_RANGES));
  const [objective, setObjective] = useState<LegObjective>('torque');
  const [seed, setSeed] = useState(7);
  const [budget, setBudget] = useState(800);
  const [roundMm, setRoundMm] = useState(0.5);
  const [result, setResult] = useState<LegOptimizeResult | null>(null);
  const [running, setRunning] = useState(false);

  const setRange = (id: LegVariable, p: Partial<VariableRange>) => setRanges((r) => ({ ...r, [id]: { ...r[id], ...p } }));
  const vars = LEG_VARIABLES.filter((v) => v.applies(design));

  const runOpt = () => {
    setRunning(true);
    setResult(null);
    // Let the busy state paint before the synchronous search.
    window.setTimeout(() => {
      try {
        setResult(
          optimizeLeg({ design: leg.state.design, requirements: leg.state.requirements, servo: leg.servo, ranges, objective, seed, budget, roundMm })
        );
      } finally {
        setRunning(false);
      }
    }, 30);
  };

  const metric = (a: LegAnalysis): [string, string][] => [
    ['Checks', a.passed ? 'pass' : `${a.checks.filter((c) => c.level === 'fail').length} failing`],
    ['Hip req. kg·cm', f(a.hipRequiredKgCm, 2)],
    ['Knee req. kg·cm', f(a.kneeRequiredKgCm, 2)],
    ['μ range', `${f(a.sweep.muMin, 0)}–${f(a.sweep.muMax, 0)}°`],
    ['Knee travel', `${f(a.kneeSpanDeg, 0)}°`],
    ['L1 + L2', `${f(a.effective.thighMm + a.effective.shinMm)} mm`],
    ['Hip inertia', `${f(a.inertia.hipKgCm2, 2)} kg·cm²`],
  ];

  return (
    <Dialog
      title="Optimize robot leg"
      wide
      onClose={onCancel}
      actions={
        <>
          <button type="button" onClick={onCancel}>
            Close
          </button>
          <button type="button" onClick={runOpt} disabled={running || !vars.some((v) => ranges[v.id].free)}>
            {running ? 'Optimizing…' : result ? 'Run again' : 'Run optimization'}
          </button>
          <button
            type="button"
            className="primary"
            disabled={!result?.improved}
            onClick={() =>
              result &&
              onApply(
                result.best.design,
                `Applied optimized leg (${result.evaluations} evaluations, ${OBJECTIVES[objective].toLowerCase()}).`
              )
            }
          >
            Apply design
          </button>
        </>
      }
    >
      <p>
        Searches the free variables (seeded random sampling, then pattern search) for a design that passes every check, then
        minimises the objective. Requirements and the {leg.servo.name} stay fixed.
      </p>
      <div className="opt-table-wrap leg-ranges">
        <table className="opt-table">
          <thead>
            <tr>
              <th>Free</th>
              <th>Variable</th>
              <th>Min</th>
              <th>Max</th>
              <th>Now</th>
              {result && <th>Best</th>}
            </tr>
          </thead>
          <tbody>
            {vars.map((v) => (
              <tr key={v.id}>
                <td>
                  <input type="checkbox" checked={ranges[v.id].free} onChange={(e) => setRange(v.id, { free: e.target.checked })} aria-label={`Vary ${v.label}`} />
                </td>
                <td>
                  {v.label} <span className="muted">{v.unit}</span>
                </td>
                <td>
                  <NumberInput value={ranges[v.id].min} step={1} decimals={1} onChange={(x) => setRange(v.id, { min: x })} />
                </td>
                <td>
                  <NumberInput value={ranges[v.id].max} step={1} decimals={1} onChange={(x) => setRange(v.id, { max: x })} />
                </td>
                <td className="mono">{f(leg.state.design[v.id])}</td>
                {result && (
                  <td className={`mono ${result.best.design[v.id] !== leg.state.design[v.id] ? 'opt-ok' : ''}`}>
                    {f(result.best.design[v.id])}
                  </td>
                )}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="muted tiny">
        Knee drive: {KNEE_DRIVES[design.kneeDrive].short}.{' '}
        {para
          ? 'Parallelogram mode: lever, pushrod and knee servo position follow L1 / r1. Untick it to optimize servo placement.'
          : design.kneeDrive === 'belt'
            ? 'Pulley teeth are searched as whole numbers.'
            : ''}
      </p>
      <div className="opt-field-grid">
        <label>
          Objective
          <select value={objective} onChange={(e) => setObjective(e.target.value as LegObjective)}>
            {(Object.keys(OBJECTIVES) as LegObjective[]).map((o) => (
              <option key={o} value={o}>
                {OBJECTIVES[o]}
              </option>
            ))}
          </select>
        </label>
        <label>
          Evaluations
          <NumberInput value={budget} min={50} max={20000} step={100} decimals={0} onChange={(v) => setBudget(Math.round(v))} />
        </label>
        <label>
          Seed
          <NumberInput value={seed} min={0} step={1} decimals={0} onChange={(v) => setSeed(Math.max(0, Math.round(v)))} />
        </label>
        <label>
          Round lengths (mm)
          <NumberInput value={roundMm} min={0} step={0.5} decimals={2} onChange={setRoundMm} />
        </label>
      </div>
      {result && (
        <div className="leg-compare">
          <table className="opt-table">
            <thead>
              <tr>
                <th />
                <th>Current</th>
                <th>Optimized</th>
              </tr>
            </thead>
            <tbody>
              {metric(result.start).map(([k, v], i) => (
                <tr key={k}>
                  <td>{k}</td>
                  <td className="mono">{v}</td>
                  <td className="mono">{metric(result.best)[i][1]}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="muted tiny">
            {result.evaluations} evaluations ·{' '}
            {result.improved ? 'better design found' : 'no improvement inside these bounds — widen them or free more variables'}
          </p>
        </div>
      )}
    </Dialog>
  );
}

// ---------------------------------------------------------------- export dialog

type ExportFormat = 'pdf' | 'png' | 'svg';

export function LegExportDialog({
  leg,
  current,
  onCancel,
  onDone,
  simSheet,
}: {
  leg: LegDesigner;
  current: number;
  /** Gait simulation sheet, exported after the drawing sheets when present. */
  simSheet?: Sheet | null;
  onCancel: () => void;
  onDone: (message: string) => void;
}) {
  const [format, setFormat] = useState<ExportFormat>('pdf');
  const [which, setWhich] = useState<'all' | 'current'>('all');
  const [dpi, setDpi] = useState(200);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const { state } = leg;
  const sheets = simSheet ? [...leg.sheets, simSheet] : leg.sheets;
  const currentSheet = simSheet && current === leg.sheets.length + 1 ? simSheet : leg.sheets[Math.min(current, leg.sheets.length - 1)];
  const stem = slug(state.title);

  const exportNow = async () => {
    setBusy(true);
    setError(null);
    try {
      const chosen = which === 'all' ? sheets : [currentSheet];
      const name = (s: Sheet, ext: string) => `${stem}-${slug(s.title)}.${ext}`;
      if (format === 'pdf') {
        const ok = await saveFile(sheetToPdf(chosen, state.title), `${stem}-drawings.pdf`, 'application/pdf');
        if (ok) onDone(`Saved ${chosen.length}-sheet PDF (${state.paper}).`);
        return;
      }
      const files = await Promise.all(
        chosen.map(async (s) => ({
          name: name(s, format),
          blob: format === 'png' ? await sheetToPng(s, dpi) : new Blob([sheetToSvg(s)], { type: 'image/svg+xml' }),
        }))
      );
      if (files.length === 1) {
        if (await saveFile(files[0].blob, files[0].name)) onDone(`Saved ${files[0].name}.`);
      } else {
        const n = await saveFiles(files);
        if (n) onDone(`Saved ${n} ${format.toUpperCase()} sheets.`);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog
      title="Export leg drawings"
      onClose={onCancel}
      actions={
        <>
          <button type="button" onClick={onCancel}>
            Cancel
          </button>
          <button type="button" className="primary" onClick={() => void exportNow()} disabled={busy}>
            {busy ? 'Exporting…' : 'Export'}
          </button>
        </>
      }
    >
      <p>
        Dimensioned assembly (side + front views, servo bodies from the library) and the calculation sheet with checks,
        postures and servo calibration.
      </p>
      <div className="opt-choice-list">
        {(
          [
            ['pdf', 'PDF — vector, all sheets in one file'],
            ['png', 'PNG image per sheet'],
            ['svg', 'SVG vector per sheet (CAD / Inkscape)'],
          ] as [ExportFormat, string][]
        ).map(([k, label]) => (
          <label key={k} className="check">
            <input type="radio" name="leg-format" checked={format === k} onChange={() => setFormat(k)} />
            {label}
          </label>
        ))}
      </div>
      <div className="opt-field-grid">
        <label>
          Paper
          <select value={state.paper} onChange={(e) => leg.patch({ paper: e.target.value as 'A3' | 'A4' })}>
            <option value="A3">A3 landscape</option>
            <option value="A4">A4 landscape</option>
          </select>
        </label>
        <label>
          Sheets
          <select value={which} onChange={(e) => setWhich(e.target.value as 'all' | 'current')}>
            <option value="all">All ({sheets.length})</option>
            <option value="current">Current sheet only</option>
          </select>
        </label>
        {format === 'png' && (
          <label>
            Resolution
            <select value={dpi} onChange={(e) => setDpi(Number(e.target.value))}>
              <option value={150}>150 dpi</option>
              <option value={200}>200 dpi</option>
              <option value={300}>300 dpi</option>
            </select>
          </label>
        )}
      </div>
      {!leg.analysis.passed && <p className="opt-warn tiny">The design fails at least one check — the title block will say FAIL.</p>}
      {error && <p className="opt-warn tiny">{error}</p>}
    </Dialog>
  );
}

// ---------------------------------------------------------------- gait servo angles

/** Saves the IK servo angles of one gait cycle per mode for the robot's controller. */
export function GaitExportDialog({ leg, onCancel, onDone }: { leg: LegDesigner; onCancel: () => void; onDone: (message: string) => void }) {
  const a = leg.analysis;
  const [modes, setModes] = useState<SimMode[]>(['walk', 'run', 'stand', 'down']);
  const [samples, setSamples] = useState(48);
  const [mirrorRight, setMirrorRight] = useState(true);
  const [formats, setFormats] = useState({ h: true, csv: true, json: true });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const tables = useMemo(() => modes.map((m) => gaitServoTable(a, m, { samples, mirrorRight })), [a, modes, samples, mirrorRight]);
  const stem = slug(leg.state.title);
  const meta = { title: leg.state.title, servoName: leg.servo.name };
  const toggleMode = (m: SimMode) => setModes((list) => (list.includes(m) ? list.filter((x) => x !== m) : (Object.keys(SIM_MODES) as SimMode[]).filter((x) => x === m || list.includes(x))));
  const nothing = !tables.length || !(formats.h || formats.csv || formats.json);

  const save = async () => {
    setBusy(true);
    setError(null);
    try {
      const files = [
        ...(formats.h ? [{ name: `${stem}-gait.h`, blob: new Blob([gaitTablesHeader(tables, meta)], { type: 'text/x-c' }) }] : []),
        ...(formats.csv ? tables.map((t) => ({ name: `${stem}-gait-${t.mode}.csv`, blob: new Blob([gaitTableCsv(t)], { type: 'text/csv' }) })) : []),
        ...(formats.json ? [{ name: `${stem}-gait.json`, blob: new Blob([gaitTablesJson(tables, meta)], { type: 'application/json' }) }] : []),
      ];
      const n = files.length === 1 ? ((await saveFile(files[0].blob, files[0].name)) ? 1 : 0) : await saveFiles(files);
      if (n) onDone(`Saved gait servo angles: ${files.map((f) => f.name).join(', ')}.`);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const channels = tables[0]?.channels ?? [];
  return (
    <Dialog
      title="Gait servo angles (inverse kinematics)"
      onClose={onCancel}
      actions={
        <>
          <button type="button" onClick={onCancel}>
            Cancel
          </button>
          <button type="button" className="primary" onClick={() => void save()} disabled={busy || nothing}>
            {busy ? 'Saving…' : 'Save'}
          </button>
        </>
      }
    >
      <p>
        One cycle of each gait (same foot paths and leg phases as the gait simulation), solved with inverse kinematics for all four legs. Each row gives
        every servo&apos;s command about its horn centre (as on the calibration sheet) and its pulse width, ready to play back on the controller at a fixed step.
      </p>
      <div className="opt-choice-list">
        {(Object.keys(SIM_MODES) as SimMode[]).map((m) => (
          <label key={m} className="check">
            <input type="checkbox" checked={modes.includes(m)} onChange={() => toggleMode(m)} />
            {SIM_MODES[m].label} <span className="muted tiny">({SIM_MODES[m].hint})</span>
          </label>
        ))}
      </div>
      <div className="opt-field-grid">
        <label>
          Steps per cycle
          <select value={samples} onChange={(e) => setSamples(Number(e.target.value))}>
            {[24, 48, 96, 192].map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </select>
        </label>
        <label className="check" title="Right-side servos are mounted mirror-image, so the same leg motion needs the opposite rotation: their commands change sign.">
          <input type="checkbox" checked={mirrorRight} onChange={(e) => setMirrorRight(e.target.checked)} />
          Right-side servos mirrored
        </label>
      </div>
      <div className="opt-choice-list">
        <label className="check">
          <input type="checkbox" checked={formats.h} onChange={(e) => setFormats((f) => ({ ...f, h: e.target.checked }))} />
          Arduino / C header (.h): pulse µs and command tables, one row per step
        </label>
        <label className="check">
          <input type="checkbox" checked={formats.csv} onChange={(e) => setFormats((f) => ({ ...f, csv: e.target.checked }))} />
          CSV per gait: feet, joint angles θ2 / φ / α, commands and pulses
        </label>
        <label className="check">
          <input type="checkbox" checked={formats.json} onChange={(e) => setFormats((f) => ({ ...f, json: e.target.checked }))} />
          JSON: all gaits, channels, horn centres and calibration
        </label>
      </div>
      <p className="muted tiny">
        Channels ({channels.length}): {channels.map((c) => c.name).join(', ')} · horn centres hip {f(a.calibration.hipCenterDeg)}°, knee α {f(a.calibration.kneeCenterDeg)}° · {f(a.calibration.usPerDeg, 2)} µs/° about {a.servo.pulseUs.center} µs.
      </p>
      <div className="opt-table-wrap">
        <table className="opt-table">
          <thead>
            <tr>
              <th>Gait</th>
              <th>Cycle</th>
              <th>Step</th>
              <th>Warnings</th>
            </tr>
          </thead>
          <tbody>
            {tables.map((t) => {
              const w = t.warnings;
              const list = [
                w.reach && `${w.reach} out of reach`,
                w.drive && `${w.drive} knee drive cannot reach`,
                w.limit && `${w.limit} past a servo limit`,
                w.pulse && `${w.pulse} pulse clamped`,
              ].filter(Boolean);
              return (
                <tr key={t.mode}>
                  <td>{SIM_MODES[t.mode].label}</td>
                  <td className="mono">{f(t.cycleS * 1000, 0)} ms</td>
                  <td className="mono">{f(t.dt * 1000, 1)} ms</td>
                  <td className={list.length ? 'leg-sim-bad' : undefined}>{list.length ? list.join(', ') : 'none'}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {a.requirements.legDof === 3 && <p className="muted tiny">3-DOF: the roll servos hold their centre (the gaits do not use roll).</p>}
      {error && <p className="opt-warn tiny">{error}</p>}
    </Dialog>
  );
}

// ---------------------------------------------------------------- custom servo dialog

export function CustomServoDialog({
  initial,
  onCancel,
  onSave,
}: {
  initial: ServoEntry;
  onCancel: () => void;
  onSave: (entry: ServoEntry) => void;
}) {
  const [s, setS] = useState<ServoEntry>(() => structuredClone(initial));
  const [seedId, setSeedId] = useState('');
  const rating = s.ratings[s.ratings.length - 1];
  const set = <K extends keyof ServoEntry>(k: K, v: ServoEntry[K]) => setS((p) => ({ ...p, [k]: v }));
  const sub = <K extends 'body' | 'flange' | 'mountingHoles' | 'shaft' | 'pulseUs'>(k: K, p: Partial<ServoEntry[K]>) =>
    setS((x) => ({ ...x, [k]: { ...x[k], ...p } }));
  const setRating = (p: Partial<typeof rating>) =>
    setS((x) => ({ ...x, ratings: [...x.ratings.slice(0, -1), { ...x.ratings[x.ratings.length - 1], ...p }] }));

  return (
    <Dialog
      title="Custom servo"
      wide
      onClose={onCancel}
      actions={
        <>
          <button type="button" onClick={onCancel}>
            Cancel
          </button>
          <button type="button" className="primary" onClick={() => onSave({ ...s, id: 'custom' })}>
            Use this servo
          </button>
        </>
      }
    >
      <div className="grid2">
        <label>
          Name
          <input type="text" value={s.name} onChange={(e) => set('name', e.target.value)} />
        </label>
        <label>
          Start from
          <select
            value={seedId}
            onChange={(e) => {
              setSeedId(e.target.value);
              const src = SERVO_LIBRARY.find((x) => x.id === e.target.value);
              if (src) setS({ ...structuredClone(src), id: 'custom', name: `Custom (from ${src.name})`, source: 'User-entered dimensions.' });
            }}
          >
            <option value="">—</option>
            {SERVO_LIBRARY.map((x) => (
              <option key={x.id} value={x.id}>
                {x.name}
              </option>
            ))}
          </select>
        </label>
      </div>
      <div className="opt-field-grid">
        <Num label="Stall (kg·cm)" value={rating.stallKgCm} min={0.1} step={0.5} onChange={(v) => setRating({ stallKgCm: v })} />
        <Num label="at voltage (V)" value={rating.voltageV} min={1} step={0.1} onChange={(v) => setRating({ voltageV: v })} />
        <Num label="Speed (s/60°)" value={rating.speedSecPer60} min={0.01} step={0.01} decimals={2} onChange={(v) => setRating({ speedSecPer60: v })} />
        <Num label="Travel (°)" value={s.travelDeg} min={10} decimals={0} onChange={(v) => set('travelDeg', v)} />
        <Num label="Safe travel (°)" value={s.safeDeg} min={10} decimals={0} onChange={(v) => set('safeDeg', v)} />
        <Num label="Mass (g)" value={s.massG} min={1} decimals={0} onChange={(v) => set('massG', v)} />
        <Num label="Pulse min (µs)" value={s.pulseUs.min} step={10} decimals={0} onChange={(v) => sub('pulseUs', { min: v })} />
        <Num label="Pulse max (µs)" value={s.pulseUs.max} step={10} decimals={0} onChange={(v) => sub('pulseUs', { max: v })} />
        <Num label="Pulse centre (µs)" value={s.pulseUs.center} step={10} decimals={0} onChange={(v) => sub('pulseUs', { center: v })} />
        <Num label="Body length" value={s.body.lengthMm} step={0.1} onChange={(v) => sub('body', { lengthMm: v })} />
        <Num label="Body width" value={s.body.widthMm} step={0.1} onChange={(v) => sub('body', { widthMm: v })} />
        <Num label="Body height" value={s.body.heightMm} step={0.1} onChange={(v) => sub('body', { heightMm: v })} />
        <Num label="Tab length (tip-tip)" value={s.flange.lengthMm} step={0.1} onChange={(v) => sub('flange', { lengthMm: v })} />
        <Num label="Tab thickness" value={s.flange.thicknessMm} step={0.1} onChange={(v) => sub('flange', { thicknessMm: v })} />
        <Num label="Tab height from base" value={s.flange.heightFromBaseMm} step={0.1} onChange={(v) => sub('flange', { heightFromBaseMm: v })} />
        <Num label="Hole pitch X" value={s.mountingHoles.pitchXMm} step={0.1} onChange={(v) => sub('mountingHoles', { pitchXMm: v })} />
        <Num label="Hole pitch Y" value={s.mountingHoles.pitchYMm} step={0.1} onChange={(v) => sub('mountingHoles', { pitchYMm: v })} />
        <Num label="Hole ⌀" value={s.mountingHoles.diameterMm} step={0.1} onChange={(v) => sub('mountingHoles', { diameterMm: v })} />
        <Num label="Shaft from end" value={s.shaft.fromEndMm} step={0.1} onChange={(v) => sub('shaft', { fromEndMm: v })} />
        <Num label="Shaft above body" value={s.shaft.heightAboveBodyMm} step={0.1} onChange={(v) => sub('shaft', { heightAboveBodyMm: v })} />
        <Num label="Spline ⌀" value={s.shaft.splineDiameterMm} step={0.1} onChange={(v) => sub('shaft', { splineDiameterMm: v })} />
      </div>
      <p className="muted tiny">Millimetres. Measure with calipers; “Save library JSON…” writes it into a servo-library.json you can drop into src/data.</p>
    </Dialog>
  );
}
