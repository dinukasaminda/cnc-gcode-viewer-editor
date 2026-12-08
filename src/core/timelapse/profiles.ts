/**
 * Printer profiles: offline machine geometry and verified command support.
 * Stored locally (localStorage); import / export as JSON.
 */

export type Kinematics = 'bedslinger-cartesian' | 'bedslinger-corexz' | 'corexy';
export type ParkSide = 'none' | 'back-right' | 'back-left' | 'front-right' | 'front-left' | 'left' | 'right' | 'front' | 'back';

/**
 * Parking preferences. Back corners keep the head behind the print, so a
 * camera in front of the printer sees the object unobstructed.
 */
export const PARK_SIDES: { id: ParkSide; label: string }[] = [
  { id: 'back-right', label: 'Back right corner' },
  { id: 'back-left', label: 'Back left corner' },
  { id: 'back', label: 'Back edge' },
  { id: 'right', label: 'Right edge' },
  { id: 'left', label: 'Left edge' },
  { id: 'front-right', label: 'Front right corner' },
  { id: 'front-left', label: 'Front left corner' },
  { id: 'front', label: 'Front edge' },
  { id: 'none', label: 'No preference' },
];

export const parkSideLabel = (s: ParkSide) => PARK_SIDES.find((p) => p.id === s)?.label ?? s;

export interface ExcludedZone {
  name: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface PrinterProfile {
  id: string;
  rev: number;
  name: string;
  manufacturer: string;
  model: string;
  firmware: 'klipper';
  flavor: string;
  kinematics: Kinematics;
  units: 'mm';
  /** Machine coordinates; origin at front-left, +X right, +Y back, +Z up. */
  origin: string;
  /** Printable polygon (machine XY). */
  printable: [number, number][];
  /** Verified travel limits of the nozzle (machine coordinates). */
  travel: { xMin: number; xMax: number; yMin: number; yMax: number; zMin: number; zMax: number };
  /** Head housing extents around the nozzle (mm, positive numbers). */
  head: { left: number; right: number; front: number; back: number };
  /** May the nozzle park outside the printable polygon (but inside travel)? */
  parkOutsidePrintable: boolean;
  excluded: ExcludedZone[];
  /** Max allowed parking speeds (mm/s). */
  maxTravelSpeed: number;
  maxZSpeed: number;
  edgeMargin: number;
  preferredSide: ParkSide;
  commands: { saveRestoreState: boolean; m400: boolean; g4: boolean; m118: boolean };
  source: string;
  /** Values confirmed against the real machine (Fluidd / Moonraker / printer.cfg). */
  verified: boolean;
  notes: string;
}

export const ENDER3_V3_PLUS: PrinterProfile = {
  id: 'ender-v3-plus',
  rev: 1,
  name: 'Creality Ender-3 V3 Plus (nominal)',
  manufacturer: 'Creality',
  model: 'Ender-3 V3 Plus',
  firmware: 'klipper',
  flavor: 'klipper',
  kinematics: 'bedslinger-corexz',
  units: 'mm',
  origin: 'front-left, +X right, +Y back (bed), +Z up',
  printable: [
    [0, 0],
    [300, 0],
    [300, 300],
    [0, 300],
  ],
  travel: { xMin: 0, xMax: 300, yMin: 0, yMax: 300, zMin: 0, zMax: 330 },
  head: { left: 35, right: 35, front: 45, back: 25 },
  parkOutsidePrintable: false,
  excluded: [],
  maxTravelSpeed: 300,
  maxZSpeed: 20,
  edgeMargin: 5,
  preferredSide: 'back-right',
  commands: { saveRestoreState: true, m400: true, g4: true, m118: false },
  source: 'Nominal 300 × 300 × 330 mm printable size. Not verified physical travel limits.',
  verified: false,
  notes: 'Enter position_min / position_max from printer.cfg (Fluidd → Machine → printer.cfg) and mark verified.',
};

export const BUILTIN_PROFILES: PrinterProfile[] = [ENDER3_V3_PLUS];

const KEY = 'dhorix.timelapse.profiles.v1';
const SELECTED_KEY = 'dhorix.timelapse.profile.selected';

const isNum = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);

