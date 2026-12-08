/**
 * Dhorix Print Optimizer bridge — calls the Rust optimizer engine through
 * Tauri commands (desktop app only). Every metric is a geometric proxy, not a
 * slicer result.
 */
import * as THREE from 'three';
import { isDesktop } from './platform';

export type InputUnit = 'mm' | 'cm' | 'm' | 'in';

export interface Bounds {
  min: [number, number, number];
  max: [number, number, number];
}

export interface MeshReport {
  vertex_count: number;
  triangle_count: number;
  objects: { name: string; first_triangle: number; triangle_count: number }[];
  bounds_mm: Bounds;
  dimensions_mm: [number, number, number];
  surface_area_mm2: number;
  volume_mm3: number | null;
  boundary_edges: number;
  non_manifold_edges: number;
  inconsistent_winding_edges: number;
  degenerate_triangles: number;
  duplicate_triangles: number;
  components: { triangle_count: number; closed_and_consistently_oriented: boolean; inward_winding: boolean }[];
  warnings: string[];
}

export interface ModelSummary {
  name: string;
  path: string;
  format: 'stl' | 'obj' | '3mf';
  units: string;
  sha256: string;
  byteLength: number;
  orientationDeg: [number, number, number];
  report: MeshReport;
}

export interface ProxyMetrics {
  overhang_area_proxy_mm2: number;
  build_height_mm: number;
  bed_contact_area_mm2: number;
}

export interface Candidate {
  id: string;
  baseline: boolean;
  placement: { rotation: { matrix: number[][] }; translation_mm: [number, number, number] };
  dimensions_mm: [number, number, number] | null;
  proxy_metrics: ProxyMetrics | null;
  status: 'screened' | 'rejected';
  rejection_reasons: string[];
  on_proxy_pareto_front: boolean;
}

export interface ScreeningReport {
  run_id: string;
  algorithm_version: string;
  outcome: 'no_fitting_orientation' | 'no_proxy_improvement' | 'proxy_tradeoffs_found' | 'fitting_orientations_found';
  candidates: Candidate[];
  pareto_candidate_ids: string[];
  warnings: string[];
  options: { build_envelope_mm: [number, number, number]; max_candidates: number; seed: number; overhang_angle_from_vertical_deg: number };
}

export interface Suggestion {
  orientation: { rotation_deg: [number, number, number] };
  down: [number, number, number];
  origin: 'current' | 'flat_face' | 'sweep';
  metrics: ProxyMetrics;
  footprint_mm: [number, number];
  fits_envelope: boolean;
  pareto: boolean;
}

export interface SuggestReport {
  current: Suggestion;
  suggestions: Suggestion[];
  poses_evaluated: number;
  warnings: string[];
}

export interface OverhangResult {
  overhang: {
    bed_z_mm: number;
    overhang_angle_from_vertical_deg: number;
    overhang_area_mm2: number;
    bed_contact_area_mm2: number;
    surface_area_mm2: number;
    overhang_faces: number;
  };
  bridges: { max_span_mm: number; bridge_area_mm2: number; spans_mm: number[] };
  supportLanding: {
    sample_spacing_mm: number;
    samples: number;
    over_bed_area_mm2: number;
    over_part_area_mm2: number;
    tallest_column_mm: number;
    landing_faces: number;
  };
  faceCodes: number[];
  severity: number[];
}

export interface SymmetryResult {
  report: {
    plane: { axis: 'X' | 'Y' | 'Z'; offset_mm: number };
    sample_count: number;
    max_deviation_mm: number;
    mean_deviation_mm: number;
    rms_deviation_mm: number;
    p95_face_deviation_mm: number;
    worst_face: number;
  };
  areaWithinTolerance: number;
  faceDeviationMm: number[];
}

export type OrientOp =
  | { kind: 'set'; rotationDeg: [number, number, number] }
  | { kind: 'turn'; axis: 0 | 1 | 2; degrees: number }
  | { kind: 'reset' }
  | { kind: 'square' }
  | { kind: 'layFlatAt'; point: [number, number, number] };

