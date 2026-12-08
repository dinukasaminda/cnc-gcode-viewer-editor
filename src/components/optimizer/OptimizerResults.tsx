import { formatNum } from '../../core/format';
import {
  OVERHANG_COLORS,
  type ModelSummary,
  type OverhangResult,
  type ScreeningReport,
  type SuggestReport,
  type Suggestion,
  type SymmetryResult,
} from '../../core/optimizer';

const n = (v: number, d = 1) => formatNum(v, d);
const area = (v: number) => `${n(v, 1)} mm²`;
const css = (hex: number) => `#${hex.toString(16).padStart(6, '0')}`;

const UNIT_NAMES: Record<string, string> = {
  millimetres: 'mm',
  centimetres: 'cm',
  metres: 'm',
  inches: 'in',
  microns: 'µm',
  feet: 'ft',
};

export function ModelReport({ model, bedMm }: { model: ModelSummary; bedMm: [number, number, number] }) {
  const r = model.report;
  const [dx, dy, dz] = r.dimensions_mm;
  const fits = dx <= bedMm[0] && dy <= bedMm[1] && dz <= bedMm[2];
  const closed = r.boundary_edges === 0 && r.non_manifold_edges === 0 && r.inconsistent_winding_edges === 0;
  return (
    <section>
      <h2>Model</h2>
      <dl className="kv compact">
        <dt>File</dt>
        <dd className="mono truncate" title={model.path}>
          {model.name}
        </dd>
        <dt>Source unit</dt>
        <dd className="mono">
          {UNIT_NAMES[model.units] ?? model.units} · {model.format.toUpperCase()}
        </dd>
        <dt>Size (as placed)</dt>
        <dd className="mono">
          {n(dx)} × {n(dy)} × {n(dz)} mm
        </dd>
        <dt>Triangles</dt>
        <dd className="mono">{r.triangle_count.toLocaleString()}</dd>
        <dt>Surface</dt>
        <dd className="mono">{area(r.surface_area_mm2)}</dd>
        <dt>Volume</dt>
        <dd className="mono">{r.volume_mm3 == null ? 'unavailable' : `${n(r.volume_mm3 / 1000, 2)} cm³`}</dd>
        <dt>Shells</dt>
        <dd className="mono">{r.components.length}</dd>
        <dt>Edges</dt>
        <dd className={closed ? 'mono opt-ok' : 'mono opt-warn'}>
          {closed
            ? 'closed, consistent'
            : `${r.boundary_edges} open · ${r.non_manifold_edges} non-manifold · ${r.inconsistent_winding_edges} flipped`}
        </dd>
        <dt>Envelope</dt>
        <dd className={fits ? 'mono opt-ok' : 'mono opt-warn'}>
          {fits ? 'fits' : 'too large'} ({bedMm.map((v) => n(v, 0)).join('×')})
        </dd>
      </dl>
      {r.warnings.length > 0 && (
        <ul className="opt-notes">
          {r.warnings.slice(0, 4).map((w) => (
            <li key={w}>{w}</li>
          ))}
        </ul>
      )}
    </section>
  );
}

const OUTCOME_TEXT: Record<ScreeningReport['outcome'], string> = {
  no_fitting_orientation: 'No orientation fits the envelope.',
  no_proxy_improvement: 'No turn improves on the current pose.',
  proxy_tradeoffs_found: 'Trade-offs found between overhang and height.',
  fitting_orientations_found: 'Fitting orientations found.',
};

