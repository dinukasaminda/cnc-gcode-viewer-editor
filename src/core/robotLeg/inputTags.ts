/**
 * Input tags: each left-panel input that shows up on the Leg assembly sheet gets
 * a number. The sheet draws that number in a balloon at the feature the input
 * sets and lists it in an INPUT KEY table; the left panel shows the same number
 * next to the field, so a value can be found on the drawing and back.
 */
import { hasPushrod, type LegAnalysis, type LegDesign, type LegRequirements } from './model.ts';

export type TagGroup = 'leg' | 'drive' | 'requirement';

export interface InputTag {
  n: number;
  /** Left-panel fields this tag stands for (design or requirement keys). */
  fields: (keyof LegDesign | keyof LegRequirements)[];
  /** Field name as in the left panel. */
  label: string;
  group: TagGroup;
  /** Drawn for this design (drive, parallelogram, mount). */
  applies: (a: LegAnalysis) => boolean;
  value: (a: LegAnalysis) => string;
}

const f = (v: number, d = 1) => (Number.isFinite(v) ? v.toFixed(d) : '—');
const sg = (v: number, d = 0) => `${v >= 0 ? '+' : ''}${v.toFixed(d)}`;
const always = () => true;
const linkage = (a: LegAnalysis) => hasPushrod(a.design);
const bell = (a: LegAnalysis) => a.design.kneeDrive === 'bellcrank';
/** Free shin lever and knee servo position (not locked by the parallelogram). */
const general = (a: LegAnalysis) => bell(a) || (a.design.kneeDrive === 'linkage' && !a.design.parallelogram);
const belt = (a: LegAnalysis) => a.design.kneeDrive === 'belt';

