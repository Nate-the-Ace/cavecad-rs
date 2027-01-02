import { byGroup, commonProps, sharedValue, writeAll, type Prop, type Subject } from '../src/lib/properties.ts';

let bad = false;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad = true;
    console.error('FAIL:', m);
  }
};

type S = Subject<{ note: string; tape?: number }>;
const written: string[] = [];
const note: Prop<S> = { id: 'note', label: 'Note', group: 'Note', control: 'text', applies: () => true, read: (s) => s.data.note, write: (s, v) => (written.push(`${s.id}=${v}`), 'ok') };
const tape: Prop<S> = { id: 'tape', label: 'Tape', group: 'Measured', control: 'length', applies: (s) => s.type === 'shot', read: (s) => s.data.tape ?? null, write: () => 'ok' };
const st: S = { type: 'station', id: 'a', data: { note: 'x' } };
const sh: S = { type: 'shot', id: 'b', data: { note: 'x', tape: 3 } };
const sh2: S = { type: 'shot', id: 'c', data: { note: 'y', tape: 3 } };

ok(commonProps([st, sh], [note, tape]).map((p) => p.id).join() === 'note', 'a station and a shot share only what both have');
ok(commonProps([sh, sh2], [note, tape]).map((p) => p.id).join() === 'note,tape', 'two shots share both');
ok(commonProps([], [note, tape]).length === 0, 'nothing selected, nothing shared');
ok(sharedValue([st, sh], note).various === false && sharedValue([st, sh], note).value === 'x', 'a value they hold alike is shown');
ok(sharedValue([sh, sh2], note).various === true && sharedValue([sh, sh2], note).value === null, 'a value that differs is VARIOUS');
ok(sharedValue([sh, sh2], tape).value === 3, 'equal numbers are shared');
ok(writeAll([sh, sh2], note, 'x') === 'ok' && written.join() === 'c=x', 'only the objects that differ are written');
ok(byGroup([tape, note]).map((g) => g.group).join() === 'Note,Measured', 'groups come in their fixed order');

// The real Note, with a stand-in engine: every kind of object has it, so any mix shares at least a Note.
import { noteProp, scanPage, type NoteData } from '../src/lib/note-prop.ts';
const calls: string[] = [];
const io = {
  setStationNote: (src: string, t: string) => (calls.push(`stationNote ${src}=${t}`), 'ok'),
  setStationTeamNote: (id: string, t: string) => (calls.push(`teamNote ${id}=${t}`), 'ok'),
  setLineText: (id: string, t: string) => (calls.push(`lineText ${id}=${t}`), 'ok'),
  setLineNote: (id: string, t: string) => (calls.push(`lineNote ${id}=${t}`), 'ok'),
  setScanNote: (p: string, t: string) => (calls.push(`scanNote ${p}=${t}`), 'ok'),
  setPhotoCaption: (id: string, t: string) => (calls.push(`photoCaption ${id}=${t}`), 'ok'),
  setNoteTitle: (id: string, t: string) => (calls.push(`noteTitle ${id}=${t}`), 'ok'),
  setCaverNote: (id: string, t: string) => (calls.push(`caverNote ${id}=${t}`), 'ok'),
  setMeasureLabel: (id: string, t: string) => (calls.push(`measure ${id}=${t}`), 'ok'),
  scanNote: (p: string) => (p === 'a/p1.png' ? 'smudged' : ''),
};
type N = Subject<NoteData>;
const real = noteProp<N>(io, (s) => s.data, (k) => k === 'text' || k === 'sym-pit');
const station = (id: string, notes: { source: string; text: string }[], team = ''): N => ({ type: 'station', id, data: { station: { id, notes, team_note: team } } });
const wall = (id: string, note = ''): N => ({ type: 'drawn', id, data: { drawn: { kind: 'wall', text: '', note } } });
const label = (id: string, text = ''): N => ({ type: 'drawn', id, data: { drawn: { kind: 'sym-pit', text, note: 'ignored' } } });
const scan = (path: string): N => ({ type: 'scan', id: `t\tmap\t${path}`, data: { scan: { path } } });
const shotN = (id: string, note = ''): N => ({ type: 'shot', id, data: { shot: { note } } });

const mixed = [station('s1', [{ source: 'sh0', text: '' }]), wall('w1'), scan('a/p2.png'), label('l1'), shotN('h1')];
ok(commonProps(mixed, [real]).map((p) => p.id).join() === 'note', 'a station, a wall, a scan, a symbol and a shot share exactly the Note');
ok(commonProps([station('s2', []), wall('w2')], [real, tape]).map((p) => p.id).join() === 'note', 'a bare station and a wall share the Note');
ok(real.control === 'note', 'the Note is edited in a multi-line box, not a 200-character line');
ok(real.read(station('s3', [], 'team words')) === 'team words', 'a station with nothing written on it reads the team note');
ok(real.read(label('l2', 'P 19')) === 'P 19' && real.read(wall('w3', 'loose')) === 'loose', 'a symbol reads its words, a wall its note');
ok(real.read(scan('a/p1.png|#2')) === 'smudged' && scanPage('a/p1.png|#2') === 'a/p1.png', 'a scan reads the note of its page, any piece');
ok(sharedValue([wall('w4', 'same'), wall('w5', 'same')], real).value === 'same', 'equal notes are shown');
ok(sharedValue([wall('w6', 'one'), scan('a/p1.png')], real).various === true, 'notes that differ read VARIOUS');
ok(sharedValue([station('s4', []), wall('w7'), scan('b.png')], real).value === '', 'old caves with no notes read as empty, not VARIOUS');
calls.length = 0;
writeAll([station('s5', [{ source: 'sh9', text: 'old' }]), station('s6', []), wall('w8'), label('l3'), shotN('h2'), scan('a/p2.png|#3')], real, 'new');
ok(
  calls.join('|') === 'stationNote sh9=new|teamNote s6=new|lineNote w8=new|lineText l3=new|stationNote h2=new|scanNote a/p2.png=new',
  `one change writes to every object through its own door (got ${calls.join('|')})`,
);

// A photo: its Note is its caption (lib/note-prop.ts), and its Station moves it (lib/photo-props.ts)
const photoN = (id: string, caption = ''): N => ({ type: 'photo', id, data: { photo: { caption } } });
ok(real.read(photoN('p1', 'the squeeze')) === 'the squeeze', 'a photo reads its caption as its Note');
calls.length = 0;
writeAll([photoN('p2', 'old'), photoN('p3', 'new')], real, 'new');
ok(calls.join('|') === 'photoCaption p2=new', `a caption change goes to each photo that differs (got ${calls.join('|')})`);
ok(commonProps([photoN('p4'), station('s7', [])], [real]).map((p) => p.id).join() === 'note', 'a photo and a station share the Note');

import { photoStationProp, type PhotoData } from '../src/lib/photo-props.ts';
type P = Subject<PhotoData>;
const moved: string[] = [];
const stationP = photoStationProp<P>({ photoMove: (ids, st) => (moved.push(`${ids.join()}>${st}`), 'ok') }, (s) => s.data, () => [['A', 'A1'], ['B', 'A2']]);
const ph = (id: string, at: string | null): P => ({ type: 'photo', id, data: { station: at } });
ok(commonProps([ph('p1', 'A'), ph('p2', 'B')], [stationP]).length === 1, 'two photos share the Station setting');
ok(sharedValue([ph('p1', 'A'), ph('p2', 'B')], stationP).various, 'photos at different stations read VARIOUS');
ok(sharedValue([ph('p1', 'A'), ph('p3', 'A')], stationP).value === 'A', 'photos at one station show it');
ok(stationP.read(ph('p4', null)) === '', 'a waiting photo has no station yet');
writeAll([ph('p1', 'A'), ph('p2', 'B')], stationP, 'B');
ok(moved.join('|') === 'p1>B', 'only the photo not already there is moved');
ok(commonProps([ph('p1', 'A'), { type: 'station', id: 's', data: { station: null } }], [stationP]).length === 0, 'a station has no Station setting');

// A voice note: its Note is its title (lib/note-prop.ts); its Station moves it and its Text is the transcript (lib/voice-props.ts)
const voiceN = (id: string, title = ''): N => ({ type: 'voice', id, data: { voice: { title } } });
ok(real.read(voiceN('v1', 'Lead on the right')) === 'Lead on the right', 'a voice note reads its title as its Note');
calls.length = 0;
writeAll([voiceN('v2', 'old'), voiceN('v3', 'new')], real, 'new');
ok(calls.join('|') === 'noteTitle v2=new', `a title change goes to each note that differs (got ${calls.join('|')})`);
ok(commonProps([voiceN('v4'), photoN('p9')], [real]).map((p) => p.id).join() === 'note', 'a voice note and a photo share the Note');

