import type { ReactNode } from 'react';
import type { HirthDerived, HirthParameters } from '../../core/hirth/types';

interface Props {
  params: HirthParameters;
  derived: HirthDerived;
}

const C = {
  body: '#2a3646',
  bodyStroke: '#5f7690',
  cut: '#e0a050',
  cutFill: 'rgba(224,160,80,0.35)',
  top: '#6fb7ff',
  topFill: 'rgba(111,183,255,0.3)',
  plane: '#c792ea',
  dim: '#8b9bb0',
  text: '#d7e1ec',
  hole: '#0b0f14',
};

const f3 = (x: number) => x.toFixed(3);

/** Crest (solid) and root (dashed) radial lines of the V-grooves across the tooth ring, in a mapped top view. */
function GrooveLines({ d, offset, X, Y, color, ks }: {
  d: HirthDerived; offset: number; X: (x: number) => number; Y: (y: number) => number; color: string; ks: number[];
}) {
  const seg = (a: number, key: string, dash?: string, stroke = color, w = 0.9) => (
    <line
      key={key}
      x1={X(d.innerRadius * Math.cos(a))}
      y1={Y(d.innerRadius * Math.sin(a))}
      x2={X(d.outerRadius * Math.cos(a))}
      y2={Y(d.outerRadius * Math.sin(a))}
      stroke={stroke}
      strokeWidth={w}
      strokeDasharray={dash}
    />
  );
  const P = d.pitchRad;
  return (
    <g>
      {ks.map((k) => seg(offset + k * P + P / 2, `c${k}`, undefined, '#9fb1c6', 0.8))}
      {ks.map((k) => seg(offset + k * P, `r${k}`, '3 2', color, 0.9))}
    </g>
  );
}
const RAD2DEG = 180 / Math.PI;

function Arrow({ id, color }: { id: string; color: string }) {
  return (
    <marker id={id} viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M0,0 L10,5 L0,10 z" fill={color} />
    </marker>
  );
}

/** Linear dimension line with arrowheads and a centred label. */
function Dim({ x1, y1, x2, y2, label, color = C.dim, offset = 0, id }: {
  x1: number; y1: number; x2: number; y2: number; label: string; color?: string; offset?: number; id: string;
}) {
  const mx = (x1 + x2) / 2;
  const my = (y1 + y2) / 2;
  const vertical = Math.abs(x2 - x1) < Math.abs(y2 - y1);
  return (
    <g>
      <line x1={x1} y1={y1} x2={x2} y2={y2} stroke={color} strokeWidth="1" markerStart={`url(#${id})`} markerEnd={`url(#${id})`} />
      <text
        x={vertical ? mx + 4 + offset : mx}
        y={vertical ? my + 3 : my - 4 + offset}
        fontSize="10"
        fill={C.text}
        textAnchor={vertical ? 'start' : 'middle'}
      >
        {label}
      </text>
    </g>
  );
}

function Figure({ title, children, caption }: { title: string; children: ReactNode; caption?: ReactNode }) {
  return (
    <figure className="fg-figure">
      <figcaption className="fg-title">{title}</figcaption>
      {children}
      {caption && <p className="fg-caption">{caption}</p>}
    </figure>
  );
}

