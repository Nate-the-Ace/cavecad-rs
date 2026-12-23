// The passage on sheets (sheet-passage-draw.ts, sheet-key.ts): colour ramps, black-and-white greys, the shadow's
// offset for each light direction, texture seeding, the floor split into under and over regions, and the key's labels.
import { FILL_STEPS, addTris, geometryKey, addWalls, lightOffset, needsPassage, parseHex, passageRegions, rampColor, rangeT, paperMottle, shadowBlurMm, textureTile, toGrey, usesPassage, type PathSink } from '../src/lib/sheet-passage-draw.ts';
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

// the sheet-size layer (parchment's and wash's blotches): the same seed and size, the same layer; nothing repeats at
// the fine tile's size; greys in black and white; darker towards the edges for parchment
for (const k of ['parchment', 'wash'] as const) {
  const a = paperMottle(k, 7, 250, 180, false)!;
  const b = paperMottle(k, 7, 250, 180, false)!;
  ok(!!a && a.cols * a.rows * 4 === a.data.length, `${k} has a sheet-size layer`);
  ok(a.cols * a.cellMm >= 250 && a.rows * a.cellMm >= 180, `${k} layer spans the box`);
  ok(Buffer.from(a.data).equals(Buffer.from(b.data)), `${k} layer is the same from the same seed`);
  ok(!Buffer.from(a.data).equals(Buffer.from(paperMottle(k, 8, 250, 180, false)!.data)), `${k} layer changes with the seed`);
  // not periodic at the fine tile's size (nor at the old 80 mm tile): rows of cells at x and x + tile differ
  for (const tileMm of [textureTile(k, 7)!.size, 80]) {
    const step = Math.round(tileMm / a.cellMm);
    let diff = 0;
    let n = 0;
    for (let j = 10; j < a.rows - 10; j += 7)
      for (let i = 0; i + step < a.cols; i += 3) {
        const o1 = (j * a.cols + i) * 4 + 3;
        const o2 = (j * a.cols + i + step) * 4 + 3;
        diff += Math.abs(a.data[o1] - a.data[o2]);
        n++;
      }
    ok(diff / n > 0.5, `${k} layer does not repeat every ${tileMm} mm (mean alpha difference ${(diff / n).toFixed(2)})`);
  }
  const grey = paperMottle(k, 7, 250, 180, true)!;
  let allGrey = true;
  for (let o = 0; o < grey.data.length; o += 4) if (grey.data[o + 3] > 0 && (grey.data[o] !== grey.data[o + 1] || grey.data[o + 1] !== grey.data[o + 2])) allGrey = false;
  ok(allGrey, `${k} layer is grey in black and white`);
  let maxA = 0;
  for (let o = 3; o < a.data.length; o += 4) maxA = Math.max(maxA, a.data[o]);
  ok(maxA < 0.5 * 255, `${k} layer stays gentle (max alpha ${maxA})`);
}
{
  const m = paperMottle('parchment', 7, 250, 180, false)!;
  const alphaAt = (xMm: number, yMm: number) => m.data[(Math.round(yMm / m.cellMm) * m.cols + Math.round(xMm / m.cellMm)) * 4 + 3];
  let edge = 0;
  let mid = 0;
  for (let y = 40; y <= 140; y += 10) {
    edge += alphaAt(0, y) + alphaAt(250, y);
    mid += alphaAt(110, y) + alphaAt(140, y);
  }
  ok(edge > mid, 'parchment darkens towards the edges');
}
for (const k of ['none', 'grain', 'linen', 'grid', 'rock'] as const) eq(paperMottle(k, 7, 250, 180, false), null, `${k} has no sheet-size layer`);
eq(paperMottle('parchment', 7, 0, 180, false), null, 'an empty box has no layer');
// the fine tiles of parchment and wash hold no big blotches (those are the sheet-size layer's)
for (const k of ['parchment', 'wash'] as const) ok(textureTile(k, 7)!.marks.every((m) => m.t !== 'blob'), `${k} tile has no blotches`);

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
  // a crossing: triangles 0 and 1 lie beneath another passage, whose triangles 3 and 4 are the upper side
  tri_covers: [false, false, false, true, true],
  z_range: [-42, -8],
  walls: [
    { pts: [[0, 0], [3, 0]], under: false },
    { pts: [[0, 1], [1, 1]], under: true },
    { pts: [[5, 5]], under: false }, // too short to draw
  ],
};
{
  const r = passageRegions(P, look('flat'), false);
  eq(r.under, [0, 1], 'flat: the triangles beneath another passage');
  eq([r.lower, r.upper], [[0, 1, 2], [3, 4]], 'flat: the upper side of the crossing drawn last, every other triangle first');
  eq([r.lowerBins.length, r.upperBins.length], [1, 1], 'flat: one colour per region');
  eq(r.upperBins[0].color, '#e7dcc3', 'flat: the tint');
  eq(passageRegions(P, look('flat'), true).upperBins[0].color, toGrey('#e7dcc3'), 'flat in B&W: its grey');
  const d = passageRegions(P, look('depth'), false);
  eq(d.lowerBins.reduce((n, b) => n + b.tris.length, 0), 3, 'depth: every lower triangle in a step');
  eq(d.upperBins.reduce((n, b) => n + b.tris.length, 0), 2, 'depth: every upper triangle in a step');
  ok(d.lowerBins.length === 3 && d.upperBins.length === 2, 'depth: one step per distinct height here');
  ok(d.lowerBins.length + d.upperBins.length <= 2 * FILL_STEPS, 'at most FILL_STEPS per region');
  const h = passageRegions(P, look('height'), true);
  ok([...h.lowerBins, ...h.upperBins].every((b) => isGrey(b.color)), 'height in B&W: greys');
  const n = passageRegions(P, look('none'), false);
  eq([n.lower.length, n.upper.length, n.lowerBins.length, n.upperBins.length], [3, 2, 0, 0], 'none: regions but no fill');
  // a lone passage: nothing over or under anything, all one lower region
  const lone = passageRegions({ ...P, tri_under: P.tris.map(() => false), tri_covers: P.tris.map(() => false) }, look('flat'), false);
  eq([lone.under.length, lone.lower.length, lone.upper.length], [0, 5, 0], 'a lone passage: one region, no crossing');
  // an older engine without tri_covers: everything lower, nothing breaks
  const { tri_covers: _gone, ...old } = P;
  eq(passageRegions(old as SheetPassage, look('flat'), false).upper, [], 'no tri_covers: no upper side');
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

{
  // the floor's cache key follows the survey's shape, not style edits
  const sc = { legs: [{ from: [0, 0, 0], to: [10, 0, -1] }], walls: [[[0, 1, 0], [10, 1, -1]]], lrud: [{ from: [0, 0, 0], to: [0, 0, -1.5] }] } as never;
  const same = { legs: [{ from: [0, 0, 0], to: [10, 0, -1] }], walls: [[[0, 1, 0], [10, 1, -1]]], lrud: [{ from: [0, 0, 0], to: [0, 0, -1.5] }] } as never;
  const moved = { legs: [{ from: [0, 0, 0], to: [10, 0.2, -1] }], walls: [[[0, 1, 0], [10, 1, -1]]], lrud: [{ from: [0, 0, 0], to: [0, 0, -1.5] }] } as never;
  const deeper = { legs: [{ from: [0, 0, 0], to: [10, 0, -1] }], walls: [[[0, 1, 0], [10, 1, -1]]], lrud: [{ from: [0, 0, 0], to: [0, 0, -2.5] }] } as never;
  ok(geometryKey(sc) === geometryKey(same), 'the same survey: the same key');
  ok(geometryKey(sc) !== geometryKey(moved) && geometryKey(sc) !== geometryKey(deeper), 'a moved station or a new down reading: a new key');
  ok(geometryKey({ legs: [], walls: [] } as never) === geometryKey({ legs: [], walls: [], lrud: [] } as never), 'no LRUD list reads as none');
}

if (failed) {
  console.error(`${failed} sheet passage check(s) failed`);
  process.exit(1);
}
console.log('sheet passage checks passed');