import { caverNameProp, noteByProp, photoByProp, type CaverData, type PhotoByData } from '../src/lib/caver-props.ts';
import { voiceStationProp, voiceTextProp, type VoiceData } from '../src/lib/voice-props.ts';
type V = Subject<VoiceData>;
const vcalls: string[] = [];
const vio = {
  noteMove: (ids: string[], st: string) => (vcalls.push(`${ids.join()}>${st}`), 'ok'),
  setNoteText: (id: string, t: string) => (vcalls.push(`text ${id}=${t}`), 'ok'),
};
let transcribes = false;
const vStation = voiceStationProp<V>(vio, (s) => s.data, () => [['A', 'A1'], ['B', 'A2']]);
const vText = voiceTextProp<V>(vio, (s) => s.data, () => transcribes);
const vn = (id: string, at: string | null, text = ''): V => ({ type: 'voice', id, data: { station: at, text } });
ok(commonProps([vn('v1', 'A'), vn('v2', 'B')], [vStation]).length === 1, 'two notes share the Station setting');
ok(sharedValue([vn('v1', 'A'), vn('v2', 'B')], vStation).various, 'notes at different stations read VARIOUS');
writeAll([vn('v1', 'A'), vn('v2', 'B')], vStation, 'B');
ok(vcalls.join('|') === 'v1>B', 'only the note not already there is moved');
ok(vStation.read(vn('v3', null)) === '', 'a waiting note has no station yet');
ok(commonProps([vn('v1', 'A'), { type: 'station', id: 's', data: { station: null, text: '' } }], [vStation]).length === 0, 'a station has no voice-note Station');
ok(!vText.applies(vn('v1', 'A')), 'no transcript on this device and none kept: nothing about a transcript is shown');
ok(vText.applies(vn('v1', 'A', 'bat roost on the ceiling')), 'a transcript made on another phone is shown, and can be corrected');
transcribes = true;
ok(vText.applies(vn('v1', 'A')), 'a device that makes transcripts offers the Text');
vcalls.length = 0;
writeAll([vn('v1', 'A', 'old')], vText, 'corrected');
ok(vcalls.join('|') === 'text v1=corrected', 'the text is written through setNoteText');

const measureN = (id: string, label = ''): N => ({ type: 'measure', id, data: { measure: { label } } });
ok(real.read(measureN('m1', 'chamber')) === 'chamber', 'a measurement reads its label as its Note');
calls.length = 0;
writeAll([measureN('m2', 'old'), measureN('m3', 'hall')], real, 'hall');
ok(calls.join('|') === 'measure m2=hall', `a label change goes to each measurement that differs (got ${calls.join('|')})`);
ok(commonProps([measureN('m4'), photoN('p9')], [real]).map((p) => p.id).join() === 'note', 'a measurement and a photo share the Note');

// A caver: its Note is its note (lib/note-prop.ts), and its Name renames it (lib/caver-props.ts)
const caverN = (id: string, note = ''): N => ({ type: 'caver', id, data: { caver: { note } } });
ok(real.read(caverN('c1', 'rigs the drop')) === 'rigs the drop', 'a caver reads its note as its Note');
calls.length = 0;
writeAll([caverN('c2', 'old'), caverN('c3', 'new')], real, 'new');
ok(calls.join('|') === 'caverNote c2=new', `a note change goes to each caver that differs (got ${calls.join('|')})`);

type C = Subject<CaverData>;
const renamed: string[] = [];
const nameP = caverNameProp<C>({ caverRename: (id, n) => (renamed.push(`${id}=${n}`), 'ok') }, (s) => s.data);
const cv = (id: string, name: string): C => ({ type: 'caver', id, data: { name } });
ok(commonProps([cv('c1', 'Ana'), cv('c2', 'Ben')], [nameP]).length === 1, 'two cavers share the Name');
ok(sharedValue([cv('c1', 'Ana'), cv('c2', 'Ben')], nameP).various, 'cavers with different names read VARIOUS');
ok(nameP.write(cv('c1', 'Ana'), '  ').startsWith('error'), 'a caver cannot be renamed to nothing');
writeAll([cv('c1', 'Ana'), cv('c2', 'Ana Ruiz')], nameP, 'Ana Ruiz');
ok(renamed.join('|') === 'c1=Ana Ruiz', 'only the caver whose name differs is renamed');
ok(commonProps([cv('c1', 'Ana'), { type: 'station', id: 's', data: { name: '' } }], [nameP]).length === 0, 'a station has no caver Name');

// Who took a photo (lib/caver-props.ts): a choice of the cave's cavers, bulk-editable
type PB = Subject<PhotoByData>;
const credited: string[] = [];
const byP = photoByProp<PB>({ photoSetBy: (ids, c) => (credited.push(`${ids.join()}>${c}`), 'ok') }, (s) => s.data, () => [['c1', 'Ana Ruiz'], ['c2', 'Ben Ott']]);
const pic = (id: string, by: string | null): PB => ({ type: 'photo', id, data: { by } });
ok(sharedValue([pic('p1', 'c1'), pic('p2', 'c2')], byP).various, 'photos by different people read VARIOUS');
ok(byP.read(pic('p3', null)) === '', 'a photo nobody is credited with reads Not known');
writeAll([pic('p1', 'c1'), pic('p2', 'c2')], byP, 'c1');
ok(credited.join('|') === 'p2>c1', 'a bulk change credits only the photos that differ');
ok(byP.options!()[0][1] === 'Not known', 'Not known is a choice');
ok(commonProps([pic('p1', 'c1'), { type: 'station', id: 's', data: { by: null } }], [byP]).length === 0, 'a station has no By');

// Who recorded a voice note (lib/caver-props.ts): changeable, bulk-editable
const noted: string[] = [];
const nbP = noteByProp<PB>({ noteSetBy: (ids, c) => (noted.push(`${ids.join()}>${c}`), 'ok') }, (s) => s.data, () => [['c1', 'Ana Ruiz']]);
const vnote = (id: string, by: string | null): PB => ({ type: 'voice', id, data: { by } });
writeAll([vnote('v1', 'c1'), vnote('v2', null)], nbP, 'c1');
ok(noted.join('|') === 'v2>c1', 'a note credit goes only to the notes that differ');
ok(commonProps([pic('p1', 'c1')], [nbP]).length === 0, 'a photo has no voice note By');

// spec 2026-12-14-survey-drawn-registry: a setting for one thing at a time, VARIOUS from one thing, the group order
import { GROUPS, MIXED } from '../src/lib/properties.ts';
const nameOnly: Prop<S> = { ...note, id: 'name', group: 'Name', one: true };
ok(commonProps([st], [nameOnly, note]).map((p) => p.id).join() === 'name,note', 'one thing picked: a one-only setting is offered');
ok(commonProps([st, sh], [nameOnly, note]).map((p) => p.id).join() === 'note', 'two picked: a one-only setting is left out');
const someOfEach: Prop<S> = { ...note, id: 'mixed', read: (s) => (s.id === 'a' ? MIXED : 'x') };
ok(sharedValue([st], someOfEach).various && sharedValue([st], someOfEach).value === null, 'one thing that holds some of each reads VARIOUS');
ok(sharedValue([sh, sh2], someOfEach).value === 'x' && !sharedValue([sh, sh2], someOfEach).various, 'things that hold one value alike show it');
const at = (g: string) => (GROUPS as readonly string[]).indexOf(g);
ok(at('Name') >= 0 && at('Name') < at('Note'), 'Name comes before the Note');
ok(at('Lead') === at('Mark') + 1 && at('Trip') === at('Lead') + 1, 'Lead and Trip come after Mark');
ok(GROUPS[GROUPS.length - 1] === 'Info', 'Info is last');

