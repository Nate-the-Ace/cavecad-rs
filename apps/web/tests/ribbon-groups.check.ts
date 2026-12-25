// What a picked selection's ribbon tab holds (spec 2026-12-13-ribbon-registry): its title, the What group's name, and
// which actions apply. Engine-free, so it runs in Node.
import { actionsFor, tabTitle, whatName, type DrawnFacts, type PickFacts } from '../src/lib/ribbon-groups.ts';
import { pressState } from '../src/lib/properties.ts';
import { stationNoteChoices } from '../src/lib/note-prop.ts';
import { extraThatFit } from '../src/lib/ribbon-fit.ts';
import { letGo, pickStyle } from '../src/lib/live-style.ts';

let bad = false;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad = true;
    console.error('FAIL:', m);
  }
};
const none: PickFacts = { stations: 0, legs: 0, splays: 0, drawn: [], photos: 0, clips: 0, voices: 0, trips: 0, members: 0, pages: 0, scans: 0, pageLinked: false, others: 0, frames: 0, cells: 0, grids: 0, sheets: 0, halo: 0 };
const line = (o: Partial<DrawnFacts> = {}): DrawnFacts => ({ kind: 'wall', label: 'Wall', symbol: false, fill: false, customFill: false, leader: false, map: true, pattern: true, otherLevel: false, ...o });
const leader = line({ kind: 'callout', label: 'Leader', symbol: true, leader: true, pattern: false });
const area = line({ kind: 'fill-sand', label: 'Sand', fill: true });

// titles
ok(tabTitle({ ...none, stations: 1 }) === 'Station', 'one station: Station');
ok(tabTitle({ ...none, legs: 1 }) === 'Leg', 'one leg: Leg');
ok(tabTitle({ ...none, splays: 1 }) === 'Splay', 'one splay: Splay');
ok(tabTitle({ ...none, drawn: [line()] }) === 'Edit Wall', 'one wall: Edit Wall');
ok(tabTitle({ ...none, drawn: [line(), line()] }) === 'Edit Wall (2)', 'two walls: Edit Wall (2)');
ok(tabTitle({ ...none, drawn: [line(), area] }) === 'Selection (2)', 'a wall and an area: Selection (2)');
ok(tabTitle({ ...none, stations: 2 }) === 'Selection (2)', 'two stations: Selection (2)');
ok(tabTitle({ ...none, stations: 1, drawn: [line()] }) === 'Selection (2)', 'a station and a line: Selection (2)');

// the What group's name
ok(whatName({ ...none, stations: 1 }) === 'Station', 'What: one station');
ok(whatName({ ...none, legs: 1 }) === 'Leg', 'What: one leg');
ok(whatName({ ...none, drawn: [line()] }) === 'Wall', 'What: one wall says its kind');
ok(whatName({ ...none, stations: 3 }) === 'Selection', 'What: several');

// actions
const ids = (f: PickFacts) => actionsFor(f).join(',');
ok(ids({ ...none, stations: 1 }) === 'section,undo-stations,done', 'one station: Section, Undo, Done');
ok(ids({ ...none, stations: 2 }) === 'undo-stations,done', 'two stations: no Section');
ok(ids({ ...none, legs: 1 }) === 'undo-stations,done', 'one leg: Undo, Done');
ok(ids({ ...none, drawn: [line()] }) === 'refit,station-swap,edit-pattern,reset-style,done', 'one map wall');
ok(ids({ ...none, drawn: [line({ map: false })] }) === 'refit,edit-pattern,reset-style,done', 'a profile wall: no Station swap');
ok(ids({ ...none, drawn: [line(), line()] }) === 'station-swap,join,reset-style,done', 'two walls: Join, no refit or pattern');
ok(ids({ ...none, drawn: [line(), area] }) === 'station-swap,reset-style,done', 'a wall and an area: no Join');
ok(ids({ ...none, drawn: [leader] }) === 'station-swap,reset-style,add-arrow,remove-arrow,done', 'one leader: arrows');
ok(ids({ ...none, drawn: [line({ customFill: true, fill: true, pattern: true })] }) === 'refit,station-swap,edit-pattern,done', 'My fill: no Reset style');
ok(ids({ ...none, stations: 1, drawn: [line()] }) === 'undo-stations,station-swap,reset-style,done', 'a station and a wall');

