/**
 * One-page PNG summary of a Hirth coupling: inputs, calculated values and the
 * Fusion 360 drawings. Built as a single SVG (the same React drawing components
 * the guide uses) and rasterized on a canvas — no network, no DOM capture.
 */
import type { ReactElement } from 'react';
import type { HirthDerived, HirthParameters } from '../../core/hirth/types';
import { PhaseDetail, SideSection, TopOverview, TriangleSketch } from './FusionGuide';
import { ToothProfileSvg } from './ToothProfileChart';

const W = 1400;
const M = 32;
const GAP = 20;
const BG = '#0b0f14';
const CARD = '#121820';
const PANEL = '#0e141c';
const BORDER = '#243041';
const TEXT = '#e7eef7';
const MUTED = '#8b9bb0';
const ACCENT = '#f3c68a';
const SANS = 'Helvetica Neue, Helvetica, Arial, sans-serif';
const MONO = 'SF Mono, Menlo, Consolas, monospace';

const f3 = (x: number) => x.toFixed(3);
const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

type Row = [string, string];

function table(x: number, y: number, w: number, title: string, rows: Row[]): { svg: string; h: number } {
  const rowH = 24;
  const h = 44 + rows.length * rowH + 10;
  let out = `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="10" fill="${CARD}" stroke="${BORDER}"/>`;
  out += `<text x="${x + 16}" y="${y + 28}" font-family="${SANS}" font-size="13" font-weight="700" letter-spacing="1.2" fill="${MUTED}">${esc(title.toUpperCase())}</text>`;
  rows.forEach(([k, v], i) => {
    const ry = y + 44 + i * rowH + 16;
    if (i % 2 === 0) out += `<rect x="${x + 8}" y="${ry - 16}" width="${w - 16}" height="${rowH}" rx="4" fill="${PANEL}"/>`;
    out += `<text x="${x + 16}" y="${ry}" font-family="${SANS}" font-size="14" fill="${MUTED}">${esc(k)}</text>`;
    out += `<text x="${x + w - 16}" y="${ry}" font-family="${MONO}" font-size="14" fill="${TEXT}" text-anchor="end">${esc(v)}</text>`;
  });
  return { svg: out, h };
}

/** Place a rendered `<svg viewBox="0 0 vw vh">` at x,y scaled to width w, inside a titled card. */
function place(markup: string, x: number, y: number, w: number, title: string): { svg: string; h: number } {
  const m = /viewBox="0 0 ([\d.]+) ([\d.]+)"/.exec(markup);
  const vw = m ? parseFloat(m[1]) : 100;
  const vh = m ? parseFloat(m[2]) : 100;
  const innerW = w - 24;
  const innerH = (innerW * vh) / vw;
  const h = innerH + 48;
  const body = markup.replace(/^<svg\b/, `<svg x="${x + 12}" y="${y + 36}" width="${innerW}" height="${innerH}" font-family="${SANS}"`);
  let out = `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="10" fill="${CARD}" stroke="${BORDER}"/>`;
  out += `<text x="${x + 14}" y="${y + 24}" font-family="${SANS}" font-size="13" font-weight="700" letter-spacing="1.2" fill="${MUTED}">${esc(title.toUpperCase())}</text>`;
  out += `<rect x="${x + 12}" y="${y + 36}" width="${innerW}" height="${innerH}" rx="6" fill="${PANEL}"/>`;
  out += body;
  return { svg: out, h };
}

async function toMarkup(el: ReactElement): Promise<string> {
  const { renderToStaticMarkup } = await import('react-dom/server');
  return renderToStaticMarkup(el);
}