export function ScreeningResults({
  report,
  busy,
  onApply,
  onExport,
}: {
  report: ScreeningReport;
  busy: boolean;
  onApply: (id: string) => void;
  onExport: () => void;
}) {
  const rows = [...report.candidates].sort((a, b) => {
    if (a.status !== b.status) return a.status === 'screened' ? -1 : 1;
    if (a.on_proxy_pareto_front !== b.on_proxy_pareto_front) return a.on_proxy_pareto_front ? -1 : 1;
    const ma = a.proxy_metrics;
    const mb = b.proxy_metrics;
    if (!ma || !mb) return 0;
    return ma.overhang_area_proxy_mm2 - mb.overhang_area_proxy_mm2 || ma.build_height_mm - mb.build_height_mm;
  });
  return (
    <section>
      <h2>Screening · {report.candidates.length} poses</h2>
      <p className="muted tiny">{OUTCOME_TEXT[report.outcome]}</p>
      <div className="opt-table-wrap">
        <table className="opt-table">
          <thead>
            <tr>
              <th>Pose</th>
              <th>Overhang</th>
              <th>Height</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {rows.map((c, i) => {
              const m = c.proxy_metrics;
              return (
                <tr key={c.id} className={c.status === 'rejected' ? 'is-rejected' : c.on_proxy_pareto_front ? 'is-pareto' : ''}>
                  <td className="mono" title={[c.id, ...c.rejection_reasons].join('\n')}>
                    {c.baseline ? 'current' : `#${i + 1}`}
                    {c.on_proxy_pareto_front && (
                      <span className="opt-star" title="On the Pareto front">
                        ★
                      </span>
                    )}
                  </td>
                  <td className="mono">{m ? n(m.overhang_area_proxy_mm2, 0) : '—'}</td>
                  <td className="mono">{m ? n(m.build_height_mm, 1) : '—'}</td>
                  <td>
                    {c.status === 'screened' && !c.baseline ? (
                      <button type="button" className="opt-mini" disabled={busy} onClick={() => onApply(c.id)}>
                        Apply
                      </button>
                    ) : c.status === 'rejected' ? (
                      <span className="muted tiny">rejected</span>
                    ) : null}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <p className="muted tiny">Overhang mm² · height mm · ★ Pareto front. Hover a pose for its ID and any rejection reasons.</p>
      <button type="button" className="wide" onClick={onExport}>
        Save report JSON…
      </button>
    </section>
  );
}

const ORIGIN_TEXT: Record<Suggestion['origin'], string> = {
  current: 'current',
  flat_face: 'flat face',
  sweep: 'sweep',
};

export function SuggestionResults({
  report,
  busy,
  onApply,
}: {
  report: SuggestReport;
  busy: boolean;
  onApply: (rotationDeg: [number, number, number]) => void;
}) {
  const cur = report.current.metrics;
  return (
    <section>
      <h2>Free-angle suggestions</h2>
      <p className="muted tiny">
        {report.poses_evaluated} poses evaluated. Current: {n(cur.overhang_area_proxy_mm2, 0)} mm² overhang,{' '}
        {n(cur.build_height_mm)} mm tall.
      </p>
      <ul className="opt-suggestions">
        {report.suggestions.map((s, i) => (
          <li key={i} className={s.pareto ? 'is-pareto' : ''}>
            <div>
              <span className="mono">
                {n(s.metrics.overhang_area_proxy_mm2, 0)} mm² · {n(s.metrics.build_height_mm)} mm
              </span>
              {s.pareto && <span className="opt-badge">best</span>}
              {!s.fits_envelope && <span className="opt-badge warn">too big</span>}
              <div className="muted tiny mono">
                {ORIGIN_TEXT[s.origin]} · {s.orientation.rotation_deg.map((a) => `${n(a, 1)}°`).join(' ')}
              </div>
            </div>
            <button type="button" className="opt-mini" disabled={busy} onClick={() => onApply(s.orientation.rotation_deg)}>
              Apply
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Legend({ items }: { items: [number | string, string][] }) {
  return (
    <ul className="opt-legend">
      {items.map(([color, label]) => (
        <li key={label}>
          <span className="opt-swatch" style={{ background: typeof color === 'number' ? css(color) : color }} />
          {label}
        </li>
      ))}
    </ul>
  );
}

export function OverhangResults({ result }: { result: OverhangResult }) {
  const o = result.overhang;
  const b = result.bridges;
  const l = result.supportLanding;
  const longest = b.spans_mm.reduce((m, v) => Math.max(m, v), 0);
  return (
    <section>
      <h2>Overhang map</h2>
      <dl className="kv compact">
        <dt>Overhang</dt>
        <dd className="mono">
          {area(o.overhang_area_mm2)} ({o.overhang_faces} faces)
        </dd>
        <dt>Bed contact</dt>
        <dd className="mono">{area(o.bed_contact_area_mm2)}</dd>
        <dt>Bridges</dt>
        <dd className="mono">
          {area(b.bridge_area_mm2)} · {b.spans_mm.length} · ≤{n(longest)} mm
        </dd>
        <dt>Support on bed</dt>
        <dd className="mono">{area(l.over_bed_area_mm2)}</dd>
        <dt>Support on part</dt>
        <dd className="mono">{area(l.over_part_area_mm2)}</dd>
        <dt>Tallest column</dt>
        <dd className="mono">{n(l.tallest_column_mm)} mm</dd>
      </dl>
      <Legend
        items={[
          [`linear-gradient(90deg, ${css(OVERHANG_COLORS.overhangLow)}, ${css(OVERHANG_COLORS.overhangHigh)})`, 'Overhang (mild → steep)'],
          [OVERHANG_COLORS.bridge, 'Bridge candidate'],
          [OVERHANG_COLORS.landing, 'Support lands on part'],
          [OVERHANG_COLORS.bedContact, 'Bed contact'],
          [OVERHANG_COLORS.selfSupporting, 'Self-supporting'],
        ]}
      />
      <p className="muted tiny">Vertical-column geometric proxy — not slicer supports.</p>
    </section>
  );
}

export function SymmetryResults({ result, toleranceMm }: { result: SymmetryResult; toleranceMm: number }) {
  const r = result.report;
  return (
    <section>
      <h2>Symmetry · {r.plane.axis} plane</h2>
      <dl className="kv compact">
        <dt>Plane</dt>
        <dd className="mono">
          {r.plane.axis} = {n(r.plane.offset_mm, 3)} mm
        </dd>
        <dt>Within {n(toleranceMm, 2)} mm</dt>
        <dd className="mono">{n(result.areaWithinTolerance * 100, 1)}% of area</dd>
        <dt>Max gap</dt>
        <dd className="mono">{n(r.max_deviation_mm, 3)} mm</dd>
        <dt>95th pct face</dt>
        <dd className="mono">{n(r.p95_face_deviation_mm, 3)} mm</dd>
        <dt>Mean / RMS</dt>
        <dd className="mono">
          {n(r.mean_deviation_mm, 3)} / {n(r.rms_deviation_mm, 3)} mm
        </dd>
        <dt>Samples</dt>
        <dd className="mono">{r.sample_count.toLocaleString()}</dd>
      </dl>
      <Legend
        items={[
          ['#7fd962', 'Symmetric'],
          ['#f0b429', `At tolerance (${n(toleranceMm, 2)} mm)`],
          ['#f07178', '3× tolerance or more'],
        ]}
      />
      <p className="muted tiny">Sampled surface gap — a review aid, not certified Hausdorff distance.</p>
    </section>
  );
}
