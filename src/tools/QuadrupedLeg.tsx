/**
 * Quadruped Leg (8-DOF) — the robot leg mechanism designer as its own tool:
 * inputs and derived values on the left, drawing sheets, the 3D model and the
 * gait simulation sheet in the middle; the Rust gait simulation / input tuning,
 * checks and the knee options A–D on the right. Shares its design
 * with Print Optimizer → Optimization → Robot leg mechanism.
 */
import { useMemo, useState } from 'react';
import {
  CustomServoDialog,
  GaitExportDialog,
  LegControls,
  LegDrawingView,
  LegExportDialog,
  LegOptimizeDialog,
  LegResults,
} from '../components/optimizer/LegDesigner';
import { LegSimPanel } from '../components/optimizer/LegSimPanel';
import { saveFusionParameters, saveLegDesignJson, useLegDesign } from '../components/optimizer/useLegDesign';
import { useLegSim } from '../components/optimizer/useLegSim';
import { buildSimSheet } from '../core/robotLeg/simSheet';

export default function QuadrupedLeg() {
  const leg = useLegDesign();
  // Open on the 3D model tab (index after the drawing sheets).
  const [sheetIndex, setSheetIndex] = useState(() => leg.sheets.length);
  const [dialog, setDialog] = useState<'optimize' | 'export' | 'servo' | 'gait' | null>(null);
  const [status, setStatus] = useState('Drag the thigh, shin or knee servo in the 3D model to pose the leg.');
  const a = leg.analysis;
  const sim = useLegSim();
  // Drawn from the run's start inputs, so applying values does not redraw it.
  const simSheet = useMemo(
    () =>
      sim.result && sim.base
        ? buildSimSheet({
            result: sim.result,
            design: sim.base.design,
            requirements: sim.base.requirements,
            servoName: leg.servo.name,
            title: leg.state.title,
            paper: leg.state.paper,
          })
        : null,
    [sim.result, sim.base, leg.servo.name, leg.state.title, leg.state.paper]
  );

  return (
    <div className="app tool-optimizer tool-leg">
      <header className="topbar tool-topbar">
        <div className="brand">
          <span className="brand-mark opt-mark leg-mark">LEG</span>
          <div>
            <h1>Quadruped Leg (8-DOF)</h1>
            <p>Leg mechanism · servo sizing · knee options A–D · 3D model · CAD drawings</p>
          </div>
        </div>
        <div className="top-actions">
          <button type="button" className="primary" onClick={() => setDialog('optimize')}>
            Optimize leg…
          </button>
          <button type="button" onClick={() => setDialog('export')}>
            Export drawings…
          </button>
          <button
            type="button"
            onClick={() => void saveFusionParameters(leg).then((name) => name && setStatus(`Saved ${name}.`))}
          >
            Fusion 360 parameters…
          </button>
          <button type="button" onClick={() => setDialog('gait')} title="Inverse-kinematics servo angles of each gait for the robot's controller (Arduino header, CSV, JSON)">
            Gait servo angles…
          </button>
          <button
            type="button"
            onClick={() => void saveLegDesignJson(leg).then((name) => name && setStatus(`Saved ${name}.`))}
          >
            Save design JSON…
          </button>
        </div>
      </header>

      <div className="workspace workspace-optimizer">
        <aside className="panel left">
          <LegControls
            leg={leg}
            onOptimize={() => setDialog('optimize')}
            onExport={() => setDialog('export')}
            onEditServo={() => setDialog('servo')}
          />
        </aside>

        <main className="viewport-wrap">
          <div className="viewport-stage">
            <LegDrawingView sheets={leg.sheets} analysis={a} index={sheetIndex} onIndex={setSheetIndex} onDesign={leg.setDesign} simSheet={simSheet} />
          </div>
        </main>

        <aside className="panel right">
          <LegSimPanel
            leg={leg}
            onStatus={(message) => {
              setStatus(message);
            }}
          />
          <LegResults
            analysis={a}
            onUse={(design, label) => {
              leg.setDesign(design);
              setStatus(`Knee actuation: ${label}.`);
            }}
          />
        </aside>
      </div>

      <footer className="statusbar">
        <span>{status}</span>
        <span className="muted">
          Leg {a.passed ? 'PASS' : 'FAIL'} · option {a.mechanism.option} · {leg.servo.name} · {a.requirements.legDof === 2 ? '2-DOF leg (8-DOF robot)' : '3-DOF leg (12-DOF robot)'} ·
          quasi-static estimate
        </span>
      </footer>

      {dialog === 'optimize' && (
        <LegOptimizeDialog
          leg={leg}
          onCancel={() => setDialog(null)}
          onApply={(design, summary) => {
            leg.setDesign(design);
            setDialog(null);
            setStatus(summary);
          }}
        />
      )}
      {dialog === 'gait' && (
        <GaitExportDialog
          leg={leg}
          onCancel={() => setDialog(null)}
          onDone={(message) => {
            setDialog(null);
            setStatus(message);
          }}
        />
      )}
      {dialog === 'export' && (
        <LegExportDialog
          leg={leg}
          current={sheetIndex}
          simSheet={simSheet}
          onCancel={() => setDialog(null)}
          onDone={(message) => {
            setDialog(null);
            setStatus(message);
          }}
        />
      )}
      {dialog === 'servo' && (
        <CustomServoDialog
          initial={leg.state.custom}
          onCancel={() => setDialog(null)}
          onSave={(custom) => {
            leg.patch({ custom, servoId: 'custom', voltageV: null });
            setDialog(null);
            setStatus(`Using ${custom.name}.`);
          }}
        />
      )}
    </div>
  );
}