export async function buildHirthSheetSvg(p: HirthParameters, d: HirthDerived): Promise<{ svg: string; width: number; height: number }> {
  const L = d.loft;
  const colW = (W - 2 * M - 2 * GAP) / 3;
  let y = M;
  let body = '';

  // Header
  body += `<text x="${M}" y="${y + 30}" font-family="${SANS}" font-size="30" font-weight="700" fill="${TEXT}">Hirth Coupling</text>`;
  body += `<text x="${M}" y="${y + 58}" font-family="${MONO}" font-size="16" fill="${ACCENT}">${esc(
    `D ${f3(p.outerDiameter)} · Di ${f3(p.innerToothDiameter)} · T ${f3(p.bodyThickness)} · N ${p.toothCount} · H ${f3(p.toothDepth)} · bolt ${p.boltDiameter}`
  )}</text>`;
  body += `<text x="${W - M}" y="${y + 30}" font-family="${SANS}" font-size="14" fill="${MUTED}" text-anchor="end">Dhorix Prints</text>`;
  body += `<text x="${W - M}" y="${y + 52}" font-family="${SANS}" font-size="13" fill="${MUTED}" text-anchor="end">${esc(new Date().toLocaleString())} · mm</text>`;
  y += 84;

  // Tables
  const inputs: Row[] = [
    ['Outer Ø D', f3(p.outerDiameter)],
    ['Inner tooth Ø Di', f3(p.innerToothDiameter)],
    ['Thickness T', f3(p.bodyThickness)],
    ['Teeth N', String(p.toothCount)],
    ['Tooth depth H', f3(p.toothDepth)],
    ['Hub recess R', f3(p.hubRecess)],
    ['Bolt Ø B', f3(p.boltDiameter)],
    ['Bore clearance Cb', f3(p.boreAllowance)],
    ['Flat fraction f', f3(p.flatFraction)],
    ['Tip trim Ct', f3(p.tipTrim)],
    ['Nozzle', f3(p.nozzleDiameter)],
  ];
  const calc: Row[] = [
    ['Index step', `${f3(d.pitchDeg)}°`],
    ['Bore Ø Db', f3(d.boreDiameter)],
    ['Radii ri / rm / ro', `${f3(d.innerRadius)} / ${f3(d.meanRadius)} / ${f3(d.outerRadius)}`],
    ['Crest Z / root Z', `${f3(d.crestZ)} / ${f3(d.rootZ)}`],
    ['Hub face Z', f3(d.hubZ)],
    ['Actual depth', f3(d.actualDepth)],
    ['Arc pitch ri / ro', `${f3(d.inner.arcPitch)} / ${f3(d.outer.arcPitch)}`],
    ['Flank angle ri / ro', `${d.inner.flankAngleDeg.toFixed(2)}° / ${d.outer.flankAngleDeg.toFixed(2)}°`],
    ['Locked pair height', f3(d.lockedHeight)],
    ['Hub face gap', f3(d.hubFaceGap)],
    ['Min / rec. release', `${f3(d.minReleaseTravel)} / ${f3(d.recommendedReleaseTravel)}`],
  ];
  const fusion: Row[] = [
    ['Plane A1 (from YZ)', f3(L.innerOffset)],
    ['Plane A2 (from YZ)', f3(L.outerOffset)],
    ['Inner triangle width', f3(L.innerWidth)],
    ['Outer triangle width', f3(L.outerWidth)],
    ['Triangle height', f3(L.height)],
    ['Apex Z', f3(d.rootZ)],
    ['Loft', 'Cut'],
    ['Circular pattern', `${L.patternCount} × 360°`],
    ['Hub cut Ø / depth', `${f3(p.innerToothDiameter)} / ${f3(p.hubRecess)}`],
    ['Hole Ø', f3(d.boreDiameter)],
    ['Top part', `flip X · rotate ${f3(d.matingPhaseDeg)}°`],
  ];
  const t1 = table(M, y, colW, 'Inputs', inputs);
  const t2 = table(M + colW + GAP, y, colW, 'Calculated', calc);
  const t3 = table(M + 2 * (colW + GAP), y, colW, 'Fusion 360', fusion);
  body += t1.svg + t2.svg + t3.svg;
  y += Math.max(t1.h, t2.h, t3.h) + GAP;

  // Drawings
  const [top, side, base, upper, tri, prof] = await Promise.all([
    toMarkup(<TopOverview p={p} d={d} />),
    toMarkup(<SideSection p={p} d={d} />),
    toMarkup(<PhaseDetail d={d} offset={0} color="#e0a050" fill="rgba(224,160,80,0.35)" label="Base groove 0" showLabel={false} />),
    toMarkup(
      <PhaseDetail d={d} offset={d.matingPhaseRad} color="#6fb7ff" fill="rgba(111,183,255,0.3)" label="Top groove half" showLabel={false} />
    ),
    toMarkup(<TriangleSketch p={p} d={d} />),
    toMarkup(<ToothProfileSvg params={p} derived={d} />),
  ]);

  const fullW = W - 2 * M;
  const topW = 440;
  const a = place(top, M, y, topW, 'Top view · planes & pattern');
  const b = place(side, M + topW + GAP, y, fullW - topW - GAP, 'Side section through a groove');
  body += a.svg + b.svg;
  y += Math.max(a.h, b.h) + GAP;

  const c = place(base, M, y, colW, 'Base part · groove 0°');
  const e = place(upper, M + colW + GAP, y, colW, `Top part · groove ${f3(d.matingPhaseDeg)}°`);
  const h = place(prof, M + 2 * (colW + GAP), y, colW, 'Tooth profile · locked');
  body += c.svg + e.svg + h.svg;
  y += Math.max(c.h, e.h, h.h) + GAP;

  const triW = Math.round(fullW * 0.72);
  const g = place(tri, M + (fullW - triW) / 2, y, triW, 'Triangle sketches · planes A1 / A2');
  body += g.svg;
  y += g.h + M;

  const height = Math.ceil(y);
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${height}" viewBox="0 0 ${W} ${height}">` +
    `<rect width="100%" height="100%" fill="${BG}"/>` +
    body +
    `</svg>`;
  return { svg, width: W, height };
}

/** Rasterize the sheet to a PNG blob (2× for crisp text). */
export async function buildHirthSheetPng(p: HirthParameters, d: HirthDerived, scale = 2): Promise<Blob> {
  const { svg, width, height } = await buildHirthSheetSvg(p, d);
  const img = new Image();
  img.decoding = 'async';
  const loaded = new Promise<void>((resolve, reject) => {
    img.onload = () => resolve();
    img.onerror = () => reject(new Error('Could not render the summary image.'));
  });
  img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  await loaded;
  const canvas = document.createElement('canvas');
  canvas.width = Math.round(width * scale);
  canvas.height = Math.round(height * scale);
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new Error('Canvas is not available.');
  ctx.scale(scale, scale);
  ctx.drawImage(img, 0, 0, width, height);
  return new Promise((resolve, reject) =>
    canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('PNG encoding failed.'))), 'image/png')
  );
}

export function sheetFileName(p: HirthParameters): string {
  const n = (x: number) => String(+x.toFixed(3)).replace('.', 'p');
  return `hirth-coupling_D${n(p.outerDiameter)}_Di${n(p.innerToothDiameter)}_T${n(p.bodyThickness)}_N${p.toothCount}.png`;
}
