import { useState, type ReactNode } from 'react';
import { NumberInput } from '../NumberInput';
import { NATIVE_TARGETS, type InputUnit, type NativeStatus, type NativeTarget } from '../../core/optimizer';

export function Dialog({
  title,
  onClose,
  children,
  actions,
  wide,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  actions: ReactNode;
  wide?: boolean;
}) {
  return (
    <div className="dialog-backdrop" role="presentation" onClick={onClose}>
      <div
        className={wide ? 'dialog opt-dialog wide-dialog' : 'dialog opt-dialog'}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === 'Escape') onClose();
        }}
      >
        <h3>{title}</h3>
        {children}
        <div className="dialog-actions">{actions}</div>
      </div>
    </div>
  );
}

const UNIT_LABELS: Record<InputUnit, string> = {
  mm: 'Millimetres (mm)',
  cm: 'Centimetres (cm)',
  m: 'Metres (m)',
  in: 'Inches (in)',
};

/** STL / OBJ carry no units, so the user confirms them before import. */
export function UnitsDialog({
  fileName,
  onCancel,
  onConfirm,
}: {
  fileName: string;
  onCancel: () => void;
  onConfirm: (unit: InputUnit) => void;
}) {
  const [unit, setUnit] = useState<InputUnit>('mm');
  return (
    <Dialog
      title="Model units"
      onClose={onCancel}
      actions={
        <>
          <button type="button" onClick={onCancel}>
            Cancel
          </button>
          <button type="button" className="primary" onClick={() => onConfirm(unit)} autoFocus>
            Open model
          </button>
        </>
      }
    >
      <p>
        <strong>{fileName}</strong> does not record its units. Choose the unit it was modelled in; the working copy is
        converted to millimetres and the source file is never changed.
      </p>
      <div className="opt-choice-list">
        {(Object.keys(UNIT_LABELS) as InputUnit[]).map((u) => (
          <label key={u} className="check">
            <input type="radio" name="opt-unit" checked={unit === u} onChange={() => setUnit(u)} />
            {UNIT_LABELS[u]}
          </label>
        ))}
      </div>
    </Dialog>
  );
}

export interface ScreeningSettings {
  bedMm: [number, number, number];
  maxCandidates: number;
  seed: number;
  overhangAngleDeg: number;
}

export function ScreeningDialog({
  initial,
  onCancel,
  onRun,
}: {
  initial: ScreeningSettings;
  onCancel: () => void;
  onRun: (settings: ScreeningSettings) => void;
}) {
  const [s, setS] = useState(initial);
  const setBed = (i: number, v: number) => {
    const bed = [...s.bedMm] as [number, number, number];
    bed[i] = v;
    setS({ ...s, bedMm: bed });
  };
  return (
    <Dialog
      title="Orientation screening"
      onClose={onCancel}
      actions={
        <>
          <button type="button" onClick={onCancel}>
            Cancel
          </button>
          <button type="button" className="primary" onClick={() => onRun(s)}>
            Run screening
          </button>
        </>
      }
    >
      <p>
        Tries whole-part 90° turns of the current pose and ranks them on <strong>overhang area</strong> and{' '}
        <strong>build height</strong> (Pareto front). Geometry stays unchanged — rigid turns only.
      </p>
      <div className="opt-field-grid">
        {(['X', 'Y', 'Z'] as const).map((axis, i) => (
          <label key={axis}>
            Envelope {axis} (mm)
            <NumberInput value={s.bedMm[i]} min={1} step={1} decimals={1} onChange={(v) => setBed(i, v)} />
          </label>
        ))}
        <label>
          Candidates (1–24)
          <NumberInput
            value={s.maxCandidates}
            min={1}
            max={24}
            step={1}
            decimals={0}
            onChange={(v) => setS({ ...s, maxCandidates: Math.round(Math.min(24, Math.max(1, v))) })}
          />
        </label>
        <label>
          Seed
          <NumberInput value={s.seed} min={0} step={1} decimals={0} onChange={(v) => setS({ ...s, seed: Math.max(0, Math.round(v)) })} />
        </label>
        <label>
          Overhang angle (° from vertical)
          <NumberInput
            value={s.overhangAngleDeg}
            min={1}
            max={89}
            step={1}
            decimals={1}
            onChange={(v) => setS({ ...s, overhangAngleDeg: v })}
          />
        </label>
      </div>
      <p className="muted tiny">Geometric proxies only — not slicer supports, material or print time.</p>
    </Dialog>
  );
}

/** Confirms opening a native Dhorix Print Optimizer window for an advanced tool. */
export function NativeDialog({
  target,
  status,
  modelName,
  posed,
  onCancel,
  onOpen,
}: {
  target: NativeTarget;
  status: NativeStatus | null;
  modelName: string | null;
  posed: boolean;
  onCancel: () => void;
  onOpen: () => void;
}) {
  const info = NATIVE_TARGETS[target];
  const available = status?.available ?? false;
  return (
    <Dialog
      title={`Open ${info.title}`}
      onClose={onCancel}
      actions={
        <>
          <button type="button" onClick={onCancel}>
            Cancel
          </button>
          <button type="button" className="primary" onClick={onOpen} disabled={!available}>
            Open window
          </button>
        </>
      }
    >
      <p>{info.what}</p>
      <p>
        This tool runs in the native <strong>Dhorix Print Optimizer</strong> window (GPU viewer).{' '}
        {target === 'robotLab'
          ? 'It opens the default robot project.'
          : modelName
            ? posed
              ? `It opens ${modelName} in the pose set here (as a millimetre 3MF copy).`
              : `It opens ${modelName}.`
            : 'No model is open here, so it starts with the demo part.'}
      </p>
      {status && !available && <p className="opt-warn tiny">Not found. {status.installHint}</p>}
      {status?.path && <p className="muted tiny mono truncate" title={status.path}>{status.path}</p>}
    </Dialog>
  );
}