/* ---------------- 1. Overview top view ---------------- */
export function TopOverview({ p, d }: { p: HirthParameters; d: HirthDerived }) {
  const S = 340;
  const cx = S / 2;
  const cy = S / 2;
  const L = d.loft;
  const extent = Math.max(L.outerOffset, d.outerRadius) + 3;
  const s = (S / 2 - 18) / extent;
  const X = (x: number) => cx + x * s;
  const Y = (y: number) => cy - y * s;
  const wedge = (rot: number) => {
    const pts = [
      [L.innerOffset, -L.innerWidth / 2],
      [L.outerOffset, -L.outerWidth / 2],
      [L.outerOffset, L.outerWidth / 2],
      [L.innerOffset, L.innerWidth / 2],
    ].map(([x, y]) => {
      const c = Math.cos(rot);
      const sn = Math.sin(rot);
      return `${X(x * c - y * sn).toFixed(2)},${Y(x * sn + y * c).toFixed(2)}`;
    });
    return pts.join(' ');
  };
  return (
    <svg viewBox={`0 0 ${S} ${S}`} className="fg-svg" role="img" aria-label="Top view of the base disc with construction planes and the patterned loft cut">
      <defs>
        <Arrow id="a-ov" color={C.dim} />
      </defs>
      <circle cx={cx} cy={cy} r={d.outerRadius * s} fill={C.body} stroke={C.bodyStroke} />
      <GrooveLines d={d} offset={0} X={(x) => X(x)} Y={(y) => Y(y)} color={C.cut} ks={Array.from({ length: p.toothCount }, (_, k) => k)} />
      <polygon points={wedge(0)} fill={C.cutFill} stroke={C.cut} strokeWidth="1" />
      <circle cx={cx} cy={cy} r={d.innerRadius * s} fill={C.body} stroke={C.bodyStroke} strokeDasharray="4 3" />
      <circle cx={cx} cy={cy} r={d.boreRadius * s} fill={C.hole} stroke={C.bodyStroke} />
      {[L.innerOffset, L.outerOffset].map((a, i) => (
        <g key={i}>
          <line x1={X(a)} x2={X(a)} y1={14} y2={S - 14} stroke={C.plane} strokeDasharray="6 4" strokeWidth="1" />
          <text
            x={i === 0 ? X(a) + 4 : X(a) - 4}
            y={i === 0 ? 26 : 40}
            fontSize="10"
            fill={C.plane}
            textAnchor={i === 0 ? 'start' : 'end'}
          >
            {i === 0 ? 'A1' : 'A2'} = {f3(a)}
          </text>
        </g>
      ))}
      <line x1={cx} y1={cy} x2={S - 8} y2={cy} stroke={C.dim} strokeDasharray="2 3" />
      <text x={S - 10} y={cy - 4} fontSize="10" fill={C.dim} textAnchor="end">
        +X
      </text>
      <Dim id="a-ov" x1={X(-d.outerRadius)} y1={S - 8} x2={X(d.outerRadius)} y2={S - 8} label={`D ${f3(p.outerDiameter)}`} />
      <text x={X(-d.innerRadius) + 2} y={cy + 4} fontSize="9" fill={C.dim}>
        Di {f3(p.innerToothDiameter)}
      </text>
    </svg>
  );
}