// photos, clips and voice notes (spec 2026-12-14-media-registry)
ok(tabTitle({ ...none, photos: 1 }) === 'Photo' && tabTitle({ ...none, clips: 1 }) === 'Clip' && tabTitle({ ...none, voices: 1 }) === 'Voice note', 'one photo, clip or voice note names itself');
ok(whatName({ ...none, clips: 1 }) === 'Clip' && whatName({ ...none, voices: 1 }) === 'Voice note', 'What: one clip or note');
ok(tabTitle({ ...none, clips: 2 }) === 'Selection (2)' && tabTitle({ ...none, photos: 1, voices: 1 }) === 'Selection (2)', 'several media: Selection');
ok(ids({ ...none, photos: 1 }) === 'view,done' && ids({ ...none, clips: 1 }) === 'view,done', 'one photo or clip: View, Done');
ok(ids({ ...none, clips: 2 }) === 'done' && ids({ ...none, voices: 1 }) === 'transcribe,done', 'several: Done; one voice note: Transcribe again, Done');
// Other level (spec 2026-12-14-survey-drawn-registry decision 17)
ok(ids({ ...none, drawn: [line({ otherLevel: true })] }) === 'refit,station-swap,other-level,edit-pattern,reset-style,done', 'one Map line over two levels: Other level, after Station swap');
ok(ids({ ...none, drawn: [line({ otherLevel: true }), line({ otherLevel: true })] }) === 'station-swap,join,reset-style,done', 'two lines: no Other level');
ok(!actionsFor({ ...none, stations: 1, drawn: [line({ otherLevel: true })] }).includes('other-level'), 'a line and a station: no Other level');

// trips, members, scan pages and placed scans (spec 2026-12-14-trips-scans-registry)
ok(tabTitle({ ...none, trips: 1 }) === 'Trip' && tabTitle({ ...none, trips: 3 }) === 'Trips (3)', 'trip titles');
ok(tabTitle({ ...none, members: 1 }) === 'Team member' && tabTitle({ ...none, pages: 2 }) === 'Scan pages (2)' && tabTitle({ ...none, scans: 1 }) === 'Scan', 'member, page and scan titles');
ok(whatName({ ...none, trips: 1 }) === 'Trip' && whatName({ ...none, trips: 3 }) === 'Trips' && whatName({ ...none, members: 1 }) === 'Member' && whatName({ ...none, pages: 2 }) === 'Pages', 'What names');
ok(ids({ ...none, trips: 1 }) === 'open-page,trip-scans,delete-trip,undo-notebook,done', 'one trip: Open page, Scans, Delete trip, Undo, Done');
ok(ids({ ...none, trips: 3 }) === 'trip-scans,undo-notebook,done', 'three trips: Scans, Undo, Done');
ok(ids({ ...none, members: 1 }) === 'cavers,take-off,undo-notebook,done' && ids({ ...none, members: 2 }) === 'take-off,undo-notebook,done', 'members: Cavers for one, Take off trip');
ok(ids({ ...none, pages: 2 }) === 'align,trim,undo-scans,done', 'pages: Align and Trim (greyed unless one linked page), Undo');
ok(ids({ ...none, scans: 2 }) === 'undo-scans,done' && ids({ ...none, stations: 1, scans: 1 }) === 'undo-stations,undo-scans,done', 'placed scans: the Scans undo');
// a switch drawn as a button
ok(pressState({ value: true, various: false }) === 'on', 'on');
ok(pressState({ value: false, various: false }) === 'off', 'off');
ok(pressState({ value: null, various: false }) === 'off', 'unset is off');
ok(pressState({ value: null, various: true }) === 'mixed', 'various is mixed');

// the which-shot list beside a station's Note
const st = (notes: { source: string; on?: string; text: string }[]) => ({ type: 'station', data: { notes } });
ok(stationNoteChoices([st([{ source: 'a', on: 'shot A1 -> A2', text: 'x' }])]).length === 0, 'one note: no list');
ok(stationNoteChoices([st([{ source: 'a', on: 'shot A1 -> A2', text: 'x' }, { source: 'b', on: 'shot A3 -> A2', text: '' }])]).map((c) => c.on).join('|') === 'shot A1 -> A2|shot A3 -> A2', 'two notes: both listed, in order');
ok(stationNoteChoices([st([{ source: 'a', text: 'x' }, { source: 'b', text: '' }]), st([])]).length === 0, 'two stations: no list');
ok(stationNoteChoices([{ type: 'shot', data: { note: 'x' } }]).length === 0, 'a shot: no list');