// A station's Name, Lead mark and fixed point (lib/station-props.ts)
import { nearProps, stationProps, UNMARKED_LEAD, type NearWalls, type StationData } from '../src/lib/station-props.ts';
type SD = Subject<StationData>;
// the near reading of a side read twice (2.5/10): a ledge left or right, an overhang up or down
type NW = Subject<NearWalls | null>;
const nCalls: string[] = [];
const nears = nearProps<NW>((s) => s.data, (s, patch) => (nCalls.push(`${s.id} ${JSON.stringify(patch)}`), 'ok'));
const nw = (id: string, w: Partial<NearWalls> | null): NW => ({ type: 'station', id, data: w && { left: null, right: null, up: null, down: null, ...w } });
ok(commonProps([nw('n1', { left: 10, up: 14 })], nears).map((p) => p.label).join() === 'Left ledge,Up overhang', 'only a side with a full extent can have a near reading');
ok(commonProps([nw('n2', null)], nears).length === 0, 'a station that holds no dimensions has none');
ok(sharedValue([nw('n1', { left: 10, left_near: 0 }), nw('n2', { left: 9, left_near: 0 })], nears[0]).value === 0, 'zero is a near reading, and shared');
ok(sharedValue([nw('n1', { left: 10, left_near: 2 }), nw('n2', { left: 9 })], nears[0]).various, 'one ledge and one plain wall read VARIOUS');
ok(writeAll([nw('n1', { left: 10 }), nw('n2', { left: 9, left_near: 2.5 })], nears[0], 2.5) === 'ok' && nCalls.join('|') === 'n1 {"left_near":2.5}', 'a change goes to each that differs, that side only');
ok(nears[0].write(nw('n3', { left: 2 }), 2).startsWith('error') && nCalls.length === 1, 'a near reading at the full extent is refused');
ok(nears[0].write(nw('n3', { left: 2, left_near: 1 }), null) === 'ok', 'and it can be cleared');
const sCalls: string[] = [];
const sio = {
  renameStation: (id: string, n: string) => (sCalls.push(`name ${id}=${n}`), n === 'A2' ? 'error: another station is already called A2' : 'ok'),
  setStationStatus: (id: string, v: string) => (sCalls.push(`status ${id}=${v}`), 'ok'),
  setStationAssigned: (id: string, v: string) => (sCalls.push(`who ${id}=${v}`), 'ok'),
  setStationTeamNote: (id: string, v: string) => (sCalls.push(`team ${id}=${v}`), 'ok'),
};
const [nameS, statusS, whoS, teamS, fixE, fixN, fixZ] = stationProps<SD>(sio, (s) => s.data, (m) => `${m.toFixed(1)} m`);
const stn = (id: string, o: Partial<StationData> = {}): SD => ({ type: 'station', id, data: { label: id.toUpperCase(), status: '', assigned: '', team_note: '', kinds: [], fixed: null, ...o } });
ok(commonProps([stn('a1')], [nameS, statusS]).map((p) => p.id).join() === 'station.name,station.status', 'one station: Name and Status');
ok(commonProps([stn('a1'), stn('a2')], [nameS, statusS]).map((p) => p.id).join() === 'station.status', 'two stations: no Name');
ok(nameS.write(stn('a1'), 'A2').startsWith('error'), 'a taken name is refused');
ok(sharedValue([stn('a', { status: 'open' }), stn('b', { status: 'pushed' }), stn('c')], statusS).various, 'Status reads VARIOUS for three differing stations');
ok(statusS.read(stn('d', { kinds: ['lead'] })) === UNMARKED_LEAD && statusS.options!([stn('d', { kinds: ['lead'] })]).some(([v, l]) => v === UNMARKED_LEAD && l === 'open (a lead)'), 'an unmarked lead reads open (a lead)');
ok(statusS.options!([stn('d2')])[0][1] === '—' && statusS.read(stn('d2')) === '', 'no mark reads —');
ok(!statusS.options!([stn('d2')]).some(([v]) => v === UNMARKED_LEAD), 'a station that is not a lead is not offered open (a lead)');
ok(!statusS.options!([stn('d', { kinds: ['lead'] }), stn('d2')]).some(([v]) => v === UNMARKED_LEAD), 'nor is a pick where only some are leads');
ok(statusS.options!([stn('d', { kinds: ['lead'] }), stn('d3', { kinds: ['lead', 'junction'] })]).some(([v]) => v === UNMARKED_LEAD), 'every picked station a lead: offered');
sCalls.length = 0;
writeAll([stn('e', { assigned: 'Ana' })], statusS, 'pushed');
ok(sCalls.join('|') === 'status e=pushed', `a Status write changes the status only; Who is left as stored (got ${sCalls.join('|')})`);
sCalls.length = 0;
statusS.write(stn('f', { status: 'open', kinds: ['lead'] }), UNMARKED_LEAD);
ok(sCalls.join() === 'status f=', 'choosing open (a lead) clears the mark');
sCalls.length = 0;
writeAll([stn('g', { assigned: 'Ana' }), stn('h')], whoS, 'Ana');
writeAll([stn('i')], teamS, 'tight but goes');
ok(sCalls.join('|') === 'who h=Ana|team i=tight but goes', `Who and Team note go through their own doors (got ${sCalls.join('|')})`);
const fixedAt = stn('j', { fixed: [1204.6, 3377, -2.5] });
ok(!fixE.applies(stn('k')) && fixE.applies(fixedAt) && fixN.applies(fixedAt), 'Fixed rows only on a fixed station');
ok(fixE.read(fixedAt) === '1204.6 m' && fixN.read(fixedAt) === '3377.0 m' && fixZ.read(fixedAt) === '-2.5 m', 'fixed coordinates as words in the unit');
ok(fixZ.read(stn('l', { fixed: [0, 0, 3] })) === '+3.0 m', 'an elevation above the datum reads with its sign');
ok(fixE.control === 'info' && fixE.write(fixedAt, 1).startsWith('error'), 'read only: no coordinate entry');

// A shot's Class and read-only Kind, Decl. and Sweep (lib/shot-props.ts)
import { shotProps, type ShotData } from '../src/lib/shot-props.ts';
type SHD = Subject<ShotData>;
const cls: string[] = [];
const [classS, kindS, declS, sweepS] = shotProps<SHD>({ setShotClass: (id: string, c: string) => (cls.push(`${id}=${c}`), 'ok') }, (s) => s.data);
const shotD = (id: string, o: Partial<ShotData> = {}): SHD => ({ type: 'shot', id, data: { splay: false, class: '', declination: null, applied_declination: null, sweep: null, ...o } });
ok(classS.options!().map(([v]) => v).join() === ',feature,ridge,generic,backsight' && classS.options!()[0][1] === 'None', 'Class: None, then the four');
writeAll([shotD('s1', { class: 'ridge' }), shotD('s2')], classS, 'ridge');
ok(cls.join() === 's2=ridge', 'a class goes to each shot that differs');
ok(classS.group === 'Flags', 'Class is in Flags');
ok(kindS.read(shotD('s3')) === 'Leg' && kindS.read(shotD('s4', { splay: true })) === 'Splay', 'Kind reads Leg or Splay');
ok(declS.read(shotD('s5', { applied_declination: 4 })) === '+4.0° (trip)', "the trip's declination");
ok(declS.read(shotD('s6', { declination: -2.5, applied_declination: -2.5 })) === '-2.5° (own)', 'its own declination');
ok(declS.read(shotD('s7')) === null, 'no declination at all reads as nothing');
const inSweep = shotD('s9', { splay: true, sweep: { first: 'x', index: 1, count: 24, at: 'B23' } });
ok(!sweepS.applies(shotD('s8', { splay: true })) && sweepS.applies(inSweep) && sweepS.read(inSweep) === '1 of 24 at B23', 'Sweep only for a splay taken in a sweep');
ok(commonProps([shotD('a'), { type: 'station', id: 'st', data: shotD('z').data }], [classS]).length === 0, 'a station has no Class');

// A symbol's Symbol and a line's All stretches (lib/line-props.ts)
import { straightProp, straightState, symbolKindProp, type LineData } from '../src/lib/line-props.ts';
type L = Subject<LineData>;
const lc: string[] = [];
const lio = {
  setLineKind: (id: string, k: string) => (lc.push(`kind ${id}=${k}`), 'ok'),
  setLineStraight: (id: string, f: string) => (lc.push(`straight ${id}=${f}`), 'ok'),
};
const isStamp = (k: string) => k.startsWith('sym-') || k === 'text' || k === 'callout';
const strP = straightProp<L>(lio, (s) => s.data, isStamp);
const symP = symbolKindProp<L>(lio, (s) => s.data, () => [['sym-pit', 'Pit'], ['sym-column', 'Column']]);
const ln = (id: string, o: Partial<LineData> = {}): L => ({ type: 'drawn', id, data: { kind: 'wall', straight: '', points: 4, closed: false, ...o } });
ok(straightState(ln('a').data) === 'curved', 'no flags: curved');
ok(straightState(ln('b', { straight: '1110' }).data) === 'straight', 'every stretch of an open line straight (the last point leads nowhere)');
ok(straightState(ln('c', { straight: '1000' }).data) === 'mixed', 'some of each');
ok(straightState(ln('d', { straight: '1110', closed: true }).data) === 'mixed', 'a closed line also has the stretch back to its start');
ok(straightState(ln('e', { straight: '11' }).data) === 'curved', 'flags that do not fit the points count as none');
ok(sharedValue([ln('f', { straight: '1000' })], strP).various, 'one line with some of each reads VARIOUS');
ok(sharedValue([ln('g'), ln('h', { straight: '1111' })], strP).various, 'a curved and a straight line read VARIOUS');
ok(sharedValue([ln('i', { straight: '1111' }), ln('j', { straight: '1110' })], strP).value === 'straight', 'two straight lines read Straight');
lc.length = 0;
writeAll([ln('k', { straight: '1000' }), ln('l', { points: 3 })], strP, 'straight');
ok(lc.join('|') === 'straight k=1111|straight l=111', `Straight writes one 1 per point (got ${lc.join('|')})`);
lc.length = 0;
writeAll([ln('m', { straight: '1111' })], strP, 'curved');
ok(lc.join() === 'straight m=', 'Curved clears every flag');
ok(!strP.applies(ln('n', { kind: 'sym-pit' })) && !strP.applies(ln('o', { kind: 'callout' })) && strP.applies(ln('p', { kind: 'fill-sand' })), 'All stretches: lines and areas, not symbols, texts or leaders');
ok(symP.applies(ln('q', { kind: 'sym-pit' })) && !symP.applies(ln('r')) && !symP.applies(ln('s', { kind: 'text' })), 'Symbol applies only to symbols');
lc.length = 0;
writeAll([ln('t', { kind: 'sym-pit' })], symP, 'sym-column');
ok(lc.join() === 'kind t=sym-column', 'a symbol swap changes only its kind');
ok(symP.write(ln('u', { kind: 'sym-pit' }), 'wall').startsWith('error'), 'a symbol cannot become a line');

