// The properties of every kind of object (see `properties.ts`): what a station, a leg or splay, and a drawn object each
// expose, classified into groups so a selection can show what it shares. A property that two kinds both have (the Note,
// for instance) is ONE property here, which is what lets stations, legs and symbols be changed together.
import { engine, SCAN_LOOK_DEFAULT, type ScanAlignment, type ScanLook, type ScanSketch, type ShotDetail, type ShotEdit, type StationDetail, type PhotoInfo, type VoiceNoteInfo, type MeasureInfo, type CaverRow, type LayerRow, type Scope, type TypeStyle } from './engine';
import { caverNameProp, noteByProp, photoByProp } from './caver-props';
import { photoStationProp } from './photo-props';
import { nearProps, stationProps } from './station-props';
import { shotProps } from './shot-props';
import { straightProp, symbolKindProp, type LineData } from './line-props';
import { formatLength } from './units';
import { languageChoices, voiceLanguageProp, voiceStationProp, voiceTextProp } from './voice-props';
import { clipProps, mediaInfoProps, mediaTimeProp, photoHeadingProp, photoTiltProp, NO_CLIP, type MediaData } from './media-props';
import { tripLabel, tripProp } from './trip-prop';
import { photos } from './photos.svelte';
import { trackAt } from './clip-track';
import { deviceOffset, type TripDay } from './media-time';
import type { TrackAt } from './media-span';
import { voice } from './voice.svelte';
import { SKETCH, parseScanRef, type ScanRef } from './scan-ref';
import { sketchProps } from './sketch-props';
import { cave } from './cave.svelte';
import { isStampKind } from './symbols';
import { noteProp, scanPage, type NoteData } from './note-prop';
import { applyAll, applyTick, commonProps, type Prop, type Subject, type Value } from './properties';
import { memberProps, parseMemberId, tripProps, type MemberData, type TripData, type TripSettingsIO } from './trip-props';
import { WHOLE_PAGE, pagePlacement, scanFitProp, scanLookProps, scanPageProps, type Placement, type ScanIO, type ScanPageData } from './scan-props';
import { isHidden, setHidden } from './scans.svelte';
import { frameProps, gridProps, sheetProps, splitFrame, titleProps, type FrameData, type GridData, type SheetData } from './sheet-props';
import { orderedScales } from './sheet.svelte';
import { gridParams, gridSet, shownStations } from './section-grid.svelte';
import { haloProps, type HaloData } from './halo-props';
import { onSheet, styleProps } from './style-props';
import { layerMoveProp, layerProps, partsFor, type KindTraits, type LayerData } from './layer-props';
import { layersData } from './layers.svelte';
import { framePlane } from './layers-view';
import { syncToTrip } from './survey.svelte';
import type { TripDetail } from './notebook';
import { ALIGN_LABELS, LEADER_ALIGN_LABELS, ARROW_LABELS, FONT_LABELS, FRAME_LABELS, LINETYPE_LABELS, PATTERN_PREFIX, SHAPE_LABELS, parseStyle, styleText, withFlag, type LineStyle } from './line-style-text';
import { placedPoints, setShape, setText, shapeOf } from './symbol-shape';
import { isFillKind } from './fills';
import { isShapedKind } from './shaped';
import { isSymbolKind, symbolChoices } from './symbols';

/** A drawn thing as the engine tells it, with the layer it is on now (`onLayer`, read once per pick for the Layer setting). */
export type DrawnInfo = NonNullable<ReturnType<typeof engine.lineInfo>> & { onLayer?: string | null };
export type StationSubject = Subject<StationDetail> & { type: 'station' };
export type ShotSubject = Subject<ShotDetail> & { type: 'shot' };
export type DrawnSubject = Subject<DrawnInfo> & { type: 'drawn' };
/** A placed scan in one view, with how it is drawn there. */
export type ScanSubject = Subject<{ ref: ScanRef; look: ScanLook; align: ScanAlignment | null }> & { type: 'scan' };
/** A station photo (its Note is its caption). */
export type PhotoSubject = Subject<PhotoInfo> & { type: 'photo' };
export type VoiceSubject = Subject<VoiceNoteInfo> & { type: 'voice' };
/** A measurement saved on a clip (its Note is its label). */
export type MeasureSubject = Subject<MeasureInfo> & { type: 'measure' };
/** A caver of the cave, picked in the Cavers view (its Note is the note kept about them). */
export type CaverSubject = Subject<CaverRow> & { type: 'caver' };
/** A sketch on a scan page, looped in Scans (its pick id is a placed scan's, lib/scan-ref.ts). */
export type SketchSubject = Subject<ScanSketch> & { type: 'sketch' };
/** A trip (spec 2026-12-14-trips-scans-registry). */
export type TripSubject = Subject<TripData> & { type: 'trip' };
/** A person on a trip, by `<trip>\t<caver>` (lib/trip-props.ts `memberId`). */
export type MemberSubject = Subject<MemberData> & { type: 'member' };
/** A scanned page, by its path (its piece mark stripped). */
export type ScanPageSubject = Subject<ScanPageData> & { type: 'scanpage' };
/** A viewframe on a stored sheet, picked in the Sheet panel (id `<sheet>|<frame>`). */
export type FrameSubject = Subject<FrameData> & { type: 'viewframe' };
/** A section grid (id: its group). */
export type GridSubject = Subject<GridData> & { type: 'sectiongrid' };
/** A stored sheet of your own (id: the sheet's). */
export type SheetSubject = Subject<SheetData> & { type: 'sheet' };
/** The cave's rock halo (id `halo`; spec 2026-12-14-sheets-frames-registry decision 25). */
export type HaloSubject = Subject<HaloData> & { type: 'halo' };
/** A layer picked in the Layers panel (id: the layer's; spec 2026-12-23-layers-design). */
export type LayerSubject = Subject<LayerData> & { type: 'layer' };
export type AnySubject = StationSubject | ShotSubject | DrawnSubject | ScanSubject | SketchSubject | PhotoSubject | VoiceSubject | MeasureSubject | CaverSubject | TripSubject | MemberSubject | ScanPageSubject | FrameSubject | GridSubject | SheetSubject | HaloSubject | LayerSubject;