/* ---------------- 2. Base vs top groove phase (top view detail) ---------------- */
export function PhaseDetail({ d, offset, color, fill, label, showLabel = true }: { d: HirthDerived; offset: number; color: string; fill: string; label: string; showLabel?: boolean }) {
  const W = 260;
  const H = 170;
  const L = d.loft;
  const P = d.pitchRad;
  const half = Math.min(1.5 * P, Math.PI / 3);
  const x0 = d.boreRadius;
  const x1 = Math.max(L.outerOffset, d.outerRadius) + 1;
  const yMax = Math.min(x1 * Math.tan(half), x1);
  const s = Math.min((W - 20) / (x1 - x0), (H - 30) / (2 * yMax));
  const X = (x: number) => 10 + (x - x0) * s;
  const Y = (y: number) => H / 2 - y * s;
  const clipId = `clip-${label.replace(/\W/g, '')}`;
  const wedge = (rot: number) =>
    [
      [L.innerOffset, -L.innerWidth / 2],
      [L.outerOffset, -L.outerWidth / 2],
      [L.outerOffset, L.outerWidth / 2],
      [L.innerOffset, L.innerWidth / 2],
    ]
      .map(([x, y]) => `${X(x * Math.cos(rot) - y * Math.sin(rot)).toFixed(2)},${Y(x * Math.sin(rot) + y * Math.cos(rot)).toFixed(2)}`)
      .join(' ');
  const ray = (a: number, r: number) => ({ x: X(r * Math.cos(a)), y: Y(r * Math.sin(a)) });
  const centre = ray(offset, x1);
  const ringPath = (r: number) => {
    // Circle arc portion inside the window, drawn as a full circle clipped.
    return <circle cx={X(0)} cy={Y(0)} r={r * s} fill="none" stroke={C.bodyStroke} strokeWidth="1" />;
  };
  return (
    <svg viewBox={`0 0 ${W} ${H}`} className="fg-svg" role="img" aria-label={label}>
      <defs>
        <clipPath id={clipId}>
          <rect x="6" y="6" width={W - 12} height={H - 12} rx="4" />
        </clipPath>
      </defs>
      <g clipPath={`url(#${clipId})`}>
        <circle cx={X(0)} cy={Y(0)} r={d.outerRadius * s} fill={C.body} />
        <GrooveLines d={d} offset={offset} X={X} Y={Y} color={color} ks={[-4, -3, -2, -1, 0, 1, 2, 3]} />
        <polygon points={wedge(offset)} fill={fill} stroke={color} strokeWidth={1.4} />
        <circle cx={X(0)} cy={Y(0)} r={d.innerRadius * s} fill={C.body} stroke={C.bodyStroke} strokeDasharray="4 3" />
        <circle cx={X(0)} cy={Y(0)} r={d.boreRadius * s} fill={C.hole} />
        {ringPath(d.outerRadius)}
        <line x1={X(0)} y1={Y(0)} x2={X(x1)} y2={Y(0)} stroke={C.dim} strokeDasharray="2 3" />
        <line x1={X(0)} y1={Y(0)} x2={centre.x} y2={centre.y} stroke={color} strokeWidth="1.2" strokeDasharray="5 3" />
      </g>
      <text x={W - 10} y={H - 10} fontSize="10" fill={color} textAnchor="end">
        groove centre {f3(offset * RAD2DEG)}°
      </text>
      {showLabel && (
        <text x={12} y={18} fontSize="10" fill={C.text}>
          {label}
        </text>
      )}
    </svg>
  );
}

/* ---------------- 3. Triangle sketches on A1 / A2 ---------------- */
export function TriangleSketch({ p, d }: { p: HirthParameters; d: HirthDerived }) {
  const L = d.loft;
  const W = 520;
  const H = 210;
  const panelW = W / 2;
  const maxW = L.outerWidth;
  const s = Math.min((panelW - 130) / maxW, (H - 100) / p.toothDepth);
  const panel = (i: 0 | 1) => {
    const a = i === 0 ? L.innerOffset : L.outerOffset;
    const w = i === 0 ? L.innerWidth : L.outerWidth;
    const ox = i * panelW + panelW / 2; // Y = 0
    const topY = 70; // Z = T
    const Yp = (y: number) => ox + y * s;
    const Zp = (z: number) => topY + (p.bodyThickness - z) * s;
    const apexZ = p.bodyThickness - p.toothDepth;
    const id = `a-tri${i}`;
    return (
      <g key={i}>
        <defs>
          <Arrow id={id} color={C.dim} />
        </defs>
        <rect x={i * panelW + 6} y={6} width={panelW - 12} height={H - 12} rx="6" fill="none" stroke="#243041" />
        <text x={i * panelW + 16} y={24} fontSize="11" fill={C.plane} fontWeight="600">
          {i === 0 ? 'Inner triangle · plane A1' : 'Outer triangle · plane A2'} (X = {f3(a)})
        </text>
        {/* body section under the top face */}
        <rect x={i * panelW + 16} y={Zp(p.bodyThickness)} width={panelW - 32} height={Zp(apexZ - 0.6 * p.toothDepth) - Zp(p.bodyThickness)} fill={C.body} />
        <line x1={i * panelW + 16} x2={(i + 1) * panelW - 16} y1={Zp(p.bodyThickness)} y2={Zp(p.bodyThickness)} stroke={C.bodyStroke} />
        <text x={i * panelW + 20} y={Zp(apexZ - 0.6 * p.toothDepth) - 5} fontSize="9" fill={C.dim}>
          top face Z = {f3(p.bodyThickness)}
        </text>
        <polygon
          points={`${Yp(-w / 2)},${Zp(p.bodyThickness)} ${Yp(w / 2)},${Zp(p.bodyThickness)} ${Yp(0)},${Zp(apexZ)}`}
          fill={C.cutFill}
          stroke={C.cut}
          strokeWidth="1.5"
        />
        <line x1={ox} x2={ox} y1={Zp(p.bodyThickness) - 30} y2={Zp(apexZ) + 26} stroke={C.dim} strokeDasharray="2 3" />
        <text x={ox + 3} y={Zp(apexZ) + 24} fontSize="9" fill={C.dim}>
          Y = 0 (radial centreline)
        </text>
        <Dim id={id} x1={Yp(-w / 2)} y1={Zp(p.bodyThickness) - 14} x2={Yp(w / 2)} y2={Zp(p.bodyThickness) - 14} label={`width ${f3(w)}`} />
        <Dim id={id} x1={Yp(w / 2) + 16} y1={Zp(p.bodyThickness)} x2={Yp(w / 2) + 16} y2={Zp(apexZ)} label={`H ${f3(p.toothDepth)}`} />
        <circle cx={Yp(0)} cy={Zp(apexZ)} r="2.5" fill={C.cut} />
        <text x={i * panelW + 16} y={H - 38} fontSize="9.5" fill={C.text}>
          ({f3(a)}, {f3(-w / 2)}, {f3(p.bodyThickness)}) · ({f3(a)}, {f3(w / 2)}, {f3(p.bodyThickness)})
        </text>
        <text x={i * panelW + 16} y={H - 22} fontSize="9.5" fill={C.text}>
          apex ({f3(a)}, 0, {f3(apexZ)}) · width = 2·{i === 0 ? 'A1' : 'A2'}·tan(π/N)
        </text>
      </g>
    );
  };
  return (
    <svg viewBox={`0 0 ${W} ${H}`} className="fg-svg" role="img" aria-label="Inner and outer triangle sketches at the same scale">
      {panel(0)}
      {panel(1)}
    </svg>
  );
}

