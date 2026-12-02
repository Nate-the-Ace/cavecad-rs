import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { buildStatus, eventsBetween, parseInbound, runCommand, type WatchActions } from '../src/lib/watch-protocol.ts';
import type { Snapshot } from '../src/lib/survey-types.ts';

const fx = (name: string) => JSON.parse(readFileSync(new URL(`../../../docs/watch-link/fixtures/${name}`, import.meta.url), 'utf8'));

const leg = { distance: 12.44, azimuth: 231.5, inclination: -8.1, roll: null, source: 'x1', leg: true };
const splay = { distance: 1.2, azimuth: 140, inclination: 0, roll: null, source: 'x1' };
const base = {
  trip: 't1',
  state: { mode: 'leg', backsights: false, from: 'A8', to: 'A9', awaiting: null, last: null },
  instruction: 'Shoot A8 to A9: three close shots make a leg. A single shot is a splay at A8.',
  standing: 'A8',
  auto: true,
  groups_legs: true,
  held: [],
  waiting: 0,
  last: splay,
  stored: [],
  reading_memory: false,
  feature: null,
  feature_hits: [],
  log: [
    { n: 1, kind: 'leg', label: 'A7 to A8', reading: leg, warnings: [], shot: 's1' },
    { n: 2, kind: 'splay', label: 'splay at A8', reading: splay, warnings: [], shot: 's2' },
  ],
  message: '',
  warnings: [],
  standing_walls: { station: 'A8', left: 1.2, right: null, up: null, down: null },
  edits: 2,
  sweep: null,
  last_sweep: null,
  sweep_kind: 'lrud',
  standard: 'digital',
} as unknown as Snapshot;

// ---- status ----
const status = buildStatus({ snap: base, seq: 7, standingId: 'stn-a8', link: 'connected', laser: null, units: 'metric', phoneBattery: null });
assert.deepEqual(status, fx('status-splay.json'), 'status matches the fixture');

const empty = buildStatus({ snap: { ...base, standing: '', log: [], last: null, standing_walls: null } as Snapshot, seq: 1, standingId: null, link: 'idle', laser: null, units: 'imperial', phoneBattery: 0.5 });
assert.equal(empty.standing, null, 'no standing station');
assert.equal(empty.last, null, 'nothing written yet');
assert.deepEqual(empty.missing, [], 'no walls asked for without a line');
assert.equal(empty.x1.linked, false);
assert.equal(empty.units, 'imperial');

const heldSnap = { ...base, auto: false, held: [{ text: 'Write A8 to A9', warnings: [], reject: null, reading: leg }, { text: 'Write splay at A9', warnings: [], reject: null, reading: splay }] } as unknown as Snapshot;
assert.deepEqual(buildStatus({ snap: heldSnap, seq: 2, standingId: null, link: 'connected', laser: true, units: 'metric', phoneBattery: null }).held, { count: 2, text: 'Write A8 to A9' });

const refusedSnap = { ...base, message: 'That shot is too far from the last one.', last: { ...splay, distance: 99 } } as Snapshot;
const refused = buildStatus({ snap: refusedSnap, seq: 3, standingId: null, link: 'connected', laser: null, units: 'metric', phoneBattery: null });
assert.equal(refused.last?.kind, 'refused');
assert.equal(refused.last?.distance, 99);
assert.equal(refused.last?.text, 'That shot is too far from the last one.');