// One Trip for shots, drawn things, photos and voice notes (lib/trip-prop.ts)
import { tripLabel, tripProp } from '../src/lib/trip-prop.ts';
type TS = Subject<{ trip: string | null }>;
const tc: string[] = [];
const tio = {
  photoSetTrip: (ids: string[], t: string) => (tc.push(`photo ${ids.join()}=${t}`), 'ok'),
  noteSetTrip: (ids: string[], t: string) => (tc.push(`note ${ids.join()}=${t}`), 'ok'),
  moveShotToTrip: (id: string, t: string) => (tc.push(`shot ${id}=${t}`), 'ok'),
  setLineTrip: (id: string, t: string) => (tc.push(`line ${id}=${t}`), 'ok'),
};
const tripT = tripProp<TS>(tio, (s) => s.data.trip, () => [{ id: 't1', name: 'Lower Pitfall', date: 'Nov 29' }, { id: 't2', name: '', date: '' }]);
const thing = (type: TS['type'], id: string, trip: string | null): TS => ({ type, id, data: { trip } });
ok(commonProps([thing('shot', 's1', 't1'), thing('drawn', 'w1', 't1')], [tripT]).length === 1 && sharedValue([thing('shot', 's1', 't1'), thing('drawn', 'w1', 't1')], tripT).value === 't1', 'a shot and a wall share one Trip');
ok(commonProps([thing('shot', 's', 't1'), thing('photo', 'p', 't1'), thing('voice', 'v', null), thing('drawn', 'w', null)], [tripT]).length === 1, 'shots, drawings, photos and voice notes all have it');
ok(commonProps([thing('station', 'x', null)], [tripT]).length === 0, 'a station has no Trip');
tc.length = 0;
writeAll([thing('shot', 's1', 't1'), thing('drawn', 'w1', null), thing('photo', 'p1', 't1'), thing('voice', 'v1', 't2')], tripT, 't2');
ok(tc.join('|') === 'shot s1=t2|line w1=t2|photo p1=t2', `each goes through its own door; one already there is left (got ${tc.join('|')})`);
ok(tripT.read(thing('drawn', 'w2', null)) === '' && tripT.options!([thing('drawn', 'w2', null)])[0][1] === '(none)', 'a drawing with no trip reads (none)');
ok(!tripT.options!([thing('shot', 's1', 't1'), thing('drawn', 'w1', 't1')]).some(([v]) => v === ''), 'shots and drawings on trips are not offered (none)');
ok(tripT.options!([thing('shot', 's1', 't1'), thing('photo', 'p1', 't1')])[0][1] === '(none)', 'a picked photo offers (none)');
ok(tripT.options!([thing('voice', 'v1', 't1')])[0][1] === '(none)', 'so does a voice note');
ok(tripT.write(thing('drawn', 'w3', 't1'), '').startsWith('error') && tripT.write(thing('shot', 's3', 't1'), '').startsWith('error'), 'a shot or a drawing cannot be set back to no trip');
tc.length = 0;
tripT.write(thing('photo', 'p4', 't1'), '');
ok(tc.join() === 'photo p4=', 'a photo can be on no trip');
ok(tripLabel({ id: 't1', name: 'Lower Pitfall', date: 'Nov 29' }) === 'Nov 29 · Lower Pitfall' && tripLabel({ id: 't2', name: '', date: '' }) === 'Trip', 'trip labels');

// spec 2026-12-14-trips-scans-registry: one call for many, totals, tick lists, teams, words after a change
import { addToAll, applyAll, applyTick, multiState, removeFromAll, teamChips, tickAll, type TeamPerson } from '../src/lib/properties.ts';
const many: string[] = [];
const allAtOnce: Prop<S> = { ...note, id: 'many', control: 'toggle', read: (s) => s.data.note === 'y', write: () => 'error: one at a time', writeMany: (subs, v) => (many.push(`${subs.map((s) => s.id).join('+')}=${v}`), 'ok') };
ok(writeAll([st, sh, sh2], allAtOnce, true) === 'ok' && many.join('|') === 'a+b=true', `one call for every thing that differs (got ${many.join('|')})`);
many.length = 0;
ok(writeAll([sh2], allAtOnce, true) === 'ok' && many.length === 0, 'nothing differs: no call');
const shotsIn: Prop<S> = { ...note, id: 'shots', control: 'info', read: (s) => s.data.tape ?? 0, write: () => 'error: read only', total: (subs) => `${subs.reduce((n, s) => n + (s.data.tape ?? 0), 0)} in all` };
ok(shotsIn.total!([sh, sh2]) === '6 in all', 'a total for several');
// a tick list: which trips a page goes with
const linksOf = new Map<string, Set<string>>([['pa', new Set(['t1'])], ['pb', new Set(['t1', 't2'])]]);
const ticks: string[] = [];
const tripsOf: Prop<S> = {
  ...note,
  id: 'trips',
  control: 'multi',
  options: () => [['t1', 'One'], ['t2', 'Two']],
  read: (s) => [...linksOf.get(s.id)!].sort().join(),
  has: (s, o) => linksOf.get(s.id)!.has(o),
  tick: (s, o, on) => (ticks.push(`${on ? '+' : '-'}${s.id}:${o}`), 'ok'),
  write: () => 'error: tick them',
  done: (subs, v) => (String(v).startsWith('-') ? `took ${subs.length} off` : ''),
};
const pA: S = { type: 'scanpage', id: 'pa', data: { note: '' } };
const pB: S = { type: 'scanpage', id: 'pb', data: { note: '' } };
ok(multiState([pA, pB], tripsOf, 't1').on === 2 && multiState([pA, pB], tripsOf, 't2').on === 1 && multiState([pA, pB], tripsOf, 't2').of === 2, 'how many hold each option');
ok(tickAll([pA, pB], tripsOf, 't2', true) === 'ok' && ticks.join() === '+pa:t2', 'ticking adds only where it is missing');
ticks.length = 0;
const untick = applyTick([pA, pB], tripsOf, 't1', false);
ok(ticks.join() === '-pa:t1,-pb:t1' && untick.said === 'took 2 off', `unticking takes it off each, with words (got ${ticks.join()} / ${untick.said})`);
// words after a change, read before it
const saying: Prop<S> = { ...note, id: 'saying', done: (subs, v) => `set ${subs.length} to ${v}` };
ok(applyAll([st, sh2], saying, 'y').said === 'set 2 to y', 'the words of a change that went through');
ok(applyAll([sh2], saying, 'y').said === '', 'nothing changed: no words');
// teams of several trips
const teamsOf = new Map<string, TeamPerson[]>([
  ['t1', [{ caver: 'ana', name: 'Ana Ruiz', role: 'book', written: false }, { caver: 'ben', name: 'Ben Cole', role: '', written: false }]],
  ['t2', [{ caver: 'ana', name: 'Ana Ruiz', role: 'point', written: false }]],
  ['t3', [{ caver: 'ana', name: 'Ana Ruiz', role: 'book', written: false }, { caver: 'cat', name: 'Cat Diaz', role: '', written: true }]],
]);
const tcalls: string[] = [];
const teamP: Prop<S> = {
  ...note,
  id: 'team',
  group: 'Team',
  control: 'team',
  read: () => null,
  write: () => 'error: use the chips',
  team: { list: (s) => teamsOf.get(s.id) ?? [], add: (s, who) => (tcalls.push(`+${s.id}:${who.caver ?? who.name}`), 'ok'), remove: (s, c) => (tcalls.push(`-${s.id}:${c}`), 'ok') },
};
const T = (id: string): S => ({ type: 'trip', id, data: { note: '' } });
const three = [T('t1'), T('t2'), T('t3')];
const chips = teamChips(three, teamP);
ok(chips.map((c) => `${c.name}:${c.on}/${c.of}:${c.role}`).join('|') === 'Ana Ruiz:3/3:null|Ben Cole:1/3:|Cat Diaz:1/3:', `everyone on any trip, on how many, a differing role is null (got ${chips.map((c) => `${c.name}:${c.on}/${c.of}:${c.role}`).join('|')})`);
ok(chips.find((c) => c.caver === 'cat')!.written && !chips.find((c) => c.caver === 'ana')!.written, 'a name only written on a trip stays grey');
ok(addToAll(three, teamP, { caver: 'ben' }) === 'ok' && tcalls.join() === '+t2:ben,+t3:ben', 'add to all skips trips that have them');
tcalls.length = 0;
addToAll([T('t1'), T('t2')], teamP, { name: 'ana  RUIZ' });
ok(tcalls.length === 0, 'a typed name matches with case and spaces ignored');
removeFromAll(three, teamP, 'ben');
ok(tcalls.join() === '-t1:ben', 'remove from all takes them off only where they are');
ok(['Trip', 'Team', 'Start', 'Page', 'Sketch', 'Fit', 'Scan'].map(at).every((x, i, a) => x >= 0 && (i === 0 || x === a[i - 1] + 1)), 'Team, Start, Page, Sketch and Fit come between Trip and Scan');