/* ---------------- 4. Side section (XZ through a groove centre) ---------------- */
export function SideSection({ p, d }: { p: HirthParameters; d: HirthDerived }) {
  const L = d.loft;
  const W = 520;
  const H = 230;
  const xMax = Math.max(L.outerOffset, d.outerRadius) + 2;
  const s = Math.min((W - 90) / xMax, (H - 110) / p.bodyThickness);
  const X = (x: number) => 40 + x * s;
  const Z = (z: number) => H - 36 - z * s;
  const T = p.bodyThickness;
  const body = [
    [d.boreRadius, 0],
    [d.outerRadius, 0],
    [d.outerRadius, T],
    [d.innerRadius, T],
    [d.innerRadius, d.hubZ],
    [d.boreRadius, d.hubZ],
  ]
    .map(([x, z]) => `${X(x)},${Z(z)}`)
    .join(' ');
  const id = 'a-side';
  return (
    <svg viewBox={`0 0 ${W} ${H}`} className="fg-svg" role="img" aria-label="Side section through a groove centre showing the loft between planes A1 and A2">
      <defs>
        <Arrow id={id} color={C.dim} />
        <pattern id="hatch" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
          <line x1="0" y1="0" x2="0" y2="6" stroke={C.cut} strokeWidth="1.2" />
        </pattern>
      </defs>
      <polygon points={body} fill={C.body} stroke={C.bodyStroke} />
      {/* loft cut region at the groove centreline: from A1 to A2, Z from T−H to T */}
      <rect x={X(L.innerOffset)} y={Z(T)} width={(L.outerOffset - L.innerOffset) * s} height={p.toothDepth * s} fill="url(#hatch)" stroke={C.cut} />
      {p.tipTrim > 0 && (
        <line x1={X(d.innerRadius)} x2={X(d.outerRadius)} y1={Z(d.crestZ)} y2={Z(d.crestZ)} stroke={C.top} strokeDasharray="4 3" />
      )}
      {[L.innerOffset, L.outerOffset].map((a, i) => (
        <g key={i}>
          <line x1={X(a)} x2={X(a)} y1={Z(T) - 34} y2={Z(0) + 4} stroke={C.plane} strokeDasharray="6 4" />
          <text x={X(a)} y={Z(T) - 38} fontSize="10" fill={C.plane} textAnchor="middle">
            {i === 0 ? 'A1' : 'A2'} {f3(a)}
          </text>
        </g>
      ))}
      <line x1={X(0)} x2={X(0)} y1={14} y2={H - 20} stroke={C.dim} strokeDasharray="8 3 2 3" />
      <text x={X(0) + 4} y={20} fontSize="9" fill={C.dim}>
        Z axis (bolt)
      </text>
      <Dim id={id} x1={X(0)} y1={Z(T * 0.35)} x2={X(d.boreRadius)} y2={Z(T * 0.35)} label="" />
      <text x={X(0) + 3} y={Z(T * 0.35) - 5} fontSize="9" fill={C.text}>
        Db/2 {f3(d.boreRadius)}
      </text>
      <Dim id={id} x1={X(0)} y1={H - 26} x2={X(d.innerRadius)} y2={H - 26} label={`Di/2 ${f3(d.innerRadius)}`} />
      <Dim id={id} x1={X(d.outerRadius) + 14} y1={Z(0)} x2={X(d.outerRadius) + 14} y2={Z(T)} label={`T ${f3(T)}`} />
      <Dim id={id} x1={X(d.boreRadius) + 10} y1={Z(T)} x2={X(d.boreRadius) + 10} y2={Z(d.hubZ)} label={`R ${f3(p.hubRecess)}`} />
      <text x={X((L.innerOffset + L.outerOffset) / 2)} y={Z(T - p.toothDepth) + 14} fontSize="10" fill={C.cut} textAnchor="middle">
        loft cut, depth H {f3(p.toothDepth)} → root Z {f3(d.rootZ)}
      </text>
      {p.tipTrim > 0 && (
        <text x={X(d.outerRadius) + 2} y={Z(T) - 6} fontSize="9" fill={C.top} textAnchor="end">
          optional crest trim Ct {f3(p.tipTrim)}
        </text>
      )}
    </svg>
  );
}

