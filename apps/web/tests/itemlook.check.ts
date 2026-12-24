// A drawn line's own look as the engine sends it: `#rrggbb;mm;opacity;mask;maskscale;font;italic`, each empty for By Kind.
import { parseItemLook, weightPx } from '../src/lib/item-look.ts';

let failed = 0;
const eq = (a: unknown, b: unknown, what: string) => {
  if (JSON.stringify(a) !== JSON.stringify(b)) { failed++; console.error(`FAIL ${what}: ${JSON.stringify(a)} != ${JSON.stringify(b)}`); }
};
const none = { color: null, mm: null, opacity: null, mask: null, maskScale: null, font: null, italic: null };
eq(parseItemLook('#00aa00;0.6;'), { ...none, color: '#00aa00', mm: 0.6 }, 'colour and weight');
eq(parseItemLook('#00AA00;;'), { ...none, color: '#00aa00' }, 'colour read in lower case');
eq(parseItemLook(';;;0'), { ...none, mask: false }, 'mask off');
eq(parseItemLook(';;;1'), { ...none, mask: true }, 'mask on');
eq(parseItemLook(';;;1;1.25'), { ...none, mask: true, maskScale: 1.25 }, 'mask on with its scale');
eq(parseItemLook(';;;;9'), { ...none, maskScale: 3 }, 'mask scale held to 3');
eq(parseItemLook(';;;;0.2'), { ...none, maskScale: 1 }, 'mask scale held to 1');
eq(parseItemLook(';;0.5'), { ...none, opacity: 0.5 }, 'opacity only');
eq(parseItemLook(';99;'), { ...none, mm: 3 }, 'weight held to the engine range');
eq(parseItemLook(''), none, 'empty');
eq(parseItemLook(';;;;;;'), none, 'seven empty slots');
eq(parseItemLook(';;;;;serif;1'), { ...none, font: 'serif', italic: true }, 'font and italic');
eq(parseItemLook(';;;;;cond;0'), { ...none, font: 'cond', italic: false }, 'condensed, upright');
eq(parseItemLook('#00aa00;0.6;;;;mono;'), { ...none, color: '#00aa00', mm: 0.6, font: 'mono' }, 'font beside colour and weight');
eq(parseItemLook(';;;;;Serif;yes'), none, 'an unknown font and italic are By Kind');
eq(parseItemLook(';;;;'), none, 'an older five-slot look');
eq(parseItemLook(undefined), none, 'missing');
eq(parseItemLook('blue;x;2'), { ...none, opacity: 1 }, 'junk ignored, opacity held');
// A paper weight in pixels: true size on a sheet, the old screen pixels when no paper scale is known, never under a hairline.
const near = (a: number, b: number, what: string) => { if (!(Math.abs(a - b) < 1e-12)) { failed++; console.error(`FAIL ${what}: ${a} != ${b}`); } };
near(weightPx(0.35, 300 / 25.4), 0.35 * 300 / 25.4, 'sheet: true size'); // (only the order of the float multiply differs)
eq(weightPx(0.35, 0), 0.35 * 6, 'no paper scale: the old screen pixels');
eq(weightPx(0.01, 2), 0.75, 'never thinner than a hairline');
for (const [mm, px] of [[NaN, 2], [Infinity, 2], [-1, 2], [0.35, NaN], [0.35, Infinity], [0.35, -5], [-Infinity, -Infinity]]) {
  const w = weightPx(mm, px);
  if (!(Number.isFinite(w) && w >= 0.75)) { failed++; console.error(`FAIL weightPx(${mm}, ${px}) = ${w}`); }
}
if (failed) process.exit(1);
console.log('item look: ok');