// A scan page keeps its page's Note; a trip and a member have none (spec 2026-12-14-trips-scans-registry decisions 7, 27)
const pageN = (path: string): N => ({ type: 'scanpage', id: path, data: { scan: { path } } });
ok(real.read(pageN('a/p1.png')) === 'smudged', 'a scan page reads its own note');
calls.length = 0;
writeAll([pageN('a/p3.png')], real, 'seen');
ok(calls.join() === 'scanNote a/p3.png=seen', 'a scan page writes its own note');
ok(!real.applies({ type: 'trip', id: 't', data: {} }) && !real.applies({ type: 'member', id: 'm', data: {} }), 'a trip and a member have no Note');

// spec 2026-12-14-sheets-frames-registry: greyed settings, the sheet groups, no Note on sheets and the halo
import { disabledWhy } from '../src/lib/properties.ts';
const p4locked: Prop<S> = { ...note, id: 'locked', disabled: (s) => (s.data.note === 'x' ? 'Locked' : null) };
ok(disabledWhy([st, sh], p4locked) === 'Locked', 'every picked thing gives a reason: greyed, with that reason');
ok(disabledWhy([st, sh2], p4locked) === null, 'one of them can change: not greyed');
ok(disabledWhy([], p4locked) === null && disabledWhy([st], note) === null, 'nothing picked, or no rule: not greyed');
const p4at = (g: string) => (GROUPS as readonly string[]).indexOf(g);
ok(
  ['Frame', 'Sections', 'Paper', 'Shows', 'Title block', 'Halo'].every((g, i) => p4at(g) === p4at('Leader') + 1 + i) && p4at('Dimensions') === p4at('Halo') + 1,
  'the sheet groups come after Leader, before Dimensions',
);
const p4note = noteProp(io, (s) => s.data as NoteData, () => false);
ok(
  ['viewframe', 'sectiongrid', 'sheet', 'halo'].every((type) => !p4note.applies({ type, id: 'x', data: {} } as Subject)) && p4note.applies({ type: 'station', id: 'a', data: {} }),
  'viewframes, grids, sheets and the halo have no Note',
);

// spec 2026-12-14-sheets-frames-registry: the sheet helpers, and the title fields as the Rust list has them
import { readFileSync } from 'node:fs';
import { FAMILIES, TITLE_FIELDS, familyState, gridName, ratioText, scaleKey, splitFrame, withFamily } from '../src/lib/sheet-props.ts';
const p4rust = readFileSync(new URL('../../../crates/cave-sheet/src/title.rs', import.meta.url), 'utf8');
const p4list = p4rust.slice(p4rust.indexOf('pub const FIELDS'), p4rust.indexOf('];', p4rust.indexOf('pub const FIELDS')));
const p4fields = [...p4list.matchAll(/id: "(\w+)",[\s\S]*?linked: (true|false)/g)].map((m) => `${m[1]}:${m[2]}`).filter((x) => !x.startsWith('sheetNumber:'));
ok(p4fields.join() === TITLE_FIELDS.map((f) => `${f.id}:${f.linked}`).join(), `the title fields follow cave_sheet::title::FIELDS (got ${p4fields.join()})`);
ok(TITLE_FIELDS.filter((f) => f.ribbon).map((f) => f.id).join() === 'caveName,location,surveyedBy,date', 'four title fields on the ribbon');
ok(FAMILIES.length === 8 && FAMILIES.map((f) => f.face).join() === 'Walls,Centre,Lines,Passage,Geology,Notes,Symbols,Other', 'eight Shows buttons, in order');
ok(familyState([], ['wall', 'ledge']) === true && familyState(['wall', 'ledge', 'x'], ['wall', 'ledge']) === false && familyState(['wall'], ['wall', 'ledge']) === MIXED, 'a family is shown, hidden, or some of each');
ok(familyState(['x'], []) === true, 'a family with no kinds reads shown');
ok(withFamily(['x', 'wall'], ['wall', 'ledge'], true).join() === 'x' && withFamily(['x'], ['wall', 'ledge'], false).join() === 'x,wall,ledge', 'showing or hiding a family leaves other kinds alone');
ok(scaleKey(20) === '20' && scaleKey(20.0000000001) === '20' && ratioText(20) === '1:240' && ratioText(1000 / 12) === '1:1000', 'scales as keys and as 1:N');
ok(gridName('sections-3') === 'Section grid 3' && gridName('odd') === 'Section grid odd', 'a grid is named by its number');
ok(splitFrame('sheet-1|frame-2|x').join() === 'sheet-1,frame-2|x', 'a frame pick id is its sheet, then the frame');

// The rock halo kept in the cave (lib/halo-props.ts)
import { HALO_DEFAULT, deviceHalo, fadeWords, haloProps } from '../src/lib/halo-props.ts';
const hCalls: string[] = [];
const hio = { setHalo: (f: 'show' | 'reach' | 'fade', v: number) => (hCalls.push(`${f}=${v}`), 'ok') };
const [hShow, hReach, hFade] = haloProps<Subject>(hio, (m) => `${Math.round(m / 0.3048)} ft`);
const [, hReachM] = haloProps<Subject>(hio, (m) => `${m} m`);
const haloS = (o: Partial<typeof HALO_DEFAULT> = {}): Subject => ({ type: 'halo', id: 'halo', data: { ...HALO_DEFAULT, ...o } });
ok(commonProps([haloS()], [hShow, hReach, hFade]).length === 3 && !hShow.applies({ type: 'station', id: 'a', data: {} }), 'the halo has Show, Distance and Fade; nothing else does');
ok(hReach.format!(6) === '20 ft' && hReachM.format!(6) === '6 m', 'Distance reads in the View tab unit, feet or metres');
ok(fadeWords(0.2) === 'holds, then drops' && fadeWords(0.5) === 'even' && fadeWords(0.9) === 'quick, long tail' && hFade.format === fadeWords, 'Fade reads in words');
ok(disabledWhy([haloS({ show: false })], hReach) !== null && disabledWhy([haloS()], hReach) === null, 'Distance and Fade are greyed while the halo is off');
hCalls.length = 0;
writeAll([haloS()], hReach, 12);
writeAll([haloS()], hShow, false);
ok(hCalls.join() === 'reach=12,show=0', `each setting is one write (got ${hCalls.join()})`);
ok(deviceHalo({}) === null && deviceHalo({ halo: true, haloReach: 6, haloFade: 0.5 }) === null, 'a device on the defaults has nothing to copy in');
ok(JSON.stringify(deviceHalo({ haloReach: 15 })) === JSON.stringify({ show: true, reach: 15, fade: 0.5 }), 'a changed distance is copied in with the rest');
ok(JSON.stringify(deviceHalo({ halo: false, haloFade: 'x' })) === JSON.stringify({ show: false, reach: 6, fade: 0.5 }), 'an unreadable value reads as the default');