const station = (s: Subject): StationDetail => s.data as StationDetail;
const shot = (s: Subject): ShotDetail => s.data as ShotDetail;
const drawn = (s: Subject): DrawnInfo => s.data as DrawnInfo;
const caverOf = (s: Subject): CaverRow => s.data as CaverRow;
/** The cave's cavers as choices ([id, name]), for a photo's By. */
const caverChoices = (): [string, string][] => {
  try {
    return engine.caverList().flatMap((c) => (c.id ? [[c.id, c.name] as [string, string]] : []));
  } catch {
    return [];
  }
};
const photoOf = (s: Subject): PhotoInfo => s.data as PhotoInfo;
const voiceOf = (s: Subject): VoiceNoteInfo => s.data as VoiceNoteInfo;
/** What the media settings read (lib/media-props.ts) from a photo or voice note. */
const mediaOf = (s: Subject): MediaData => {
  if (s.type === 'voice') {
    const n = voiceOf(s);
    return { ...NO_CLIP, trip: n.trip, time: n.recorded_at, seconds: n.seconds, clip: false, depth: null };
  }
  const p = photoOf(s);
  return {
    trip: p.trip,
    time: p.taken_at,
    seconds: p.seconds,
    clip: p.seconds !== null,
    heading: p.heading,
    heading_given: p.heading_given,
    heading_turn: p.heading_turn,
    tilt: p.tilt,
    tilt_given: p.tilt_given,
    tilt_turn: p.tilt_turn,
    shown_heading: p.shown_heading,
    shown_tilt: p.shown_tilt,
    declination: p.declination,
    trim_in: p.trim_in,
    trim_out: p.trim_out,
    poster_at: p.poster_at,
    span: p.span,
    mute: p.mute,
    depth: photos.depth[s.id]?.source ?? null,
  };
};
/** The cave's trips with their dates, for Trip and the trip-date note. */
const tripDays = (): TripDay[] => {
  try {
    return engine.notebookTrips().map((t) => ({ id: t.id, name: t.name, date: t.date }));
  } catch {
    return [];
  }
};
/** Which trip a photo, voice note, shot or drawn thing is on (lib/trip-prop.ts), or null. */
const tripOf = (s: Subject): string | null => {
  if (s.type === 'photo' || s.type === 'voice') return mediaOf(s).trip;
  if (s.type === 'shot') return shot(s).trip_id || null;
  if (s.type === 'drawn') return drawn(s).trip || null;
  return null;
};
/** A clip's direction track read at a time, or null when it has none loaded. */
const trackOf = (id: string): TrackAt | null => {
  const t = photos.tracks[id];
  return t ? (x: number) => trackAt(t, x) : null;
};
/** The cave's stations as choices ([id, label]), for a photo's Station. */
const stationChoices = (): [string, string][] => {
  try {
    return engine.stationRows(cave.adjusted).map((r) => [r.id, r.station] as [string, string]);
  } catch {
    return [];
  }
};

/** The plot scales in the View tab's units, as [feet per inch, label]. */
const plotScales = (): [number, string][] => {
  try {
    return orderedScales(engine.sheetOptions().scales, cave.units).map((s) => [s.feet_per_inch, s.label] as [number, string]);
  } catch {
    return [];
  }
};
/** Which layers a viewframe's Shows family switches VP Show on now (`cave_layers::frame_families`). */
/** The Shows families of each view, read once per change of the cave (every Shows button of every picked frame asks). */
let familiesCache: { key: string; byView: Map<string, { key: string; layers: string[] }[]> } | null = null;
const familyLayers = (family: string, shows: string): string[] => {
  try {
    const key = `${engine.docSerial()}:${engine.revision()}`;
    if (familiesCache?.key !== key) familiesCache = { key, byView: new Map() };
    const view = framePlane(shows);
    let fams = familiesCache.byView.get(view);
    if (!fams) familiesCache.byView.set(view, (fams = engine.sheetFrameFamilies(shows)));
    return fams.find((f) => f.key === family)?.layers ?? [];
  } catch {
    return [];
  }
};

/** The papers a sheet or grid may use, by name. */
const paperNames = (): string[] => {
  try {
    return engine.sheetOptions().papers.map((p) => p.name);
  } catch {
    return [];
  }
};

type Edge = 'left' | 'right' | 'up' | 'down';
const EDGES: Edge[] = ['left', 'right', 'up', 'down'];
const EDGE_LABEL: Record<Edge, string> = { left: 'Left', right: 'Right', up: 'Up', down: 'Down' };

