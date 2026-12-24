// A viewframe overrides layers like an AutoCAD viewport (lib/frame-layers.ts, lib/layer-looks.ts): VP Show hides a layer
// in that frame only, a VP look changes it there only (a point symbol on its family's default layer too), trip overrides
// hide a trip's things there, and Plot off draws in the preview but is left out when printing.
import { familyShown, frameLooks, frameShows, printedLegend, surveyDrops, vpShowPatch, PLOTS_ALL, type FrameOverrides } from '../src/lib/frame-layers.ts';
import { layerIdOf, readLayerLooks, sheetBase } from '../src/lib/layer-looks.ts';
import type { TypeStyle } from '../src/lib/engine.ts';

let failed = 0;
const eq = (a: unknown, b: unknown, what: string) => {
  if (JSON.stringify(a) !== JSON.stringify(b)) { failed++; console.error(`FAIL ${what}: ${JSON.stringify(a)} != ${JSON.stringify(b)}`); }
};

const parts = { mm: 0.4, weight: 2.4, opacity: 1, linetype: 'solid', pattern: [], mask: false, maskScale: 1.1, font: 'sans', italic: false, case: 'as', spacing: 0, sizePt: 9, taperMm: 0 };
const stal = { key: 'sym-stalactite', label: 'Stalactite', ink: 'text', color: '#222222', words: false, line: false, under_opacity: 0.4, layer: '', ...parts } as unknown as TypeStyle;
const wall = { ...stal, key: 'wall', label: 'Wall', color: '#111111', line: true } as unknown as TypeStyle;

// a symbol family's default layer lists its point symbols (`members`), so a symbol finds its family's layer
const looks = readLayerLooks({
  'L-wall': { kind: 'wall', own: false, color: '#111111', ...parts },
  'L-symfam': { kind: 'symfam-speleothems', own: false, color: '#333333', ...parts, members: ['sym-stalactite', 'sym-column', 7] },
  'L-own': { kind: null, own: true, color: '#00ff00', ...parts },
});
eq(layerIdOf('sym-stalactite', undefined, looks), 'L-symfam', 'a point symbol is on its family layer');
eq(layerIdOf('wall', undefined, looks), 'L-wall', 'a kind is on its default layer');
eq(layerIdOf('wall', 'L-own', looks), 'L-own', 'a thing on a layer of its own is there');
eq(layerIdOf('nope', undefined, looks), undefined, 'a kind no layer lists has none');

// the symbol on its default layer with a frame override: the frame's colour wins over its palette entry
const frame: FrameOverrides = { layers: { 'L-symfam': { color: '#ff0000', weight: 0.7 }, 'L-wall': { show: false } } };
const fl = frameLooks(frame);
eq([...fl.keys()], ['L-symfam'], 'VP Show alone carries no look');
const framed = sheetBase('sym-stalactite', stal, undefined, looks, fl)!;
eq([framed.color, framed.mm], ['#ff0000', 0.7], "a symbol on its family's default layer takes the frame's VP look");
eq(sheetBase('sym-stalactite', stal, undefined, looks)!.color, '#222222', 'the same symbol in another frame keeps its own entry');
const noMembers = readLayerLooks({ 'L-symfam': { kind: 'symfam-speleothems', own: false, color: '#333333', ...parts } });
eq(sheetBase('sym-stalactite', stal, undefined, noMembers, fl)!.color, '#222222', 'without members the symbol would miss its layer (the bug this guards)');
eq(sheetBase('wall', wall, undefined, looks, fl)!.color, '#111111', "a layer the frame only hides keeps the layer's look");
// a VP linetype brings its pattern; solid has none
const lt = frameLooks({ layers: { L: { linetype: 'dashed', opacity: 0.3 } } }, (n) => (n === 'dashed' ? [2, -1] : undefined)).get('L')!;
eq([lt.linetype, lt.pattern, lt.opacity], ['dashed', [2, -1], 0.3], 'VP linetype and opacity');
eq(frameLooks({ layers: { L: { linetype: 'solid' } } }).get('L')!.pattern, [], 'VP solid has no pattern');
eq(frameLooks(null).size, 0, 'no frame: no looks');

// VP Show and trip overrides: in that frame only
const shows = frameShows(frame);
eq(shows('L-wall', 'w1'), false, 'VP Show off hides the layer in the frame');
eq(shows('L-symfam', 's1'), true, 'a VP look alone hides nothing');
eq(frameShows({})('L-wall', 'w1'), true, 'another frame shows it');
eq(frameShows({ hide: ['t1'] })('L-wall', 't1'), false, "a thing the frame's trip override hides");
eq(frameShows({ hide: ['t1'] })('L-wall', 't2'), true, 'other things show');
eq(frameShows(null)(undefined, undefined), true, 'the quick sheet shows everything');

