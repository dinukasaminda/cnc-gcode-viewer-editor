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
  KNEE_DRIVES,
  beltGeometry,
  compareOptions,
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
}) {
  return (
    <label title={title}>
      {label}
      <NumberInput value={value} onChange={onChange} step={step} min={min} max={max} decimals={decimals} disabled={disabled} />
    </label>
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
  const mech = analysis.mechanism;
  const d = state.design;
  const r = state.requirements;
  const drive = d.kneeDrive;
  const linkage = drive === 'linkage';
  // Parallelogram lock only applies to the linkage drive.
  const para = linkage && d.parallelogram;
  const belt = drive === 'belt' ? beltGeometry(d) : null;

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

      <Group title="Requirements">
        <div className="grid2">
          <Num label="Robot mass (kg)" value={r.massKg} min={0.05} step={0.1} decimals={2} onChange={(v) => setRequirements({ massKg: v })} />
          <Num label="Legs in stance" value={r.stanceLegs} min={1} max={4} step={1} decimals={0} onChange={(v) => setRequirements({ stanceLegs: Math.round(v) })} />
          <Num label="Safety factor" value={r.safetyFactor} min={1} step={0.1} decimals={2} onChange={(v) => setRequirements({ safetyFactor: v })} />
          <Num label="Max L1 + L2 (mm, 0 = any)" value={r.maxLegLengthMm} min={0} step={5} onChange={(v) => setRequirements({ maxLegLengthMm: v })} />
          <Num label="Tall stand height" value={r.tallHeightMm} min={10} onChange={(v) => setRequirements({ tallHeightMm: v })} />
          <Num label="Walk height" value={r.walkHeightMm} min={10} onChange={(v) => setRequirements({ walkHeightMm: v })} />
          <Num label="Stride length" value={r.strideMm} min={0} onChange={(v) => setRequirements({ strideMm: v })} />
          <Num label="Stride centre X (+fwd)" value={r.strideCenterMm} onChange={(v) => setRequirements({ strideCenterMm: v })} />
          <Num label="Crouch height" value={r.crouchHeightMm} min={10} onChange={(v) => setRequirements({ crouchHeightMm: v })} />
          <Num label="Crouch foot X" value={r.crouchXMm} onChange={(v) => setRequirements({ crouchXMm: v })} />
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
          <Num label="Hip θ2 min (°)" value={r.hipMinDeg} onChange={(v) => setRequirements({ hipMinDeg: v })} />
          <Num label="Hip θ2 max (°)" value={r.hipMaxDeg} onChange={(v) => setRequirements({ hipMaxDeg: v })} />
          <Num label="Knee bend φ min (°)" value={r.kneeBendMinDeg} onChange={(v) => setRequirements({ kneeBendMinDeg: v })} />
          <Num label="Knee bend φ max (°)" value={r.kneeBendMaxDeg} onChange={(v) => setRequirements({ kneeBendMaxDeg: v })} />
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
        <p className="tiny mono" title="Q1 doc classification">
          Option {mech.option} · {mech.name}
          {mech.mobility != null && ` · M = ${mech.mobility}`} · {mech.mapping}
        </p>
        {linkage && (
          <>
            <label className="check">
              <input type="checkbox" checked={d.parallelogram} onChange={(e) => setDesign({ parallelogram: e.target.checked })} />
              Parallelogram (Lc = L1, r2 = r1, knee servo on hip axis)
            </label>
            <div className="grid2">
              <Num label="Crank r1 (mm)" value={d.crankMm} min={3} step={0.5} onChange={(v) => setDesign({ crankMm: v })} />
              <Num label="Lever r2 (mm)" value={para ? d.crankMm : d.leverMm} min={3} step={0.5} disabled={para} onChange={(v) => setDesign({ leverMm: v })} />
              <Num label="Pushrod Lc (mm)" value={para ? d.thighMm : d.couplerMm} min={10} step={0.5} disabled={para} onChange={(v) => setDesign({ couplerMm: v })} />
              <Num label="Crank index γ0 (°)" value={d.crankIndexDeg} min={0} max={90} onChange={(v) => setDesign({ crankIndexDeg: v })} />
            </div>
          </>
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
                <Num label="Servo drum radius (mm)" value={d.servoDrumRadiusMm} min={1} step={0.5} onChange={(v) => setDesign({ servoDrumRadiusMm: v })} />
                <Num label="Knee drum radius (mm)" value={d.kneeDrumRadiusMm} min={1} step={0.5} onChange={(v) => setDesign({ kneeDrumRadiusMm: v })} />
                <Num label="Allowable tension (N)" value={d.beltAllowableN} min={1} step={5} decimals={0} onChange={(v) => setDesign({ beltAllowableN: v })} title="Working load of the cable and crimps" />
                <Num label="Knee drum mass (g)" value={d.kneePulleyMassG} min={0} decimals={0} onChange={(v) => setDesign({ kneePulleyMassG: v })} />
              </div>
            )}
            {d.beltKind === 'timing' && (
            <div className="grid2">
              <Num label="Servo pulley (teeth)" value={d.servoPulleyTeeth} min={10} max={80} decimals={0} onChange={(v) => setDesign({ servoPulleyTeeth: Math.round(v) })} />
              <Num label="Knee pulley (teeth)" value={d.kneePulleyTeeth} min={10} max={120} decimals={0} onChange={(v) => setDesign({ kneePulleyTeeth: Math.round(v) })} />
              <label>
                Belt profile
                <select value={d.beltPitchMm} onChange={(e) => setDesign({ beltPitchMm: Number(e.target.value) })}>
                  <option value={2}>GT2 · 2 mm pitch</option>
                  <option value={3}>HTD 3M · 3 mm pitch</option>
                  <option value={5}>HTD 5M · 5 mm pitch</option>
                </select>
              </label>
              <Num label="Belt width (mm)" value={d.beltWidthMm} min={3} step={1} decimals={0} onChange={(v) => setDesign({ beltWidthMm: v })} />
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
            <p className="muted tiny mono">
              i = {f(belt.ratio, 2)} · ⌀{f(belt.servoRadiusMm * 2)} / ⌀{f(belt.kneeRadiusMm * 2)} ·{' '}
              {belt.kind === 'cable' ? `cable ${f(belt.lengthMm)} mm` : `loop ${belt.teeth}T (${f(belt.lengthMm)} mm)`}
            </p>
          </>
        )}
        {drive === 'direct' && (
          <p className="muted tiny">
            The {entry.name} rides on the thigh at the knee: +{entry.massG} g on the swinging leg. Knee servo travel equals the knee bend.
          </p>
        )}
      </Group>

      <Group title="Leg geometry & mass">
        <div className="grid2">
          <Num label="Thigh L1 (mm)" value={d.thighMm} min={10} step={0.5} onChange={(v) => setDesign({ thighMm: v })} />
          <Num label="Shin L2 (mm)" value={d.shinMm} min={10} step={0.5} onChange={(v) => setDesign({ shinMm: v })} />
          <Num label="Foot ⌀ (mm)" value={d.footDiameterMm} min={1} onChange={(v) => setDesign({ footDiameterMm: v })} />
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
          <Num label="Link section W (mm)" value={d.linkSectionWMm} min={1} step={0.5} onChange={(v) => setDesign({ linkSectionWMm: v })} title="Across the leg" />
          <Num label="Link section H (mm)" value={d.linkSectionHMm} min={1} step={0.5} onChange={(v) => setDesign({ linkSectionHMm: v })} title="In the leg plane (bending depth)" />
          <Num label="Pin ⌀ (mm)" value={d.pinDiameterMm} min={0.5} step={0.5} onChange={(v) => setDesign({ pinDiameterMm: v })} />
          <Num label="Pin bearing length (mm)" value={d.pinContactMm} min={0.5} step={0.5} onChange={(v) => setDesign({ pinContactMm: v })} />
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
          <div className="leg-servo-dims muted tiny mono">
            {f(entry.body.lengthMm)}×{f(entry.body.widthMm)}×{f(entry.body.heightMm)} mm
            <br />
            tabs {f(entry.flange.lengthMm)} · {entry.massG} g
          </div>
        </div>
        <div className="row-actions">
          <button type="button" onClick={onEditServo}>
            {state.servoId === 'custom' ? 'Edit custom servo…' : 'Custom servo…'}
          </button>
          <button type="button" onClick={() => void saveLibrary()} title="Library file incl. your custom servo (src/data/servo-library.json)">
            Save library JSON…
          </button>
        </div>
        <div className="grid2">
          {linkage && (
            <>
              <Num label="Knee servo X (mm)" value={para ? 0 : d.kneeServoXMm} disabled={para} step={0.5} onChange={(v) => setDesign({ kneeServoXMm: v })} />
              <Num label="Knee servo Z (mm)" value={para ? 0 : d.kneeServoZMm} disabled={para} step={0.5} onChange={(v) => setDesign({ kneeServoZMm: v })} />
            </>
          )}
          <Num
            label={`${linkage ? 'Pushrod' : drive === 'belt' ? 'Belt' : 'Servo'} plane offset`}
            value={d.linkageOffsetMm}
            min={0}
            step={0.5}
            onChange={(v) => setDesign({ linkageOffsetMm: v })}
          />
          {r.legDof === 3 && (
            <Num label="Roll axis → leg (mm)" value={d.hipRollOffsetMm} min={0} step={0.5} onChange={(v) => setDesign({ hipRollOffsetMm: v })} />
          )}
          <Num label="Hip servo body dir (°)" value={d.hipServoBodyDeg} step={15} decimals={0} onChange={(v) => setDesign({ hipServoBodyDeg: v })} title="Direction the servo body extends from its shaft, CCW from +X (drawing)" />
          {drive !== 'direct' && (
            <Num label="Knee servo body dir (°)" value={d.kneeServoBodyDeg} step={15} decimals={0} onChange={(v) => setDesign({ kneeServoBodyDeg: v })} />
          )}
        </div>
        {para && <p className="muted tiny">Parallelogram puts the knee servo on the hip axis; untick it to place the knee servo freely.</p>}
        {drive === 'belt' && <p className="muted tiny">The belt drive keeps the knee servo on the hip axis, behind the hip servo.</p>}
      </Group>

      <section>
        <button type="button" className="wide" onClick={leg.reset}>
          Reset to spec baseline
        </button>
      </section>
    </>
  );
}

