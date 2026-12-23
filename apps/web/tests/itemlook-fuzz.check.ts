// Junk fed to the per-item look reader: it never throws and only ever gives values the views can draw.
// Seeded so a failure can be replayed: FUZZ_SEED=<n> npm run test:itemlookfuzz
import * as itemLook from '../src/lib/item-look.ts';
const { parseItemLook } = itemLook;

const seed = Number(process.env.FUZZ_SEED ?? 20261223) >>> 0;
let state = seed || 1;
// mulberry32
const rand = () => {
  state = (state + 0x6d2b79f5) >>> 0;
  let t = state;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const int = (n: number) => Math.floor(rand() * n);
const pick = <T>(xs: T[]): T => xs[int(xs.length)];

const parts = ['', ' ', '#00aa00', '#ABCDEF', '#abc', '#gggggg', 'red', '0', '1', '-1', '0.5', '1.25', '3', '99', '-0', '1e308', '-1e308', '1e-320',
  'NaN', 'nan', 'Infinity', '-Infinity', 'inf', '0x10', '  2  ', '1,5', '١', '🦇', '\u0000', '￿', '\ud800', 'true', 'null', ';', '\n'];
function junk(): string {
  switch (int(8)) {
    case 0: return '';
    case 1: return ';'.repeat(int(50));
    case 2: return Array.from({ length: int(8) }, () => pick(parts)).join(';');
    case 3: return Array.from({ length: 10000 }, () => pick(['#', ';', '1', '.', 'a', 'e', '-'])).join('');
    case 4: return String.fromCharCode(...Array.from({ length: int(64) }, () => int(256)));
    case 5: return String.fromCodePoint(...Array.from({ length: int(32) }, () => int(0x110000) & ~0x800)); // no lone surrogates from here
    case 6: return Array.from({ length: 5 }, () => (rand() < 0.5 ? String(rand() * 10 - 3) : pick(parts))).join(';');
    default: return Array.from({ length: int(12) }, () => String.fromCharCode(int(0x10000))).join(pick([';', '', ' ']));
  }
}

let failed = 0;
const bad = (what: string, input: string, out: unknown) => {
  failed++;
  if (failed <= 10) console.error(`FAIL ${what}: ${JSON.stringify(input.slice(0, 80))} -> ${JSON.stringify(out)}`);
};
const inRange = (n: unknown, lo: number, hi: number) => n === null || (typeof n === 'number' && Number.isFinite(n) && n >= lo && n <= hi);

for (let i = 0; i < 5000; i++) {
  const input = junk();
  let out: ReturnType<typeof parseItemLook>;
  try {
    out = parseItemLook(input);
  } catch (e) {
    bad(`threw ${e}`, input, null);
    continue;
  }
  if (!(out.color === null || /^#[0-9a-f]{6}$/.test(out.color))) bad('colour', input, out);
  if (!inRange(out.mm, 0, Infinity)) bad('weight', input, out);
  if (!inRange(out.opacity, 0, 1)) bad('opacity', input, out);
  if (!inRange(out.maskScale, 1, 3)) bad('mask scale', input, out);
  if (!(out.mask === true || out.mask === false || out.mask === null)) bad('mask', input, out);
}
for (const odd of [undefined, null, 42, {}] as unknown as string[]) {
  try { parseItemLook(odd); } catch (e) { bad(`threw on ${String(odd)}: ${e}`, String(odd), null); }
}

// The weight on screen (Task 6 adds `weightPx`): nonsense in, a drawable width out, never under the hairline.
const weightPx = (itemLook as Record<string, unknown>).weightPx as ((mm: number, pxPerMm: number) => number) | undefined;
if (typeof weightPx === 'function') {
  const hair = ((itemLook as Record<string, unknown>).HAIRLINE_PX as number | undefined) ?? 0;
  const odd = [NaN, Infinity, -Infinity, -1, 0, 1e-9, 0.35, 1e308, -1e308];
  for (const mm of odd) for (const px of odd) {
    const w = weightPx(mm, px);
    if (!(Number.isFinite(w) && w >= hair)) bad(`weightPx(${mm}, ${px}) = ${w}`, '', null);
  }
}

if (failed) { console.error(`item look fuzz: ${failed} failures (seed ${seed})`); process.exit(1); }
console.log(`item look fuzz: ok (seed ${seed}, 5000 inputs${typeof weightPx === 'function' ? ', weightPx checked' : ''})`);