/** Native optimizer window targets (the egui app's stages + robot lab). */
export type NativeTarget =
  | 'model'
  | 'optimize'
  | 'inspect'
  | 'structure'
  | 'topology'
  | 'printer'
  | 'export'
  | 'section'
  | 'robotLab';

/** What each native window target offers (shown before launching it). */
export const NATIVE_TARGETS: Record<NativeTarget, { title: string; what: string }> = {
  model: { title: 'Model stage', what: 'Import, orientation and + add / − cut bodies.' },
  optimize: { title: 'Optimization stage', what: 'Optimization stack, history timeline and overhang map.' },
  inspect: { title: 'Inspection stage', what: 'Symmetry heatmap, turntable and showroom renders.' },
  structure: {
    title: 'Structural analysis',
    what: 'Face selection and brush, saved face sets, region permissions, and load cases (fixed supports, mass, force, pressure).',
  },
  topology: {
    title: 'Topology optimization',
    what: 'Voxel SIMP topology optimization with keep regions and weighted load cases (unverified estimates).',
  },
  printer: {
    title: 'Printer parameters',
    what: 'Manual parameter lists and trials for Bambu Studio and Creality Print, printer constraint profiles and recorded slicer estimates.',
  },
  export: { title: 'Export stage', what: 'Candidate OBJ/report, .dpo project Save As and parameter text/JSON.' },
  section: { title: 'Section analysis', what: 'Live clipping plane, filled caps, section area, perimeter and centroid.' },
  robotLab: {
    title: 'Robot lab',
    what: 'Rigid-link robots: poses, crawl/trot gaits and their optimizer, keyframe motions, servo sizing and joint PID.',
  },
};

export interface NativeStatus {
  available: boolean;
  path: string | null;
  installHint: string;
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isDesktop()) throw new Error('The Print Optimizer engine runs in the Dhorix Prints desktop app.');
  const { invoke } = await import('@tauri-apps/api/core');
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e));
  }
}

export const optimizer = {
  open: (path: string, units?: InputUnit) => call<ModelSummary>('optimizer_open', { path, units: units ?? null }),
  current: () => call<ModelSummary | null>('optimizer_current'),
  close: () => call<void>('optimizer_close'),
  orient: (op: OrientOp) => call<ModelSummary>('optimizer_orient', { op }),
  screen: (options: { bedMm: [number, number, number]; maxCandidates: number; seed: number; overhangAngleDeg: number }) =>
    call<ScreeningReport>('optimizer_screen', { options }),
  applyCandidate: (id: string) => call<ModelSummary>('optimizer_apply_candidate', { id }),
  suggest: (options: { bedMm: [number, number, number]; overhangAngleDeg: number }) =>
    call<SuggestReport>('optimizer_suggest', { options }),
  overhang: (options: { overhangAngleDeg: number; maxBridgeMm: number }) =>
    call<OverhangResult>('optimizer_overhang', { options }),
  symmetry: (options: { axis: 'x' | 'y' | 'z'; plane: 'bounds' | 'centroid' | 'custom'; offsetMm?: number; toleranceMm: number }) =>
    call<SymmetryResult>('optimizer_symmetry', { options }),
  export: (path: string, format: 'obj' | '3mf' | 'source', geometry: 'posed' | 'source') =>
    call<{ path: string; sha256: string; byteLength: number }>('optimizer_export', { path, format, geometry }),
  nativeStatus: () => call<NativeStatus>('optimizer_native_status'),
  openNative: (target: NativeTarget) => call<string>('optimizer_open_native', { target }),
};

/** Posed render mesh as flat-shaded, non-indexed geometry (one vertex trio per face). */
export async function fetchMeshGeometry(): Promise<THREE.BufferGeometry> {
  const buf = await call<ArrayBuffer>('optimizer_mesh');
  const view = new DataView(buf);
  const vertexCount = view.getUint32(0, true);
  const triangleCount = view.getUint32(4, true);
  const positions = new Float32Array(buf, 8, vertexCount * 3);
  const indices = new Uint32Array(buf.slice(8 + vertexCount * 12, 8 + vertexCount * 12 + triangleCount * 12));
  const flat = new Float32Array(triangleCount * 9);
  for (let t = 0; t < triangleCount * 3; t++) {
    const v = indices[t] * 3;
    flat[t * 3] = positions[v];
    flat[t * 3 + 1] = positions[v + 1];
    flat[t * 3 + 2] = positions[v + 2];
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.BufferAttribute(flat, 3));
  geometry.computeVertexNormals();
  geometry.computeBoundingBox();
  return geometry;
}

