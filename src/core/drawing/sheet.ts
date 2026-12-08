/**
 * Minimal 2D drawing-sheet model for engineering drawings. A sheet is a list
 * of primitives in paper millimetres (origin top-left, y down) that renders
 * to SVG (screen / PNG) and to a vector PDF with no extra dependencies.
 */

export type Pt = [number, number];

export interface Stroke {
  color?: string;
  width?: number;
  dash?: number[];
}

export type Prim =
  | ({ kind: 'line'; a: Pt; b: Pt } & Stroke)
  | ({ kind: 'poly'; pts: Pt[]; closed?: boolean; fill?: string } & Stroke)
  | ({ kind: 'circle'; c: Pt; r: number; fill?: string } & Stroke)
  | {
      kind: 'text';
      at: Pt;
      text: string;
      size: number;
      anchor?: 'start' | 'middle' | 'end';
      /** Degrees, counter-clockwise on paper. */
      rotate?: number;
      bold?: boolean;
      color?: string;
    };

export interface Sheet {
  title: string;
  widthMm: number;
  heightMm: number;
  prims: Prim[];
}

export const PAPER: Record<'A3' | 'A4', [number, number]> = { A3: [420, 297], A4: [297, 210] };

const INK = '#111111';

// ---------- SVG ----------

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const n = (v: number) => (Math.round(v * 1000) / 1000).toString();

function strokeAttrs(p: Stroke): string {
  const dash = p.dash?.length ? ` stroke-dasharray="${p.dash.map(n).join(' ')}"` : '';
  return `stroke="${p.color ?? INK}" stroke-width="${n(p.width ?? 0.35)}"${dash} stroke-linecap="round" stroke-linejoin="round"`;
}

export function sheetToSvg(sheet: Sheet, pxPerMm?: number): string {
  const size = pxPerMm
    ? `width="${n(sheet.widthMm * pxPerMm)}" height="${n(sheet.heightMm * pxPerMm)}"`
    : `width="${sheet.widthMm}mm" height="${sheet.heightMm}mm"`;
  const out: string[] = [
    `<svg xmlns="http://www.w3.org/2000/svg" ${size} viewBox="0 0 ${sheet.widthMm} ${sheet.heightMm}" font-family="Helvetica, Arial, sans-serif">`,
    `<rect x="0" y="0" width="${sheet.widthMm}" height="${sheet.heightMm}" fill="#ffffff"/>`,
  ];
  for (const p of sheet.prims) {
    switch (p.kind) {
      case 'line':
        out.push(`<line x1="${n(p.a[0])}" y1="${n(p.a[1])}" x2="${n(p.b[0])}" y2="${n(p.b[1])}" ${strokeAttrs(p)}/>`);
        break;
      case 'poly': {
        const tag = p.closed ? 'polygon' : 'polyline';
        out.push(`<${tag} points="${p.pts.map((q) => `${n(q[0])},${n(q[1])}`).join(' ')}" fill="${p.fill ?? 'none'}" ${strokeAttrs(p)}/>`);
        break;
      }
      case 'circle':
        out.push(`<circle cx="${n(p.c[0])}" cy="${n(p.c[1])}" r="${n(p.r)}" fill="${p.fill ?? 'none'}" ${strokeAttrs(p)}/>`);
        break;
      case 'text': {
        const rot = p.rotate ? ` transform="rotate(${n(-p.rotate)} ${n(p.at[0])} ${n(p.at[1])})"` : '';
        out.push(
          `<text x="${n(p.at[0])}" y="${n(p.at[1])}" font-size="${n(p.size)}" text-anchor="${p.anchor ?? 'start'}"${p.bold ? ' font-weight="bold"' : ''} fill="${p.color ?? INK}"${rot}>${esc(p.text)}</text>`
        );
        break;
      }
    }
  }
  out.push('</svg>');
  return out.join('\n');
}

/** Rasterize a sheet (browser only). Resolves a PNG blob. */
export async function sheetToPng(sheet: Sheet, dpi = 200): Promise<Blob> {
  const px = dpi / 25.4;
  const svg = sheetToSvg(sheet, px);
  const url = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
  try {
    const img = new Image();
    await new Promise<void>((resolve, reject) => {
      img.onload = () => resolve();
      img.onerror = () => reject(new Error('Could not render the drawing'));
      img.src = url;
    });
    const canvas = document.createElement('canvas');
    canvas.width = Math.round(sheet.widthMm * px);
    canvas.height = Math.round(sheet.heightMm * px);
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('Canvas unavailable');
    ctx.fillStyle = '#fff';
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
    return await new Promise<Blob>((resolve, reject) =>
      canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('PNG encoding failed'))), 'image/png')
    );
  } finally {
    URL.revokeObjectURL(url);
  }
}

