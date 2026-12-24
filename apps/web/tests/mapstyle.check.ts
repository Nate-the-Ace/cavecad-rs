// Own Map Style presets kept under cavecad.styles: saved from a cave's style, read back, unknown keys carried, and junk
// never throws. Seeded so a failure can be replayed: FUZZ_SEED=<n> npm run test:mapstyle
import { readOwnPresets, ownPresetFrom, upsertOwnPreset } from '../src/lib/map-style-presets.ts';
import { LIGHT_DIRECTIONS, TEXTURES, FILL_MODES, FONTS, CASES, nearestLight, isWash, kindLayout } from '../src/lib/sheet-look-options.ts';

let failed = 0;
const eq = (a: unknown, b: unknown, what: string) => {
  if (JSON.stringify(a) !== JSON.stringify(b)) { failed++; console.error(`FAIL ${what}: ${JSON.stringify(a)} != ${JSON.stringify(b)}`); }
};
const p = ownPresetFrom('Pitfall print', { preset: 'Classic ink', paper: '#ffffff', kinds: { wall: { color: '#222222', mm: 0.5 } } });
eq(p, { name: 'Pitfall print', base: 'Classic ink', paper: '#ffffff', parts: [['wall', 'color', '#222222'], ['wall', 'weight', '0.5']] }, 'from style');
eq(ownPresetFrom('m', { preset: 'Blueprint', paper: '#000000', kinds: { label: { mask: true, maskScale: 1.25, opacity: 0.5, linetype: 'dashed' } } }).parts,
  [['label', 'opacity', '0.5'], ['label', 'linetype', 'dashed'], ['label', 'mask', '1'], ['label', 'maskscale', '1.25']], 'mask and the rest');
eq(ownPresetFrom('s', { preset: 'Classic ink', paper: '#ffffff', kinds: { sheet: { 'fill.mode': 'flat', 'overlap.shadow': '1' } } }).parts,
  [['sheet', 'fill.mode', 'flat'], ['sheet', 'overlap.shadow', '1']], 'the sheet look is carried by part name');
eq(ownPresetFrom('p', { preset: 'Classic ink', paper: '#ffffff', kinds: { page: { title: 'banner', north: 'star', bar: 'dual' } } }).parts,
  [['page', 'title', 'banner'], ['page', 'north', 'star'], ['page', 'bar', 'dual']], 'the page look is kept in an own preset too');
eq(ownPresetFrom('w', { preset: 'Classic ink', paper: '#ffffff', kinds: { name: { font: 'serif', italic: true, case: 'upper', spacing: 0.15, sizePt: 14 }, wall: { taperMm: 2 } } }).parts,
  [['name', 'font', 'serif'], ['name', 'italic', '1'], ['name', 'case', 'upper'], ['name', 'spacing', '0.15'], ['name', 'size', '14'], ['wall', 'taper', '2']], 'words parts and taper');
const stored = JSON.stringify([{ ...p, future: 42 }]);
eq((readOwnPresets(stored)[0] as unknown as { future: number }).future, 42, 'unknown key carried');
eq(readOwnPresets(stored)[0].parts, p.parts, 'parts read back');
eq(readOwnPresets('not json'), [], 'junk reads as none');
eq(readOwnPresets(null), [], 'nothing kept reads as none');
eq(readOwnPresets('[{"name":"a","base":"b","parts":[["wall","color"],["wall","color","#000000"],[1,2,3]]}]')[0].parts, [['wall', 'color', '#000000']], 'junk parts left out');
eq(upsertOwnPreset([p], { ...p, paper: '#000000' }).length, 1, 'same name replaces');
eq(upsertOwnPreset([p], { ...p, name: 'Other' }).length, 2, 'a new name adds');

