import { DEFAULTS, remember, recall, parseHistory, candidates, nameShortcuts, isNameShortcut, normalizeTyped, aliasProblem, browserKeeps, comboLabel, comboOf, comboProblem, describe, effective, emptyStored, firstValue, holder, keyName, matchAlias, matchKeys, newId, normalizeAlias, parseStored, put, remove, removedDefaults, restore, type FunctionDef, type Shortcut } from '../src/lib/aliases.ts';
import { buildCatalog, GROUP_ORDER } from '../src/lib/function-catalog.ts';
import { optionsFor } from '../src/lib/commands.ts';
import { matchLayer } from '../src/lib/layer-props.ts';
import { readFileSync } from 'node:fs';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad++;
    console.log('FAIL', m);
  }
};

// the shipped set
ok(new Set(DEFAULTS.map((s) => s.id)).size === DEFAULTS.length, 'every shipped shortcut has its own id');
const al = DEFAULTS.map((s) => s.alias).filter(Boolean);
ok(new Set(al).size === al.length, 'no alias is shipped twice');
const ks = DEFAULTS.map((s) => s.keys).filter(Boolean);
ok(new Set(ks).size === ks.length, 'no key combination is shipped twice');
ok(DEFAULTS.every((s) => s.alias === normalizeAlias(s.alias) && !aliasProblem(s.alias) && !comboProblem(s.keys)), 'every shipped alias and combination is one a person could make');
ok(DEFAULTS.every((s) => s.id.startsWith('d.')), 'shipped ids start d.');

// typing
ok(normalizeAlias(' wa-ll ') === 'WALL' && normalizeAlias('p2') === 'P2', 'an alias is upper case letters and digits');
ok(aliasProblem('2P') !== '' && aliasProblem('P2') === '' && aliasProblem('') === '', 'an alias starts with a letter');

// key combinations
const press = (code: string, m: Partial<{ ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }> = {}) => ({ code, ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...m });
ok(comboOf(press('KeyW', { metaKey: true, shiftKey: true }), true) === 'Mod+Shift+W', 'Cmd is Mod on a Mac');
ok(comboOf(press('KeyW', { ctrlKey: true, shiftKey: true }), false) === 'Mod+Shift+W', 'Ctrl is Mod elsewhere: the same kept shortcut');
ok(comboOf(press('KeyW', { ctrlKey: true }), true) === 'Ctrl+W', 'Ctrl on a Mac is its own key');
ok(comboOf(press('ShiftLeft', { shiftKey: true }), false) === '' && comboOf(press('Escape'), false) === '', 'modifiers alone, and Escape, make no combination');
ok(comboOf(press('F8'), false) === 'F8' && keyName('Digit4') === '4' && keyName('Space') === '' && keyName('Enter') === '', 'function keys stand alone; Space and Enter are never a shortcut');
ok(comboProblem('W') !== '' && comboProblem('Shift+W') !== '' && comboProblem('Alt+W') === '' && comboProblem('F8') === '' && comboProblem('Delete') === '', 'a bare letter is for typed aliases');
ok(browserKeeps('Mod+W') && !browserKeeps('Mod+Shift+L'), 'the browser keeps some for itself');
ok(comboLabel('Mod+Shift+W', true) === '⌘⇧W' && comboLabel('Mod+Shift+W', false) === 'Ctrl+Shift+W', 'a combination reads as the computer writes it');