// ---------- Text metrics (Helvetica AFM widths, 1/1000 em) ----------

const HELV = [
  278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556,
  556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
  667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556,
  556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/** Approximate text width in mm for Helvetica at `size` mm. */
export function textWidth(text: string, size: number, bold = false): number {
  let w = 0;
  for (const ch of pdfText(text)) {
    const c = ch.charCodeAt(0);
    w += c >= 32 && c <= 126 ? HELV[c - 32] : 556;
  }
  return (w / 1000) * size * (bold ? 1.06 : 1);
}

// ---------- PDF ----------

/** PDF base-14 fonts cover WinAnsi only; spell out the rest. */
const PDF_SUBST: Record<string, string> = {
  θ: 'th',
  φ: 'phi',
  γ: 'g',
  μ: 'mu',
  τ: 'tau',
  α: 'alpha',
  σ: 'sigma',
  Δ: 'D',
  ω: 'w',
  η: 'eta',
  π: 'pi',
  ᵀ: 'T',
  '\u0307': "'", // combining dot (time derivative) → prime
  '≠': '!=',
  '√': 'sqrt',
  '◄': '<',
  '≤': '<=',
  '≥': '>=',
  '→': '->',
  '←': '<-',
  '≈': '~',
  '✓': 'OK',
  '✗': 'X',
  '⌀': 'Ø',
  '−': '-',
  '‑': '-',
  '…': '...',
  '’': "'",
  '“': '"',
  '”': '"',
};
const WINANSI: Record<string, number> = { '—': 0x97, '–': 0x96, '•': 0x95, '‰': 0x89, '€': 0x80 };

function pdfText(s: string): string {
  let out = '';
  for (const ch of s) out += PDF_SUBST[ch] ?? ch;
  return out;
}

function pdfString(s: string): string {
  let out = '(';
  for (const ch of pdfText(s)) {
    let code = WINANSI[ch] ?? ch.charCodeAt(0);
    if (code > 255) code = 63; // '?'
    if (ch === '(' || ch === ')' || ch === '\\') out += '\\' + ch;
    else if (code < 32 || code > 126) out += '\\' + code.toString(8).padStart(3, '0');
    else out += ch;
  }
  return out + ')';
}

function rgb(color = INK): string {
  const m = /^#?([0-9a-f]{6})$/i.exec(color);
  const v = m ? parseInt(m[1], 16) : 0x111111;
  return [(v >> 16) & 255, (v >> 8) & 255, v & 255].map((c) => (c / 255).toFixed(3)).join(' ');
}

function pageContent(sheet: Sheet): string {
  const k = 72 / 25.4;
  const H = sheet.heightMm * k;
  const ops: string[] = [`${k.toFixed(6)} 0 0 ${(-k).toFixed(6)} 0 ${H.toFixed(3)} cm`, '1 J 1 j'];
  const f = (v: number) => (Math.round(v * 1000) / 1000).toString();
  // Opaque white paper so rasterizers that honour alpha don't show black.
  ops.push(`1 1 1 rg 0 0 ${f(sheet.widthMm)} ${f(sheet.heightMm)} re f`);
  const stroke = (p: Stroke) => {
    ops.push(`${rgb(p.color)} RG ${f(p.width ?? 0.35)} w [${(p.dash ?? []).map(f).join(' ')}] 0 d`);
  };
  for (const p of sheet.prims) {
    switch (p.kind) {
      case 'line':
        stroke(p);
        ops.push(`${f(p.a[0])} ${f(p.a[1])} m ${f(p.b[0])} ${f(p.b[1])} l S`);
        break;
      case 'poly': {
        if (p.pts.length < 2) break;
        stroke(p);
        const path = p.pts.map((q, i) => `${f(q[0])} ${f(q[1])} ${i ? 'l' : 'm'}`).join(' ');
        if (p.fill && p.fill !== 'none') ops.push(`${rgb(p.fill)} rg ${path} h B`);
        else ops.push(`${path}${p.closed ? ' h' : ''} S`);
        break;
      }
      case 'circle': {
        stroke(p);
        const c = 0.5523 * p.r;
        const [x, y] = p.c;
        const r = p.r;
        const path = `${f(x + r)} ${f(y)} m ${f(x + r)} ${f(y + c)} ${f(x + c)} ${f(y + r)} ${f(x)} ${f(y + r)} c ${f(x - c)} ${f(y + r)} ${f(x - r)} ${f(y + c)} ${f(x - r)} ${f(y)} c ${f(x - r)} ${f(y - c)} ${f(x - c)} ${f(y - r)} ${f(x)} ${f(y - r)} c ${f(x + c)} ${f(y - r)} ${f(x + r)} ${f(y - c)} ${f(x + r)} ${f(y)} c`;
        if (p.fill && p.fill !== 'none') ops.push(`${rgb(p.fill)} rg ${path} B`);
        else ops.push(`${path} S`);
        break;
      }
      case 'text': {
        const w = textWidth(p.text, p.size, p.bold);
        const shift = p.anchor === 'middle' ? -w / 2 : p.anchor === 'end' ? -w : 0;
        const t = ((p.rotate ?? 0) * Math.PI) / 180;
        const [cs, sn] = [Math.cos(t), Math.sin(t)];
        // Text x-axis along (cos, −sin) and up along (−sin, −cos) in the y-down page frame.
        const x = p.at[0] + shift * cs;
        const y = p.at[1] - shift * sn;
        ops.push(
          `BT ${rgb(p.color)} rg /${p.bold ? 'F2' : 'F1'} ${f(p.size)} Tf ${f(cs)} ${f(-sn)} ${f(-sn)} ${f(-cs)} ${f(x)} ${f(y)} Tm ${pdfString(p.text)} Tj ET`
        );
        break;
      }
    }
  }
  return ops.join('\n');
}

/** Vector PDF, one page per sheet. */
export function sheetToPdf(sheets: Sheet[], title = 'Drawing'): Uint8Array {
  const objects: string[] = [];
  const addObj = (body: string) => {
    objects.push(body);
    return objects.length;
  };
  const catalog = addObj('');
  const pages = addObj('');
  const font = addObj('<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>');
  const fontBold = addObj('<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>');
  const info = addObj(`<< /Title ${pdfString(title)} /Producer (Dhorix Prints) >>`);
  const kids: number[] = [];
  for (const sheet of sheets) {
    const content = pageContent(sheet);
    const stream = addObj(`<< /Length ${content.length} >>\nstream\n${content}\nendstream`);
    const w = (sheet.widthMm * 72) / 25.4;
    const h = (sheet.heightMm * 72) / 25.4;
    kids.push(
      addObj(
        `<< /Type /Page /Parent ${pages} 0 R /MediaBox [0 0 ${w.toFixed(2)} ${h.toFixed(2)}] /Resources << /Font << /F1 ${font} 0 R /F2 ${fontBold} 0 R >> >> /Contents ${stream} 0 R >>`
      )
    );
  }
  objects[catalog - 1] = `<< /Type /Catalog /Pages ${pages} 0 R >>`;
  objects[pages - 1] = `<< /Type /Pages /Kids [${kids.map((k) => `${k} 0 R`).join(' ')}] /Count ${kids.length} >>`;
  let pdf = '%PDF-1.4\n%âãÏÓ\n';
  const offsets: number[] = [];
  objects.forEach((body, i) => {
    offsets.push(pdf.length);
    pdf += `${i + 1} 0 obj\n${body}\nendobj\n`;
  });
  const xref = pdf.length;
  pdf += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const o of offsets) pdf += `${o.toString().padStart(10, '0')} 00000 n \n`;
  pdf += `trailer\n<< /Size ${objects.length + 1} /Root ${catalog} 0 R /Info ${info} 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  // Every character is ≤ 0xFF, so offsets above are byte offsets.
  const bytes = new Uint8Array(pdf.length);
  for (let i = 0; i < pdf.length; i++) bytes[i] = pdf.charCodeAt(i) & 0xff;
  return bytes;
}

// ---------- Drawing helpers ----------

export class SheetBuilder {
  readonly prims: Prim[] = [];

  line(a: Pt, b: Pt, s: Stroke = {}) {
    this.prims.push({ kind: 'line', a, b, ...s });
  }

  poly(pts: Pt[], s: Stroke & { closed?: boolean; fill?: string } = {}) {
    this.prims.push({ kind: 'poly', pts, ...s });
  }

  rect(x: number, y: number, w: number, h: number, s: Stroke & { fill?: string } = {}) {
    this.poly([[x, y], [x + w, y], [x + w, y + h], [x, y + h]], { closed: true, ...s });
  }

  circle(c: Pt, r: number, s: Stroke & { fill?: string } = {}) {
    this.prims.push({ kind: 'circle', c, r, ...s });
  }

  text(at: Pt, text: string, size = 3, opts: { anchor?: 'start' | 'middle' | 'end'; rotate?: number; bold?: boolean; color?: string } = {}) {
    this.prims.push({ kind: 'text', at, text, size, ...opts });
  }

  /** Arc from a0 to a1 (degrees, CCW on paper from +x). */
  arc(c: Pt, r: number, a0: number, a1: number, s: Stroke = {}) {
    const steps = Math.max(8, Math.ceil(Math.abs(a1 - a0) / 4));
    const pts: Pt[] = [];
    for (let i = 0; i <= steps; i++) {
      const a = ((a0 + ((a1 - a0) * i) / steps) * Math.PI) / 180;
      pts.push([c[0] + r * Math.cos(a), c[1] - r * Math.sin(a)]);
    }
    this.poly(pts, s);
  }

  arrowHead(tip: Pt, from: Pt, size = 2.2, color = INK) {
    const dx = tip[0] - from[0];
    const dy = tip[1] - from[1];
    const l = Math.hypot(dx, dy) || 1;
    const [ux, uy] = [dx / l, dy / l];
    const back: Pt = [tip[0] - ux * size, tip[1] - uy * size];
    const w = size * 0.32;
    this.poly([tip, [back[0] - uy * w, back[1] + ux * w], [back[0] + uy * w, back[1] - ux * w]], { closed: true, fill: color, color, width: 0.1 });
  }

  /** Centre mark for a pivot. */
  centerMark(c: Pt, r = 2.5, color = INK) {
    this.line([c[0] - r * 1.6, c[1]], [c[0] + r * 1.6, c[1]], { color, width: 0.18, dash: [2, 0.6, 0.4, 0.6] });
    this.line([c[0], c[1] - r * 1.6], [c[0], c[1] + r * 1.6], { color, width: 0.18, dash: [2, 0.6, 0.4, 0.6] });
    this.circle(c, r, { color, width: 0.35 });
  }

  /**
   * Aligned dimension between a and b, offset sideways by `off` mm (positive = left of a→b).
   * Label defaults to the paper length divided by `scale` (model mm).
   */
  dim(a: Pt, b: Pt, off: number, label: string, opts: { color?: string; size?: number } = {}) {
    const color = opts.color ?? '#1f4e8c';
    const dx = b[0] - a[0];
    const dy = b[1] - a[1];
    const l = Math.hypot(dx, dy) || 1;
    const [nx, ny] = [dy / l, -dx / l];
    const a2: Pt = [a[0] + nx * off, a[1] + ny * off];
    const b2: Pt = [b[0] + nx * off, b[1] + ny * off];
    const ext = Math.sign(off) * 1.5;
    this.line([a[0] + nx * Math.sign(off) * 1, a[1] + ny * Math.sign(off) * 1], [a2[0] + nx * ext, a2[1] + ny * ext], { color, width: 0.18 });
    this.line([b[0] + nx * Math.sign(off) * 1, b[1] + ny * Math.sign(off) * 1], [b2[0] + nx * ext, b2[1] + ny * ext], { color, width: 0.18 });
    this.line(a2, b2, { color, width: 0.18 });
    this.arrowHead(a2, b2, 2, color);
    this.arrowHead(b2, a2, 2, color);
    let ang = (Math.atan2(-dy, dx) * 180) / Math.PI;
    if (ang > 90) ang -= 180;
    if (ang <= -90) ang += 180;
    const mid: Pt = [(a2[0] + b2[0]) / 2, (a2[1] + b2[1]) / 2];
    const t = (ang * Math.PI) / 180;
    // Lift the label off the line, toward the reader's "up" for its rotation.
    const lift: Pt = [-Math.sin(t) * 0.9, -Math.cos(t) * 0.9];
    this.text([mid[0] + lift[0], mid[1] + lift[1]], label, opts.size ?? 2.6, { anchor: 'middle', rotate: ang, color });
  }

  /** Leader with a note. */
  note(from: Pt, to: Pt, text: string, color = INK) {
    this.line(from, to, { color, width: 0.18 });
    this.arrowHead(from, to, 1.8, color);
    const right = to[0] >= from[0];
    this.line(to, [to[0] + (right ? 3 : -3), to[1]], { color, width: 0.18 });
    this.text([to[0] + (right ? 4 : -4), to[1] + 1], text, 2.5, { anchor: right ? 'start' : 'end', color });
  }

  table(x: number, y: number, cols: number[], rows: string[][], opts: { header?: boolean; size?: number; rowH?: number } = {}) {
    const size = opts.size ?? 2.5;
    const rowH = opts.rowH ?? size * 1.9;
    const width = cols.reduce((a, b) => a + b, 0);
    rows.forEach((row, i) => {
      const yy = y + i * rowH;
      if (opts.header && i === 0) this.rect(x, yy, width, rowH, { fill: '#e8edf3', width: 0.18 });
      let xx = x;
      row.forEach((cell, j) => {
        this.text([xx + 1.2, yy + rowH * 0.68], cell, size, { bold: opts.header && i === 0 });
        xx += cols[j];
      });
      this.line([x, yy + rowH], [x + width, yy + rowH], { width: 0.12, color: '#8a94a3' });
    });
    this.rect(x, y, width, rows.length * rowH, { width: 0.25 });
    let xx = x;
    for (const c of cols.slice(0, -1)) {
      xx += c;
      this.line([xx, y], [xx, y + rows.length * rowH], { width: 0.12, color: '#8a94a3' });
    }
    return y + rows.length * rowH;
  }
}
