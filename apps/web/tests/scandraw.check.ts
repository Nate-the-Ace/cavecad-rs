import { insidePolygon, scanOutline, scanToView, screenMatrix } from '../src/lib/scan-draw.ts';
import { parseScanRef, piecePath, scanRefId } from '../src/lib/scan-ref.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const apply = (m: number[], x: number, y: number): [number, number] => [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];

// A scan pixel goes to the view's metres (x = 0.01 px + 3, y = -0.01 py + 5: north up the page), then to the screen.
const matrix: [number, number, number, number, number, number] = [0.01, 0, 3, 0, -0.01, 5];
const frame = { ox: 100, oy: 400, scale: 20 };
const [sx, sy] = apply(screenMatrix(matrix, frame), 200, 100);
const X = 0.01 * 200 + 3;
const Y = -0.01 * 100 + 5;
ok(Math.abs(sx - (100 + 20 * X)) < 1e-9 && Math.abs(sy - (400 - 20 * Y)) < 1e-9, `metres to screen: ${sx},${sy}`);

// A scan turned a quarter (x = -0.02 py, y = 0.02 px): its pixel (50, 10) is at metres (-0.2, 1).
const [tx, ty] = apply(screenMatrix([0, -0.02, 0, 0.02, 0, 0], { ox: 0, oy: 0, scale: 1 }), 50, 10);
ok(Math.abs(tx - -0.2) < 1e-9 && Math.abs(ty - -1) < 1e-9, `turned scan: ${tx},${ty}`);

// picking a placed scan: its outline in view metres, and whether a click is on it
{
  const m: [number, number, number, number, number, number] = [0.01, 0, 5, 0, -0.01, 20]; // 1 px = 1 cm, y flipped, at (5, 20)
  ok(scanToView({ matrix: m, warp: null }, 100, 200).every((v, i) => Math.abs(v - [6, 18][i]) < 1e-9), 'a pixel lands in view metres');
  const whole = scanOutline({ matrix: m, warp: null, trim: null }, { w: 400, h: 300 })!;
  ok(whole.length === 4 && Math.abs(whole[2][0] - 9) < 1e-9 && Math.abs(whole[2][1] - 17) < 1e-9, 'the whole picture is its outline');
  ok(insidePolygon(whole, 7, 18.5) && !insidePolygon(whole, 10, 18.5), 'a click inside picks it, outside does not');
  ok(scanOutline({ matrix: m, warp: null, trim: null }, null) === null, 'an untrimmed scan whose picture is not here yet has no outline');
  const trimmed = scanOutline({ matrix: m, warp: null, trim: [[0, 0], [100, 0], [100, 100], [0, 100]] }, null)!;
  ok(insidePolygon(trimmed, 5.5, 19.5) && !insidePolygon(trimmed, 7, 18.5), 'a trimmed scan counts only inside its outline');
  const ref = { trip: 'T1', view: 'section:abc', path: 'scans/2024/p 1.jpg|#2' };
  ok(JSON.stringify(parseScanRef(scanRefId(ref))) === JSON.stringify(ref) && parseScanRef('nope') === null, 'a scan pick id round-trips');
  ok(piecePath('a.jpg', 1) === 'a.jpg' && piecePath('a.jpg', 3) === 'a.jpg|#3', 'piece paths as the engine keys them');
}

if (bad) process.exit(1);
console.log('scan draw ok');
