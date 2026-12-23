// The passage on sheets (sheet-passage-draw.ts, sheet-key.ts): colour ramps, black-and-white greys, the shadow's
// offset for each light direction, texture seeding, the floor split into under and over regions, and the key's labels.
import { FILL_STEPS, addTris, addWalls, lightOffset, needsPassage, parseHex, passageRegions, rampColor, rangeT, shadowBlurMm, textureTile, toGrey, usesPassage, type PathSink } from '../src/lib/sheet-passage-draw.ts';
import { keyCaption, keyColor, keyLabels, KEY_STEPS } from '../src/lib/sheet-key.ts';
import type { SheetLook, SheetPassage } from '../src/lib/engine';

let failed = 0;
const ok = (cond: boolean, what: string) => {
  if (!cond) {
    failed++;
    console.error(`FAIL ${what}`);
  }
};
const eq = (a: unknown, b: unknown, what: string) => ok(JSON.stringify(a) === JSON.stringify(b), `${what}: ${JSON.stringify(a)} != ${JSON.stringify(b)}`);
const lum = (hex: string) => {
  const [r, g, b] = parseHex(hex).map((c) => {
    const v = c / 255;
    return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const isGrey = (hex: string) => {
  const [r, g, b] = parseHex(hex);
  return r === g && g === b;
};

// ramps
eq(rampColor('depth', 1), '#e6e6e6', 'depth: the highest floor is pale');
eq(rampColor('depth', 0), '#3c3c3c', 'depth: the deepest floor is dark');
ok(lum(rampColor('depth', 0.25)) < lum(rampColor('depth', 0.75)), 'depth: deeper is darker');
for (let i = 0; i <= 10; i++) ok(isGrey(rampColor('depth', i / 10)), `depth ${i / 10} is a grey`);
{
  const [r0, , b0] = parseHex(rampColor('height', 0));
  const [r1, , b1] = parseHex(rampColor('height', 1));
  ok(b0 > r0, 'height: the lowest floor is blue');
  ok(r1 > b1, 'height: the highest floor is warm');
}
eq(rampColor('height', -3), rampColor('height', 0), 'height clamps below');
eq(rampColor('depth', 7), rampColor('depth', 1), 'depth clamps above');
eq(rangeT(-25, [-42, -8]), 0.5, 'range: the middle is 0.5');
eq(rangeT(5, [5, 5]), 0.5, 'a flat range is the middle');

// toGrey
eq(toGrey('#ffffff'), '#ffffff', 'white stays white');
eq(toGrey('#000000'), '#000000', 'black stays black');
eq(toGrey('#777777'), '#777777', 'a grey stays itself');
eq(toGrey('#fff'), '#ffffff', 'short hex');
for (const c of ['#e7dcc3', '#1d4f80', '#d1352b', '#4a7fb5', rampColor('height', 0.3)]) {
  const g = toGrey(c);
  ok(isGrey(g), `${c} becomes a grey`);
  ok(Math.abs(lum(g) - lum(c)) < 0.006, `${c} keeps its lightness (${lum(c).toFixed(3)} vs ${lum(g).toFixed(3)})`);
}
eq(toGrey('nonsense'), '#000000', 'unreadable is black');

// the shadow falls away from the light (canvas axes: x right, y down)
const s = Math.SQRT1_2;
const dirs: [number, [number, number]][] = [
  [0, [0, 1]], // light from the top: shadow below
  [45, [-s, s]], // top right: below left
  [90, [-1, 0]], // right: left
  [135, [-s, -s]], // bottom right: above left
  [180, [0, -1]], // bottom: above
  [225, [s, -s]], // bottom left: above right
  [270, [1, 0]], // left: right
  [315, [s, s]], // top left: below right
];
for (const [deg, [x, y]] of dirs) {
  const [dx, dy] = lightOffset(deg, 2);
  ok(Math.abs(dx - 2 * x) < 1e-9 && Math.abs(dy - 2 * y) < 1e-9, `light ${deg}: offset ${dx},${dy} wants ${2 * x},${2 * y}`);
}
ok(shadowBlurMm(1) < shadowBlurMm(12), 'softer blurs more');
eq(shadowBlurMm(99), shadowBlurMm(12), 'softness clamps to 12');
eq(shadowBlurMm(NaN), shadowBlurMm(5), 'unreadable softness is the default');

// textures: the same seed, the same tile; another seed, another tile
for (const k of ['grain', 'wash', 'parchment', 'linen', 'grid', 'rock'] as const) {
  const a = textureTile(k, 7);
  const b = textureTile(k, 7);
  ok(!!a && a.marks.length > 0, `${k} has marks`);
  eq(a, b, `${k} is the same from the same seed`);
}
for (const k of ['grain', 'wash', 'parchment', 'rock'] as const) ok(JSON.stringify(textureTile(k, 7)) !== JSON.stringify(textureTile(k, 8)), `${k} changes with the seed`);
ok(JSON.stringify(textureTile('grain', 7)) !== JSON.stringify(textureTile('rock', 7)), 'kinds differ on one seed');
eq(textureTile('none', 7), null, 'no texture, no tile');

// floor regions on a tiny crossing: two lower triangles under the upper passage, three open ones
const look = (fillMode: SheetLook['fillMode'], over: Partial<SheetLook['overlap']> = {}, texture: SheetLook['texture'] = 'none'): SheetLook => ({
  fillMode,
  fillColor: '#e7dcc3',
  fillOpacity: 0.6,
  edge: 0.3,
  texture,
  overlap: { gap: false, dashed: false, shadow: false, covers: false, light: 315, soft: 5, ...over },
});
const P: SheetPassage = {
  tris: [
    [[0, 0], [1, 0], [0, 1]],
    [[1, 0], [1, 1], [0, 1]], // wound the other way round
    [[2, 0], [3, 0], [2, 1]],
    [[0, 5], [1, 5], [0, 6]],
    [[4, 4], [5, 4], [4, 5]],
  ],
  tri_z: [-42, -40, -30, -8, -20],
  tri_under: [true, true, false, false, false],
  z_range: [-42, -8],
  walls: [
    { pts: [[0, 0], [3, 0]], under: false },
    { pts: [[0, 1], [1, 1]], under: true },
    { pts: [[5, 5]], under: false }, // too short to draw
  ],
};
{
  const r = passageRegions(P, look('flat'), false);
  eq([r.under.length, r.over.length], [2, 3], 'flat: two under, three over');
  eq([r.underBins.length, r.overBins.length], [1, 1], 'flat: one colour per region');
  eq(r.overBins[0].color, '#e7dcc3', 'flat: the tint');
  eq(passageRegions(P, look('flat'), true).overBins[0].color, toGrey('#e7dcc3'), 'flat in B&W: its grey');
  const d = passageRegions(P, look('depth'), false);
  eq(d.underBins.reduce((n, b) => n + b.tris.length, 0), 2, 'depth: every under triangle in a step');
  eq(d.overBins.reduce((n, b) => n + b.tris.length, 0), 3, 'depth: every over triangle in a step');
  ok(d.overBins.length === 3 && d.underBins.length === 2, 'depth: one step per distinct height here');
  ok(d.underBins.length + d.overBins.length <= 2 * FILL_STEPS, 'at most FILL_STEPS per region');
  const h = passageRegions(P, look('height'), true);
  ok([...h.underBins, ...h.overBins].every((b) => isGrey(b.color)), 'height in B&W: greys');
  const n = passageRegions(P, look('none'), false);
  eq([n.under.length, n.over.length, n.underBins.length, n.overBins.length], [2, 3, 0, 0], 'none: regions but no fill');
}
{
  // the path builders: every triangle wound one way, walls as polylines
  const ops: string[] = [];
  const pts: [number, number][] = [];
  const sink: PathSink = { moveTo: (x, y) => (ops.push('M'), pts.push([x, y])), lineTo: (x, y) => (ops.push('L'), pts.push([x, y])), closePath: () => ops.push('Z') };
  const id = (x: number, y: number): [number, number] => [x, -y]; // y flips, as on a sheet
  eq(addTris(sink, P.tris, [0, 1, 99], id), 2, 'two triangles added, the missing one skipped');
  eq(ops.join(''), 'MLLZMLLZ', 'triangles as closed paths');
  for (let t = 0; t < 2; t++) {
    const [a, b, c] = pts.slice(t * 3, t * 3 + 3);
    ok((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) > 0, `triangle ${t} wound the same way`);
  }
  ops.length = 0;
  eq(addWalls(sink, P.walls, true, id), 1, 'one under wall');
  eq(addWalls(sink, P.walls, false, id), 1, 'one over wall (the one-point piece skipped)');
  eq(addWalls(sink, P.walls, null, id), 2, 'all walls');
}
ok(!usesPassage(look('none')) && !needsPassage(look('none')), 'nothing on: no floor needed');
ok(!usesPassage(look('none', {}, 'rock')) && needsPassage(look('none', {}, 'rock')), 'rock speckle needs the floor to keep off it');
ok(usesPassage(look('none', { gap: true })) && usesPassage(look('flat')), 'an overlap or a fill uses the floor');

// the key
eq(keyLabels([-42, -8], 'metric'), { high: '-8 m', low: '-42 m' }, 'key labels in metres');
eq(keyLabels([-42, -8], 'imperial'), { high: '-26 ft', low: '-138 ft' }, 'key labels in feet');
eq(keyLabels([-3.2, -1.1], 'metric'), { high: '-1.1 m', low: '-3.2 m' }, 'a small range gets a decimal');
eq(keyCaption('depth'), 'DEPTH', 'depth caption');
eq(keyCaption('height'), 'HEIGHT', 'height caption');
eq(keyCaption('flat'), '', 'no caption for a flat tint');
eq(keyColor('depth', 0, false), rampColor('depth', 1), 'the key starts at the high end');
eq(keyColor('depth', KEY_STEPS - 1, false), rampColor('depth', 0), 'the key ends at the low end');
ok(isGrey(keyColor('height', 3, true)), 'height key in B&W is grey');

if (failed) {
  console.error(`${failed} sheet passage check(s) failed`);
  process.exit(1);
}
console.log('sheet passage checks passed');
