import { useRef, useState } from 'react';
import { NumberInput } from '../NumberInput';
import { saveFile } from '../../core/platform';
import { ENDER3_V3_PLUS, PARK_SIDES, normalizeProfile, parkSideLabel, uniqueProfileId, type Kinematics, type ParkSide, type PrinterProfile } from '../../core/timelapse/profiles';

interface Props {
  profiles: PrinterProfile[];
  selectedId: string;
  onSelect: (id: string) => void;
  onChange: (list: PrinterProfile[], selectId?: string) => void;
  confirmed: boolean;
  onConfirm: (v: boolean) => void;
  mismatches: string[];
}

const polyText = (p: [number, number][]) => p.map(([x, y]) => `${x}x${y}`).join(', ');
const zonesText = (z: PrinterProfile['excluded']) => z.map((q) => `${q.name}: ${q.x}, ${q.y}, ${q.w}, ${q.h}`).join('\n');

function parsePoly(t: string): [number, number][] | null {
  const pts = t
    .split(/[,;\n]+/)
    .map((s) => s.trim())
    .filter(Boolean)
    .map((s) => s.split(/x/i).map((v) => Number(v.trim())));
  if (pts.length < 3 || pts.some((p) => p.length !== 2 || !p.every(Number.isFinite))) return null;
  return pts as [number, number][];
}

function parseZones(t: string): PrinterProfile['excluded'] | null {
  const out: PrinterProfile['excluded'] = [];
  for (const line of t.split('\n')) {
    const s = line.trim();
    if (!s) continue;
    const m = /^(.*?):\s*(-?[\d.]+)\s*,\s*(-?[\d.]+)\s*,\s*([\d.]+)\s*,\s*([\d.]+)\s*$/.exec(s);
    if (!m) return null;
    out.push({ name: m[1].trim() || 'zone', x: Number(m[2]), y: Number(m[3]), w: Number(m[4]), h: Number(m[5]) });
  }
  return out;
}