// what is in force
const none = emptyStored();
ok(effective(none).length === DEFAULTS.length && effective(none).every((s) => s.origin === 'default'), 'nothing changed: the shipped set');
const mineWall: Shortcut = { id: 'u.1', fn: 'draw.line', alias: 'W', keys: 'Mod+Shift+W', options: { type: 'wall', close: true } };
let st = put(none, mineWall);
ok(effective(st).find((s) => s.id === 'u.1')?.origin === 'mine', 'a shortcut of the person\'s own');
st = put(st, { ...DEFAULTS.find((s) => s.id === 'd.line')!, alias: 'LI' });
ok(effective(st).find((s) => s.id === 'd.line')?.alias === 'LI' && effective(st).find((s) => s.id === 'd.line')?.origin === 'changed', 'a shipped one changed');
ok(put(st, DEFAULTS.find((s) => s.id === 'd.line')!).mine.every((m) => m.id !== 'd.line'), 'changed back to how it came: no longer kept');
st = remove(st, 'd.trim');
ok(!effective(st).some((s) => s.id === 'd.trim') && removedDefaults(st).map((s) => s.id).join() === 'd.trim', 'a shipped one removed is offered back');
ok(effective(restore(st, 'd.trim')).some((s) => s.id === 'd.trim' && s.alias === 'TR'), 'and comes back as it came');
ok(!remove(st, 'u.1').mine.some((m) => m.id === 'u.1') && !remove(st, 'u.1').removed.includes('u.1'), 'one of the person\'s own is simply forgotten');

// a later release ships more: they arrive, and never take what the person already uses
const later = [...DEFAULTS, { id: 'd.new', fn: 'view.halo', alias: 'W', keys: 'Mod+Shift+W', options: {} }, { id: 'd.new2', fn: 'view.ink', alias: 'INK', keys: '', options: {} }];
const eff = effective(put(none, mineWall), later);
ok(eff.some((s) => s.id === 'd.new2' && s.alias === 'INK'), 'a new shipped shortcut arrives');
ok(eff.find((s) => s.id === 'd.new')?.alias === '' && eff.find((s) => s.id === 'd.new')?.keys === '' && eff.find((s) => s.id === 'u.1')?.alias === 'W', 'the person\'s alias wins over a new shipped one');

// clashes and matching
const list = effective(put(none, mineWall));
ok(holder(list, 'u.9', 'alias', 'WALL')?.id === 'd.line.wall' && holder(list, 'd.line.wall', 'alias', 'WALL') === undefined && holder(list, 'u.9', 'alias', '') === undefined, 'who already has an alias');
ok(holder(list, 'u.9', 'keys', 'Mod+Z')?.id === 'd.undo', 'who already has a combination');
ok(matchAlias(list, 'wall')?.options.type === 'wall' && matchAlias(list, 'L')?.id === 'd.line' && matchAlias(list, 'WA') === undefined, 'the whole alias runs, not a part of one');
ok(matchKeys(list, 'Mod+Shift+W')?.id === 'u.1' && matchKeys(list, '') === undefined, 'a combination runs its shortcut');

ok(candidates(list, 'l').map((s) => s.alias).slice(0, 3).join() === 'L,LE,LEDGE' && candidates(list, 'le')[0].alias === 'LE', 'beside the cursor: the exact alias first, then the ones that start with it, shortest first');
ok(candidates(list, '').length === 0 && candidates(list, 'zzz').length === 0, 'nothing typed, or nothing like it, offers nothing');

// the Up arrow walks back through what was typed
let hist: string[] = [];
for (const c of ['l', 'wall', 'wall', 'tr', 'l']) hist = remember(hist, c);
ok(hist.join() === 'L,WALL,TR,L', 'what was run is remembered, the same one twice running once');
ok(recall(hist, 1) === 'L' && recall(hist, 2) === 'TR' && recall(hist, 4) === 'L' && recall(hist, 5) === '' && recall(hist, 0) === '', 'one step back is the last one run; past either end is nothing');
ok(remember(hist, '') === hist && remember(['A', 'B', 'C'], 'd', 3).join() === 'B,C,D', 'nothing typed adds nothing; the oldest go first');
ok(parseHistory(JSON.stringify(hist)).join() === hist.join() && parseHistory('nope').length === 0 && parseHistory('{"a":1}').length === 0, 'kept and read back; unreadable is none');