// the Passage and Overlaps groups' choices: eight compass points 45 degrees apart, top left first; seven textures; washes
eq(LIGHT_DIRECTIONS.map(([d]) => d), [315, 0, 45, 90, 135, 180, 225, 270], 'light directions in degrees');
eq(LIGHT_DIRECTIONS.find(([d]) => d === 135)?.[1], 'Bottom right', 'light 135 is bottom right');
eq(new Set(LIGHT_DIRECTIONS.map(([d]) => d)).size, 8, 'eight distinct points');
eq([nearestLight(315), nearestLight(-45), nearestLight(350), nearestLight(721), nearestLight(NaN)], [315, 315, 0, 0, 315], 'nearest compass point');
eq(TEXTURES.map(([t]) => t), ['none', 'grain', 'wash', 'parchment', 'linen', 'grid', 'rock'], 'textures');
eq(FILL_MODES.filter(([m]) => isWash(m)).map(([m]) => m), ['depth', 'height'], 'washes want the key');

// the Kind group's words and line controls (W3, K4): the four families and three cases the engine takes, and which rows a kind gets
eq(FONTS.map(([f]) => f), ['sans', 'serif', 'mono', 'cond'], 'fonts');
eq(CASES.map(([c]) => c), ['as', 'upper', 'small'], 'cases');
eq([kindLayout({ words: true, line: false }), kindLayout({ words: false, line: true }), kindLayout({ words: false, line: false }), kindLayout(undefined), kindLayout({ words: true, line: true })],
  ['words', 'line', 'plain', 'plain', 'words'], 'kind layouts');

// fuzz: 2000 junk texts never throw and only give presets with a string name and base and array parts
const seed = Number(process.env.FUZZ_SEED ?? 20261223) >>> 0;
let state = seed || 1;
const rand = () => {
  state = (state + 0x6d2b79f5) >>> 0;
  let t = state;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const int = (n: number) => Math.floor(rand() * n);
const pick = <T>(xs: T[]): T => xs[int(xs.length)];
const atoms: unknown[] = [null, true, false, 0, -1, 1e308, '', 'x', 'Classic ink', '#ffffff', [], {}, [['wall', 'color', '#000000']], ['a', 'b'], { name: 1 }];
function value(depth: number): unknown {
  if (depth > 4 || rand() < 0.4) return pick(atoms);
  if (rand() < 0.5) return Array.from({ length: int(6) }, () => value(depth + 1));
  const o: Record<string, unknown> = {};
  for (const k of ['name', 'base', 'paper', 'parts', 'extra', '__proto__', 'constructor']) if (rand() < 0.6) o[k] = value(depth + 1);
  return o;
}
function junk(): string {
  const good = JSON.stringify([p, { ...p, name: 'b', parts: value(1) }, value(0)]);
  switch (int(6)) {
    case 0: return good.slice(0, int(good.length)); // truncated
    case 1: return JSON.stringify(value(0));
    case 2: return JSON.stringify(Array.from({ length: 5000 }, () => pick(atoms))); // huge array
    case 3: return String.fromCharCode(...Array.from({ length: int(64) }, () => int(256)));
    case 4: return JSON.stringify([{ name: pick(atoms), base: pick(atoms), parts: pick(atoms) }]);
    default: return good;
  }
}
let fuzzBad = 0;
for (let i = 0; i < 2000; i++) {
  const text = junk();
  let out: unknown;
  try {
    out = readOwnPresets(text);
  } catch (e) {
    if (fuzzBad++ < 10) console.error(`FAIL threw on ${JSON.stringify(text.slice(0, 80))}: ${e}`);
    continue;
  }
  const ok = Array.isArray(out) && out.every((q) => q && typeof q.name === 'string' && typeof q.base === 'string' && Array.isArray(q.parts)
    && (q.parts as unknown[]).every((x) => Array.isArray(x) && x.length === 3 && x.every((y) => typeof y === 'string')));
  if (!ok && fuzzBad++ < 10) console.error(`FAIL bad result for ${JSON.stringify(text.slice(0, 80))}: ${JSON.stringify(out).slice(0, 120)}`);
}
if (fuzzBad) { failed += fuzzBad; console.error(`fuzz: ${fuzzBad} bad (seed ${seed})`); }
if (failed) process.exit(1);
console.log(`map style: ok (fuzz seed ${seed})`);
