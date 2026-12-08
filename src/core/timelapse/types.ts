/**
 * G-code timelapse planner — shared types.
 * Pure data, no DOM: used by the worker, the UI and the Node tests.
 */

/** Segment kinds stored in ToolpathArrays.kind. */
export const KIND_DEPOSIT = 0;
export const KIND_TRAVEL = 1;
export const KIND_ZMOVE = 2;
export const KIND_WIPE = 3;
/** Moves inside an existing DHORIX_TL block (only seen when reparsing output). */
export const KIND_INJECTED = 4;
export const KIND_COUNT = 5;

export type Severity = 'error' | 'warning' | 'info';

export interface Issue {
  severity: Severity;
  code: string;
  message: string;
  /** 1-based source line, when the issue points at one. */
  line?: number;
}

/** Interpreter state at one point of the file (Klipper semantics). */
export interface MotionState {
  /** Active G-code coordinates (what G1 X/Y/Z/E would address). */
  x: number;
  y: number;
  z: number;
  e: number;
  /** Machine (toolhead) coordinates in mm. */
  mx: number;
  my: number;
  mz: number;
  /** Physical E position (cumulative filament, mm). */
  me: number;
  absCoord: boolean;
  absExtrude: boolean;
  /** Last F word, mm/min. */
  feed: number;
  speedFactor: number;
  extrudeFactor: number;
  /** Filament currently retracted (mm) since the last deposit. */
  retractDepth: number;
  fwRetracted: boolean;
  homed: boolean;
  positionKnown: boolean;
  modesKnown: boolean;
  objectOpen: boolean;
}

export interface Boundary {
  /** 0-based line index: the capture block is inserted BEFORE this line. */
  line: number;
  byteOffset: number;
  state: MotionState;
  ok: boolean;
  reasons: string[];
  /** Slicer elapsed-time estimate at the boundary (s), if the file has one. */
  elapsed: number | null;
  /** Own feed-based estimate at the boundary (s). */
  estimate: number;
  final: boolean;
}

export interface LayerInfo {
  /** 1-based completed print layer. */
  number: number;
  /** Nominal layer Z (mm). */
  z: number;
  height: number;
  markerLine: number;
  segStart: number;
  segEnd: number;
  retStart: number;
  retEnd: number;
  firstDepositLine: number;
  lastDepositLine: number;
  depositCount: number;
  /** Max deposited Z up to and including this layer. */
  maxZ: number;
  nonPlanar: boolean;
  boundary: Boundary | null;
  /** Why no boundary was found (when boundary is null). */
  failReason?: string;
}

export interface GcodeMetadata {
  generator?: string;
  printerModel?: string;
  printerSettings?: string;
  printableArea?: [number, number][];
  printableHeight?: number;
  layerCount?: number;
  layerHeight?: number;
  firstLayerHeight?: number;
  nozzleDiameter?: number;
  lineWidth?: number;
  printSequence?: string;
  timelapseType?: string;
  timeLapseGcode?: string;
  flavor?: string;
  spiralMode?: boolean;
  primeTower?: boolean;
  estimatedTime?: string;
  estimatedSeconds?: number;
  filamentMm?: number;
  filamentG?: number;
  filamentType?: string;
  relativeE?: boolean;
  firmwareRetraction?: boolean;
  objectsBounding?: number[];
}

/** Flat toolpath, one entry per (linearized) move segment, in file order. */
export interface ToolpathArrays {
  count: number;
  /** x0,y0,z0,x1,y1,z1 per segment (machine mm). */
  pos: Float32Array;
  kind: Uint8Array;
  feature: Uint8Array;
  /** 0-based source line. */
  line: Uint32Array;
  /** mm/min */
  feed: Float32Array;
  /** Extrusion width (mm) for deposits. */
  width: Float32Array;
}

/** Retraction (type 0) and prime / unretract (type 1) events without XY motion. */
export interface RetractArrays {
  count: number;
  pos: Float32Array;
  type: Uint8Array;
  line: Uint32Array;
}

export interface EndOffsetRef {
  line: number;
  offset: number;
  valid: boolean;
}

export interface ParseResult {
  meta: GcodeMetadata;
  layers: LayerInfo[];
  toolpath: ToolpathArrays;
  retracts: RetractArrays;
  featureNames: string[];
  lineCount: number;
  /** Byte offset of each line start, plus a final sentinel = file size. */
  lineStarts: Uint32Array;
  lineEnding: 'LF' | 'CRLF';
  issues: Issue[];
  /** False when automatic editing / export must be disabled. */
  editable: boolean;
  hasDhorix: boolean;
  /** Line index before which the DHORIX_TL_HEADER is inserted. */
  headerLine: number;
  /** First executable command line (0-based), -1 when none. */
  firstExecLine: number;
  bbox: { min: [number, number, number]; max: [number, number, number] } | null;
  endOffsets: EndOffsetRef[];
  stats: {
    commands: number;
    arcs: number;
    invalidArcs: number;
    unknown: Record<string, number>;
    startupDeposits: number;
    parseMs: number;
  };
  /** Own feed-based total time estimate (s, approximate). */
  estimateSeconds: number;
}