// what was kept is read back; a newer version's data is carried
const round = parseStored(JSON.stringify(st));
ok(JSON.stringify(round) === JSON.stringify(st), 'kept and read back the same');
ok(parseStored('not json').mine.length === 0 && parseStored(null).removed.length === 0 && parseStored('{"mine":3}').mine.length === 0, 'unreadable is nothing changed');
const future = parseStored(JSON.stringify({ v: 1, mine: [{ id: 'u.7', fn: 'draw.future', alias: 'fu', keys: '', options: { depth: 3 } }], removed: [] }));
ok(future.mine[0].fn === 'draw.future' && future.mine[0].alias === 'FU' && future.mine[0].options.depth === 3, 'a function this version does not know is carried');
ok(newId([{ id: 'u.1' }, { id: 'u.2' }], 1) === 'u.3', 'a new id clashes with none');

// the catalogue
const cat: FunctionDef[] = buildCatalog({
  lineGroups: [
    { name: 'Passage lines', tools: [{ key: 'wall', label: 'Wall' }, { key: 'ledge', label: 'Ledge' }] },
    { name: 'Annotation', tools: [{ key: 'text', label: 'Text' }, { key: 'callout', label: 'Note' }] },
  ],
  fills: [{ key: 'fill-sand', label: 'Sand' }],
  customFills: ['My grit'],
  symbols: [{ key: 'sym-pit', name: 'Pit', category: 'Floor' }],
  panels: [{ id: 'profile', title: 'Profile' }],
  optionsFor,
  show: (_d, v) => String(v),
});
ok(new Set(cat.map((f) => f.id)).size === cat.length, 'every function has its own id');
ok(cat.every((f) => GROUP_ORDER.includes(f.group) && f.label && f.hint), 'every function is named, described and in a known group');
const line = cat.find((f) => f.id === 'draw.line')!;
const type = line.options.find((o) => o.id === 'type')!;
ok(type.kind === 'choice' && type.choices.map((c) => c.value).join() === 'wall,ledge', 'Line has a Type of every line type; text and notes are functions of their own');
ok(line.options.map((o) => o.id).join() === 'type,layer,detail,close', 'Line offers its Type, Layer and options, less the ones that belong to the device');
// a drawing function's Layer (spec 2026-12-23-layers-design): "Line with Type = Wall, Layer = Upper walls"
const layerOpt = line.options.find((o) => o.id === 'layer')!;
ok(layerOpt.kind === 'text' && layerOpt.label === 'Layer', 'the Layer is typed as a name (a shortcut follows the account into every cave)');
ok(['draw.line', 'draw.text', 'draw.callout', 'draw.fill', 'draw.symbol'].every((id) => cat.find((f) => f.id === id)!.options.some((o) => o.id === 'layer')), 'every drawing function that draws one thing can preset its Layer');
ok(!cat.find((f) => f.id === 'edit.eraser')!.options.some((o) => o.id === 'layer') && !cat.find((f) => f.id === 'draw.brush')!.options.some((o) => o.id === 'layer'), 'the eraser and the brush have none');
const upperWall: Shortcut = { id: 'u.2', fn: 'draw.line', alias: 'UW', keys: '', options: { type: 'wall', layer: 'Upper walls' } };
ok(describe(upperWall, cat) === 'Line · Type: Wall · Layer: Upper walls', `a shortcut with a Layer in words (${describe(upperWall, cat)})`);
const keptLayer = parseStored(JSON.stringify(put(emptyStored(), upperWall)));
ok(keptLayer.mine[0].options.layer === 'Upper walls' && matchAlias(effective(keptLayer), 'uw')?.options.layer === 'Upper walls', 'the Layer is kept and runs with the shortcut');
ok(matchLayer('upper walls', [{ id: 'own1', name: 'Upper walls' }, { id: 'kind', name: 'Walls' }]) === 'own1' && matchLayer('Lower walls', [{ id: 'own1', name: 'Upper walls' }]) === null, 'its name finds the layer in the open cave; one it does not have finds none (drawn on the usual layer)');
const rf = readFileSync(new URL('../src/lib/run-function.ts', import.meta.url), 'utf8');
ok(rf.includes("id !== 'layer'") && rf.includes('drawPreset.layer = layer'), 'a Layer is not a command option: it is held for the tool the shortcut armed');
ok(cat.some((f) => f.id === 'draw.text') && cat.some((f) => f.id === 'draw.callout') && cat.some((f) => f.id === 'panel.profile'), 'text, notes and each panel are functions');
ok(cat.find((f) => f.id === 'draw.fill')!.options[0].kind === 'choice' && (cat.find((f) => f.id === 'draw.fill')!.options[0] as { choices: { value: string }[] }).choices.map((c) => c.value).join() === 'fill-sand,pat:My grit', 'a fill of the caver\'s own can be preset');
ok(cat.every((f) => new Set(f.options.map((o) => o.id)).size === f.options.length), 'no option twice on a function');
ok(describe(mineWall, cat) === 'Line · Type: Wall · Close curve: On', 'a shortcut in words');
ok(describe(future.mine[0], cat) === 'draw.future · depth: 3', 'an unknown one is named by its ids');
ok(firstValue(type) === 'wall' && firstValue({ id: 'x', label: 'X', kind: 'toggle' }) === true, 'an added option starts at a sensible value');
// a function's full name runs it
const names = nameShortcuts(cat);
ok(names.length === cat.length && names.every(isNameShortcut) && names.every((n) => Object.keys(n.options).length === 0), 'every function has its name, with its usual settings');
ok(matchAlias(list, 'line', names)?.fn === 'draw.line' && matchAlias(list, 'Select All', names)?.fn === 'edit.select-all' && matchAlias(list, 'thawall', names)?.fn === 'view.thaw-all', 'the whole name runs the function, typed without its spaces');
ok(matchAlias(list, 'profile', names)?.fn === 'panel.profile' && matchAlias(list, 'zoomtothewholecave', names)?.fn === 'view.zoom-extents', 'panels and long names too');
ok(matchAlias(list, 'lin', names) === undefined, 'part of a name is not the name');
ok(matchAlias(list, 'wall', names)?.options.type === 'wall', 'an alias still runs with its settings');
const trimmed = [...list, { id: 'u.t', fn: 'edit.eraser', alias: 'TRIM', keys: '', options: {} }];
ok(matchAlias(trimmed, 'trim', names)?.fn === 'edit.eraser' && candidates(trimmed, 'trim', names).filter((s) => s.alias === 'TRIM').length === 1, 'an alias spelled like a name wins, and the name is not offered twice');
const off = candidates(list, 'se', names).map((s) => s.alias);
ok(off.includes('SELECTALL'), 'names are offered as they are typed');
ok(candidates(list, 'l', names).map((s) => s.alias).slice(0, 3).join() === 'L,LE,LEDGE' && !candidates(list, 'l', names).some((s) => s.alias === 'LINE'), 'aliases come before names; a name that only repeats an alias already offered is left out');
ok(candidates(list, 'line', names)[0].alias === 'LINE' && candidates(list, 'line', names)[0].fn === 'draw.line', 'but typed in full it is there, on top');
ok(normalizeTyped('Zoom to the whole cave') === 'ZOOMTOTHEWHOLECAVE', 'a long name is not cut short');
const nameSet = names.map((n) => n.alias);
ok(new Set(nameSet).size === nameSet.length, `no two functions share a name (${nameSet.filter((n, i) => nameSet.indexOf(n) !== i).join()})`);

// every shipped shortcut names a function the catalogue has (line types are checked against the engine in the app)
const full = new Set(cat.map((f) => f.id));
ok(DEFAULTS.every((s) => full.has(s.fn)), `every shipped shortcut runs a real function (${DEFAULTS.filter((s) => !full.has(s.fn)).map((s) => s.fn).join()})`);
ok(DEFAULTS.every((s) => Object.keys(s.options).every((o) => cat.find((f) => f.id === s.fn)!.options.some((x) => x.id === o))), 'and presets only options that function has');

console.log(bad ? 'FAILED' : 'alias checks ok');
process.exit(bad ? 1 : 0);