// a line being dragged is drawn with its live style; every other line with what it has
ok(pickStyle({ a: 'lt=dash' }, 'a', 'lt=solid') === 'lt=dash', 'a dragged line uses its live style');
ok(pickStyle({ a: 'lt=dash' }, 'b', 'lt=solid') === 'lt=solid', 'another line keeps its own');
ok(pickStyle({ a: '' }, 'a', 'lt=solid') === '', 'a live empty style (reset) wins too');
ok(pickStyle({}, undefined, undefined) === '', 'nothing stored: empty');
// a slider let go saves what it was dragged to, without waiting for the browser's `change` (which never comes once the
// slider is back on the stored value: every ribbon slider sprang back and saved nothing)
const down = letGo({ size: 0.4, other: 2 }, 'size', 1);
ok(down.save === 0.4 && !('size' in down.drag) && down.drag.other === 2, 'let go: the dragged value is saved, other sliders are left alone');
ok(letGo(down.drag, 'size', 0.4).save === null, 'the change or blur that follows does not save again');
ok(letGo({ size: 1 }, 'size', 1).save === null, 'let go where it started: nothing to save');
ok(letGo({ size: 1 }, 'size', null).save === 1, 'things that differ (VARIOUS) all take the value');

// spec 2026-12-14-sheets-frames-registry: viewframes, section cells, grids, sheets and the halo
ok(tabTitle({ ...none, frames: 1 }) === 'Viewframe', 'one frame: Viewframe');
ok(tabTitle({ ...none, frames: 2 }) === 'Viewframes (2)' && tabTitle({ ...none, frames: 1, cells: 1 }) === 'Viewframes (2)', 'several frames: Viewframes (n)');
ok(tabTitle({ ...none, cells: 1 }) === 'Section cell', 'one cell: Section cell');
ok(tabTitle({ ...none, grids: 1 }) === 'Section grid' && tabTitle({ ...none, grids: 2 }) === 'Section grids (2)', 'grids');
ok(tabTitle({ ...none, sheets: 1 }) === 'Sheet' && tabTitle({ ...none, sheets: 3 }) === 'Sheets (3)', 'sheets');
ok(tabTitle({ ...none, halo: 1 }) === 'Rock halo' && whatName({ ...none, halo: 1 }) === 'Rock halo', 'the halo');
ok(whatName({ ...none, cells: 1 }) === 'Section cell' && whatName({ ...none, frames: 2 }) === 'Selection', 'What names one, Selection for several');
ok(ids({ ...none, frames: 1 }) === 'focus-inside,delete-frames,undo-sheets,done', 'one frame: Focus inside, Delete, Undo, Done');
ok(ids({ ...none, frames: 2 }) === 'delete-frames,undo-sheets,done', 'two frames: no Focus inside');
ok(ids({ ...none, cells: 1 }) === 'delete-frames,undo-sheets,done', 'a cell: no Focus inside');
ok(ids({ ...none, grids: 1 }) === 'pick-stations,regenerate,delete-grid,undo-sheets,done', 'one grid');
ok(ids({ ...none, grids: 2 }) === 'regenerate,delete-grid,undo-sheets,done', 'Pick stations needs one grid');
ok(ids({ ...none, sheets: 1 }) === 'add-viewframe,delete-sheet,undo-sheets,done', 'one sheet');
ok(ids({ ...none, sheets: 2 }) === 'delete-sheet,undo-sheets,done', 'two sheets: no Add viewframe');
ok(ids({ ...none, halo: 1 }) === 'undo-settings,done', 'the halo: Undo in Settings, Done');
// layers picked in the Layers panel (spec 2026-12-23-layers-design)
ok(tabTitle({ ...none, layers: 1 }) === 'Layer' && tabTitle({ ...none, layers: 3 }) === 'Layers (3)' && whatName({ ...none, layers: 2 }) === 'Layers', 'layers are named as layers');
ok(ids({ ...none, layers: 2 }) === 'undo-layers,done', 'layers: Undo in Layers, Done');

// the Panels group shows as many panels as the ribbon has room for (it kept them behind More on any width)
ok(extraThatFit([70, 60, 80], 4, 58, 0) === 0, 'no room: all behind More');
ok(extraThatFit([70, 60, 80], 4, 58, 73) === 0 && extraThatFit([70, 60, 80], 4, 58, 74) === 1, 'a button is shown once it and its gap fit');
ok(extraThatFit([70, 60, 80], 4, 58, 138) === 2, 'then the next');
ok(extraThatFit([70, 60, 80], 4, 58, 160) === 3, 'the last takes the place of the More button');
ok(extraThatFit([Infinity, Infinity], 4, 58, 900) === 0, 'not measured yet: none');

if (bad) process.exit(1);
console.log('ribbon groups: ok');
