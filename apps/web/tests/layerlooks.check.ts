// Sheets resolve a drawn thing's look through its layer: the thing's own look wins (laid on by ink.ts), then a viewframe's
// override for its layer, then a layer of its own's look, else its kind's palette entry exactly as before layers.
import { readLayerLooks, sheetBase, workingLook, NO_LAYER_LOOKS, type FrameLook } from '../src/lib/layer-looks.ts';
import { parseItemLook } from '../src/lib/item-look.ts';
import type { TypeStyle } from '../src/lib/engine.ts';

let failed = 0;
const eq = (a: unknown, b: unknown, what: string) => {
  if (JSON.stringify(a) !== JSON.stringify(b)) { failed++; console.error(`FAIL ${what}: ${JSON.stringify(a)} != ${JSON.stringify(b)}`); }
};

const parts = { mm: 0.4, weight: 2.4, opacity: 1, linetype: 'solid', pattern: [], mask: false, maskScale: 1.1, font: 'sans', italic: false, case: 'as', spacing: 0, sizePt: 9, taperMm: 0 };
const wall = { key: 'wall', label: 'Wall', ink: 'text', color: '#111111', words: false, line: true, under_opacity: 0.4, layer: 'WALLS', ...parts } as unknown as TypeStyle;
const text = { ...wall, key: 'text', label: 'Text', words: true, line: false } as unknown as TypeStyle;
const looks = readLayerLooks({
  'L-wall': { kind: 'wall', own: false, color: '#111111', ...parts },
  'L-own': { kind: null, own: true, ...parts, color: '#00ff00', mm: 0.9, linetype: 'dashed', pattern: [2, -1] },
  'L-bad': 'junk',
  'L-nocolor': { kind: null, own: true },
});

// a thing on its default layer: exactly its kind's palette entry (the same object: nothing changes for existing caves)
eq(sheetBase('wall', wall, undefined, looks) === wall, true, 'default layer keeps the palette entry');
eq(sheetBase('wall', wall, undefined, NO_LAYER_LOOKS) === wall, true, 'no layer looks loaded: palette entry');
eq(sheetBase('nope', undefined, undefined, looks), undefined, 'an unknown kind on its default layer has nothing, as before');
// a thing on a layer of its own: the layer's look, with what the look is for still from its kind
const own = sheetBase('wall', wall, 'L-own', looks)!;
eq([own.color, own.mm, own.linetype, own.pattern], ['#00ff00', 0.9, 'dashed', [2, -1]], 'own layer look wins over the kind');
eq([own.key, own.line, own.words], ['wall', true, false], 'kind says what the look is for');
eq(sheetBase('text', text, 'L-own', looks)!.words, true, 'words stay words on an own layer');
eq(sheetBase('wall', wall, 'L-unknown', looks) === wall, true, 'a layer id with no look falls back to the kind');
eq(looks.byId.has('L-bad') || looks.byId.has('L-nocolor'), false, 'junk entries left out');
eq(readLayerLooks('not an object').byId.size, 0, 'junk reads as no layers');
eq(readLayerLooks([1, 2]).byId.size, 0, 'an array reads as no layers');
// a viewframe's override for the layer sits over the layer, under the thing's own look
const frame = new Map<string, FrameLook>([['L-own', { color: '#0000ff', opacity: 0.5 }], ['L-wall', { color: '#ff00ff' }]]);
const framed = sheetBase('wall', wall, 'L-own', looks, frame)!;
eq([framed.color, framed.opacity, framed.mm], ['#0000ff', 0.5, 0.9], 'frame over own layer');
eq(sheetBase('wall', wall, undefined, looks, frame)!.color, '#ff00ff', 'frame finds a default-layer thing by its kind');
eq(sheetBase('wall', wall, undefined, looks, new Map())=== wall, true, 'an empty frame changes nothing');
// the thing's own look is laid on last (as ink.ts does): it wins over the frame and the layer
const item = parseItemLook('#ff0000;;;;;;');
eq(item.color ?? framed.color, '#ff0000', 'object override wins');
eq(item.mm ?? framed.mm, 0.9, 'parts the object leaves By Kind follow its layer');

