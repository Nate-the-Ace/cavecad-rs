// Map Style per-item properties (spec 2026-12-22-map-style-design): By Kind or a value, written through one engine door.
import { styleProps, BY_KIND, MASK_SCALE_RANGE, TRANSPARENCY_RANGE, WEIGHT_RANGE_MM } from '../src/lib/style-props.ts';
import { commonProps, sharedValue, type Value } from '../src/lib/properties.ts';

type S = { type: string; id: string; data: null; look?: string; source?: 'map' | 'sheet' };
let failed = 0;
const eq = (a: unknown, b: unknown, what: string) => {
  if (JSON.stringify(a) !== JSON.stringify(b)) {
    failed++;
    console.error(`FAIL ${what}: ${JSON.stringify(a)} != ${JSON.stringify(b)}`);
  }
};
const calls: [string, string, string][] = [];
const props = styleProps<S>({
  isDrawn: (s) => s.type === 'drawn',
  isMaskable: (s) => s.type === 'drawn' && s.id !== 'a',
  isWords: (s) => s.type === 'drawn' && s.id.startsWith('w'),
  lookOf: (s) => s.look,
  kindMask: (s) => s.id === 'k',
  setLineLook: (id, part, v) => {
    calls.push([id, part, v]);
    return 'ok';
  },
});
const by = Object.fromEntries(props.map((p) => [p.id, p]));
// things picked on a sheet: the Look is a sheet setting
const d = (id: string, look: string): S => ({ type: 'drawn', id, data: null, look, source: 'sheet' });
const plain = d('a', '');
const own = d('b', '#00aa00;0.6;0.75;1');
eq(props.map((p) => p.group), ['Look', 'Look', 'Look', 'Look', 'Look', 'Look', 'Look'], 'group');
eq(props.map((p) => p.id), ['look.color', 'look.weight', 'look.opacity', 'look.mask', 'look.maskscale', 'look.font', 'look.italic'], 'ids');
eq(by['look.mask'].applies(plain), false, 'a plain line has no mask');
eq(by['look.mask'].read(own), '1', 'mask on');
eq(by['look.mask'].read(d('b', ';;;0')), '0', 'mask off');
eq(by['look.mask'].read(d('b', '')), BY_KIND, 'mask By Kind');
eq(by['look.color'].applies({ type: 'station', id: 's', data: null, source: 'sheet' }), false, 'stations have no look');
// the same line picked on the Map (or any working view) has no Look; picked on a sheet it has
const onMap: S = { ...own, source: 'map' };
const unsaid: S = { ...own, source: undefined };
eq(props.filter((p) => p.applies(onMap)).map((p) => p.id), [], 'a line picked on the Map: no Look');
eq(props.filter((p) => p.applies(unsaid)).map((p) => p.id), [], 'a line picked with no source (a working view): no Look');
eq(commonProps([onMap], props).map((p) => p.id), [], 'the Map pick shares no Look setting');
eq(props.filter((p) => p.applies(own)).map((p) => p.id), ['look.color', 'look.weight', 'look.opacity', 'look.mask', 'look.maskscale'], 'the same line picked on the sheet: the Look');
eq(commonProps([own, onMap], props).map((p) => p.id), [], 'a sheet pick mixed with a Map pick shares no Look');
eq(by['look.color'].read(plain), BY_KIND, 'colour By Kind');
eq(by['look.color'].read(own), '#00aa00', 'own colour');
eq(by['look.weight'].read(own), 0.6, 'own weight mm');
eq(by['look.weight'].read(plain), BY_KIND, 'weight By Kind');
eq(by['look.opacity'].read(own), 25, 'transparency percent');
eq(by['look.opacity'].read(plain), BY_KIND, 'transparency By Kind');
eq(by['look.maskscale'].read(d('b', ';;;1;1.25')), 1.25, 'own mask size');
eq(by['look.maskscale'].read(plain), BY_KIND, 'mask size By Kind');
// a word's own Font and Italic (spec 2026-12-23-sheet-words-ink W4): words picked on a sheet only
const word = d('w1', ';;;;;serif;1');
eq(by['look.font'].applies(own), false, 'a line has no Font');
eq(by['look.font'].applies(word) && by['look.italic'].applies(word), true, 'a word picked on the sheet has Font and Italic');
eq(by['look.font'].applies({ ...word, source: 'map' }), false, 'a word picked on the Map has no Font');
eq(by['look.font'].read(word), 'serif', 'own font');
eq(by['look.italic'].read(word), '1', 'own italic');
eq(by['look.italic'].read(d('w2', ';;;;;;0')), '0', 'own upright');
eq(by['look.font'].read(d('w3', '')), BY_KIND, 'font By Kind');
eq(by['look.italic'].read(d('w3', '')), BY_KIND, 'italic By Kind');
eq(by['look.font'].read(d('w4', ';;;;;comic;x')), BY_KIND, 'an unknown font reads By Kind');
eq(by['look.font'].options!([word]).map(([v]) => v), [BY_KIND, 'sans', 'serif', 'mono', 'cond'], 'font choices');
calls.length = 0;
by['look.font'].write(word, 'cond');
by['look.font'].write(word, BY_KIND);
by['look.italic'].write(word, '0');
by['look.italic'].write(word, true);
by['look.italic'].write(word, null);
eq(calls, [['w1', 'font', 'cond'], ['w1', 'font', ''], ['w1', 'italic', '0'], ['w1', 'italic', '1'], ['w1', 'italic', '']], 'font and italic writes');
eq(by['look.font'].write(word, 'comic').startsWith('error'), true, 'an unknown font is refused');
eq(by['look.italic'].write(word, 'maybe').startsWith('error'), true, 'italic is On, Off or By Kind');
calls.length = 0;
// an old note colour and a leader's old paper backing come from the engine already folded into the look text
eq(by['look.color'].read(d('n', '#ff8800;;;;')), '#ff8800', 'a note colour reads through look.color');
by['look.opacity'].write(own, 50);
by['look.weight'].write(own, BY_KIND);
by['look.mask'].write(own, '0');
by['look.maskscale'].write(own, 1.5);
by['look.color'].write(own, BY_KIND);
eq(calls, [['b', 'opacity', '0.5'], ['b', 'weight', ''], ['b', 'mask', '0'], ['b', 'maskscale', '1.5'], ['b', 'color', '']], 'writes');
// Mask size is greyed while the resolved mask is off: the item's own, else its kind's
eq(by['look.maskscale'].disabled!(d('b', ';;;1')), null, 'own mask on: size can change');
eq(by['look.maskscale'].disabled!(d('b', '')), 'Mask is off', 'kind without a mask: greyed');
eq(by['look.maskscale'].disabled!(d('k', '')), null, 'kind with a mask: size can change');
eq(by['look.maskscale'].disabled!(d('k', ';;;0')), 'Mask is off', 'own mask off beats the kind');
// the weight list keeps an unusual thickness a picked thing has
eq(by['look.weight'].options!([d('b', ';0.45')]).some(([v]) => v === '0.45'), true, 'an own odd thickness is offered');
// two picked lines with different colours read VARIOUS; alike they share it
const red = d('r', '#ff0000;;');
const blue = d('u', '#0000ff;;');
eq(commonProps([red, blue], props).map((p) => p.id), ['look.color', 'look.weight', 'look.opacity', 'look.mask', 'look.maskscale'], 'two lines share the Look');
eq(sharedValue([red, blue], by['look.color']).various, true, 'different colours read VARIOUS');
eq(sharedValue([red, d('x', '#ff0000;;')], by['look.color']), { value: '#ff0000', various: false }, 'alike colours are shown');

