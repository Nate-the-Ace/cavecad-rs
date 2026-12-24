// Run: npm run test:layers
import assert from 'node:assert/strict';
import { colour7, decideOnce, framePlane, isOverridden, layerLabel, vpApplies, toggleTargets, tree, type FrameState, type GroupRow, type LayerRow, type TripRow } from '../src/lib/layers-view.ts';

const L = (id: string, groups: string[], o: Partial<LayerRow> = {}): LayerRow => ({ id, name: id, own: false, count: 1, show: true, lock: false, plot: true, color: '#ffffff', weight: null, linetype: 'continuous', opacity: 100, groups, kinds: [], ...o });
const G: GroupRow[] = [
  { id: 'plan', name: 'Plan', parent: null },
  { id: 'pass', name: 'Passage', parent: 'plan' },
  { id: 'empty', name: 'Empty', parent: null },
  { id: 'ctl', name: 'Control', parent: null },
];
const layers = [
  L('Walls', ['pass']), L('Floor', ['pass'], { show: false }), L('Water', ['plan']),
  L('Survey', ['ctl']), L('Shared', ['plan', 'ctl']), L('Notes', []),
];
const trips: TripRow[] = [
  { id: 't1', name: 'Trip 1', date: '2026-01-01', show: true, lock: false, plot: true, layers: [{ layer: 'Walls', show: true, lock: false, plot: true, count: 3 }, { layer: 'Survey', show: false, lock: false, plot: true, count: 2 }] },
  { id: 't2', name: 'Trip 2', date: '2026-02-01', show: false, lock: true, plot: true, layers: [] },
];
const ids = (rows: { type: string; id: string }[]) => rows.map((r) => `${r.type}:${r.id}`);

// tree: groups, nesting, multi-membership, ungrouped, trips, empty group left out
const rows = tree(layers, G, trips, '', null, new Set());
assert.deepEqual(ids(rows), [
  'group:plan', 'group:pass', 'layer:Walls', 'layer:Floor', 'layer:Water', 'layer:Shared',
  'group:ctl', 'layer:Survey', 'layer:Shared',
  'ungrouped:ungrouped', 'layer:Notes',
  'trips:trips', 'trip:t1', 'triplayer:t1|Walls', 'triplayer:t1|Survey', 'trip:t2',
]);
assert.deepEqual(rows.map((r) => r.depth).slice(0, 6), [0, 1, 2, 2, 1, 1]);
const row = (id: string, type: string) => rows.find((r) => r.id === id && r.type === type)!;
// roll-up
assert.equal(row('pass', 'group').show, 'mixed');
assert.equal(row('plan', 'group').show, 'mixed');
assert.equal(row('ctl', 'group').show, true);
assert.equal(row('Walls', 'layer').show, true);
assert.equal(row('Floor', 'layer').show, false);
assert.equal(rows.find((r) => r.type === 'trips')!.show, 'mixed');
assert.equal(row('t2', 'trip').show, false);
assert.equal(row('t2', 'trip').lock, true);
assert.equal(row('t1|Survey', 'triplayer').show, false);
assert.equal(row('t1|Survey', 'triplayer').name, 'Survey');
// group of all off
assert.equal(tree([L('A', ['ctl'], { show: false })], G, [], '', null, new Set())[0].show, false);
// collapsed
assert.deepEqual(ids(tree(layers, G, trips, '', null, new Set(['plan', 'trips']))), ['group:plan', 'group:ctl', 'layer:Survey', 'layer:Shared', 'ungrouped:ungrouped', 'layer:Notes', 'trips:trips']);
assert.deepEqual(ids(tree(layers, G, trips, '', null, new Set(['pass', 't1']))).filter((x) => x.startsWith('trip')), ['trips:trips', 'trip:t1', 'trip:t2']);
assert.ok(!ids(tree(layers, G, trips, '', null, new Set(['pass']))).includes('layer:Walls'));
assert.ok(ids(tree(layers, G, trips, '', null, new Set(['ungrouped']))).every((x) => x !== 'layer:Notes'));
// a layer in several groups: a line under each, each line's key unique, every group's roll-up covers it
{
  const G2: GroupRow[] = [...G, { id: 'notes', name: 'Notes', parent: 'plan' }];
  const ls = [L('Survey', ['ctl']), L('Splay', ['ctl', 'notes'], { show: false }), L('Both', ['plan', 'pass'])];
  const r2 = tree(ls, G2, [], '', null, new Set());
  assert.deepEqual(ids(r2), ['group:plan', 'group:pass', 'layer:Both', 'group:notes', 'layer:Splay', 'layer:Both', 'group:ctl', 'layer:Survey', 'layer:Splay']);
  assert.equal(new Set(r2.map((r) => r.key)).size, r2.length);
  assert.deepEqual(r2.filter((r) => r.id === 'Splay').map((r) => r.key), ['notes/Splay', 'ctl/Splay']);
  const g = (id: string) => r2.find((r) => r.type === 'group' && r.id === id)!;
  assert.equal(g('notes').show, false);
  assert.equal(g('ctl').show, 'mixed');
  assert.equal(g('plan').show, 'mixed'); // Both (on) once, Splay (off) through Notes
  // the whole table keys uniquely, trips too
  assert.equal(new Set(rows.map((r) => r.key)).size, rows.length);
}
// no groups, no trips
assert.deepEqual(ids(tree([L('A', [])], [], [], '', null, new Set())), ['ungrouped:ungrouped', 'layer:A']);