// A viewframe's settings (lib/sheet-props.ts frameProps)
import { frameProps, type FrameData } from '../src/lib/sheet-props.ts';
const fCalls: string[] = [];
const fio = { sheetSetFrame: (sheet: string, frame: string, e: object) => (fCalls.push(`${sheet}|${frame} ${JSON.stringify(e)}`), 'ok') };
const fKinds: Record<string, string[]> = { walls: ['L-pw'], centreline: ['L-cl'], Linework: ['L-wall', 'L-ledge'], symbols: ['L-symfam-a', 'L-symfam-b'] };
const fprops = frameProps<Subject>(fio, () => [[20, '1" = 20 ft'], [50, '1" = 50 ft']], (k) => fKinds[k] ?? []);
const fp = (id: string) => fprops.find((p) => p.id === id)!;
const frameS = (id: string, o: Partial<FrameData['frame']> = {}, group = ''): Subject => ({ type: 'viewframe', id: `s1|${id}`, data: { sheet: 's1', sheetName: 'Sheet 1', group, frame: { id, feet_per_inch: 50, twist: 0, locked: false, hidden: [], label: '', shows: '', ...o } } });
const fMain = frameS('main');
const fDetail = frameS('d', { feet_per_inch: 20 });
ok(sharedValue([fMain, fDetail], fp('frame.scale')).various, 'two frames with different scales read VARIOUS');
fCalls.length = 0;
writeAll([fMain, fDetail], fp('frame.ratio'), '1:120');
ok(fCalls.join('|') === 's1|main {"feet_per_inch":10}|s1|d {"feet_per_inch":10}', `one typed scale sets both (got ${fCalls.join('|')})`);
ok(fp('frame.ratio').write(fMain, 'junk').startsWith('error'), 'a scale that is not one is refused');
ok(!commonProps([fMain, fDetail], fprops).some((p) => p.id === 'frame.label') && commonProps([fMain], fprops).some((p) => p.id === 'frame.label'), 'Label only for one frame');
fCalls.length = 0;
const fOut = frameS('o', { label_at: 'bottom-right-out' });
ok(fp('frame.labelSpot').read(fMain) === 'top-left' && fp('frame.labelOut').read(fMain) === 'in', 'an old frame reads Label at Top left, Inside');
ok(fp('frame.labelSpot').read(fOut) === 'bottom-right' && fp('frame.labelOut').read(fOut) === 'out', 'a stored place reads back as spot and side');
writeAll([fOut, fMain], fp('frame.labelSpot'), 'top-center');
ok(fCalls.join('|') === 's1|o {"label_at":"top-center-out"}|s1|main {"label_at":"top-center"}', `Label at keeps each frame's side (got ${fCalls.join('|')})`);
fCalls.length = 0;
writeAll([fOut], fp('frame.labelOut'), 'in');
ok(fCalls.join('|') === 's1|o {"label_at":"bottom-right"}', `Label side keeps the spot (got ${fCalls.join('|')})`);
const fLocked = frameS('k', { locked: true });
ok(!!disabledWhy([fLocked], fp('frame.scale'))?.startsWith('Locked') && disabledWhy([fLocked, fMain], fp('frame.scale')) === null, 'a locked frame greys Scale; with an unlocked one picked too it does not');
fCalls.length = 0;
writeAll([fLocked, fMain], fp('frame.twist'), 15);
ok(fCalls.join('|') === 's1|main {"twist":15}', `a mixed pick skips the locked frame (got ${fCalls.join('|')})`);
ok(fp('frame.scale').hint!([fLocked, fMain])?.text === '1 locked frame keeps its scale and twist.', 'and says so');
// the Shows buttons are VP Show of their families' layers in that frame
const fPart = frameS('p', { layers: { 'L-wall': { show: false }, 'L-pw': { color: '#ff0000' } } });
ok(fp('frame.shows.Linework').read(fPart) === MIXED && sharedValue([fPart], fp('frame.shows.Linework')).various, 'a family partly hidden reads VARIOUS');
ok(fp('frame.shows.walls').read(fPart) === true, 'a VP colour alone leaves Walls shown');
fCalls.length = 0;
writeAll([fPart], fp('frame.shows.Linework'), true);
ok(fCalls.join() === 's1|p {"layers":{"L-wall":{"show":null},"L-ledge":{"show":null}}}', `pressing it clears VP Show on all its layers (got ${fCalls.join()})`);
fCalls.length = 0;
writeAll([fMain], fp('frame.shows.symbols'), false);
ok(fCalls.join() === 's1|main {"layers":{"L-symfam-a":{"show":false},"L-symfam-b":{"show":false}}}', `Symbols off: VP Show off on every symbol family (got ${fCalls.join()})`);
ok(fp('frame.shows.symbols').read(frameS('q', { layers: { 'L-symfam-a': { show: false }, 'L-symfam-b': { show: false } } })) === false, 'all of them off reads off');
const fCell = frameS('c', { shows: 'section:abc', feet_per_inch: 10 }, 'sections-2');
ok(commonProps([fCell], fprops).map((p) => p.id).join() === 'frame.locked,cell.lrud,cell.mark,cell.scale,cell.twist,cell.grid', 'a section cell: Lock, its own Shows and Info');
ok(fp('cell.scale').read(fCell) === '1:120' && fp('cell.grid').read(fCell) === 'Section grid 2' && !fp('cell.mark').hint, 'its scale and grid read-only; no note under a cell');
ok(commonProps([fMain, fCell], fprops).map((p) => p.id).join() === 'frame.locked', 'a frame and a cell share Lock');
ok(fp('frame.scale').options!([fMain, frameS('x', { feet_per_inch: 250 / 12 })]).some(([, l]) => l === '1:250 (custom)'), 'an unlisted scale is offered as custom');
{
  // a profile frame's Run: the cave's runs to choose from, written through the frame door with `run`
  const rio = { ...fio, profileRuns: (adjusted: boolean) => (adjusted ? [{ key: 'A', stations: 12, length: 90, tie: null }, { key: 'B2', stations: 1, length: 4, tie: 'A3' }] : []) };
  const rprops = frameProps<Subject>(rio, () => [[20, '1" = 20 ft']], () => []);
  const run = rprops.find((p) => p.id === 'frame.run')!;
  const fProf = frameS('profile-1', { shows: 'profile:A' });
  const fGone = frameS('profile-2', { shows: 'profile:Z' });
  ok(run.applies(fProf) && !run.applies(fMain) && !run.applies(fCell) && !run.applies(frameS('i', { shows: 'inset' })), 'Run applies only to profile frames');
  ok(run.read(fProf) === 'A' && sharedValue([fProf, fGone], run).various, 'it reads the frame\'s run');
  ok(JSON.stringify(run.options!([fProf, fGone])) === JSON.stringify([['A', 'A · 12 stations'], ['B2', 'B2 · 1 station'], ['Z', 'Z (not in the cave now)']]), `runs from the engine, a gone one kept (got ${JSON.stringify(run.options!([fProf, fGone]))})`);
  fCalls.length = 0;
  writeAll([fProf], run, 'B2');
  ok(fCalls.join() === 's1|profile-1 {"run":"B2"}', `one frame-door write with run (got ${fCalls.join()})`);
  ok(run.write(fProf, '').startsWith('error'), 'no run is refused');
  ok(!fprops.find((p) => p.id === 'frame.run')!.options!([fProf]).some(([k]) => k === 'B2'), 'with no runs to ask, only the held run is offered');
}

// A section grid's settings and the title block words (lib/sheet-props.ts gridProps, titleProps)
import { gridProps, titleProps } from '../src/lib/sheet-props.ts';
const gCalls: string[] = [];
const gprops = gridProps<Subject>({ sheetGridSet: (g: string, p: object) => (gCalls.push(`${g} ${JSON.stringify(p)}`), 'ok') }, () => ['ANSI B -- 17 x 11'], () => [[20, '1" = 20 ft']], () => [['t1', 'Trip 1'], ['t2', 'Trip 2']], () => ['st1', 'st2']);
const gp = (id: string) => gprops.find((p) => p.id === id)!;
const gridS = (group: string, o: object = {}, values: object = {}): Subject => ({
  type: 'sectiongrid',
  id: group,
  data: { group, params: { kind: 'sections', group, paper: 'ANSI B -- 17 x 11', turned: false, feet_per_inch: 0, metric: false, mode: 'all', trip: '', stations: [], hidden: [], title: true, values, ...o }, sheets: 1, cells: 2, values, shown: { caveName: 'Pitfall Cave' } },
});
ok(disabledWhy([gridS('g1')], gp('grid.trip')) !== null && disabledWhy([gridS('g1', { mode: 'trip', trip: 't1' })], gp('grid.trip')) === null, 'Trip is greyed unless By trip');
gCalls.length = 0;
writeAll([gridS('g1')], gp('grid.mode'), 'trip');
ok(gCalls.join() === 'g1 {"mode":"trip","trip":"t1"}', `By trip with no trip takes the first (got ${gCalls.join()})`);
gCalls.length = 0;
writeAll([gridS('g1')], gp('grid.mode'), 'pick');
ok(gCalls.join() === 'g1 {"mode":"pick","stations":["st1","st2"]}', 'Picked starts from the stations shown now');
ok(gp('grid.scale').read(gridS('g1')) === '0' && gp('grid.scale').options!([gridS('g1')])[0].join() === '0,Best fit', 'scale 0 is Best fit');
gCalls.length = 0;
writeAll([gridS('g1'), gridS('g2', { hidden: ['lrud'] })], gp('grid.show.lrud'), false);
ok(gCalls.join('|') === 'g1 {"hidden":["lrud"]}', 'a change to several grids goes to each that differs');
const tCalls: string[] = [];
const tprops = titleProps<Subject>({ sheetSetTitle: (s: string, f: string, t: string) => (tCalls.push(`sheet ${s} ${f}=${t}`), 'ok'), sheetGridSetTitle: (g: string, f: string, t: string) => (tCalls.push(`grid ${g} ${f}=${t}`), 'ok') });
const tp = (id: string) => tprops.find((p) => p.id === `title.${id}`)!;
const tLinked = gridS('g1');
ok(tp('caveName').read(tLinked) === '' && tp('caveName').placeholder!([tLinked]) === 'Pitfall Cave', 'a linked field following the notebook reads empty, the notebook words as placeholder');
const tTyped = gridS('g3', {}, { caveName: { text: 'Pitfall', link: 'manual' } });
ok(tp('caveName').read(tTyped) === 'Pitfall' && tp('caveName').placeholder!([tTyped]) === '', 'a typed field reads its words');
tCalls.length = 0;
writeAll([tTyped], tp('caveName'), '');
ok(tCalls.join() === 'grid g3 caveName=', 'clearing it follows the notebook again');
ok(tprops.length === 12 && tprops.filter((p) => !p.more).map((p) => p.id).join() === 'title.caveName,title.location,title.surveyedBy,title.date', 'twelve fields, four on the ribbon, the rest under All fields…');

