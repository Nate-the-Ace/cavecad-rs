// The sync file's rules (lib/handoff.ts): the manifest, the file's name, where package files are kept, reading a sync
// file, the file plan and the result line. Run: npm run test:handoff
import {
  HANDOFF_FILE,
  NOT_THIS_CAVE,
  buildHandoff,
  ownCaveName,
  chooseCaveRecord,
  deviceKind,
  deviceLabel,
  fileWords,
  fromDeviceName,
  handoffName,
  issueSentences,
  mayTrashOwn,
  joinAnd,
  packagePathOf,
  parseHandoff,
  personOf,
  planFiles,
  readPackage,
  replaceTarget,
  syncRoute,
  trashedCopyOf,
  resultLine,
  capNames,
  sha256Hex,
  storePathOf,
  syncDetails,
  type CaveIssue,
} from '../src/lib/handoff.ts';
import { scanStoreKey } from '../src/lib/local-pages.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const same = (a: unknown, b: unknown, m: string) => ok(JSON.stringify(a) === JSON.stringify(b), `${m}: ${JSON.stringify(a)} !== ${JSON.stringify(b)}`);
const enc = new TextEncoder();
const H = (c: string) => c.repeat(64);
// photo ids and a LiDAR shot id as the photos plan's store keys take them (local-pages.ts `storeKind`)
const PID = '01J9Z8Q4V6W2X3Y4Z5A6B7C8D9';
const PID2 = '01J9Z8Q4V6W2X3Y4Z5A6B7C8DA';
const PID3 = '01J9Z8Q4V6W2X3Y4Z5A6B7C8DB';
const SHOT = 'lidar/188bed09-3d95-48c0-ae27-27fb48823382.cvcap';
// voice notes (spec Part F): audio/ + note id + the recording's extension
const NOTE = 'audio/01J9Z8Q4V6W2X3Y4Z5A6B7C8DC.m4a';
const NOTE2 = 'audio/01J9Z8Q4V6W2X3Y4Z5A6B7C8DD.m4a';
// a station video clip (spec Part A, "Video clips"): a photo whose file is a video
const CLIP = 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8DE.mp4';

// ---- manifest -----------------------------------------------------------------------------------------------
const files = [{ path: `images/${PID}.jpg`, size: 3, sha256: H('a') }, { path: 'scans/Trip 1/p.png', size: 2, sha256: H('b') }];
const text = buildHandoff({ caveId: 'c-1', caveName: 'Pitfall Cave', fromDevice: "Nathan's iPhone", files });
same(parseHandoff(text), { handoff: 1, cave_id: 'c-1', cave_name: 'Pitfall Cave', from_device: "Nathan's iPhone", files }, 'a manifest reads back as written');
ok(JSON.parse(text).handoff === 1, 'the manifest says its version');
const err = (t: string) => { const r = parseHandoff(t); return 'error' in r ? r.error : ''; };
ok(/newer CaveCAD/.test(err(JSON.stringify({ handoff: 2, cave_id: 'c', files: [] }))), 'a newer manifest is refused as newer');
ok(/could not be read/.test(err('{not json')), 'bad JSON is refused');
ok(/could not be read/.test(err(JSON.stringify({ handoff: 1, cave_id: 'c', files: [{ path: '../x.jpg', size: 1, sha256: H('a') }] }))), 'a path that climbs out is refused');
ok(/could not be read/.test(err(JSON.stringify({ handoff: 1, cave_id: 'c', files: [{ path: 'images/x.jpg', size: 1, sha256: 'XYZ' }] }))), 'a malformed hash is refused');
ok(HANDOFF_FILE === 'handoff.json', 'the manifest file name');
ok(NOT_THIS_CAVE === 'that copy is a different cave', "the engine's words for another cave (filelog::NOT_THIS_CAVE)");

// ---- names ------------------------------------------------------------------------------------------------
ok(handoffName('Pitfall Cave', "Nathan's iPhone") === "Pitfall Cave sync (from Nathan's iPhone).zip", 'the sync file is named after the cave and the device');
ok(handoffName('A/B: Pit', '') === 'A B Pit sync (from another device).zip', 'unsafe characters go, and a device with no name is "another device"');
ok(fromDeviceName('scans/b.jpg', 'Phone') === 'scans/b (from Phone).jpg', 'the incoming page of a pair is renamed after its device');
ok(fromDeviceName('scans/b.jpg', 'Phone', 2) === 'scans/b (from Phone 2).jpg', 'and numbered when that name is taken');
ok(fromDeviceName('scans/.page', 'Phone') === 'scans/.page (from Phone)', 'a name with no extension keeps the mark at its end');