// filter: flat, each once
assert.deepEqual(ids(tree(layers, G, trips, 'wal', null, new Set())), ['layer:Walls']);
assert.deepEqual(ids(tree(layers, G, trips, 'WALL', null, new Set())), ['layer:Walls']);
assert.equal(tree(layers, G, trips, 'a', null, new Set()).length, 4); // Walls, Water, Shared by name; Floor by its group Passage; Survey has no a
assert.deepEqual(ids(tree(layers, G, trips, 'wal, water', null, new Set())), ['layer:Walls', 'layer:Water']);
assert.deepEqual(ids(tree(layers, G, trips, 'w*', null, new Set())), ['layer:Walls', 'layer:Water']);
assert.deepEqual(ids(tree(layers, G, trips, 'wal*', null, new Set())), ['layer:Walls']);
assert.deepEqual(ids(tree(layers, G, trips, 'all*', null, new Set())), []); // anchored
assert.deepEqual(ids(tree(layers, G, trips, 'Wall?', null, new Set())), ['layer:Walls']);
assert.deepEqual(ids(tree(layers, G, trips, 'Wal?', null, new Set())), []);
assert.deepEqual(ids(tree(layers, G, trips, 'control', null, new Set())), ['layer:Survey', 'layer:Shared']); // group name matches
assert.deepEqual(ids(tree(layers, G, trips, 'plan, notes', null, new Set())), ['layer:Walls', 'layer:Floor', 'layer:Water', 'layer:Shared', 'layer:Notes']);
assert.deepEqual(ids(tree(layers, G, trips, 'shared, control', null, new Set())), ['layer:Survey', 'layer:Shared']);
assert.equal(tree(layers, G, trips, '  ,  ', null, new Set()).length, 16); // blank filter = no filter