function wallProp(edge: Edge): Prop {
  return {
    id: `station.${edge}`,
    label: EDGE_LABEL[edge],
    group: 'Dimensions',
    control: 'length',
    min: 0,
    applies: (s) => s.type === 'station' && !!station(s).walls,
    read: (s) => station(s).walls![edge],
    write: (s, v) => editWalls(station(s), { [edge]: v as number | null }),
  };
}
function openProp(edge: Edge): Prop {
  return {
    id: `station.${edge}_open`,
    label: `${EDGE_LABEL[edge]} open`,
    group: 'Dimensions',
    control: 'toggle',
    applies: (s) => s.type === 'station' && !!station(s).walls,
    read: (s) => station(s).walls![`${edge}_open` as const],
    write: (s, v) => editWalls(station(s), { [`${edge}_open`]: !!v }),
  };
}
function editWalls(d: StationDetail, patch: Record<string, number | boolean | null>): string {
  const w = d.walls!;
  return engine.setStationWalls(d.id, { left: w.left, right: w.right, up: w.up, down: w.down, left_open: w.left_open, right_open: w.right_open, up_open: w.up_open, down_open: w.down_open, left_near: w.left_near, right_near: w.right_near, up_near: w.up_near, down_near: w.down_near, ...patch });
}

type ShotNumber = 'distance' | 'azimuth' | 'inclination' | 'back_azimuth' | 'back_inclination';
type ShotFlag = 'exclude_from_plot' | 'exclude_from_all' | 'no_adjust' | 'exclude_from_length' | 'azimuth_omitted';
function editShot(d: ShotDetail, patch: Partial<ShotEdit>): string {
  const next: ShotEdit = { distance: d.distance, azimuth: d.azimuth, inclination: d.inclination, back_azimuth: d.back_azimuth, back_inclination: d.back_inclination, exclude_from_plot: d.exclude_from_plot, exclude_from_all: d.exclude_from_all, no_adjust: d.no_adjust, ...patch };
  return engine.setShot(d.id, next);
}
const shotNumber = (key: ShotNumber, label: string, control: 'length' | 'angle'): Prop => ({
  id: `shot.${key}`,
  label,
  group: 'Measured',
  control,
  min: control === 'length' ? 0 : undefined,
  applies: (s) => s.type === 'shot',
  read: (s) => shot(s)[key] as Value,
  write: (s, v) => editShot(shot(s), { [key]: v as number | null }),
});
const shotFlag = (key: ShotFlag, label: string): Prop => ({
  id: `shot.${key}`,
  label,
  group: 'Flags',
  control: 'toggle',
  applies: (s) => s.type === 'shot',
  read: (s) => shot(s)[key],
  write: (s, v) => editShot(shot(s), { [key]: !!v }),
});


// ---- drawn objects: lines, areas, symbols, text and leaders ----
const kindOf = (s: Subject): string => drawn(s).kind;
const isDrawn = (s: Subject): boolean => s.type === 'drawn';
/** Lines and areas (anything with a pattern of its own): not symbols, text, a passage name (words along a curve) or a custom fill. */
const hasPattern = (s: Subject): boolean => isDrawn(s) && !isStampKind(kindOf(s)) && kindOf(s) !== 'fill-custom' && kindOf(s) !== 'name';
const isPlainLine = (s: Subject): boolean => isDrawn(s) && !isStampKind(kindOf(s)) && !isFillKind(kindOf(s)) && kindOf(s) !== 'name';
/** Things with words: text, leaders, a symbol with words, and a passage name (a curve with its name along it, not a stamp). */
const hasWords = (s: Subject): boolean => isDrawn(s) && (kindOf(s) === 'name' || (isStampKind(kindOf(s)) && (kindOf(s) === 'text' || kindOf(s) === 'callout' || !!drawn(s).text)));
const isLeader = (s: Subject): boolean => isDrawn(s) && kindOf(s) === 'callout';

/** Whether a drawn thing's kind has a mask in the cave's Map Style (what its Mask By Kind gives). */
const kindMask = (s: Subject): boolean => {
  try {
    return engine.palette().find((t) => t.key === kindOf(s))?.mask ?? false;
  } catch {
    return false;
  }
};
const styleOf = (s: Subject): LineStyle => parseStyle(drawn(s).style);
const setStyle = (s: Subject, patch: Partial<LineStyle>): string => engine.setLineStyle(s.id, styleText({ ...styleOf(s), ...patch }));
const times = (v: number): string => `×${v.toFixed(2)}`;

/** The draw types a line or an area may be changed to. */
const typeOptions = (area: boolean) => (): [string, string][] => {
  const out: [string, string][] = [];
  try {
    for (const g of engine.drawToolGroups()) for (const t of g.tools) if (!isStampKind(t.key) && isFillKind(t.key) === area) out.push([t.key, t.label]);
  } catch {
    /* the engine is not ready: no choices */
  }
  return out;
};

const styleSelect = (id: string, label: string, group: Prop['group'], field: 'lt' | 'arrow' | 'shape' | 'frame' | 'font' | 'align', options: [string, string][], applies: (s: Subject) => boolean): Prop => ({
  id,
  label,
  group,
  control: 'select',
  options: () => options,
  applies,
  read: (s) => styleOf(s)[field],
  write: (s, v) => setStyle(s, { [field]: String(v ?? '') }),
});
const styleRange = (id: string, label: string, group: Prop['group'], field: 'scale' | 'density' | 'size' | 'angle', min: number, max: number, step: number, applies: (s: Subject) => boolean, format: (v: number) => string = times): Prop => ({
  id,
  label,
  group,
  control: 'range',
  min,
  max,
  step,
  format,
  applies,
  read: (s) => styleOf(s)[field],
  write: (s, v) => setStyle(s, { [field]: Number(v) }),
  // the views draw the line with this while the slider is dragged (lib/line-style.svelte.ts `setLive`)
  preview: (s, v) => styleText({ ...styleOf(s), [field]: Number(v) }),
});
const styleFlag = (id: string, label: string, group: Prop['group'], letter: string, applies: (s: Subject) => boolean, inverted = false): Prop => ({
  id,
  label,
  group,
  control: 'toggle',
  applies,
  read: (s) => (inverted ? !styleOf(s).flags.includes(letter) : styleOf(s).flags.includes(letter)),
  write: (s, v) => setStyle(s, { flags: withFlag(styleOf(s).flags, letter, inverted ? !v : !!v) }),
});

