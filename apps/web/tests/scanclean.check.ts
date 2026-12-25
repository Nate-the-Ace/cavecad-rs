// "Clean paper": pencil and black ink stay, the printed coloured grid and the paper go. Pages are built from colours
// measured on real Truitt scans (a flatbed page and a phone-scanner page).
import { CleanCache } from '../src/lib/clean-cache.ts';
import { cleanPixels, inkOf, thresholds } from '../src/lib/scan-clean.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };

type RGB = [number, number, number];
/** A page: paper, a grid every 20 px (thick every 100), a pencil line down the middle, a faint pencil line, extras. */
function page(paper: RGB, thick: RGB, thin: RGB, pencil: RGB, faint: RGB, fringe?: RGB) {
  const w = 200, h = 200, p = new Uint8ClampedArray(w * h * 4);
  const set = (x: number, y: number, c: RGB) => { const i = (y * w + x) * 4; p[i] = c[0]; p[i + 1] = c[1]; p[i + 2] = c[2]; p[i + 3] = 255; };
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) set(x, y, paper);
  for (let k = 0; k < w; k += 20) for (let t = 0; t < h; t++) { const c = k % 100 === 0 ? thick : thin; set(k, t, c); set(t, k, c); }
  for (let y = 0; y < h; y++) { set(103, y, pencil); set(104, y, pencil); } // crosses grid lines
  for (let y = 0; y < h; y++) { set(157, y, faint); if (fringe) { set(156, y, fringe); set(158, y, fringe); } }
  return { p, w, h, a: (x: number, y: number) => p[(y * w + x) * 4 + 3] };
}

// flatbed: off-white paper, cyan grid, thin lines smeared toward grey by JPEG
const flat = page([246, 247, 247], [99, 171, 195], [188, 212, 214], [110, 110, 110], [175, 175, 175]);
const fm = cleanPixels(flat.p, flat.w, flat.h, 0.5, [25, 25, 25]);
ok(fm.paper.join(',') === '246,247,247', 'paper colour measured: ' + fm.paper);
ok(fm.grid[0] > fm.grid[1] && fm.grid[1] > fm.grid[2], 'the cyan grid darkens red most, then green, then blue: ' + fm.grid.map((v) => v.toFixed(2)));
ok(flat.a(50, 100) === 0, 'open paper is see-through');
ok(flat.a(100, 50) < 20 && flat.a(50, 100) < 20, 'a thick grid line goes: ' + flat.a(100, 50));
ok(flat.a(120, 50) < 20 && flat.a(50, 120) < 20, 'a thin grid line goes: ' + flat.a(120, 50));
ok(flat.a(103, 50) > 150, 'pencil stays: ' + flat.a(103, 50));
ok(flat.a(103, 100) > 150 && flat.a(103, 120) > 150, 'pencil stays where it crosses grid lines: ' + flat.a(103, 100) + ', ' + flat.a(103, 120));
ok(flat.a(157, 50) > 40, 'faint pencil on open paper stays: ' + flat.a(157, 50));
ok(flat.p[(50 * 200 + 103) * 4] === 25, 'what stays is drawn in the ink colour');

// phone-scanner app: pure white paper, a grid darker than the pencil, light coloured sharpening fringes by the pencil
const phone = page([255, 255, 255], [34, 141, 193], [132, 198, 232], [150, 150, 150], [200, 200, 200], [247, 237, 227]);
cleanPixels(phone.p, phone.w, phone.h, 0.5, [235, 235, 225]);
ok(phone.a(100, 50) < 20 && phone.a(120, 50) < 20, 'the dark grid goes: ' + phone.a(100, 50) + ', ' + phone.a(120, 50));
ok(phone.a(103, 50) > 100, 'pencil stays: ' + phone.a(103, 50));
ok(phone.a(157, 50) > 30, 'faint pencil beside light sharpening fringes stays (a fringe is not grid): ' + phone.a(157, 50));
ok(phone.a(156, 50) < 10, 'the fringe itself goes: ' + phone.a(156, 50));

// strength: more cleaning asks more of a mark
ok(thresholds(1).open > thresholds(0).open && thresholds(0.5).nearGrid > thresholds(0.5).open, 'strength raises the bar, more so by grid lines');
const soft = page([246, 247, 247], [99, 171, 195], [188, 212, 214], [110, 110, 110], [175, 175, 175]);
cleanPixels(soft.p, soft.w, soft.h, 1, [25, 25, 25]);
ok(soft.a(157, 50) < flat.a(157, 50), 'at full strength faint pencil fades more');

ok(inkOf('#1a2b3c').join(',') === '26,43,60' && inkOf('#fff').join(',') === '255,255,255' && inkOf('rgb(10, 20, 30)').join(',') === '10,20,30' && inkOf('oops').join(',') === '25,25,25', 'ink colours read from CSS');

// a page drawn at several strengths at once keeps each picture (one per page made them push each other out for ever)
{
  let now = 0;
  const gone: string[] = [];
  const c = new CleanCache<string>((v) => gone.push(v), () => now);
  for (const k of ['a', 'b', 'c', 'd']) c.set('p', k, k);
  ok(['a', 'b', 'c', 'd'].every((k) => c.get('p', k) === k) && !gone.length, 'four looks in use are all kept');
  now = 40_000;
  c.get('p', 'c');
  c.set('p', 'e', 'e');
  ok(gone.join() === 'a,b' + ',d' && c.get('p', 'c') === 'c' && c.get('p', 'e') === 'e', `strengths tried and left are let go: ${gone}`);
  c.set('q', 'a', 'q');
  c.forget('p');
  ok(c.get('p', 'c') === undefined && c.get('q', 'a') === 'q', 'forgetting a page leaves the others');
  c.clear();
  ok(gone.length === 6, 'clearing lets go of all');
}

if (bad) { console.log(`${bad} failed`); process.exit(1); }
console.log('scan clean: all ok');