// working views with the Layer looks switch on: the layer's look, the thing's own look on top, colour 7 for the theme
const wDark = workingLook('wall', wall, undefined, looks, undefined, true)!;
eq([wDark.color, wDark.weight, wDark.opacity, wDark.pattern], ['#ecf5fe', 2.4, 1, []], 'near-black default layer shown light on dark');
eq(workingLook('wall', wall, undefined, looks, undefined, false)!.color, '#111111', 'near-black stays black on light');
const wOwn = workingLook('wall', wall, 'L-own', looks, undefined, true)!;
eq([wOwn.color, wOwn.mm, wOwn.weight, wOwn.pattern], ['#00ff00', 0.9, 2.4, [2, -1]], 'own layer colour, mm and pattern (weight as the layer sends it)');
const wItem = workingLook('wall', wall, 'L-own', looks, '#ff0000;0.5;0.4;1;;;', true)!;
eq([wItem.color, wItem.mm, wItem.weight, wItem.opacity], ['#ff0000', 0.5, 3, 0.4], 'object override wins: colour, weight (mm x 6), opacity');
eq(workingLook('wall', wall, undefined, looks, '#000000;;;;;;', true)!.color, '#ecf5fe', 'an object colour of near-black is colour 7 too');
eq(workingLook('nope', undefined, undefined, looks, undefined, true), undefined, 'unknown kind: caller draws it as today');
eq(workingLook('wall', wall, undefined, looks, undefined, true, '#c0c8d0')!.color, '#c0c8d0', 'near-black shows in the theme text colour given');
eq('mask' in wItem, false, 'no masks in the working views');

// a thing drawn in a profile is on the Profile Wall layer (the scene names it): its kind's palette entry with only the
// parts set on that layer over it, so it looks like the plan wall until styled apart; frames find it by that layer
{
  const vl = readLayerLooks({
    'L-wall': { kind: 'wall', own: false, plane: 'plan', color: '#111111', ...parts },
    'L-pwall': { kind: 'profile|wall', own: false, plane: 'profile', color: '#111111', ...parts, parts: {} },
    'L-pwall2': { kind: 'profile|wall', own: false, plane: 'profile', color: '#0000ff', ...parts, parts: { color: '#0000ff' } },
  });
  eq(sheetBase('wall', wall, 'L-pwall', vl)!.color, '#111111', 'a profile wall with no look of its own is drawn as the plan wall');
  const blue = sheetBase('wall', wall, 'L-pwall2', vl)!;
  eq([blue.color, blue.mm, blue.line], ['#0000ff', 0.4, true], 'only the parts set on the profile layer change');
  eq(sheetBase('wall', wall, undefined, vl) === wall, true, 'the plan wall keeps its palette entry');
  const vpFrame = new Map<string, FrameLook>([['L-pwall', { color: '#ff0000' }]]);
  eq(sheetBase('wall', wall, 'L-pwall', vl, vpFrame)!.color, '#ff0000', "a frame's override of Profile wall reaches the profile wall");
  eq(sheetBase('wall', wall, undefined, vl, vpFrame) === wall, true, "and never the plan wall");
}

// a look set on Plan › Dripline is that layer's own: a plan thing (no layer from the scene) takes it, the profile and
// section ones keep the base; and the other way round
{
  const drip = { ...wall, key: 'dripline', label: 'Dripline', color: '#222222' } as unknown as TypeStyle;
  const vl = readLayerLooks({
    'L-drip': { kind: 'dripline', own: false, plane: 'plan', color: '#ff0000', ...parts, parts: { color: '#ff0000' } },
    'L-pdrip': { kind: 'profile|dripline', own: false, plane: 'profile', color: '#222222', ...parts, parts: {} },
    'L-sdrip': { kind: 'section|dripline', own: false, plane: 'section', color: '#0000ff', ...parts, parts: { color: '#0000ff' } },
  });
  eq(sheetBase('dripline', drip, undefined, vl)!.color, '#ff0000', 'the plan dripline takes its layer\'s own colour');
  eq(sheetBase('dripline', drip, 'L-pdrip', vl) === drip, true, 'the profile dripline keeps the base (same entry)');
  eq(sheetBase('dripline', drip, 'L-sdrip', vl)!.color, '#0000ff', 'the section dripline takes its own');
}

if (failed) { console.error(`${failed} layer look check(s) failed`); process.exit(1); }
console.log('layer looks ok');