const shapeOfSubject = (s: Subject) => shapeOf(placedPoints(s.id, drawn(s).view) ?? []);
/** What Symbol and All stretches read from a drawn thing (lib/line-props.ts). */
const lineData = (s: Subject): LineData => ({ kind: drawn(s).kind, straight: drawn(s).straight, points: drawn(s).points, closed: drawn(s).closed });

/** Any area, including one filled with the caver's own fill. */
const isAnyArea = (s: Subject): boolean => isDrawn(s) && isFillKind(kindOf(s));
/** The caver's saved patterns (line patterns or fills) as choices, after the built-in ones. */
const patternChoices = (kind: 'lines' | 'fills'): [string, string][] => {
  try {
    return engine.patternLibrary()[kind].map((p) => [PATTERN_PREFIX + p.name, p.name] as [string, string]);
  } catch {
    return [];
  }
};

export const DRAWN_PROPERTIES: Prop[] = [
  // which symbol it is, then what it is like
  symbolKindProp(engine, lineData, symbolChoices),
  {
    id: 'symbol.size',
    label: 'Size',
    group: 'Symbol',
    control: 'length',
    min: 0,
    applies: (s) => isDrawn(s) && isSymbolKind(kindOf(s)),
    read: (s) => shapeOfSubject(s)?.size ?? null,
    write: (s, v) => setShape(s.id, drawn(s).view, { size: Number(v) }),
  },
  {
    id: 'symbol.turn',
    label: 'Rotation',
    group: 'Symbol',
    control: 'angle',
    applies: (s) => isDrawn(s) && isSymbolKind(kindOf(s)),
    read: (s) => {
      const r = shapeOfSubject(s)?.rotation;
      return r === undefined ? null : Math.round(r);
    },
    write: (s, v) => setShape(s.id, drawn(s).view, { rotation: Number(v) }),
  },
  // how a line or an area is drawn
  {
    id: 'draw.kind',
    label: 'Type',
    group: 'Line',
    control: 'select',
    options: typeOptions(false),
    applies: isPlainLine,
    read: (s) => kindOf(s),
    write: (s, v) => engine.setLineKind(s.id, String(v)),
  },
  {
    id: 'draw.area',
    label: 'Area',
    group: 'Line',
    control: 'select',
    options: () => [...typeOptions(true)(), ['fill-custom', 'My fill']],
    applies: isAnyArea,
    read: (s) => kindOf(s),
    write: (s, v) => engine.setLineKind(s.id, String(v)),
  },
  { ...styleSelect('draw.linetype', 'Linetype', 'Line', 'lt', LINETYPE_LABELS, hasPattern), options: () => [...LINETYPE_LABELS, ...patternChoices('lines')] },
  {
    id: 'draw.fill',
    label: 'Fill',
    group: 'Line',
    control: 'select',
    options: () => [['', 'Pick a fill…'], ...patternChoices('fills')],
    applies: (s) => isDrawn(s) && kindOf(s) === 'fill-custom',
    read: (s) => styleOf(s).lt,
    write: (s, v) => setStyle(s, { lt: String(v ?? '') }),
  },
  styleRange('draw.scale', 'Linetype scale', 'Line', 'scale', 0.25, 4, 0.05, hasPattern),
  straightProp(engine, lineData, isStampKind),
  styleRange('draw.density', 'Hatch density', 'Line', 'density', 0.25, 4, 0.05, isAnyArea),
  styleRange('draw.angle', 'Pattern angle', 'Line', 'angle', -90, 90, 1, isAnyArea, (v) => `${v.toFixed(0)}°`),
  {
    id: 'draw.closed',
    label: 'Closed curve',
    group: 'Line',
    control: 'toggle',
    applies: isPlainLine,
    read: (s) => drawn(s).closed,
    write: (s, v) => engine.setLineClosed(s.id, !!v),
  },
  {
    id: 'draw.flip',
    label: 'Flip side',
    group: 'Line',
    face: 'flip',
    control: 'press', // a button, as on the desktop ribbon: each press puts the marks on the other side (a flowline's arrows the other way)
    applies: (s) => isDrawn(s) && isShapedKind(kindOf(s)),
    read: (s) => drawn(s).flip,
    write: (s, v) => engine.setLineFlip(s.id, !!v),
  },
  // a drawn thing's own Colour, Thickness, Transparency, Mask and Mask size (and a word's Font and Italic), each By Kind until set (Map Style; a note's
  // old colour and a leader's old paper backing read through them)
  ...styleProps<Subject>({
    isDrawn,
    isMaskable: (s) => isLeader(s) || hasWords(s) || (isDrawn(s) && isSymbolKind(kindOf(s))),
    lookOf: (s) => drawn(s).look,
    isWords: (s) => isDrawn(s) && ['text', 'callout', 'name'].includes(kindOf(s)), // the words kinds: a Font and Italic of their own on sheets (station labels are not drawn through Map Style)
    kindMask,
    // the Look applies only to things picked on a sheet, so it is the Sheet panel's work: one step in `sheets` (its Undo)
    setLineLook: (id, part, v) => engine.setLineLookIn('sheets', id, part, v), // the panel that wrote calls changed()
  }),
  // the words of a note, a text or a label
  styleSelect('text.font', 'Type face', 'Text format', 'font', FONT_LABELS, hasWords),
  styleRange('text.size', 'Size', 'Text format', 'size', 0.4, 4, 0.05, hasWords),
  { ...styleFlag('text.bold', 'Bold', 'Text format', 'b', hasWords), look: 'button', face: 'B' },
  { ...styleFlag('text.italic', 'Italic', 'Text format', 'i', hasWords), look: 'button', face: 'I' },
  { ...styleFlag('text.underline', 'Underline', 'Text format', 'u', hasWords), look: 'button', face: 'U' },
  { ...styleSelect('text.align', 'Align', 'Text format', 'align', ALIGN_LABELS, hasWords), look: 'segmented', options: (subjects) => (subjects?.length && subjects.every(isLeader) ? LEADER_ALIGN_LABELS : ALIGN_LABELS) },
  // the working views' note colour and paper backing (style text); a sheet draws from the Look instead, so not for sheet picks
  {
    id: 'text.color',
    label: 'Colour',
    group: 'Text format',
    control: 'color',
    applies: (s) => hasWords(s) && !onSheet(s),
    read: (s) => styleOf(s).color,
    write: (s, v) => setStyle(s, { color: String(v ?? '') }),
  },
  // a leader: its arrow, its line and the frame round its note
  styleSelect('leader.arrow', 'Arrowhead', 'Leader', 'arrow', ARROW_LABELS, isLeader),
  styleSelect('leader.shape', 'Leader line', 'Leader', 'shape', SHAPE_LABELS, isLeader),
  styleSelect('leader.frame', 'Note frame', 'Leader', 'frame', FRAME_LABELS, isLeader),
  styleFlag('leader.outline', 'Frame outline', 'Leader', 'n', isLeader, true),
  styleFlag('leader.backing', 'Paper backing', 'Leader', 'f', (s) => isLeader(s) && !onSheet(s)),
  styleFlag('leader.halo', 'Letter outline', 'Leader', 'h', isLeader),
];