const DEFS: Omit<InputTag, 'n'>[] = [
  { fields: ['thighMm'], label: 'Thigh L1', group: 'leg', applies: always, value: (a) => `${f(a.design.thighMm)} mm` },
  { fields: ['shinMm'], label: 'Shin L2', group: 'leg', applies: always, value: (a) => `${f(a.design.shinMm)} mm` },
  { fields: ['footDiameterMm'], label: 'Foot ⌀', group: 'leg', applies: always, value: (a) => `${f(a.design.footDiameterMm)} mm` },
  {
    fields: ['linkSectionWMm', 'linkSectionHMm'],
    label: 'Link section W × H',
    group: 'leg',
    applies: always,
    value: (a) => `${f(a.design.linkSectionWMm)} × ${f(a.design.linkSectionHMm)} mm`,
  },
  {
    fields: ['pinDiameterMm', 'pinContactMm'],
    label: 'Pin ⌀ · bearing length',
    group: 'leg',
    applies: always,
    value: (a) => `${f(a.design.pinDiameterMm)} · ${f(a.design.pinContactMm)} mm`,
  },
  { fields: ['walkHeightMm'], label: 'Walk height', group: 'requirement', applies: always, value: (a) => `${f(a.requirements.walkHeightMm)} mm` },
  { fields: ['tallHeightMm'], label: 'Tall stand height', group: 'requirement', applies: always, value: (a) => `${f(a.requirements.tallHeightMm)} mm` },
  { fields: ['strideMm'], label: 'Stride length', group: 'requirement', applies: always, value: (a) => `${f(a.requirements.strideMm)} mm` },
  { fields: ['strideCenterMm'], label: 'Stride centre X (+fwd)', group: 'requirement', applies: always, value: (a) => `${sg(a.requirements.strideCenterMm, 1)} mm` },
  {
    fields: ['crouchHeightMm', 'crouchXMm'],
    label: 'Crouch height · foot X',
    group: 'requirement',
    applies: always,
    value: (a) => `${f(a.requirements.crouchHeightMm)} · ${sg(a.requirements.crouchXMm, 1)} mm`,
  },
  {
    fields: ['hipMinDeg', 'hipMaxDeg'],
    label: 'Hip θ2 min / max',
    group: 'requirement',
    applies: always,
    value: (a) => `${sg(a.requirements.hipMinDeg)}° / ${sg(a.requirements.hipMaxDeg)}°`,
  },
  {
    fields: ['kneeBendMinDeg', 'kneeBendMaxDeg'],
    label: 'Knee bend φ min / max',
    group: 'requirement',
    applies: always,
    value: (a) => `${f(a.requirements.kneeBendMinDeg, 0)}° / ${f(a.requirements.kneeBendMaxDeg, 0)}°`,
  },
  {
    fields: ['hipServoRangeDeg', 'kneeServoRangeDeg', 'rollServoRangeDeg'],
    label: 'Servo rotation limits hip / knee (/ roll)',
    group: 'requirement',
    applies: always,
    value: (a) => {
      const r = a.requirements;
      const h = (v: number) => `±${f(v / 2, 0)}°`;
      return `${h(r.hipServoRangeDeg)} / ${h(r.kneeServoRangeDeg)}${r.legDof === 3 ? ` / ${h(r.rollServoRangeDeg)}` : ''}`;
    },
  },
  { fields: ['crankMm'], label: 'Crank r1', group: 'drive', applies: linkage, value: (a) => `${f(a.design.crankMm)} mm` },
  { fields: ['leverMm'], label: 'Lever r2', group: 'drive', applies: general, value: (a) => `${f(a.design.leverMm)} mm` },
  { fields: ['couplerMm'], label: 'Pushrod Lc', group: 'drive', applies: (a) => a.design.kneeDrive === 'linkage' && !a.design.parallelogram, value: (a) => `${f(a.design.couplerMm)} mm` },
  { fields: ['crankIndexDeg'], label: 'Crank index γ0', group: 'drive', applies: linkage, value: (a) => `${f(a.design.crankIndexDeg, 0)}°` },
  {
    fields: ['kneeServoXMm', 'kneeServoZMm'],
    label: 'Knee servo X / Z',
    group: 'drive',
    applies: (a) => general(a) && !a.transfer,
    value: (a) => `${sg(a.design.kneeServoXMm, 1)} / ${sg(a.design.kneeServoZMm, 1)} mm`,
  },
  {
    fields: ['kneeOrbitDeg', 'kneeOrbitMm'],
    label: 'Position around hip · centre distance',
    group: 'drive',
    applies: (a) => !!a.transfer,
    value: (a) => `${f(a.design.kneeOrbitDeg, 0)}° · ${f(a.design.kneeOrbitMm)} mm`,
  },
  {
    fields: ['kneeBarCount', 'kneeBarArmMm'],
    label: 'Bars · bar lever (triangle plate: link arm)',
    group: 'drive',
    applies: (a) => a.transfer?.kind === 'bars' || a.transfer?.kind === 'plate',
    value: (a) => (a.transfer?.kind === 'plate' ? `1 link · ${f(a.design.kneeBarArmMm)} mm` : `${a.design.kneeBarCount} · ${f(a.design.kneeBarArmMm)} mm`),
  },
  {
    fields: ['kneeGearModuleMm', 'kneeGearFaceMm'],
    label: 'Gear module · face width',
    group: 'drive',
    applies: (a) => a.transfer?.kind === 'gears',
    value: (a) => `m${f(a.design.kneeGearModuleMm, 2)} · ${f(a.design.kneeGearFaceMm)} mm`,
  },
  {
    fields: ['servoPulleyTeeth', 'servoDrumRadiusMm'],
    label: 'Servo pulley (teeth) / drum radius',
    group: 'drive',
    applies: belt,
    value: (a) => (a.design.beltKind === 'cable' ? `R ${f(a.design.servoDrumRadiusMm)} mm` : `${a.design.servoPulleyTeeth} T`),
  },
  {
    fields: ['kneePulleyTeeth', 'kneeDrumRadiusMm'],
    label: 'Knee pulley (teeth) / drum radius',
    group: 'drive',
    applies: belt,
    value: (a) => (a.design.beltKind === 'cable' ? `R ${f(a.design.kneeDrumRadiusMm)} mm` : `${a.design.kneePulleyTeeth} T`),
  },
  {
    fields: ['beltPitchMm', 'beltWidthMm'],
    label: 'Belt profile · width',
    group: 'drive',
    applies: belt,
    value: (a) => (a.design.beltKind === 'cable' ? 'cable' : `${f(a.design.beltPitchMm, 0)} mm pitch · ${f(a.design.beltWidthMm, 0)} mm`),
  },
  { fields: ['hipServoBodyDeg'], label: 'Hip servo body dir', group: 'leg', applies: always, value: (a) => `${f(a.design.hipServoBodyDeg, 0)}°` },
  {
    fields: ['kneeServoBodyDeg'],
    label: 'Knee servo body dir',
    group: 'drive',
    applies: (a) => a.design.kneeDrive !== 'direct',
    value: (a) => `${f(a.design.kneeServoBodyDeg, 0)}°`,
  },
  { fields: ['linkageOffsetMm'], label: 'Drive plane offset', group: 'drive', applies: always, value: (a) => `${f(a.design.linkageOffsetMm)} mm` },
  { fields: ['hipRollOffsetMm'], label: 'Roll axis → leg', group: 'leg', applies: (a) => a.requirements.legDof === 3, value: (a) => `${f(a.design.hipRollOffsetMm)} mm` },
  // Added later: numbers above stay as they were.
  {
    fields: ['bellPivotMm', 'bellPivotOffsetMm'],
    label: 'Bell crank pivot along thigh · offset',
    group: 'drive',
    applies: bell,
    value: (a) => `${f(a.design.bellPivotMm)} · ${sg(a.design.bellPivotOffsetMm, 1)} mm`,
  },
  {
    fields: ['bellInMm', 'bellOutMm'],
    label: 'Bell crank arms b_in / b_out',
    group: 'drive',
    applies: bell,
    value: (a) => `${f(a.design.bellInMm)} / ${f(a.design.bellOutMm)} mm`,
  },
  { fields: ['bellAngleDeg'], label: 'Angle between bell crank arms', group: 'drive', applies: bell, value: (a) => `${f(a.design.bellAngleDeg, 0)}°` },
  { fields: ['bellRod1Mm'], label: 'Upper rod', group: 'drive', applies: bell, value: (a) => `${f(a.design.bellRod1Mm)} mm` },
  { fields: ['bellRod2Mm'], label: 'Lower rod', group: 'drive', applies: bell, value: (a) => `${f(a.design.bellRod2Mm)} mm` },
  {
    fields: ['kneeLeverShape', 'kneeLeverWebMm'],
    label: 'Shin lever triangle plate (down the shin)',
    group: 'drive',
    applies: (a) => linkage(a) && a.design.kneeLeverShape === 'triangle',
    value: (a) => `${f(a.design.kneeLeverWebMm)} mm`,
  },
];

/** All tags, numbered in a fixed order (the number of an input never changes). */
export const INPUT_TAGS: InputTag[] = DEFS.map((d, i) => ({ ...d, n: i + 1 }));

const BY_FIELD = new Map<string, InputTag>(INPUT_TAGS.flatMap((t) => t.fields.map((k) => [k as string, t] as const)));

/** Tag of a left-panel field, if it has one. */
export const tagOf = (field: string): InputTag | undefined => BY_FIELD.get(field);

/** Tag number of a field when the assembly sheet draws it for this design. */
export function shownTag(a: LegAnalysis, field: string): number | undefined {
  const t = BY_FIELD.get(field);
  return t && t.applies(a) ? t.n : undefined;
}

export const TAG_COLOR: Record<TagGroup, string> = { leg: '#222222', drive: '#0b6e8a', requirement: '#c46a00' };