// glob special characters are literal; a layer matching by name and by group is listed once
{
  const sp = [L('a.b', []), L('axb', []), L('c+d', []), L('cd', []), L('(x)', []), L('Shared', ['ctl'])];
  const t = (f: string) => ids(tree(sp, G, [], f, null, new Set()));
  assert.deepEqual(t('a.*'), ['layer:a.b']);
  assert.deepEqual(t('a.b'), ['layer:a.b']);
  assert.deepEqual(t('c+*'), ['layer:c+d']);
  assert.deepEqual(t('(x)'), ['layer:(x)']);
  assert.deepEqual(t('(?)*'), ['layer:(x)']);
  assert.deepEqual(t('con*, shared'), ['layer:Shared']);
}
// a group whose parent is not listed stands at the top; a layer only in unknown groups is Ungrouped
{
  const orphan: GroupRow[] = [{ id: 'k', name: 'Kid', parent: 'gone' }];
  const r = tree([L('A', ['k']), L('B', ['zzz'])], orphan, [], '', null, new Set());
  assert.deepEqual(ids(r), ['group:k', 'layer:A', 'ungrouped:ungrouped', 'layer:B']);
  assert.deepEqual(r.map((x) => x.depth), [0, 1, 0, 1]);
}
// a trip layer whose layer is not listed falls back to its id; empty inputs
assert.equal(tree([], G, [{ id: 't', name: 'T', date: '', show: true, lock: false, plot: true, layers: [{ layer: 'Zed', show: true, lock: false, plot: true, count: 1 }] }], '', null, new Set()).at(-1)!.name, 'Zed');
assert.deepEqual(tree([], [], [], '', null, new Set()), []);

// frame state
const frame: FrameState = { vpHidden: new Set(['Floor']), vpOverrides: { Walls: { weight: 0.7 }, Water: {} } };
const fr = tree(layers, G, trips, '', frame, new Set());
const f = (id: string, type: string) => fr.find((r) => r.id === id && r.type === type)!;
assert.equal(f('Walls', 'layer').vpShow, true);
assert.equal(f('Walls', 'layer').overridden, true);
assert.equal(f('Floor', 'layer').vpShow, false);
assert.equal(f('Floor', 'layer').overridden, true);
assert.equal(f('Water', 'layer').overridden, false);
assert.equal(f('pass', 'group').vpShow, 'mixed');
assert.equal(f('ctl', 'group').vpShow, true);
assert.equal(f('ctl', 'group').overridden, false);
assert.equal(f('pass', 'group').overridden, true);
assert.equal(rows[2].vpShow, undefined);
assert.equal(rows[2].overridden, undefined);

// isOverridden
assert.equal(isOverridden('Walls', null), false);
assert.equal(isOverridden('Walls', frame), true);
assert.equal(isOverridden('Floor', frame), true);
assert.equal(isOverridden('Water', frame), false);
assert.equal(isOverridden('Survey', frame), false);
assert.equal(isOverridden('x', { vpHidden: new Set(), vpOverrides: { x: { color: '#fff' } } }), true);

// toggleTargets
assert.deepEqual(toggleTargets(new Set(['a', 'b']), 'a'), ['a', 'b']);
assert.deepEqual(toggleTargets(new Set(['a', 'b']), 'c'), ['c']);
assert.deepEqual(toggleTargets(new Set(), 'c'), ['c']);

// decideOnce
assert.equal(decideOnce([true, true]), false);
assert.equal(decideOnce([true, false]), false);
assert.equal(decideOnce([false, false]), true);
assert.equal(decideOnce([false]), true);
assert.equal(decideOnce([]), true);

// colour7
assert.equal(colour7('#000000', true), '#ecf5fe');
assert.equal(colour7('#000000', false), '#000000');
assert.equal(colour7('#101010', true), '#ecf5fe');
assert.equal(colour7('#ffffff', false), '#1a1a1a');
assert.equal(colour7('#ffffff', true), '#ffffff');
assert.equal(colour7('#fff', false), '#1a1a1a');
assert.equal(colour7('#ff0000', true), '#ff0000');
assert.equal(colour7('#ff0000', false), '#ff0000');
assert.equal(colour7('#808080', true), '#808080');
assert.equal(colour7('nonsense', true), 'nonsense');
assert.equal(colour7('#000000', true, '#d0d8e0'), '#d0d8e0', 'colour 7 is the theme text colour passed in');
assert.equal(colour7('#ffffff', false, ' #222222 '), '#222222');
assert.equal(colour7('#ff0000', true, '#d0d8e0'), '#ff0000');