export function FusionGuide({ params: p, derived: d }: Props) {
  const L = d.loft;
  const half = d.matingPhaseDeg;
  return (
    <div className="fusion-guide">
      <header className="fg-head">
        <h2>Fusion 360 — triangle loft-cut method</h2>
        <p className="muted">
          All values in mm, from your current inputs. Z is the bolt axis; the disc sits on the XY plane. Both parts are cut the same way —
          the top part only differs by a half-pitch phase of <strong>{f3(half)}°</strong>.
        </p>
      </header>

      <div className="fg-grid fg-grid-top">
        <Figure
          title="1 · Top view — construction planes and patterned cut"
          caption={
            <>
              Planes are offsets from the <b>YZ</b> plane at X = A1 and X = A2 (purple). The highlighted wedge is one loft cut between the two
              triangles; faint wedges are its circular pattern ×{p.toothCount}. Dashed circle = hub recess edge (Di).
            </>
          }
        >
          <TopOverview p={p} d={d} />
        </Figure>

        <Figure
          title="2 · Side section through a groove centre (XZ)"
          caption={
            <>
              The planes sit outside the tooth ring (A1 &lt; Di/2, A2 &gt; D/2) so the loft cuts cleanly across the full ring width. The groove root
              is flat at Z = T − H along the whole radius.
            </>
          }
        >
          <SideSection p={p} d={d} />
        </Figure>
      </div>

      <Figure
        title="3 · Base vs top part — groove phase (top view detail, teeth facing up)"
        caption={
          <>
            Base grooves are centred on 0° (the +X axis). The top part needs its grooves on <b>{f3(half)}°</b> (half a pitch of{' '}
            {f3(d.pitchDeg)}°), so that when it is flipped over, its teeth fall into the base grooves.
          </>
        }
      >
        <div className="fg-pair">
          <PhaseDetail d={d} offset={0} color={C.cut} fill={C.cutFill} label="Base part — groove on 0°" />
          <PhaseDetail d={d} offset={d.matingPhaseRad} color={C.top} fill={C.topFill} label={`Top part — groove on ${f3(half)}°`} />
        </div>
      </Figure>

      <Figure
        title="4 · The two triangle sketches (same scale)"
        caption={
          <>
            Both triangles: top edge on the top face (Z = T), apex down at Z = T − H, centred on the same radial line (Y = 0). The outer one is
            wider because the groove widens with radius: width = 2·A·tan(π/N) = 2·A·tan({f3(180 / p.toothCount)}°).
          </>
        }
      >
        <TriangleSketch p={p} d={d} />
      </Figure>


      <div className="fg-steps">
        <section>
          <h3>Base part — steps</h3>
          <ol>
            <li>
              Sketch on <b>XY</b>: circle Ø <b>{f3(p.outerDiameter)}</b> centred on origin. Extrude <b>{f3(p.bodyThickness)}</b> along +Z.
            </li>
            <li>
              Construct → <i>Offset Plane</i> from <b>YZ</b> by <b>A1 = {f3(L.innerOffset)}</b>. Sketch the inner triangle: (Y −{f3(L.innerWidth / 2)}, Z{' '}
              {f3(p.bodyThickness)}), (Y +{f3(L.innerWidth / 2)}, Z {f3(p.bodyThickness)}), apex (Y 0, Z {f3(d.rootZ)}).
            </li>
            <li>
              Offset Plane from <b>YZ</b> by <b>A2 = {f3(L.outerOffset)}</b>. Outer triangle: (Y ±{f3(L.outerWidth / 2)}, Z {f3(p.bodyThickness)}),
              apex (Y 0, Z {f3(d.rootZ)}).
            </li>
            <li>
              <i>Loft</i> inner → outer triangle, Operation: <b>Cut</b>.
            </li>
            <li>
              <i>Circular Pattern</i> (features): the loft, axis <b>Z</b>, quantity <b>{p.toothCount}</b>, 360°.
            </li>
            {p.tipTrim > 0 && (
              <li>
                Optional (matches this app's crest clearance): cut the tooth-ring top face down by <b>Ct = {f3(p.tipTrim)}</b> (Press Pull / extrude
                cut ring Di → D) — crests end at Z {f3(d.crestZ)}.
              </li>
            )}
            <li>
              Sketch on the top face: circle Ø <b>{f3(p.innerToothDiameter)}</b>. Extrude <b>Cut {f3(p.hubRecess)}</b> (hub face at Z {f3(d.hubZ)}).
            </li>
            <li>
              <i>Hole</i> Ø <b>{f3(d.boreDiameter)}</b> through all, on the Z axis (bolt {p.boltDiameter} + {f3(p.boreAllowance)} clearance).
            </li>
          </ol>
        </section>
        <section>
          <h3>Top part — two options</h3>
          <p>
            <b>A · Same body (recommended).</b> Print the base part twice. In an assembly: copy the body, rotate <b>180° about X</b> (teeth face down),
            rotate <b>{f3(half)}° about Z</b>, move up so its bottom is at Z <b>{f3(d.lockedHeight)}</b> (2T − H).
          </p>
          <p>
            <b>B · Separate top design.</b> Repeat the base steps, then <i>Move/Copy → rotate the body {f3(half)}°
            about Z</i>. Grooves now sit on {f3(half)}°, so after flipping 180° about X it meshes without any extra rotation.
          </p>
          <p className="muted">
            Without the half-pitch rotation the flipped part lands crest-on-crest and will not seat. Each further index step is {f3(d.pitchDeg)}°.
          </p>
          <h3>Difference from the 3D preview</h3>
          <p className="muted">
            This loft gives sharp V grooves (no root flat, sharp crests unless trimmed). The 3D preview uses the printable profile with root/crest
            flats (f = {f3(p.flatFraction)}) and crest trim, so the two are close but not identical.
          </p>
        </section>
      </div>
    </div>
  );
}