// ---- fuzz: junk look texts and junk written values never throw, read in range and write only good values ----
let seed = Number(process.env.FUZZ_SEED ?? 20261223) >>> 0;
const rand = () => {
  // mulberry32
  seed = (seed + 0x6d2b79f5) >>> 0;
  let t = seed;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const pick = <T,>(xs: T[]): T => xs[Math.floor(rand() * xs.length)];
const PARTS = ['sans', 'serif', 'cond', 'Mono', '', ' ', '#00ff00', '#ABCDEF', '#abc', 'red', '0', '1', '-1', '0.5', '1.25', '99', '-5', 'NaN', 'Infinity', '1e9', 'abc', '2', '3.5', ';', '\u0000', '0x10'];
const junkLook = (): string => {
  if (rand() < 0.1) return pick(['', ';;;;', ';;;;;;;', 'undefined', 'null']);
  return Array.from({ length: Math.floor(rand() * 7) }, () => pick(PARTS)).join(';');
};
const JUNK: Value[] = [NaN, '', 'abc', -5, 999, null, 0, 1, 0.5, 1.5, 50, '50', '#123456', '123456', '#zzzzzz', '1', '0', true, false, Infinity, -Infinity, ' ', '1e3'];
const inRange = (n: number, [lo, hi]: [number, number]) => typeof n === 'number' && Number.isFinite(n) && n >= lo && n <= hi;
const READ_OK: Record<string, (v: Value) => boolean> = {
  'look.color': (v) => typeof v === 'string' && /^#[0-9a-f]{6}$/.test(v),
  'look.weight': (v) => inRange(v as number, WEIGHT_RANGE_MM),
  'look.opacity': (v) => inRange(v as number, TRANSPARENCY_RANGE),
  'look.mask': (v) => v === '1' || v === '0',
  'look.maskscale': (v) => inRange(v as number, MASK_SCALE_RANGE),
  'look.font': (v) => v === 'sans' || v === 'serif' || v === 'mono' || v === 'cond',
  'look.italic': (v) => v === '1' || v === '0',
};
const STORED_OK: Record<string, (t: string) => boolean> = {
  color: (t) => /^#[0-9a-f]{6}$/.test(t),
  weight: (t) => inRange(Number(t), WEIGHT_RANGE_MM),
  opacity: (t) => inRange(Number(t), [0, 1]),
  mask: (t) => t === '1' || t === '0',
  maskscale: (t) => inRange(Number(t), MASK_SCALE_RANGE),
  font: (t) => t === 'sans' || t === 'serif' || t === 'mono' || t === 'cond',
  italic: (t) => t === '1' || t === '0',
};
let fuzzFails = 0;
const fuzzFail = (m: string) => {
  if (fuzzFails++ < 10) console.error(`FAIL fuzz (seed ${process.env.FUZZ_SEED ?? 'default'}): ${m}`);
};
for (let i = 0; i < 2000; i++) {
  const s = d(pick(['k', 'b', 'w5']), junkLook());
  const p = pick(props);
  const v = pick(JUNK);
  calls.length = 0;
  try {
    const r = p.read(s);
    if (r !== BY_KIND && !READ_OK[p.id](r)) fuzzFail(`${p.id} read ${JSON.stringify(s.look)} gave ${JSON.stringify(r)}`);
    p.disabled?.(s);
    p.options?.([s]);
    const w = p.write(s, v);
    if (typeof w !== 'string') fuzzFail(`${p.id} write ${String(v)} gave ${String(w)}`);
  } catch (e) {
    fuzzFail(`${p.id} threw on look ${JSON.stringify(s.look)} value ${String(v)}: ${e}`);
  }
  for (const [, part, t] of calls) if (t !== '' && !STORED_OK[part](t)) fuzzFail(`${p.id} wrote ${part}=${JSON.stringify(t)} for ${String(v)}`);
}
if (fuzzFails) failed += fuzzFails;

if (failed) process.exit(1);
console.log('style props: ok');