// A stored sheet's settings (lib/sheet-props.ts sheetProps)
import { sheetProps } from '../src/lib/sheet-props.ts';
const shCalls: string[] = [];
const shprops = sheetProps<Subject>(
  { sheetSet: (id: string, e: { name?: string }) => (shCalls.push(`${id} ${JSON.stringify(e)}`), id === 's2' && e.name === 'Sheet 1' ? 'error: another sheet is already called Sheet 1' : 'ok') },
  () => ['ANSI B -- 17 x 11', 'ISO A4 -- 297 x 210 mm'],
);
const shp = (id: string) => shprops.find((p) => p.id === id)!;
const sheetS = (id: string, name: string): Subject => ({ type: 'sheet', id, data: { id, name, paper: 'ANSI B -- 17 x 11', turned: false, values: {}, shown: {} } });
ok([...new Set(commonProps([sheetS('s1', 'Sheet 1')], [...shprops, ...tprops]).map((p) => p.group))].join() === 'Name,Paper,Title block', 'a sheet: Name, Paper, Title block');
ok(!commonProps([sheetS('s1', 'A'), sheetS('s2', 'B')], shprops).some((p) => p.id === 'sheet.name'), 'Name only for one sheet');
ok(shp('sheet.name').write(sheetS('s2', 'Sheet 2'), 'Sheet 1').startsWith('error'), 'a taken name is refused');
shCalls.length = 0;
writeAll([sheetS('s1', 'A'), sheetS('s2', 'B')], shp('sheet.paper'), 'ISO A4 -- 297 x 210 mm');
ok(shCalls.length === 2, 'Paper goes to every picked sheet');
tCalls.length = 0;
writeAll([sheetS('s1', 'A')], tp('location'), 'Big Hollow');
ok(tCalls.join() === 'sheet s1 location=Big Hollow', "a sheet's title words go to that sheet");

// Map Style looks (lib/style-props.ts): two drawn things with different own colours read VARIOUS; a station has no Look.
import { styleProps } from '../src/lib/style-props.ts';
type LS = Subject<{ look: string }>;
const lookCalls: string[] = [];
const lookProps = styleProps<LS>({ isDrawn: (s) => s.type === 'drawn', isMaskable: () => false, lookOf: (s) => s.data.look, setLineLook: (id, part, v) => (lookCalls.push(`${id} ${part}=${v}`), 'ok') });
const lookColor = lookProps.find((p) => p.id === 'look.color')!;
const redLine: LS = { type: 'drawn', id: 'r', data: { look: '#ff0000;;' }, source: 'sheet' };
const blueLine: LS = { type: 'drawn', id: 'u', data: { look: '#0000ff;;' }, source: 'sheet' };
ok(commonProps([redLine, blueLine], lookProps).map((p) => p.id).join() === 'look.color,look.weight,look.opacity', 'two drawn lines share Colour, Thickness and Transparency');
ok(sharedValue([redLine, blueLine], lookColor).various === true, 'two different own colours read VARIOUS');
ok(commonProps([redLine, { type: 'station', id: 's', data: { look: '' }, source: 'sheet' }], lookProps).length === 0, 'a station has no Look');
ok(commonProps([{ ...redLine, source: undefined }], lookProps).length === 0, 'a line picked on the Map has no Look (a sheet setting)');
writeAll([redLine, blueLine], lookColor, '');
ok(lookCalls.join() === 'r color=,u color=', 'By Kind is written to every picked line');

// the working views' note Colour and leader Paper backing (style text) stay in the registry, as before Map Style, and are
// gated off sheet picks (a sheet draws from the Look). property-defs.ts needs the engine, so its source is checked here.
import { onSheet } from '../src/lib/style-props.ts';
import { parseStyle, styleText, withFlag } from '../src/lib/line-style-text.ts';
const pdefs = readFileSync(new URL('../src/lib/property-defs.ts', import.meta.url), 'utf8');
const textColor = pdefs.slice(pdefs.indexOf("id: 'text.color'"), pdefs.indexOf('}', pdefs.indexOf("id: 'text.color'")));
ok(
  textColor.includes("group: 'Text format'") && textColor.includes("control: 'color'") && textColor.includes('applies: (s) => hasWords(s) && !onSheet(s)') && textColor.includes('styleOf(s).color') && textColor.includes('setStyle(s, { color:'),
  "a note's Colour (Text format) reads and writes the style text, words only, not on a sheet",
);
ok(pdefs.includes("styleFlag('leader.backing', 'Paper backing', 'Leader', 'f', (s) => isLeader(s) && !onSheet(s))"), "a leader's Paper backing is flag f, not on a sheet");
ok(onSheet({ ...redLine }) && !onSheet({ ...redLine, source: undefined }), 'a sheet pick is told from a working-view pick');
ok(parseStyle(styleText({ ...parseStyle(''), color: '#ff0000' })).color === '#ff0000', 'a note colour round-trips through the style text');
ok(withFlag('b', 'f', true).includes('f') && !withFlag('bf', 'f', false).includes('f'), 'the paper backing flag turns on and off');