/** Validate / normalize a profile from JSON. Throws with a readable message. */
export function normalizeProfile(raw: unknown): PrinterProfile {
  if (!raw || typeof raw !== 'object') throw new Error('Profile must be a JSON object.');
  const r = raw as Partial<PrinterProfile>;
  const d = ENDER3_V3_PLUS;
  if (typeof r.id !== 'string' || !/^[A-Za-z0-9_.-]{1,64}$/.test(r.id)) throw new Error('Profile "id" must be 1–64 characters of A–Z a–z 0–9 _ . -');
  const t = r.travel ?? d.travel;
  for (const k of ['xMin', 'xMax', 'yMin', 'yMax', 'zMin', 'zMax'] as const) {
    if (!isNum(t[k])) throw new Error(`travel.${k} must be a number.`);
  }
  if (t.xMax <= t.xMin || t.yMax <= t.yMin || t.zMax <= t.zMin) throw new Error('Travel maxima must be greater than minima.');
  const printable = Array.isArray(r.printable) ? r.printable.filter((p) => Array.isArray(p) && p.length === 2 && isNum(p[0]) && isNum(p[1])) : d.printable;
  if (printable.length < 3) throw new Error('Printable polygon needs at least 3 points.');
  const head = r.head ?? d.head;
  const cmd = r.commands ?? d.commands;
  return {
    id: r.id,
    rev: isNum(r.rev) && r.rev >= 0 ? Math.floor(r.rev) : 0,
    name: typeof r.name === 'string' && r.name.trim() ? r.name.slice(0, 120) : r.id,
    manufacturer: typeof r.manufacturer === 'string' ? r.manufacturer.slice(0, 80) : '',
    model: typeof r.model === 'string' ? r.model.slice(0, 80) : '',
    firmware: 'klipper',
    flavor: typeof r.flavor === 'string' ? r.flavor.slice(0, 40) : 'klipper',
    kinematics: (['bedslinger-cartesian', 'bedslinger-corexz', 'corexy'] as const).includes(r.kinematics as Kinematics) ? (r.kinematics as Kinematics) : 'bedslinger-cartesian',
    units: 'mm',
    origin: typeof r.origin === 'string' ? r.origin.slice(0, 120) : d.origin,
    printable: printable.map((p) => [p[0], p[1]] as [number, number]),
    travel: { xMin: t.xMin, xMax: t.xMax, yMin: t.yMin, yMax: t.yMax, zMin: t.zMin, zMax: t.zMax },
    head: {
      left: isNum(head.left) ? Math.max(0, head.left) : d.head.left,
      right: isNum(head.right) ? Math.max(0, head.right) : d.head.right,
      front: isNum(head.front) ? Math.max(0, head.front) : d.head.front,
      back: isNum(head.back) ? Math.max(0, head.back) : d.head.back,
    },
    parkOutsidePrintable: r.parkOutsidePrintable === true,
    excluded: Array.isArray(r.excluded)
      ? r.excluded
          .filter((z) => z && isNum(z.x) && isNum(z.y) && isNum(z.w) && isNum(z.h) && z.w > 0 && z.h > 0)
          .map((z) => ({ name: typeof z.name === 'string' ? z.name.slice(0, 60) : 'zone', x: z.x, y: z.y, w: z.w, h: z.h }))
      : [],
    maxTravelSpeed: isNum(r.maxTravelSpeed) && r.maxTravelSpeed > 0 ? r.maxTravelSpeed : d.maxTravelSpeed,
    maxZSpeed: isNum(r.maxZSpeed) && r.maxZSpeed > 0 ? r.maxZSpeed : d.maxZSpeed,
    edgeMargin: isNum(r.edgeMargin) && r.edgeMargin >= 0 ? r.edgeMargin : d.edgeMargin,
    preferredSide: PARK_SIDES.some((s) => s.id === r.preferredSide) ? (r.preferredSide as ParkSide) : 'back-right',
    commands: {
      saveRestoreState: cmd.saveRestoreState !== false,
      m400: cmd.m400 !== false,
      g4: cmd.g4 !== false,
      m118: cmd.m118 === true,
    },
    source: typeof r.source === 'string' ? r.source.slice(0, 400) : '',
    verified: r.verified === true,
    notes: typeof r.notes === 'string' ? r.notes.slice(0, 1000) : '',
  };
}