// ---- events ----
const before = { ...base, log: [base.log[0]], waiting: 0 } as Snapshot;
let ev = eventsBetween(before, base, 'connected', 'connected', 10);
assert.deepEqual(ev, [{ v: 1, type: 'event', seq: 10, kind: 'splay' }], 'a new splay');
ev = eventsBetween({ ...base, log: [] } as Snapshot, base, 'connected', 'connected', 20);
assert.deepEqual(ev.map((e) => [e.seq, e.kind]), [[20, 'leg']], 'leg wins: one shot event per change');
ev = eventsBetween(base, { ...base, waiting: 2 } as Snapshot, 'connected', 'connected', 30);
assert.deepEqual(ev, [{ v: 1, type: 'event', seq: 30, kind: 'group', n: 2 }], 'group grows');
assert.deepEqual(eventsBetween(base, { ...base, waiting: 1 } as Snapshot, 'connected', 'connected', 35), [], 'a first shot waiting does not buzz');
ev = eventsBetween(base, refusedSnap, 'connected', 'connected', 40);
assert.deepEqual(ev.map((e) => e.kind), ['refused']);
const refusedAgain = { ...refusedSnap, last: { ...splay, distance: 98 } } as Snapshot;
assert.deepEqual(eventsBetween(refusedSnap, refusedAgain, 'connected', 'connected', 45).map((e) => e.kind), ['refused'], 'same refusal, new reading: buzz again');
assert.deepEqual(eventsBetween(refusedSnap, refusedSnap, 'connected', 'connected', 46), [], 'identical refusal: nothing');
ev = eventsBetween(base, base, 'connected', 'lost', 50);
assert.deepEqual(ev.map((e) => e.kind), ['link_lost']);
assert.deepEqual(eventsBetween(null, base, 'idle', 'connected', 60), [], 'first snapshot: no buzz for history');
assert.deepEqual(eventsBetween(base, base, 'connected', 'connected', 70), [], 'nothing new');
// a backsight counts as a leg (station confirmed); an LRUD wall shot as a splay
ev = eventsBetween(base, { ...base, log: [...base.log, { n: 3, kind: 'back', label: 'backsight A8 to A7', reading: leg, warnings: [], shot: 's1' }, { n: 4, kind: 'lrud', label: 'left wall at A8', reading: splay, warnings: [], shot: null }] } as Snapshot, 'connected', 'connected', 80);
assert.deepEqual(ev.map((e) => e.kind), ['leg'], 'back + lrud in one step: one leg event');

// ---- commands ----
const calls: string[] = [];
const actions = (over: Partial<WatchActions> = {}): WatchActions => ({
  undo: () => (calls.push('undo'), true),
  nextStation: () => calls.push('next'),
  accept: () => calls.push('accept'),
  discard: () => calls.push('discard'),
  laser: (on) => calls.push(`laser ${on}`),
  fire: () => calls.push('fire'),
  canLaser: () => true,
  ...over,
});
assert.deepEqual(runCommand({ v: 1, type: 'cmd', id: 'c1', name: 'undo' }, actions()), fx('reply-ok.json'));
assert.deepEqual(runCommand({ v: 1, type: 'cmd', id: 'c2', name: 'undo' }, actions({ undo: () => false })), fx('reply-error.json'));
for (const name of ['next_station', 'accept', 'discard', 'laser_on', 'laser_off', 'fire'] as const) assert.equal(runCommand({ v: 1, type: 'cmd', id: name, name }, actions()).ok, true, name);
assert.deepEqual(calls, ['undo', 'next', 'accept', 'discard', 'laser true', 'laser false', 'fire']);
assert.deepEqual(runCommand({ v: 1, type: 'cmd', id: 'f', name: 'fire' }, actions({ canLaser: () => false })), { v: 1, type: 'reply', id: 'f', ok: false, error: 'No X1 linked' });
assert.deepEqual(runCommand({ v: 1, type: 'cmd', id: 'p', name: 'photo' }, actions()), { v: 1, type: 'reply', id: 'p', ok: false, error: 'Photo comes in a later version' });

// ---- inbound ----
assert.deepEqual(parseInbound(JSON.stringify(fx('cmd-undo.json'))), fx('cmd-undo.json'));
assert.deepEqual(parseInbound(JSON.stringify(fx('note.json'))), fx('note.json'));
assert.deepEqual(parseInbound(JSON.stringify(fx('baro.json'))), fx('baro.json'));
assert.deepEqual(parseInbound(JSON.stringify({ ...fx('cmd-undo.json'), v: 2 })), { error: 'version' });
assert.deepEqual(parseInbound('[1]'), { error: 'bad message' });
assert.deepEqual(parseInbound('not json'), { error: 'bad message' });
assert.deepEqual(parseInbound(JSON.stringify({ v: 1, type: 'cmd', id: 'x', name: 'format_disk' })), { error: 'bad message' });

console.log('watch link: ok');
