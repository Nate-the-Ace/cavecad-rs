// A PDF's pages become JPEGs next to it: names sort in page order, and pages are drawn at 150 dpi with a size cap.
import { MAX_SIDE, PDF_DPI, pageNames, pageScale } from '../src/lib/pdf-pages.ts';
import { scanKind } from '../src/lib/scan-tree.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };

ok(pageNames('2025/Trip 3.pdf', 3).join('|') === '2025/Trip 3 p01.jpg|2025/Trip 3 p02.jpg|2025/Trip 3 p03.jpg', 'names beside the PDF, two digits at least: ' + pageNames('2025/Trip 3.pdf', 3).join('|'));
ok(pageNames('Big.PDF', 120)[0] === 'Big p001.jpg' && pageNames('Big.PDF', 120)[119] === 'Big p120.jpg', 'as many digits as the last page needs, so they sort in order');
ok(pageNames('x.pdf', 2).every((n) => scanKind(n) === 'image'), 'every page is a picture the cave takes');

const letter = pageScale(612, 792); // US letter, points
ok(Math.abs(letter - PDF_DPI / 72) < 1e-9, 'a letter page is drawn at 150 dpi');
ok(Math.round(612 * letter) === 1275 && Math.round(792 * letter) === 1650, 'which is 1275 by 1650 pixels');
const poster = pageScale(2592, 3456); // 36 x 48 in
ok(Math.abs(Math.max(2592, 3456) * poster - MAX_SIDE) < 1e-6, 'a poster page is shrunk so its long side is ' + MAX_SIDE);

if (bad) { console.log(`${bad} failed`); process.exit(1); }
console.log('pdf pages: all ok');