// Layers (spec 2026-12-23-layers-design): the Layer of drawn things, and a layer picked in the Layers panel
import { layerMoveProp, layerProps, matchLayer, partsFor, type LayerData } from '../src/lib/layer-props.ts';
{
  type D = Subject<{ layer: string | null; view: string }>;
  const moves: string[] = [];
  const targetsAsked: string[][] = [];
  const mv = layerMoveProp<D>(
    {
      targets: (ids) => (targetsAsked.push(ids), [{ id: 'L1', name: 'Upper walls' }, { id: 'Lw', name: 'Walls' }]),
      move: (ids, layer, scope) => (moves.push(`${scope}:${ids.join('+')}>${layer}`), layer === 'bad' ? 'error: that layer does not take these' : 'ok'),
      nameOf: (id) => (id === 'Lx' ? 'Old layer' : ''),
    },
    (s) => s.type === 'drawn',
    (s) => s.data.layer,
    (s) => (s.source === 'sheet' ? 'sheets' : s.data.view),
  );
  const w1: D = { type: 'drawn', id: 'w1', data: { layer: 'Lw', view: 'map' } };
  const w2: D = { type: 'drawn', id: 'w2', data: { layer: 'L1', view: 'map' } };
  const p1: D = { type: 'drawn', id: 'p1', data: { layer: 'Lw', view: 'profile' } };
  const stn: D = { type: 'station', id: 's', data: { layer: null, view: 'map' } };
  ok(mv.group === 'Layer' && mv.control === 'select' && GROUPS.includes('Layer'), 'Layer is a select in its own group');
  ok(commonProps([w1, w2], [mv]).length === 1 && commonProps([w1, stn], [mv]).length === 0, 'drawn things have a Layer; a station has none');
  ok(sharedValue([w1, w2], mv).various && sharedValue([w1, p1], mv).value === 'Lw', 'things on different layers read VARIOUS, on one layer its id');
  ok(mv.options!([w1, w2]).map(([v, l]) => `${v}=${l}`).join() === 'L1=Upper walls,Lw=Walls' && targetsAsked.at(-1)!.join() === 'w1,w2', 'the choices are the layers the engine accepts for all the picked things');
  const onX: D = { type: 'drawn', id: 'x1', data: { layer: 'Lx', view: 'map' } };
  ok(mv.options!([onX, { ...onX, id: 'x2' }]).at(-1)!.join() === 'Lx,Old layer' && !mv.options!([onX, w1]).some(([v]) => v === 'Lx'), 'the layer they share is offered when the move list leaves it out; not when they differ');
  ok(writeAll([w1, w2, p1], mv, 'L1') === 'ok' && moves.join() === 'map:w1>L1,profile:p1>L1', 'several picked move in one call per panel they were picked in, and only those not on it already');
  moves.length = 0;
  ok(writeAll([{ ...w1, source: 'sheet' }], mv, 'L1') === 'ok' && moves.join() === 'sheets:w1>L1', 'a sheet pick moves in the Sheet panel');
  ok(writeAll([w1], mv, 'bad').startsWith('error') && writeAll([w1], mv, '').startsWith('error'), 'a refused move or no layer says why');

  const sets: string[] = [];
  const lp = layerProps<Subject<LayerData>>({ set: (id, part, v) => (sets.push(`${id} ${part}=${v}`), 'ok'), linetypes: () => [['solid', 'Solid'], ['dashed', 'Dashed']] }, (s) => s.data);
  const look = { color: '#112233', mm: 0.35, opacity: 1, linetype: 'solid', mask: false, maskScale: 1.1, font: 'sans', italic: false, case: 'as', spacing: 0, sizePt: 9, taperMm: 0 };
  const row = (id: string, parts: LayerData['parts'], over: Partial<LayerData> = {}, lk: Partial<typeof look> = {}): Subject<LayerData> => ({ type: 'layer', id, data: { id, name: id, own: true, kind: null, count: 3, show: true, lock: false, plot: true, note: '', look: { ...look, ...lk }, parts, ...over } });
  const lineParts = partsFor([{ words: false, line: true, mask: false }]);
  const wordParts = partsFor([{ words: true, line: false, mask: true }]);
  ok(lineParts.join() === 'color,opacity,weight,linetype,taper', `a line layer: colour, transparency, thickness, pattern, taper (${lineParts})`);
  ok(wordParts.join() === 'color,opacity,mask,maskscale,size,font,italic,case,spacing', `a words layer: no thickness or pattern, the mask and the words parts (${wordParts})`);
  ok(partsFor([{ words: true, line: false, mask: true, leader: true }]).includes('weight') && partsFor([{ words: false, line: false, mask: true }]).join() === 'color,opacity,weight,linetype,mask,maskscale', 'a leader keeps its line; a symbol gets the mask and no words parts');
  ok(partsFor([]).length === 0, 'no kinds, no look parts');
  const walls = row('A', lineParts);
  const upper = row('B', lineParts, {}, { mm: 0.5 });
  const labels = row('C', wordParts);
  const ids = (list: Prop<Subject<LayerData>>[]) => list.map((p) => p.id).join();
  ok(ids(commonProps([walls], lp)) === 'layer.name,layer.show,layer.lock,layer.plot,layer.color,layer.weight,layer.opacity,layer.linetype,layer.taper,layer.note', `one line layer: ${ids(commonProps([walls], lp))}`);
  ok(ids(commonProps([walls, upper], lp)) === 'layer.show,layer.lock,layer.plot,layer.color,layer.weight,layer.opacity,layer.linetype,layer.taper,layer.note', 'two layers: no Name (one at a time)');
  ok(ids(commonProps([walls, labels], lp)) === 'layer.show,layer.lock,layer.plot,layer.color,layer.opacity,layer.note', 'a line layer and a words layer share only the parts both use');
  ok(commonProps([row('D', [], { look: null })], lp).every((p) => !['layer.color', 'layer.weight'].includes(p.id)), 'a layer with no look shows no look parts');
  ok(commonProps([walls, { type: 'drawn', id: 'x', data: walls.data }], lp).length === 0, 'layers are not mixed with other things');
  const weight = lp.find((p) => p.id === 'layer.weight')!;
  const color = lp.find((p) => p.id === 'layer.color')!;
  ok(sharedValue([walls, upper], weight).various && sharedValue([walls, row('E', lineParts)], weight).value === '0.35', 'thicknesses that differ read VARIOUS; equal ones are shown');
  ok(sharedValue([walls, upper], color).value === '#112233', 'a shared colour is shown');
  ok(writeAll([walls, upper], weight, '0.5') === 'ok' && sets.join() === 'A weight=0.5', 'a change goes to every picked layer that does not hold it (layer_set)');
  sets.length = 0;
  ok(writeAll([walls], weight, '9') === 'ok' && sets.join() === 'A weight=3', 'a thickness is held to the engine range');
  sets.length = 0;
  const show = lp.find((p) => p.id === 'layer.show')!;
  writeAll([walls, row('F', lineParts, { show: false })], show, false);
  ok(sets.join() === 'A show=0', 'Show off for both: the one still shown is switched');
  sets.length = 0;
  const op = lp.find((p) => p.id === 'layer.opacity')!;
  ok(op.read(walls) === 0 && writeAll([walls], op, 40) === 'ok' && sets.join() === 'A opacity=0.6', 'Transparency reads and writes in percent');
  sets.length = 0;
  ok(lp.find((p) => p.id === 'layer.color')!.write(walls, 'nope').startsWith('error') && lp.find((p) => p.id === 'layer.name')!.write(walls, ' ').startsWith('error') && sets.length === 0, 'junk colours and empty names never reach the engine');
  ok(color.write(walls, '') === 'ok' && sets.join() === 'A color=' && color.write(row('K', lineParts, { own: false }), '').startsWith('error'), 'Auto clears an own layer\'s colour; a built-in layer keeps one');
  sets.length = 0;
  const mscale = lp.find((p) => p.id === 'layer.maskscale')!;
  ok(disabledWhy([labels], mscale) === 'Mask is off' && disabledWhy([row('G', wordParts, {}, { mask: true })], mscale) === null, 'Mask size is greyed while the mask is off');
  const lt = lp.find((p) => p.id === 'layer.linetype')!;
  ok(lt.options!([row('H', lineParts, {}, { linetype: 'pat:Gone' })]).some(([v]) => v === 'pat:Gone'), 'a pattern a layer holds is offered even when the library lost it');
  ok(!real.applies({ type: 'layer', id: 'A', data: {} } as N), 'the shared Note leaves layers to their own');
  ok(lp.find((p) => p.id === 'layer.note')!.group === 'Note' && lp.find((p) => p.id === 'layer.font')!.group === 'Text format', 'note under Note, words parts under Text format');

  // the Layer offers the layers of the picked thing's own view, by full name; a shortcut's Layer matches short or full
  {
    const byView: Record<string, { id: string; name: string; full: string }[]> = {
      map: [{ id: 'LpW', name: 'Wall', full: 'Plan wall' }],
      profile: [{ id: 'Lup', name: 'Upper walls', full: 'Upper walls' }, { id: 'LprW', name: 'Wall', full: 'Profile wall' }],
    };
    type V = Subject<{ layer: string | null; view: string }>;
    const viewOf = new Map<string, string>([['pm', 'map'], ['pp', 'profile']]);
    const vm = layerMoveProp<V>(
      { targets: (ids) => byView[viewOf.get(ids[0])!] ?? [], move: () => 'ok', nameOf: () => '' },
      (s) => s.type === 'drawn',
      (s) => s.data.layer,
      (s) => s.data.view,
    );
    const pm: V = { type: 'drawn', id: 'pm', data: { layer: 'LpW', view: 'map' } };
    const pp: V = { type: 'drawn', id: 'pp', data: { layer: 'LprW', view: 'profile' } };
    ok(vm.options!([pm]).map(([, l]) => l).join() === 'Plan wall' && vm.options!([pp]).map(([, l]) => l).join() === 'Upper walls,Profile wall', 'Layer options are per view, with full names');
    ok(matchLayer('wall', byView.profile) === 'LprW' && matchLayer('Profile WALL', byView.profile) === 'LprW' && matchLayer('wall', byView.map) === 'LpW' && matchLayer('Plan wall', byView.profile) === null, 'a shortcut Layer matches short or full names within the thing\'s view');
    const pLayer = row('LprW', ['color'], { own: false, kind: 'profile|wall', plane: 'profile', name: 'Wall', full: 'Profile wall' });
    const plLayer = row('LpW', ['color'], { own: false, kind: 'wall', plane: 'plan', name: 'Wall', full: 'Plan wall' });
    const colour = lp.find((p) => p.id === 'layer.color')!;
    sets.length = 0;
    ok(colour.write(pLayer, '') === 'ok' && sets.join() === 'LprW color=', 'a profile built-in layer cleared follows its kind again');
    sets.length = 0;
    ok(colour.write(plLayer, '') === 'ok' && sets.join() === 'LpW color=', 'a plan built-in layer cleared follows its kind too');
    const survey = row('Lc', ['color'], { own: false, kind: 'centerline', plane: null, name: 'Survey line', full: 'Survey line' });
    ok(colour.write(survey, '').startsWith('error'), 'a survey layer always has a colour');
  }
  ok(matchLayer('upper WALLS ', [{ id: 'L1', name: 'Upper walls' }]) === 'L1' && matchLayer('L1', [{ id: 'L1', name: 'x' }]) === 'L1' && matchLayer('nope', [{ id: 'L1', name: 'x' }]) === null && matchLayer('', [{ id: '', name: '' }]) === null, 'a layer is found by id or by name, case ignored');
  // property-defs.ts wires them: the Layer moves through layerMove, a layer's edits through layerSet, picked layers load as subjects
  ok(pdefs.includes('layerMoveProp(') && pdefs.includes('engine.layerMove(ids, layer, scope as Scope)') && pdefs.includes('engine.layerSet(id, part, v)') && pdefs.includes("out.push({ type: 'layer', id, data: layerData(r, palette) })"), 'property-defs wires the Layer and the layer subject');
}

if (bad) process.exit(1);
console.log('properties ok');
