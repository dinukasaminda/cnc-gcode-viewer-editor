import { useMemo } from 'react';
import { profileHeight } from '../../core/hirth/toothProfile';
import type { HirthDerived, HirthParameters } from '../../core/hirth/types';

interface Props {
  params: HirthParameters;
  derived: HirthDerived;
}

const W = 320;
const H = 150;
const PAD = { l: 34, r: 8, t: 10, b: 24 };

/**
 * Unrolled tooth profile over two pitches: lower half (grey) and the upper half
 * in its locked, phased position (amber). Shows flank contact and crest/root clearance.
 */
export function ToothProfileChart({ params, derived }: Props) {
  return (
    <figure className="hirth-chart">
      <ToothProfileSvg params={params} derived={derived} />
      <figcaption className="muted tiny">
        Unrolled profile over 2 pitches (θ). Grey = lower half, amber = upper half locked at phase {derived.matingPhaseDeg.toFixed(3)}°.
        Flanks touch; the {params.tipTrim.toFixed(3)} mm gap at each crest is the crest–root clearance. Vertical scale exaggerated.
      </figcaption>
    </figure>
  );
}

/** Just the SVG (also used by the image export). */
export function ToothProfileSvg({ params: p, derived: d }: Props) {
  const { lowerPath, upperPath, yTicks, xTicks, sx, sy } = useMemo(() => {
    const P = d.pitchRad;
    const th0 = -P / 2;
    const th1 = th0 + 2 * P;
    const zMin = d.rootZ - 0.35 * p.toothDepth;
    const zMax = p.bodyThickness + 0.35 * p.toothDepth;
    const sx = (th: number) => PAD.l + ((th - th0) / (th1 - th0)) * (W - PAD.l - PAD.r);
    const sy = (z: number) => PAD.t + (1 - (z - zMin) / (zMax - zMin)) * (H - PAD.t - PAD.b);
    const n = 400;
    const phi = P / 2;
    let lower = `M${sx(th0)},${sy(zMin)}`;
    let upper = `M${sx(th0)},${sy(zMax)}`;
    for (let i = 0; i <= n; i++) {
      const th = th0 + ((th1 - th0) * i) / n;
      lower += ` L${sx(th).toFixed(2)},${sy(p.bodyThickness + profileHeight(th, p)).toFixed(2)}`;
      upper += ` L${sx(th).toFixed(2)},${sy(p.bodyThickness - p.toothDepth - profileHeight(phi - th, p)).toFixed(2)}`;
    }
    lower += ` L${sx(th1)},${sy(zMin)} Z`;
    upper += ` L${sx(th1)},${sy(zMax)} Z`;
    const yTicks = [
      { z: p.bodyThickness, label: 'T' },
      { z: d.crestZ, label: 'crest' },
      { z: d.rootZ, label: 'root' },
    ];
    const xTicks = [0, 1, 2, 3, 4].map((i) => th0 + (i * P) / 2);
    return { lowerPath: lower, upperPath: upper, yTicks, xTicks, sx, sy };
  }, [p, d]);

  const deg = (th: number) => ((th * 180) / Math.PI).toFixed(2);

  return (
    <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label="Unrolled tooth profile of both halves in the locked position">
      <path d={upperPath} fill="rgba(224,160,80,0.35)" stroke="#e0a050" strokeWidth="1.2" />
      <path d={lowerPath} fill="rgba(201,211,222,0.25)" stroke="#c9d3de" strokeWidth="1.2" />
      {yTicks.map((t) => (
        <g key={t.label}>
          <line x1={PAD.l} x2={W - PAD.r} y1={sy(t.z)} y2={sy(t.z)} stroke="#3a4c63" strokeDasharray="3 3" strokeWidth="0.8" />
          <text x={PAD.l - 4} y={sy(t.z) + 3} textAnchor="end" fontSize="8" fill="#8b9bb0">
            {t.label}
          </text>
        </g>
      ))}
      {xTicks.map((th) => (
        <text key={th} x={sx(th)} y={H - 8} textAnchor="middle" fontSize="8" fill="#8b9bb0">
          {deg(th)}°
        </text>
      ))}
    </svg>
  );
}