export default function ProfilePanel({ profiles, selectedId, onSelect, onChange, confirmed, onConfirm, mismatches }: Props) {
  const profile = profiles.find((p) => p.id === selectedId) ?? profiles[0];
  const [draft, setDraft] = useState<PrinterProfile | null>(null);
  const [polyDraft, setPolyDraft] = useState('');
  const [zoneDraft, setZoneDraft] = useState('');
  const [err, setErr] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const fileRef = useRef<HTMLInputElement>(null);

  const startEdit = (p: PrinterProfile) => {
    setDraft(structuredClone(p));
    setPolyDraft(polyText(p.printable));
    setZoneDraft(zonesText(p.excluded));
    setErr(null);
  };

  const saveDraft = () => {
    if (!draft) return;
    const poly = parsePoly(polyDraft);
    if (!poly) {
      setErr('Printable polygon: use "x×y" points like 0x0, 300x0, 300x300, 0x300.');
      return;
    }
    const zones = parseZones(zoneDraft);
    if (!zones) {
      setErr('Excluded zones: one per line as "name: x, y, width, height".');
      return;
    }
    try {
      const before = profiles.find((p) => p.id === draft.id);
      const next = normalizeProfile({ ...draft, printable: poly, excluded: zones, rev: (before?.rev ?? draft.rev) + 1 });
      onChange(
        profiles.map((p) => (p.id === draft.id ? next : p)),
        next.id
      );
      setDraft(null);
      setNote(`Saved revision ${next.rev}.`);
    } catch (e) {
      setErr((e as Error).message);
    }
  };

  const set = <K extends keyof PrinterProfile>(k: K, v: PrinterProfile[K]) => setDraft((d) => (d ? { ...d, [k]: v } : d));
  const setTravel = (k: keyof PrinterProfile['travel'], v: number) => setDraft((d) => (d ? { ...d, travel: { ...d.travel, [k]: v } } : d));
  const setHead = (k: keyof PrinterProfile['head'], v: number) => setDraft((d) => (d ? { ...d, head: { ...d.head, [k]: v } } : d));
  const setCmd = (k: keyof PrinterProfile['commands'], v: boolean) => setDraft((d) => (d ? { ...d, commands: { ...d.commands, [k]: v } } : d));

  const importJson = async (file: File) => {
    try {
      const raw = JSON.parse(await file.text());
      const arr = Array.isArray(raw) ? raw : [raw];
      let list = [...profiles];
      let last = '';
      for (const r of arr) {
        const p = normalizeProfile(r);
        if (list.some((q) => q.id === p.id)) {
          list = list.map((q) => (q.id === p.id ? p : q));
        } else list.push(p);
        last = p.id;
      }
      onChange(list, last);
      setNote(`Imported ${arr.length} profile(s).`);
      setErr(null);
    } catch (e) {
      setErr(`Import failed: ${(e as Error).message}`);
    }
  };

  if (draft) {
    return (
      <section className="tl-profile-edit">
        <h2>Edit printer profile</h2>
        <p className="muted tiny">
          ID <span className="mono">{draft.id}</span> · saving creates revision {(profiles.find((p) => p.id === draft.id)?.rev ?? 0) + 1}
        </p>
        <label className="tl-field">
          <span>Name</span>
          <input type="text" value={draft.name} onChange={(e) => set('name', e.target.value)} />
        </label>
        <div className="grid2">
          <label className="tl-field">
            <span>Manufacturer</span>
            <input type="text" value={draft.manufacturer} onChange={(e) => set('manufacturer', e.target.value)} />
          </label>
          <label className="tl-field">
            <span>Model</span>
            <input type="text" value={draft.model} onChange={(e) => set('model', e.target.value)} />
          </label>
        </div>
        <label className="tl-field">
          <span>Kinematics</span>
          <select value={draft.kinematics} onChange={(e) => set('kinematics', e.target.value as Kinematics)}>
            <option value="bedslinger-cartesian">Bed-slinger (Cartesian, Y bed)</option>
            <option value="bedslinger-corexz">Bed-slinger (CoreXZ, Y bed)</option>
            <option value="corexy">CoreXY (later)</option>
          </select>
        </label>
        <h3 className="tl-sub">Verified travel limits · machine mm</h3>
        <div className="tl-grid3">
          {(['xMin', 'xMax', 'yMin', 'yMax', 'zMin', 'zMax'] as const).map((k) => (
            <label key={k} className="tl-field">
              <span>{k.replace('Min', ' min').replace('Max', ' max').toUpperCase()}</span>
              <NumberInput value={draft.travel[k]} onChange={(v) => setTravel(k, v)} step={1} decimals={2} />
            </label>
          ))}
        </div>
        <label className="tl-field">
          <span>Printable polygon (x×y, …)</span>
          <input type="text" className="mono" value={polyDraft} onChange={(e) => setPolyDraft(e.target.value)} />
        </label>
        <label className="check-row">
          <input type="checkbox" checked={draft.parkOutsidePrintable} onChange={(e) => set('parkOutsidePrintable', e.target.checked)} />
          Nozzle may park outside the printable polygon (within travel)
        </label>
        <h3 className="tl-sub">Head housing around the nozzle · mm</h3>
        <div className="tl-grid4">
          {(['left', 'right', 'front', 'back'] as const).map((k) => (
            <label key={k} className="tl-field">
              <span>{k}</span>
              <NumberInput value={draft.head[k]} onChange={(v) => setHead(k, v)} step={1} min={0} decimals={1} />
            </label>
          ))}
        </div>
        <label className="tl-field">
          <span>Excluded zones (clips, wipers) — "name: x, y, w, h" per line</span>
          <textarea className="mono" rows={3} value={zoneDraft} onChange={(e) => setZoneDraft(e.target.value)} placeholder="front clip: 0, 0, 30, 8" />
        </label>
        <div className="grid2">
          <label className="tl-field">
            <span>Max XY park speed mm/s</span>
            <NumberInput value={draft.maxTravelSpeed} onChange={(v) => set('maxTravelSpeed', v)} step={10} min={1} decimals={0} />
          </label>
          <label className="tl-field">
            <span>Max Z speed mm/s</span>
            <NumberInput value={draft.maxZSpeed} onChange={(v) => set('maxZSpeed', v)} step={1} min={0.1} decimals={1} />
          </label>
          <label className="tl-field">
            <span>Edge margin mm</span>
            <NumberInput value={draft.edgeMargin} onChange={(v) => set('edgeMargin', v)} step={1} min={0} decimals={1} />
          </label>
          <label className="tl-field">
            <span>Preferred parking</span>
            <select value={draft.preferredSide} onChange={(e) => set('preferredSide', e.target.value as ParkSide)}>
              {PARK_SIDES.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.label}
                </option>
              ))}
            </select>
          </label>
        </div>
        <h3 className="tl-sub">Verified firmware commands</h3>
        <label className="check-row">
          <input type="checkbox" checked={draft.commands.saveRestoreState} onChange={(e) => setCmd('saveRestoreState', e.target.checked)} />
          SAVE_GCODE_STATE / RESTORE_GCODE_STATE
        </label>
        <label className="check-row">
          <input type="checkbox" checked={draft.commands.m400} onChange={(e) => setCmd('m400', e.target.checked)} />
          M400
        </label>
        <label className="check-row">
          <input type="checkbox" checked={draft.commands.g4} onChange={(e) => setCmd('g4', e.target.checked)} />
          G4 P (ms)
        </label>
        <label className="check-row">
          <input type="checkbox" checked={draft.commands.m118} onChange={(e) => setCmd('m118', e.target.checked)} />
          M118 (optional event)
        </label>
        <label className="tl-field">
          <span>Source of values</span>
          <input type="text" value={draft.source} onChange={(e) => set('source', e.target.value)} placeholder="printer.cfg position_min / position_max, measured…" />
        </label>
        <label className="check-row">
          <input type="checkbox" checked={draft.verified} onChange={(e) => set('verified', e.target.checked)} />
          Values verified on the real machine
        </label>
        {err && <p className="tl-err tiny">{err}</p>}
        <div className="tl-row">
          <button type="button" className="primary" onClick={saveDraft}>
            Save profile
          </button>
          <button type="button" onClick={() => setDraft(null)}>
            Cancel
          </button>
        </div>
      </section>
    );
  }

  return (
    <section>
      <h2>Printer profile</h2>
      <select aria-label="Printer profile" value={profile.id} onChange={(e) => onSelect(e.target.value)}>
        {profiles.map((p) => (
          <option key={p.id} value={p.id}>
            {p.name} · rev {p.rev}
          </option>
        ))}
      </select>
      <div className="tl-profile-facts tiny">
        <span>
          Travel X {profile.travel.xMin}…{profile.travel.xMax} · Y {profile.travel.yMin}…{profile.travel.yMax} · Z {profile.travel.zMin}…{profile.travel.zMax} mm
        </span>
        <span>
          {profile.kinematics} · park {parkSideLabel(profile.preferredSide).toLowerCase()} · {profile.excluded.length} excluded zone(s)
        </span>
        <span className={profile.verified ? 'tl-ok' : 'tl-warn'}>{profile.verified ? '✓ Verified values' : '⚠ Not verified — nominal values only'}</span>
      </div>
      {mismatches.length > 0 && (
        <ul className="warn-list tl-mini-list">
          {mismatches.map((m) => (
            <li key={m}>{m}</li>
          ))}
        </ul>
      )}
      <label className="check-row tl-confirm">
        <input type="checkbox" checked={confirmed} onChange={(e) => onConfirm(e.target.checked)} />
        I confirm limits, origin, head clearance and commands of rev {profile.rev} match my printer
      </label>
      <div className="tl-row tl-wrap">
        <button type="button" onClick={() => startEdit(profile)}>
          Edit
        </button>
        <button
          type="button"
          onClick={() => {
            const id = uniqueProfileId(profile.id + '-copy', profiles);
            const copy = { ...structuredClone(profile), id, rev: 1, name: profile.name + ' (copy)', verified: false };
            onChange([...profiles, copy], id);
            startEdit(copy);
          }}
        >
          Duplicate
        </button>
        <button
          type="button"
          onClick={() => {
            const id = uniqueProfileId('printer', profiles);
            const p = { ...structuredClone(ENDER3_V3_PLUS), id, rev: 1, name: 'New printer', manufacturer: '', model: '', verified: false };
            onChange([...profiles, p], id);
            startEdit(p);
          }}
        >
          New
        </button>
        <button
          type="button"
          disabled={profiles.length <= 1}
          onClick={() => {
            if (!window.confirm(`Delete profile "${profile.name}"? This cannot be undone (export it first to keep a copy).`)) return;
            const list = profiles.filter((p) => p.id !== profile.id);
            onChange(list, list[0].id);
          }}
        >
          Delete
        </button>
        <button type="button" onClick={() => fileRef.current?.click()}>
          Import JSON
        </button>
        <button type="button" onClick={() => void saveFile(JSON.stringify(profile, null, 2), `${profile.id}.printer-profile.json`, 'application/json')}>
          Export JSON
        </button>
        <input
          ref={fileRef}
          type="file"
          accept=".json,application/json"
          hidden
          onChange={(e) => {
            const f = e.target.files?.[0];
            if (f) void importJson(f);
            e.target.value = '';
          }}
        />
      </div>
      {note && <p className="muted tiny">{note}</p>}
      {err && <p className="tl-err tiny">{err}</p>}
    </section>
  );
}