/** What a fit or look setting acts on: a placed scan, or the placement a scan page resolves (lib/scan-props.ts). */
const placeOf = (s: Subject): Placement | null => {
  if (s.type === 'scan') {
    const d = (s as ScanSubject).data;
    return { ref: d.ref, look: d.look, mode: d.align?.mode ?? null, matches: d.align?.anchors.length ?? 0 };
  }
  if (s.type === 'sketch') {
    const k = (s as SketchSubject).data;
    return { ref: { trip: SKETCH, view: k.view, path: k.id }, look: k.look, mode: k.fit, matches: k.names.length };
  }
  return s.type === 'scanpage' ? (s as ScanPageSubject).data.at : null;
};
/** Changes every placed sketch on a page as one undo step. */
const eachOn = (page: string, change: (k: ScanSketch) => string): string =>
  engine.editGroup(() => {
    for (const k of engine.sketchList(cave.adjusted)) {
      const r = k.page === page && k.spot ? change(k) : 'ok';
      if (r !== 'ok') return r;
    }
    return 'ok';
  });
const scanIO: ScanIO = {
  setComplete: (paths, on) => engine.scanSetComplete(paths, on),
  // through the scans list, so a page hidden or shown leaves or comes back to the tree at once
  setHidden: (paths, on) => {
    const m = setHidden(paths, on);
    return m ? `error: ${m}` : 'ok';
  },
  // a sketch keeps its own fit and look, under its id; a page's go to every sketch on it
  setMode: (trip, view, path, mode) => (trip === WHOLE_PAGE ? eachOn(path, (k) => engine.sketchSetFit(k.id, mode)) : trip === SKETCH ? engine.sketchSetFit(path, mode) : engine.scanSetMode(trip, view, path, mode)),
  look: (trip, view, path) => (trip === SKETCH || trip === WHOLE_PAGE ? engine.sketchList(cave.adjusted).find((k) => (trip === SKETCH ? k.id === path : k.page === path && k.spot))?.look : engine.scanLook(trip, view, path)) ?? SCAN_LOOK_DEFAULT,
  setLook: (trip, view, path, look) => (trip === WHOLE_PAGE ? eachOn(path, (k) => engine.sketchSetLook(k.id, look)) : trip === SKETCH ? engine.sketchSetLook(path, look) : engine.scanSetLook(trip, view, path, look)),
};
/** The cave's trips as choices ([id, `date · name`]). */
const tripChoices = (): [string, string][] => tripDays().map((t) => [t.id, tripLabel(t)]);

/** The settings of a placed scan or a page's placement, per view: Clean paper, how much, and opacity. */
export const SCAN_PROPERTIES: Prop[] = scanLookProps(scanIO, placeOf);