// ---- the device's name ---------------------------------------------------------------------------------------
ok(deviceKind('Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X)', 'iPhone', 5) === 'iPhone', 'an iPhone');
ok(deviceKind('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Version/18.1 Safari/605.1.15', 'MacIntel', 5) === 'iPad', 'iPadOS calls itself a Mac with touch');
ok(deviceKind('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Chrome/131', 'MacIntel', 0) === 'Mac', 'a Mac');
ok(deviceKind('Mozilla/5.0 (Linux; Android 14; Pixel 8) Chrome/131 Mobile', 'Linux armv8l', 5) === 'Android', 'Android');
ok(deviceKind('Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/131', 'Win32', 0) === 'Windows PC', 'Windows');
ok(personOf('Ana') === 'Ana' && personOf('Phone') === '' && personOf('Laptop') === '' && personOf(' ') === '', "the device guess of me.svelte.ts is not a person's name");
ok(deviceLabel('Ana', 'iPhone') === "Ana's iPhone" && deviceLabel('Ana', 'Mac') === "Ana's Mac" && deviceLabel('', 'Android') === 'another device', 'the name in file names and result lines');

// ---- package paths and the store (key kinds by shape) -------------------------------------------------------
ok(storePathOf('scans/Trip 1/p.jpg') === 'Trip 1/p.jpg' && storePathOf('Scans/p.png') === 'p.png', 'a scan page is kept at its path inside scans/');
ok(storePathOf(`scans/images/${PID}.jpg`) === scanStoreKey(`images/${PID}.jpg`) && scanStoreKey(`images/${PID}.jpg`) !== `images/${PID}.jpg`, 'a scan page shaped like a photo key goes under the reserved scans prefix');
ok(storePathOf('scans/images/holiday.jpg') === 'images/holiday.jpg', 'a scans images/ folder whose pages are not photo-shaped keeps its paths');
ok(storePathOf(`images/${PID}.jpg`) === `images/${PID}.jpg` && storePathOf(`Images/${PID}.HEIC`) === `images/${PID}.HEIC`, 'a photo is kept at its key');
ok(storePathOf(SHOT) === SHOT, 'a LiDAR shot is kept at its key');
ok(storePathOf(CLIP) === CLIP && storePathOf('images/01J9Z8Q4V6W2X3Y4Z5A6B7C8DE.MOV') === 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8DE.MOV', 'a clip is kept at its key, as a photo');
ok(storePathOf(NOTE) === NOTE && storePathOf('Audio/01J9Z8Q4V6W2X3Y4Z5A6B7C8DC.M4A') === 'audio/01J9Z8Q4V6W2X3Y4Z5A6B7C8DC.M4A', 'a voice note is kept at its key');
ok(storePathOf('audio/interview.m4a') === null && storePathOf(`audio/${PID}.txt`) === null, 'an audio/ file that is not a voice-note key is not a package file');
ok(storePathOf(`scans/${NOTE}`) === scanStoreKey(NOTE), 'a scan page shaped like a voice-note key goes under the reserved scans prefix');
// a clip's companions (its direction track and its depth) travel beside it in images/
const TRACK = 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8DE.track.json';
const DEPTH = 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8DE.depth';
ok(storePathOf(TRACK) === TRACK && storePathOf(DEPTH) === DEPTH, "a clip's direction track and depth file are kept at their keys");
ok(storePathOf(`scans/${TRACK}`) === scanStoreKey(TRACK), 'a scan page shaped like a track key goes under the reserved scans prefix');
ok(storePathOf('images/holiday.jpg') === null && storePathOf('lidar/notes.txt') === null, 'an images/ or lidar/ file that is not a photo or shot key is not a package file');
ok(storePathOf('surface/photo.jpg') === null && storePathOf('x.dxf') === null && storePathOf('scans') === null, 'nothing else is a package file');
ok(storePathOf('scans/../x.png') === null && storePathOf(`../images/${PID}.jpg`) === null, 'nothing that climbs out');
for (const p of ['scans/Trip 1/p.jpg', `scans/images/${PID}.jpg`, 'scans/scans/x.png', `images/${PID}.jpg`, SHOT, NOTE, `scans/${NOTE}`, TRACK, DEPTH, `scans/${TRACK}`]) {
  ok(packagePathOf(storePathOf(p)!) === p, `store key back to package path: ${p}`);
}

// ---- reading a sync file --------------------------------------------------------------------------------------
const db = enc.encode('SQLite format 3\u0000rest');
{
  const r = readPackage([
    { name: 'Pitfall Cave/Pitfall Cave.cavecad', data: db },
    { name: 'Pitfall Cave/Pitfall Cave.dxf', data: enc.encode('dxf') },
    { name: 'Pitfall Cave/scans/Trip 1/p1.jpg', data: enc.encode('p1') },
  ]);
  ok(!('error' in r) && r.manifest === null && r.caveEntry === 'Pitfall Cave/Pitfall Cave.cavecad', 'a Project export: its cave file, no manifest');
  same(!('error' in r) && r.files.map((f) => f.path), ['scans/Trip 1/p1.jpg'], 'a Project export: its scans, not its DXF');
}
{
  const r = readPackage([
    { name: 'Other/Other.cavecad', data: db },
    { name: 'Pitfall Cave/handoff.json', data: enc.encode('{}') },
    { name: 'Pitfall Cave/Pitfall Cave.cavecad', data: db },
    { name: `Pitfall Cave/images/${PID}.jpg`, data: enc.encode('a') },
    { name: 'Pitfall Cave/images/holiday.jpg', data: enc.encode('h') },
    { name: `Pitfall Cave/${SHOT}`, data: enc.encode('s') },
    { name: `Pitfall Cave/${NOTE}`, data: enc.encode('v') },
    { name: `Pitfall Cave/${DEPTH}`, data: enc.encode('d') },
    { name: 'Pitfall Cave/audio/interview.m4a', data: enc.encode('i') },
    { name: 'Pitfall Cave/Scans/p.png', data: enc.encode('p') },
    { name: 'Pitfall Cave/notes.txt', data: enc.encode('n') },
    { name: 'Pitfall Cave/scans/../../evil.png', data: enc.encode('e') },
  ]);
  ok(!('error' in r) && r.manifest === '{}' && r.caveEntry === 'Pitfall Cave/Pitfall Cave.cavecad', 'a sync file: the cave file beside its manifest');
  same(!('error' in r) && r.files.map((f) => f.path), [`images/${PID}.jpg`, SHOT, NOTE, DEPTH, 'scans/p.png'], 'a sync file: photos, LiDAR, voice notes, depth files and scans, nothing else');
}
{
  const r = readPackage([{ name: 'Pit.cavecad', data: db }, { name: 'scans/p.png', data: enc.encode('p') }]);
  same(!('error' in r) && r.files.map((f) => f.path), ['scans/p.png'], 'a cave file packed with its scans');
}
ok('error' in readPackage([{ name: 'a/b.png', data: enc.encode('x') }]), 'no cave file: said so');

// ---- the file plan -------------------------------------------------------------------------------------------
{
  const kept = [
    { path: `images/${PID}.jpg`, size: 3, sha: H('a') },
    { path: `images/${PID2}.jpg`, size: 3, sha: H('b') },
    { path: NOTE, size: 5, sha: H('n') },
    { path: 'scans/b.png', size: 3, sha: H('b') },
    { path: 'scans/b (from Phone).png', size: 3, sha: H('x') },
    { path: 'scans/c.png', size: 3, sha: H('y') },
    { path: 'scans/c (from Phone).png', size: 3, sha: H('z') },
  ];
  const incoming = [
    { path: `images/${PID}.jpg`, size: 3, sha256: H('a') },
    { path: `images/${PID2}.jpg`, size: 3, sha256: H('c') },
    { path: `images/${PID3}.jpg`, size: 4, sha256: H('d') },
    { path: NOTE, size: 5, sha256: H('o') },
    { path: NOTE2, size: 6, sha256: H('m') },
    { path: 'scans/b.png', size: 3, sha256: H('c') },
    { path: 'scans/c.png', size: 3, sha256: H('z') },
    { path: 'scans/p.png', size: 2, sha256: H('e') },
    { path: SHOT, size: 1, sha256: H('f') },
  ];
  const listed = [
    { path: `images/${PID}.jpg`, size: 3, sha256: H('a') },
    { path: `images/${PID2}.jpg`, size: 3, sha256: H('c') },
    { path: `images/${PID3}.jpg`, size: 4, sha256: H('d') },
    { path: NOTE, size: 5, sha256: H('o') },
    { path: NOTE2, size: 6, sha256: H('m') },
    { path: 'scans/b.png', size: 3, sha256: H('c') },
    { path: 'scans/c.png', size: 3, sha256: H('z') },
    { path: 'scans/p.png', size: 2, sha256: H('9') },
    { path: 'scans/gone.png', size: 1, sha256: H('1') },
  ];
  const plan = planFiles(kept, incoming, listed, 'Phone');
  same(plan.write, [{ from: `images/${PID3}.jpg`, to: `images/${PID3}.jpg` }, { from: NOTE2, to: NOTE2 }, { from: 'scans/b.png', to: 'scans/b (from Phone 2).png' }], 'a new photo and a new voice note are added; a different scan page at a kept path is kept beside it');
  same(plan.same, [`images/${PID}.jpg`, 'scans/c.png'], 'the same file, or a page brought in before under its device name, is skipped');
  same(plan.conflicting, [`images/${PID2}.jpg`, NOTE], "a different photo or voice note under a kept id: this device's is kept");
  same(plan.missing, ['scans/gone.png'], 'listed but not in the sync file');
  same(plan.unproven, ['scans/p.png', SHOT], 'not as listed, or not listed at all: not written');
}
{
  const plan = planFiles([], [{ path: `images/${PID}.jpg`, size: 1, sha256: H('a') }, { path: 'scans/q.png', size: 1, sha256: H('b') }], null, '');
  same(plan.write.map((s) => s.to), [`images/${PID}.jpg`, 'scans/q.png'], 'with no manifest every file is added by its path');
}

{
  // freed clips: the sender lists one it freed (not sent); this device keeps one it freed freed
  const freed = [{ path: CLIP, size: 9, sha256: H('c'), freed: true as const }, { path: `images/${PID}.jpg`, size: 1, sha256: H('a') }];
  const back = parseHandoff(buildHandoff({ caveId: 'c', caveName: 'P', fromDevice: 'X', files: freed }));
  same(!('error' in back) && back.files, freed, 'a freed entry is built and read back');
  ok('error' in parseHandoff(JSON.stringify({ handoff: 1, cave_id: 'c', files: [{ path: CLIP, size: 1, sha256: H('a'), freed: 'yes' }] })), 'freed is only ever true');
  const plan = planFiles([], [{ path: `images/${PID}.jpg`, size: 1, sha256: H('a') }], freed, 'X');
  same([plan.missing, plan.unproven, plan.write.map((w) => w.to)], [[], [], [`images/${PID}.jpg`]], 'a freed listed file is neither expected nor missing');
  const here = planFiles([], [{ path: CLIP, size: 9, sha256: H('c') }], null, 'X', new Set([CLIP]));
  same([here.write, here.stayFreed], [[], [CLIP]], 'a clip freed here stays freed');
}

// ---- words and the result line -------------------------------------------------------------------------------
ok(joinAnd([]) === '' && joinAnd(['a']) === 'a' && joinAnd(['a', 'b']) === 'a and b' && joinAnd(['a', 'b', 'c']) === 'a, b and c', 'lists in words');
same(fileWords([`images/${PID}.jpg`, NOTE, NOTE2, 'scans/x.png', 'scans/y.png', SHOT]), ['1 photo', '2 voice notes', '2 scan pages'], 'files counted by kind; old Capture shots are carried silently');
same(fileWords([CLIP, TRACK, DEPTH]), ['1 clip'], "a clip's track and depth files are part of the clip, not counted apart");
const none = { changes: 0, written: [] as string[], from: '', newCave: '', missing: [] as string[], unproven: [] as string[], conflicting: [] as string[], notKept: [] as string[], notKeptWhy: '', note: '', issues: [] as CaveIssue[], tail: '' };
ok(resultLine({ ...none, changes: 4, written: [`images/${PID}.jpg`, NOTE, NOTE2], from: "Ana's iPhone" }) === "Synced: 4 new changes, 1 photo and 2 voice notes from Ana's iPhone", 'voice notes are counted');
ok(resultLine({ ...none, written: [`images/${PID}.jpg`, `images/${PID2}.jpg`, CLIP], from: "Ana's iPhone" }) === "Synced: 2 photos and 1 clip from Ana's iPhone", 'clips are counted apart from photos');
const three = [`images/${PID}.jpg`, `images/${PID2}.jpg`, `images/${PID3}.jpg`];
ok(resultLine({ ...none, changes: 42, written: three, from: "Nathan's iPhone" }) === "Synced: 42 new changes and 3 photos from Nathan's iPhone", 'the line after a sync');
ok(resultLine(none) === 'Already in sync', 'nothing new');
ok(resultLine({ ...none, changes: 1, written: ['scans/p.png', SHOT] }) === 'Synced: 1 new change and 1 scan page', 'singular words, no device; an old Capture shot is not named');
ok(resultLine({ ...none, newCave: 'Fingerprint Cave', written: three, from: "Nathan's iPhone" }) === "Added Fingerprint Cave to your caves with 3 photos from Nathan's iPhone", 'a cave new to this device');
ok(resultLine({ ...none, tail: 'You can delete the sync file in Files.' }) === 'Already in sync. You can delete the sync file in Files.', 'the phone says where the sync file can be deleted');
ok(
  resultLine({ ...none, missing: ['scans/gone.png'], unproven: ['scans/p.png', 'scans/q.png'], conflicting: [`images/${PID2}.jpg`], notKept: [`images/${PID3}.jpg`], notKeptWhy: 'This browser has no space left for more scans.', note: 'Its handoff.json is for another cave, so its files were not brought in.' }) ===
    `Already in sync. Its handoff.json is for another cave, so its files were not brought in. Not in the sync file, so skipped: scans/gone.png. Not as the sync file lists them, so skipped: scans/p.png, scans/q.png. A different file is already kept here under the same name, so this device's was kept: images/${PID2}.jpg. This browser has no space left for more scans. Not kept: images/${PID3}.jpg.`,
  'skipped, conflicting and not-kept files are named',
);
// what the merge left to look at
const dupA8: CaveIssue = { kind: 'duplicateLabel', label: 'A8', stations: ['s1', 's2'] };
const dupB2: CaveIssue = { kind: 'duplicateLabel', label: 'B2', stations: ['s3', 's4', 's5'] };
const shotGone: CaveIssue = { kind: 'danglingReference', entity: 'h1', entityKind: 'Shot', field: 'ShotTo', target: 's9' };
const lineGone: CaveIssue = { kind: 'danglingReference', entity: 'f1', entityKind: 'Feature', field: 'FeatureStation', target: 's9' };
const missing: CaveIssue = { kind: 'missingRequired', entity: 'h2', entityKind: 'Shot', field: 'ShotFrom' };
same(issueSentences([dupA8]), ['2 stations share a name: A8.'], 'one shared name');
same(issueSentences([dupA8, dupB2]), ['Stations share names: A8 (2) and B2 (3).'], 'several shared names');
same(issueSentences([shotGone]), ['1 shot points at something deleted on another device.'], 'one dangling reference');
same(issueSentences([shotGone, shotGone, lineGone, missing]), ['2 shots and 1 drawn line point at something deleted on another device.'], 'dangling references by kind; other issues are left to the Check tools');
ok(
  resultLine({ ...none, changes: 3, from: "Ana's iPhone", issues: [dupA8], tail: 'You can delete the sync file in Files.' }) ===
    "Synced: 3 new changes from Ana's iPhone. 2 stations share a name: A8. You can delete the sync file in Files.",
  'the result line says what to look at, before the phone\'s last sentence',
);
for (const s of [resultLine({ ...none, changes: 2 }), resultLine({ ...none, newCave: 'X' })]) ok(!/copy/i.test(s), `no "copy" in what the person reads: ${s}`);

// ---- Details: what came in, from the ops the merge applied --------------------------------------------------------
{
  const t = (kind: string, change: 'new' | 'changed' | 'removed', name = '') => ({ id: `${kind}-${name}-${Math.random()}`, kind, change, name });
  const touched = [
    t('Station', 'new', 'A9'), t('Station', 'new', 'A10'), t('Station', 'changed', 'A2'), t('Station', 'removed'),
    t('Trip', 'new', 'Trip 7'), t('Shot', 'new'), t('Shot', 'new'), t('Photo', 'new'), t('VoiceNote', 'new'), t('VoiceNote', 'changed'),
    t('Feature', 'new'), t('Symbol', 'changed'), t('Setting', 'changed'),
  ];
  same(
    syncDetails(touched, { ...none, written: [`images/${PID}.jpg`, CLIP, NOTE], missing: ['scans/gone.png'], conflicting: [`images/${PID2}.jpg`], issues: [dupA8] }),
    [
      'Stations: 2 new (A9, A10), 1 changed (A2), 1 removed',
      'Trips: 1 new (Trip 7)',
      'Shots: 2 new',
      'Photos and clips: 1 new',
      'Voice notes: 1 new, 1 changed',
      'Sketches: 1 new, 1 changed',
      'Files: 1 photo, 1 clip and 1 voice note',
      'Skipped, not in the sync file: scans/gone.png',
      `Kept this device's file, skipped the one with the same name: images/${PID2}.jpg`,
      '2 stations share a name: A8.',
    ],
    'one line per kind, names for stations and trips, then files, skipped files and clashes',
  );
  const many = Array.from({ length: 8 }, (_, i) => t('Station', 'new', `B${i + 1}`));
  same(syncDetails(many, none), ['Stations: 8 new (B1, B2, B3, B4, B5 and 3 more)'], 'names are capped');
  same(syncDetails([], none), ['Nothing new.'], 'nothing to list');
  ok(capNames(['a', 'b']) === 'a, b' && capNames(['a', 'b', 'c'], 2) === 'a, b and 1 more', 'capped names');
  ok(syncDetails(touched, none).every((l) => !/copy/i.test(l)), 'no "copy" in the details');
}

// ---- hashes -------------------------------------------------------------------------------------------------
ok((await sha256Hex(enc.encode('abc'))) === 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad', 'SHA-256 in hex');

// which shelf cave a sync file goes into: never a backup; the open one, else the newest
{
  const recs = [
    { id: 'old', updated: 100, cave: 'C' },
    { id: 'bak', updated: 900, cave: 'C', backupOf: 'old' },
    { id: 'new', updated: 500, cave: 'C' },
    { id: 'other', updated: 999, cave: 'D' },
  ];
  const of = (r: { cave: string }) => r.cave;
  ok(chooseCaveRecord(recs, of, 'C', '')?.id === 'new', 'the newest listed cave with the id, never the newer backup');
  ok(chooseCaveRecord(recs, of, 'C', 'old')?.id === 'old', 'the open cave first');
  ok(chooseCaveRecord(recs, of, 'C', 'bak')?.id === 'new', 'a backup is never it, even open');
  ok(chooseCaveRecord(recs, of, 'E', '') === null && chooseCaveRecord(recs, of, '', '') === null, 'none has it');
  ok(chooseCaveRecord([recs[1]], of, 'C', '') === null, 'only a backup has it: none');
}

// a different cave with the same name (another cave id) is added under its own name, never merged
{
  same(ownCaveName('Pitfall Cave', "Ana's iPhone", ['Plumbline Pit']), { name: 'Pitfall Cave', clash: false }, 'no cave by that name: its own name');
  same(ownCaveName('Pitfall Cave', "Ana's iPhone", ['pitfall cave ']), { name: "Pitfall Cave (from Ana's iPhone)", clash: true }, 'the same name here: named from the device');
  same(ownCaveName('Pitfall Cave', "Ana's iPhone", ['Pitfall Cave', "Pitfall Cave (from Ana's iPhone)"]).name, "Pitfall Cave (from Ana's iPhone 2)", 'that taken too: numbered');
  same(ownCaveName('Pitfall Cave', '', ['Pitfall Cave']).name, 'Pitfall Cave (from another device)', 'no device name');
  const line = resultLine({ changes: 0, written: [], from: "Ana's iPhone", newCave: "Pitfall Cave (from Ana's iPhone)", sameNameAs: 'Pitfall Cave', missing: [], unproven: [], conflicting: [], notKept: [], notKeptWhy: '', note: '', issues: [], tail: '' });
  same(line, "This is a different Pitfall Cave than yours (it was not synced before the trip), so it was added as its own cave: Pitfall Cave (from Ana's iPhone).", 'the line says so');
}

// a phone whose own cave was brought into the cave it gets: which shelf cave that is (to replace, after asking)
{
  same(replaceTarget(['b-id'], [{ id: 's1', caveId: 'a-id' }, { id: 's2', caveId: 'b-id' }]), 's2', 'the shelf cave the incoming cave holds');
  same(replaceTarget([], [{ id: 's1', caveId: 'a-id' }]), null, 'it holds none: nothing to replace');
  same(replaceTarget(['b-id'], [{ id: 's1', caveId: 'a-id' }]), null, 'not on this shelf: nothing to replace');
  same(replaceTarget(['b-id'], [{ id: 's1', caveId: 'b-id', trashedAt: 5 }]), null, 'a copy in the Trash is never replaced');
  same(replaceTarget([''], [{ id: 's1', caveId: '' }]), null, 'an unknown cave id matches nothing');
}

// a sync file of a cave this device keeps listed merges into it, even when the cave was brought into another elsewhere
{
  same(syncRoute('t', 'y', ['t', 'y']), { to: 'merge', id: 't' }, 'own cave still listed: a normal sync, never the folded route');
  same(syncRoute(null, 'y', ['y']), { to: 'folded', id: 'y' }, 'own cave gone (replaced or trashed): into the cave it was brought into');
  same(syncRoute(null, 'y', ['z']), { to: 'new' }, 'the cave it went into is not listed here: new');
  same(syncRoute(null, null, ['y']), { to: 'new' }, 'nothing known: new');
}

// the phone's own copy goes to the Trash only when everything of it is in the cave that came
{
  same(mayTrashOwn({ holdsAll: true, notKept: [], problem: '' }), { trash: true }, 'all of it in, every file kept: to the Trash');
  same(mayTrashOwn({ holdsAll: false, notKept: [], problem: '' }), { trash: false, why: 'not every change of it is in the cave that came' }, 'changes missing: kept');
  same(mayTrashOwn({ holdsAll: true, notKept: ['images/a.jpg'], problem: '' }), { trash: false, why: 'a file of it could not be kept with the cave that came (images/a.jpg)' }, 'a file not kept: kept');
  same(mayTrashOwn({ holdsAll: true, notKept: [], problem: 'A tie could not be recorded.' }), { trash: false, why: 'A tie could not be recorded' }, 'the bring-in had a problem: kept');
}

// a sync that merged into a cave already here still offers to replace the own copy, never the cave it merged into
{
  same(replaceTarget(['b-id'], [{ id: 's1', caveId: 'a-id' }, { id: 's2', caveId: 'b-id' }], 's1'), 's2', 'merged into s1: s2 is still the own copy');
  same(replaceTarget(['b-id'], [{ id: 's2', caveId: 'b-id' }], 's2'), null, 'the cave merged into is never its own replacement');
}

// a sync file of a cave whose copy is in the Trash brings that copy back instead of adding a second one
{
  const recs = [
    { id: 'b', source: 'sync:c1', trashedAt: 1, backupOf: 'x' },
    { id: 't', source: 'sync:c1', trashedAt: 1 },
    { id: 'l', source: 'sync:c2' },
    { id: 'k', caveId: 'c3', trashedAt: 2 },
  ];
  same(trashedCopyOf('c1', recs), 't', 'found by the sync source, never the backup');
  same(trashedCopyOf('c3', recs), 'k', 'found by its cave id');
  same(trashedCopyOf('c2', recs), null, 'listed (not in the Trash): not this rule');
  same(trashedCopyOf('', recs), null, 'no cave id: none');
}

console.log(bad ? 'FAILED' : 'handoff ok');
process.exit(bad ? 1 : 0);
