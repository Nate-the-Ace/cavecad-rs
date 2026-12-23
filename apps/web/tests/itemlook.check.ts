// A drawn line's own look as the engine sends it: `#rrggbb;mm;opacity;mask;maskscale`, each empty for By Kind.
import { parseItemLook } from '../src/lib/item-look.ts';

let failed = 0;
const eq = (a: unknown, b: unknown, what: string) => {
  if (JSON.stringify(a) !== JSON.stringify(b)) { failed++; console.error(`FAIL ${what}: ${JSON.stringify(a)} != ${JSON.stringify(b)}`); }
};
const none = { color: null, mm: null, opacity: null, mask: null, maskScale: null };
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
eq(parseItemLook(undefined), none, 'missing');
eq(parseItemLook('blue;x;2'), { ...none, opacity: 1 }, 'junk ignored, opacity held');
if (failed) process.exit(1);
console.log('item look: ok');