const tripIO: TripSettingsIO = {
  setTripField: (trip, field, text) => engine.notebookSetTripField(trip, field, text),
  setDeclination: (trip, d) => engine.notebookSetDeclination(trip, d),
  tripTeam: (trip) => engine.tripTeam(trip).map((m) => ({ caver: m.caver, name: m.name, role: m.role, written: m.written })),
  addCaver: (trip, caver) => engine.tripAddCaver(trip, caver),
  addMember: (trip, name) => engine.tripAddMember(trip, name),
  removeMember: (trip, caver) => engine.tripRemoveMember(trip, caver),
  setRole: (trip, caver, role) => engine.tripSetRole(trip, caver, role),
  setPrefix: (trip, prefix) => engine.tripSetPrefix(trip, prefix),
  setStart: (trip, station) => engine.tripSetStart(trip, station),
  prefixClashes: (trip, prefix) => engine.tripPrefixClashes(trip, prefix),
  nextPrefix: (trip) => engine.tripNextPrefix(trip),
  // the Survey on the open trip takes up a new prefix or start at once (the Trip sheet's old `follow`)
  follow: (trip) => {
    if (cave.trip === trip) syncToTrip();
  },
};
const tripOfSubject = (s: Subject): TripData => s.data as TripData;
const memberOf = (s: Subject): MemberData => s.data as MemberData;
const pageOf = (s: Subject): ScanPageData => s.data as ScanPageData;
/** A trip's detail as its settings read it. */
const tripData = (d: TripDetail): TripData => ({ name: d.name, date: d.date, instruments: d.instruments, declination: d.declination, source: d.declination_source, unit: d.unit, tape: d.tape_mode, prefix: d.prefix, start: d.start, index: d.index, count: d.count, shots: d.shots, splays: d.splays, length: d.length, bearings: d.bearings });

/** What a kind of thing draws with (lib/layer-props.ts `partsFor`): the palette's words and line, a mask behind symbols and words. */
function traitsOf(viewKind: string, palette: TypeStyle[]): KindTraits {
  // a profile or section kind (`profile|wall`) draws as its base kind
  const kind = viewKind.replace(/^(profile|section)\|/, '');
  const family = kind.startsWith('symfam-');
  const e = family ? undefined : palette.find((t) => t.key === kind); // a symbol family's layer: symbols, a mask and no words
  const words = !!e?.words || kind === 'text' || kind === 'callout' || kind === 'name';
  return { words, line: !!e?.line && !words, mask: words || family || isStampKind(kind), leader: kind === 'callout' };
}

/** A layer's row as its settings read it, with the look parts that apply to the kinds on it (the engine lists them;
 *  a default layer of a drawing the survey makes: its own kind). */
function layerData(r: LayerRow, palette: TypeStyle[]): LayerData {
  const kinds = r.kinds?.length ? r.kinds : r.kind ? [r.kind] : [];
  const look = r.look ? { color: r.look.color, mm: r.look.mm, opacity: r.look.opacity, linetype: r.look.linetype, mask: r.look.mask, maskScale: r.look.maskScale, font: r.look.font, italic: r.look.italic, case: r.look.case, spacing: r.look.spacing, sizePt: r.look.sizePt, taperMm: r.look.taperMm } : null;
  return { id: r.id, name: r.name, full: r.full || r.name, plane: r.plane ?? null, own: r.own, kind: r.kind, count: r.count, show: r.show, lock: r.lock, plot: r.plot, note: r.note, look, parts: look ? partsFor(kinds.map((k) => traitsOf(k, palette))) : [] };
}