// Plan, Profile and Section drawings are on separate layers (Nathan, 2026-12-23): three view groups, each with its own
// Wall; the group says the view, so a row reads "Wall" inside it and "Profile wall" everywhere else
{
  const VG: GroupRow[] = [
    { id: 'plan', name: 'Plan', parent: null, plane: 'plan' },
    { id: 'plan-pass', name: 'Passage', parent: 'plan', plane: 'plan' },
    { id: 'prof', name: 'Profile', parent: null, plane: 'profile' },
    { id: 'prof-pass', name: 'Passage', parent: 'prof', plane: 'profile' },
    { id: 'sec', name: 'Sections', parent: null, plane: 'section' },
    { id: 'sec-pass', name: 'Passage', parent: 'sec', plane: 'section' },
    { id: 'mine', name: 'Upper', parent: null },
    { id: 'ctl', name: 'Control', parent: null },
  ];
  const walls = [
    L('w-plan', ['plan-pass'], { name: 'Wall', full: 'Plan wall', plane: 'plan' }),
    L('w-prof', ['prof-pass', 'mine'], { name: 'Wall', full: 'Profile wall', plane: 'profile' }),
    L('w-sec', ['sec-pass'], { name: 'Wall', full: 'Section wall', plane: 'section' }),
    L('survey', ['ctl'], { name: 'Survey line', full: 'Survey line', plane: null }),
  ];
  const vt = tree(walls, VG, [{ id: 't', name: 'Trip', date: '', show: true, lock: false, plot: true, layers: [{ layer: 'w-prof', show: true, lock: false, plot: true, count: 1 }] }], '', null, new Set());
  assert.deepEqual(ids(vt), [
    'group:plan', 'group:plan-pass', 'layer:w-plan',
    'group:prof', 'group:prof-pass', 'layer:w-prof',
    'group:sec', 'group:sec-pass', 'layer:w-sec',
    'group:mine', 'layer:w-prof',
    'group:ctl', 'layer:survey',
    'trips:trips', 'trip:t', 'triplayer:t|w-prof',
  ]);
  const named = (key: string) => vt.find((r) => r.key === key)!.name;
  assert.equal(named('plan-pass/w-plan'), 'Wall');
  assert.equal(named('prof-pass/w-prof'), 'Wall');
  assert.equal(named('sec-pass/w-sec'), 'Wall');
  assert.equal(named('mine/w-prof'), 'Profile wall', 'in a group of your own the full name');
  assert.equal(named('ctl/survey'), 'Survey line');
  assert.equal(vt.find((r) => r.type === 'triplayer')!.name, 'Profile wall', 'under a trip the full name');
  // a filter flattens to full names, and matches them
  const f = tree(walls, VG, [], 'profile wall', null, new Set());
  assert.deepEqual(f.map((r) => r.name), ['Profile wall']);
  assert.deepEqual(tree(walls, VG, [], 'wall', null, new Set()).map((r) => r.name), ['Plan wall', 'Profile wall', 'Section wall']);
  assert.equal(layerLabel(walls[1], VG[2]), 'Wall');
  assert.equal(layerLabel(walls[1], VG[0]), 'Profile wall', 'a profile layer filed under Plan reads in full');
  assert.equal(layerLabel({ name: 'Old' }, null), 'Old', 'a row with no full name keeps its name');
}

// a viewframe shows one view: another view's layer never shows there, so its VP cells are dimmed
assert.equal(framePlane(''), 'plan');
assert.equal(framePlane('inset'), 'plan');
assert.equal(framePlane('profile:A'), 'profile');
assert.equal(framePlane('section:ST1'), 'section');
assert.equal(vpApplies('profile', 'profile'), true);
assert.equal(vpApplies('plan', 'profile'), false);
assert.equal(vpApplies(null, 'section'), true, 'a survey layer shows in every view');
assert.equal(vpApplies('plan', null), true, 'no frame: nothing dimmed');

console.log('layers ok');