export function loadProfiles(): PrinterProfile[] {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return BUILTIN_PROFILES.map((p) => structuredClone(p));
    const arr = JSON.parse(raw) as unknown[];
    const out: PrinterProfile[] = [];
    for (const r of arr) {
      try {
        const p = normalizeProfile(r);
        // Earlier builds defaulted the built-in profile to the right edge.
        if (p.id === ENDER3_V3_PLUS.id && p.preferredSide === 'right' && !p.verified) p.preferredSide = ENDER3_V3_PLUS.preferredSide;
        out.push(p);
      } catch {
        /* skip broken */
      }
    }
    return out.length ? out : BUILTIN_PROFILES.map((p) => structuredClone(p));
  } catch {
    return BUILTIN_PROFILES.map((p) => structuredClone(p));
  }
}

export function saveProfiles(list: PrinterProfile[]) {
  try {
    localStorage.setItem(KEY, JSON.stringify(list));
  } catch {
    /* storage unavailable */
  }
}

export function loadSelectedProfileId(): string | null {
  try {
    return localStorage.getItem(SELECTED_KEY);
  } catch {
    return null;
  }
}

export function saveSelectedProfileId(id: string) {
  try {
    localStorage.setItem(SELECTED_KEY, id);
  } catch {
    /* ignore */
  }
}

export function uniqueProfileId(base: string, list: PrinterProfile[]): string {
  const stem = base.replace(/[^A-Za-z0-9_.-]+/g, '-').slice(0, 56) || 'printer';
  let id = stem;
  let k = 2;
  while (list.some((p) => p.id === id)) id = `${stem}-${k++}`;
  return id;
}

/** Point-in-polygon (even-odd). */
export function pointInPolygon(x: number, y: number, poly: [number, number][]): boolean {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i];
    const [xj, yj] = poly[j];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}

/** Distance from a point to a polygon's boundary. */
export function distToPolygonEdge(x: number, y: number, poly: [number, number][]): number {
  let best = Infinity;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    best = Math.min(best, distPointSeg(x, y, poly[j][0], poly[j][1], poly[i][0], poly[i][1]));
  }
  return best;
}

export function distPointSeg(px: number, py: number, ax: number, ay: number, bx: number, by: number): number {
  const dx = bx - ax;
  const dy = by - ay;
  const l2 = dx * dx + dy * dy;
  let t = l2 > 0 ? ((px - ax) * dx + (py - ay) * dy) / l2 : 0;
  t = Math.max(0, Math.min(1, t));
  return Math.hypot(px - (ax + t * dx), py - (ay + t * dy));
}

/** Compare file metadata with the profile; returns warning messages. */
export function profileMismatches(
  p: PrinterProfile,
  meta: { printerModel?: string; printableArea?: [number, number][]; printableHeight?: number; flavor?: string }
): string[] {
  const out: string[] = [];
  if (meta.printerModel && p.model && !meta.printerModel.toLowerCase().includes(p.model.toLowerCase())) {
    out.push(`File was sliced for "${meta.printerModel}", profile is "${p.model}".`);
  }
  if (meta.printableArea) {
    const xs = meta.printableArea.map((q) => q[0]);
    const ys = meta.printableArea.map((q) => q[1]);
    const pxs = p.printable.map((q) => q[0]);
    const pys = p.printable.map((q) => q[1]);
    const d = Math.max(
      Math.abs(Math.min(...xs) - Math.min(...pxs)),
      Math.abs(Math.max(...xs) - Math.max(...pxs)),
      Math.abs(Math.min(...ys) - Math.min(...pys)),
      Math.abs(Math.max(...ys) - Math.max(...pys))
    );
    if (d > 0.5) out.push(`Slicer printable_area (${meta.printableArea.map((q) => q.join('×')).join(', ')}) differs from the profile polygon.`);
  }
  if (meta.printableHeight !== undefined && Math.abs(meta.printableHeight - (p.travel.zMax - p.travel.zMin)) > 1) {
    out.push(`Slicer printable_height ${meta.printableHeight} mm differs from the profile Z travel ${p.travel.zMax - p.travel.zMin} mm.`);
  }
  if (meta.flavor && !/klipper/i.test(meta.flavor)) out.push(`G-code flavor is "${meta.flavor}", profile firmware is Klipper.`);
  return out;
}