export type Rgb = [number, number, number];

/** Same geometry with one colour per face (shares the position/normal buffers). */
export function withFaceColors(base: THREE.BufferGeometry, colorOf: (face: number) => Rgb): THREE.BufferGeometry {
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', base.getAttribute('position'));
  g.setAttribute('normal', base.getAttribute('normal'));
  const faces = base.getAttribute('position').count / 3;
  const colors = new Float32Array(faces * 9);
  for (let f = 0; f < faces; f++) {
    const [r, gr, b] = colorOf(f);
    for (let k = 0; k < 3; k++) {
      colors[f * 9 + k * 3] = r;
      colors[f * 9 + k * 3 + 1] = gr;
      colors[f * 9 + k * 3 + 2] = b;
    }
  }
  g.setAttribute('color', new THREE.BufferAttribute(colors, 3));
  g.boundingBox = base.boundingBox;
  return g;
}

const hex = (h: number): Rgb => [((h >> 16) & 255) / 255, ((h >> 8) & 255) / 255, (h & 255) / 255];
const mix = (a: Rgb, b: Rgb, t: number): Rgb => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];

export const OVERHANG_COLORS = {
  selfSupporting: 0x8b9bb0,
  bedContact: 0x3d9cf0,
  overhangLow: 0xf0b429,
  overhangHigh: 0xf07178,
  bridge: 0xc792ea,
  landing: 0x4fd1c5,
};

export function overhangColor(code: number, severity: number): Rgb {
  switch (code) {
    case 1:
      return hex(OVERHANG_COLORS.bedContact);
    case 2:
      return mix(hex(OVERHANG_COLORS.overhangLow), hex(OVERHANG_COLORS.overhangHigh), Math.min(1, Math.max(0, severity)));
    case 3:
      return hex(OVERHANG_COLORS.bridge);
    case 4:
      return hex(OVERHANG_COLORS.landing);
    default:
      return hex(OVERHANG_COLORS.selfSupporting);
  }
}

/** Green → yellow at the tolerance → red at 3× tolerance (desktop heatmap rule). */
export function symmetryColor(deviationMm: number, toleranceMm: number): Rgb {
  const green = hex(0x7fd962);
  const yellow = hex(0xf0b429);
  const red = hex(0xf07178);
  if (deviationMm <= toleranceMm) return mix(green, yellow, toleranceMm > 0 ? deviationMm / toleranceMm : 0);
  return mix(yellow, red, Math.min(1, (deviationMm - toleranceMm) / Math.max(2 * toleranceMm, 1e-9)));
}

/** Native "Open" dialog for STL / OBJ / 3MF. Resolves the chosen path or null. */
export async function pickModelPath(): Promise<string | null> {
  const { open } = await import('@tauri-apps/plugin-dialog');
  const picked = await open({
    multiple: false,
    directory: false,
    title: 'Open a model for the Print Optimizer',
    filters: [{ name: '3D models', extensions: ['stl', 'obj', '3mf'] }],
  });
  return typeof picked === 'string' ? picked : null;
}

/** Native "Save as" path. Resolves null when cancelled. */
export async function pickSavePath(defaultName: string, ext: string): Promise<string | null> {
  const { save } = await import('@tauri-apps/plugin-dialog');
  const path = await save({ defaultPath: defaultName, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
  return path ?? null;
}

export function extensionOf(path: string): string {
  const m = /\.([a-z0-9]+)$/i.exec(path);
  return m ? m[1].toLowerCase() : '';
}

export function baseName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

export function stemOf(path: string): string {
  return baseName(path).replace(/\.[^.]+$/, '');
}