// ---------------------------------------------------------------- viewport

/** Parts that can be grabbed in the 3D view, and the joint each one turns. */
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
    return p ? buildLeg3D(analysis, p.theta2, p.theta3) : buildLeg3D(analysis, manual.hip, manual.hip + manual.bend);
  }, [analysis, poseId, manual]);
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
      setManual({ hip: theta2, bend: theta3 - theta2 });
      setPoseId('manual');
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
        <button type="button" onClick={() => setFitKey((k) => k + 1)}>
          Fit
        </button>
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

export function LegDrawingView({
  sheets,
  analysis,
  index,
  onIndex,
  onDesign,
}: {
  sheets: Sheet[];
  analysis: LegAnalysis;
  index: number;
  onIndex: (i: number) => void;
  /** Lets the 3D view move the inboard knee servo around the hip axis. */
  onDesign?: (p: Partial<LegDesign>) => void;
}) {
  const show3d = index >= sheets.length;
  const sheet = sheets[Math.min(index, sheets.length - 1)];
  const svg = useMemo(() => (show3d ? '' : sheetToSvg(sheet)), [sheet, show3d]);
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
        <span className="muted tiny">
          {show3d ? 'orbit · pan · zoom' : `${sheet.widthMm === 420 ? 'A3' : 'A4'} landscape · live preview`}
        </span>
      </div>
      {show3d ? <LegModel3D analysis={analysis} onDesign={onDesign} /> : <div className="leg-sheet" dangerouslySetInnerHTML={{ __html: svg }} />}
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
}: {
  leg: LegDesigner;
  current: number;
  onCancel: () => void;
  onDone: (message: string) => void;
}) {
  const [format, setFormat] = useState<ExportFormat>('pdf');
  const [which, setWhich] = useState<'all' | 'current'>('all');
  const [dpi, setDpi] = useState(200);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const { sheets, state } = leg;
  const stem = slug(state.title);

  const exportNow = async () => {
    setBusy(true);
    setError(null);
    try {
      const chosen = which === 'all' ? sheets : [sheets[Math.min(current, sheets.length - 1)]];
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