/** Every property, by the kinds of object it applies to. A property several kinds have is listed once. */
export const PROPERTIES: Prop[] = [
  ...DRAWN_PROPERTIES,
  // which layer a drawn thing is on: moved in the panel it was picked in (a sheet pick: the Sheet panel)
  layerMoveProp(
    {
      targets: (ids) => engine.layerMoveTargets(ids),
      move: (ids, layer, scope) => engine.layerMove(ids, layer, scope as Scope),
      nameOf: (layer) => {
        try {
          // the rows read once per change of the cave (`layersData`), not again for every read
          const r = layersData().rows.find((x) => x.id === layer);
          return r ? r.full || r.name : '';
        } catch {
          return '';
        }
      },
    },
    isDrawn,
    (s) => drawn(s).onLayer ?? null,
    (s) => (onSheet(s) ? 'sheets' : drawn(s).view || 'map'),
  ),
  // a layer picked in the Layers panel: its name, switches, look and note, one step in Layers
  ...layerProps({ set: (id, part, v) => engine.layerSet(id, part, v), linetypes: () => [...LINETYPE_LABELS.filter(([v]) => v !== ''), ...patternChoices('lines')] }, (s) => s.data as LayerData),
  scanFitProp(scanIO, placeOf),
  ...SCAN_PROPERTIES,
  ...sketchProps({ setKind: (id, k) => engine.sketchSetKind(id, k), setDone: (id, on) => engine.sketchSetDone(id, on), setTurn: (id, t) => engine.sketchSetTurn(id, t) }, (s) => s.data as ScanSketch),
  ...scanPageProps(scanIO, pageOf, tripChoices, (m) => formatLength(m, cave.units, 2)),
  ...tripProps(tripIO, tripOfSubject, (m) => formatLength(m, cave.units, 1), stationChoices),
  ...memberProps(tripIO, memberOf),
  ...haloProps(engine, (m) => formatLength(m, cave.units)),
  ...frameProps(engine, plotScales, familyLayers),
  ...gridProps({ sheetGridSet: gridSet }, paperNames, plotScales, tripChoices, shownStations),
  ...sheetProps(engine, paperNames),
  ...titleProps(engine),
  ...clipProps(engine, mediaOf),
  photoStationProp(engine, (s) => ({ station: photoOf(s).station }), stationChoices),
  photoHeadingProp(engine, mediaOf, trackOf),
  photoTiltProp(engine, mediaOf, trackOf),
  tripProp(engine, tripOf, tripDays),
  mediaTimeProp(engine, mediaOf, tripDays, () => deviceOffset()),
  ...mediaInfoProps(mediaOf),
  photoByProp(engine, (s) => ({ by: photoOf(s).by }), caverChoices),
  voiceStationProp(engine, (s) => ({ station: voiceOf(s).station, text: voiceOf(s).text }), stationChoices),
  caverNameProp(engine, (s) => ({ name: caverOf(s).name })),
  noteByProp(engine, (s) => ({ by: voiceOf(s).by }), caverChoices),
  voiceTextProp(engine, (s) => ({ station: voiceOf(s).station, text: voiceOf(s).text }), () => voice.speech),
  voiceLanguageProp(
    engine,
    (s) => ({ language: voiceOf(s).language }),
    () => voice.speech,
    () => languageChoices(typeof navigator === 'undefined' ? 'en' : navigator.language, voice.languages, voice.list.map((n) => n.language)),
  ),
  // Note: every kind of object but a trip, a member, a viewframe, a section grid, a sheet and the halo has one (see note-prop.ts)
  noteProp(
    // drawn words go through setText, so a symbol whose label is cleared drops its label point (one undo step)
    new Proxy(engine, { get: (t, k, r) => (k === 'setLineText' ? setText : Reflect.get(t, k, r)) }),
    (s): NoteData => ({
      station: s.type === 'station' ? station(s) : undefined,
      shot: s.type === 'shot' ? shot(s) : undefined,
      drawn: s.type === 'drawn' ? drawn(s) : undefined,
      scan: s.type === 'scan' ? { path: (s as ScanSubject).data.ref.path } : s.type === 'scanpage' ? { path: (s as ScanPageSubject).data.path } : s.type === 'sketch' ? { path: (s as SketchSubject).data.page } : undefined,
      photo: s.type === 'photo' ? { caption: photoOf(s).caption } : undefined,
      voice: s.type === 'voice' ? { title: voiceOf(s).title } : undefined,
      measure: s.type === 'measure' ? { label: (s.data as MeasureInfo).label } : undefined,
      caver: s.type === 'caver' ? { note: caverOf(s).note } : undefined,
    }),
    (kind) => isStampKind(kind) || kind === 'text' || kind === 'callout' || kind === 'name', // a passage name's words are its note
  ),
  ...stationProps(
    engine,
    (s) => {
      const d = station(s);
      return { label: d.label, status: d.status, assigned: d.assigned, team_note: d.team_note, kinds: d.kinds, fixed: d.fixed };
    },
    (m) => formatLength(m, cave.units, 1),
  ),
  ...EDGES.map(wallProp),
  ...EDGES.map(openProp),
  ...nearProps((s) => station(s).walls, (s, patch) => editWalls(station(s), patch)),
  shotNumber('distance', 'Tape', 'length'),
  shotNumber('azimuth', 'Azimuth', 'angle'),
  shotNumber('inclination', 'Inclination', 'angle'),
  shotNumber('back_azimuth', 'Back azimuth', 'angle'),
  shotNumber('back_inclination', 'Back inclination', 'angle'),
  shotFlag('exclude_from_plot', 'Not on map'),
  shotFlag('exclude_from_all', 'Void shot'),
  shotFlag('no_adjust', 'Hold fixed'),
  // only the switch asked for is sent (editShot leaves the other two out), so a refused No bearing changes nothing
  shotFlag('exclude_from_length', 'Left out of length'),
  shotFlag('azimuth_omitted', 'No bearing recorded'),
  ...shotProps(engine, (s) => shot(s)),
  {
    id: 'station.benchmark',
    label: 'Benchmark',
    group: 'Mark',
    control: 'toggle',
    look: 'button',
    face: 'landmark',
    applies: (s) => s.type === 'station',
    read: (s) => station(s).benchmark,
    write: (s, v) => engine.setStationBenchmark(s.id, !!v),
  },
];

/** What a selection is made of: survey things picked (`stations`, `shots`: ids), drawn objects selected (ids), placed
 * scans (scan pick ids), photos, voice notes, measurements, cavers, trips, members (`<trip>\t<caver>`), scan pages (paths)
 * and layers picked in the Layers panel (ids). */