// Plot off: drawn in the preview, left out when printing (the layer, or the thing)
const noplot = { layers: ['L-wall'], things: ['s9'] };
eq([frameShows({}, false, noplot)('L-wall', 'w1'), frameShows({}, false, noplot)('L-symfam', 's9')], [true, true], 'the preview draws what does not plot');
eq([frameShows({}, true, noplot)('L-wall', 'w1'), frameShows({}, true, noplot)('L-symfam', 's9'), frameShows({}, true, noplot)('L-symfam', 's1')], [false, false, true], 'printing leaves it out');
eq(frameShows(null, true, noplot)('L-wall'), false, 'printing the quick sheet leaves a Plot-off layer out too');
eq(frameShows({}, true, PLOTS_ALL)('L-wall', 'w1'), true, 'everything plots: all printed');

// the Shows buttons: a family's state from VP Show of its layers, and the patch that switches them
eq(familyShown({ layers: { a: { show: false } } }, ['a', 'b']), 'mixed', 'some of a family hidden: mixed');
eq(familyShown({ layers: { a: { show: false }, b: { show: false } } }, ['a', 'b']), false, 'all hidden: off');
eq(familyShown({}, ['a']), true, 'none hidden: on');
eq(familyShown({}, []), true, 'a family with no layers reads on');
eq(vpShowPatch(['a', 'b'], false), { a: { show: false }, b: { show: false } }, 'off: VP Show off on each');
eq(vpShowPatch(['a'], true), { a: { show: null } }, 'on: back to the layer (cleared)');

// VP look values that came by another door (a whole sheet stored at once) are checked here: only good ones are used
const junk = frameLooks({ layers: { L: { color: 'red', weight: 0, opacity: 2 } as never, M: { color: '#AbCdEf', weight: -1, opacity: -0.1 } as never, N: { weight: 0.5, opacity: 0 } } });
eq(junk.has('L'), false, 'a bad colour, weight 0 and opacity 2 give no look');
eq(junk.get('M'), { color: '#AbCdEf' }, 'a good colour is kept, a weight below 0 and opacity below 0 are not');
eq(junk.get('N'), { mm: 0.5, opacity: 0 }, 'weight above 0 and opacity 0 are fine');
eq(frameLooks({ layers: { L: null as never } }).size, 0, 'a broken entry is skipped');
eq(frameLooks({ layers: { L: { weight: 12 } } }).size, 0, 'a weight over 10 mm (the engine refuses it) is not used');
eq(frameLooks({ layers: { L: { weight: 10 } } }).get('L'), { mm: 10 }, 'a weight of exactly 10 mm is kept');

// survey walls have no id: the trips a frame (or a print) leaves out are built again without
eq(surveyDrops({ drop: ['t2', 't1'] }), ['t1', 't2'], "a frame's own trip drops");
eq(surveyDrops({ drop: ['t1'] }, false, { layers: [], things: [], trips: ['t3'] }), ['t1'], 'the preview draws trips that do not plot');
eq(surveyDrops({ drop: ['t1'] }, true, { layers: [], things: [], trips: ['t3', 't1'] }), ['t1', 't3'], 'printing leaves them out too');
eq(surveyDrops(null, true, { layers: [], things: [], trips: ['t3'], profile_trips: ['t4'] }, true), ['t4'], 'a profile frame reads the profile walls');
eq(surveyDrops(null), [], 'nothing left out');

// the printed legend leaves out a kind whose layer does not plot
const entries = [{ kind: 'wall' }, { kind: 'centerline' }, { kind: 'pit' }];
const lay = (k: string) => ({ wall: 'L-wall', centerline: 'L-c' })[k];
eq(printedLegend(entries, true, noplot, lay).map((e) => e.kind), ['centerline', 'pit'], 'Plot off: not in the printed legend');
eq(printedLegend(entries, false, noplot, lay).length, 3, 'the preview lists it');
// an entry is a layer: it is judged by its own layer (two layers of one kind, one not plotted)
const byLayer = [{ kind: 'wall', layer: 'L-wall' }, { kind: 'wall', layer: 'L-mine' }];
eq(printedLegend(byLayer, true, noplot, lay).map((e) => e.layer), ['L-mine'], 'Plot judged by the entry\'s own layer');

if (failed) {
  console.error(`${failed} frame-layers check(s) failed`);
  process.exit(1);
}
console.log('frame layers ok');