export function loadSubjects(sel: { stations?: string[]; shots?: string[]; drawn?: string[]; scans?: string[]; photos?: string[]; voiceNotes?: string[]; measures?: string[]; cavers?: string[]; trips?: string[]; members?: string[]; scanPages?: string[]; frames?: string[]; grids?: string[]; sheets?: string[]; halo?: boolean; layers?: string[] }): AnySubject[] {
  const out: AnySubject[] = [];
  for (const id of sel.stations ?? []) {
    const data = engine.stationDetail(id, cave.adjusted);
    if (data) out.push({ type: 'station', id, data });
  }
  if (sel.shots?.length) {
    const details = engine.shotDetails(sel.shots);
    sel.shots.forEach((id, i) => {
      const data = details[i];
      if (data) out.push({ type: 'shot', id, data });
    });
  }
  if (sel.drawn?.length) {
    // the layer each is on, in one read (the Layer setting shows it)
    let on: (string | null)[] = [];
    try {
      on = engine.layersOf(sel.drawn);
    } catch {
      on = [];
    }
    sel.drawn.forEach((id, i) => {
      const data = engine.lineInfo(id);
      if (data) out.push({ type: 'drawn', id, data: { ...data, onLayer: on[i] ?? null } });
    });
  }
  const sketches = sel.scans?.some((id) => parseScanRef(id)?.trip === SKETCH) ? engine.sketchList(cave.adjusted) : [];
  for (const id of sel.scans ?? []) {
    const ref = parseScanRef(id);
    if (ref?.trip === SKETCH) {
      const data = sketches.find((k) => k.id === ref.path);
      if (data) out.push({ type: 'sketch', id, data });
    } else if (ref) out.push({ type: 'scan', id, data: { ref, look: engine.scanLook(ref.trip, ref.view, ref.path) ?? SCAN_LOOK_DEFAULT, align: engine.scanAlignment(ref.trip, ref.view, ref.path) } });
  }
  if (sel.photos?.length) {
    const all = engine.photoList();
    for (const id of sel.photos) {
      const data = all.find((p) => p.id === id);
      if (data) out.push({ type: 'photo', id, data });
    }
  }
  if (sel.voiceNotes?.length) {
    const all = engine.noteList();
    for (const id of sel.voiceNotes) {
      const data = all.find((n) => n.id === id);
      if (data) out.push({ type: 'voice', id, data });
    }
  }
  if (sel.measures?.length) {
    const byPhoto = new Map<string, MeasureInfo[]>();
    for (const p of engine.photoList()) if (p.seconds !== null) byPhoto.set(p.id, engine.measureList(p.id));
    for (const id of sel.measures) {
      for (const list of byPhoto.values()) {
        const data = list.find((m) => m.id === id);
        if (data) out.push({ type: 'measure', id, data });
      }
    }
  }
  if (sel.cavers?.length) {
    const all = engine.caverList();
    for (const id of sel.cavers) {
      const data = all.find((c) => c.id === id);
      if (data) out.push({ type: 'caver', id, data });
    }
  }
  for (const id of sel.trips ?? []) {
    const d = engine.tripDetail(id);
    if (d) out.push({ type: 'trip', id, data: tripData(d) });
  }
  if (sel.members?.length) {
    const cavers = engine.caverList();
    const days = tripDays();
    for (const id of sel.members) {
      const m = parseMemberId(id);
      const on = m ? engine.tripTeam(m.trip).find((x) => x.caver === m.caver) : undefined;
      if (!m || !on) continue;
      const c = cavers.find((x) => x.id === m.caver);
      const t = days.find((x) => x.id === m.trip);
      out.push({ type: 'member', id, data: { trip: m.trip, caver: m.caver, name: on.name, role: on.role, tripName: t?.name ?? '', tripDate: t?.date ?? '', trips: c?.trips ?? 1, roles: c?.roles ?? [] } });
    }
  }
  if (sel.scanPages?.length) {
    const pageTrips = engine.scanPageTrips();
    const done = new Set(engine.scanCompleted());
    const all = engine.sketchList(cave.adjusted);
    for (const raw of sel.scanPages) {
      const path = scanPage(raw);
      const mine = all.filter((k) => k.page === path);
      const at = pagePlacement(path, mine);
      const moved = mine.flatMap((k) => (k.moved === null ? [] : [k.moved]));
      out.push({
        type: 'scanpage',
        id: path,
        data: { path, complete: done.has(path), hidden: isHidden(path), trips: pageTrips.find((p) => p.path === path)?.trips ?? [], at, drift: moved.length ? Math.max(...moved) : null },
      });
    }
  }
  // the stored sheets, read once for every viewframe, grid and sheet picked
  const sheetsAll = sel.frames?.length || sel.grids?.length || sel.sheets?.length ? engine.sheetsList() : [];
  for (const id of sel.frames ?? []) {
    const [sheet, frame] = splitFrame(id);
    const d = sheetsAll.find((x) => x.id === sheet);
    const f = d?.frames.find((x) => x.id === frame);
    if (d && f) out.push({ type: 'viewframe', id, data: { sheet, sheetName: d.name, group: d.auto?.group ?? '', frame: f } });
  }
  for (const group of sel.grids ?? []) {
    const params = gridParams(group);
    if (!params) continue;
    const sheets = sheetsAll.filter((d) => d.auto?.group === group);
    const cells = sheets.reduce((n, d) => n + d.frames.filter((f) => f.shows.startsWith('section:')).length, 0);
    const shown = (sheets[0] && engine.sheetTitleValues(sheets[0].id)) || {};
    out.push({ type: 'sectiongrid', id: group, data: { group, params, sheets: sheets.length, cells, values: params.values ?? {}, shown } });
  }
  for (const id of sel.sheets ?? []) {
    const d = sheetsAll.find((x) => x.id === id);
    if (d) out.push({ type: 'sheet', id, data: { id, name: d.name, paper: d.paper, turned: d.turned, values: d.values ?? {}, shown: engine.sheetTitleValues(id) ?? {} } });
  }
  if (sel.halo) out.push({ type: 'halo', id: 'halo', data: engine.halo() });
  if (sel.layers?.length) {
    const rows = engine.layersList();
    const palette = engine.palette();
    for (const id of sel.layers) {
      const r = rows.find((x) => x.id === id);
      if (r) out.push({ type: 'layer', id, data: layerData(r, palette) });
    }
  }
  return out;
}

/** The properties a selection shares. */
export const sharedProps = (subjects: AnySubject[]): Prop[] => commonProps(subjects, PROPERTIES);

/** A property by its id: a panel's own field writes through the same setting as the ribbon (one code path). */
export function propById(id: string): Prop {
  const p = PROPERTIES.find((x) => x.id === id);
  if (!p) throw new Error(`no property ${id}`);
  return p;
}

/** Writes `v` to `subjects` through property `id` as one undo step: the result and what it did in words. */
export const writeById = (id: string, subjects: AnySubject[], v: Value): { result: string; said: string } => engine.editGroup(() => applyAll(subjects, propById(id), v));

/** Ticks or unticks an option of a `multi` property (a page's Trips) on `subjects` as one undo step. */
export const tickById = (id: string, subjects: AnySubject[], option: string, on: boolean): { result: string; said: string } => engine.editGroup(() => applyTick(subjects, propById(id), option, on));
