import { insidePolygon, scanOutline, scanToView, screenMatrix } from '../src/lib/scan-draw.ts';
import { standUp, type RunPoint } from '../src/lib/scan-stand.ts';
import { affineWarp, warpGrid } from '../src/lib/scan-warp.ts';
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

// a scan placed in a Profile stands up in the cave along its run, bending where the run bends
{
  // 1 px = 0.1 m: the picture covers s -5..25 and z 10 down to -10
  const grid = warpGrid(affineWarp([0.1, 0, -5, 0, -0.1, 10]), { x0: 0, y0: 0, w: 300, h: 200 }, 1);
  // 10 m north, a 6 m pitch, then 10 m east
  const run: RunPoint[] = [
    { s: 0, z: 0, at: [100, 200, 0] },
    { s: 10, z: 0, at: [100, 210, 0] },
    { s: 10, z: -6, at: [100, 210, -6] },
    { s: 20, z: -6, at: [110, 210, -6] },
  ];
  // where a point of the band belongs: north up to the pitch, east after it, height as it is, on past both ends
  const want = (s: number, z: number) => (s <= 10 ? [100, 200 + s, z] : [100 + (s - 10), 210, z]);
  const { pos, px } = standUp(grid, run);
  let off = 0;
  let area = 0;
  for (let i = 0; i < pos.length / 3; i++) {
    const w = want(px[i * 2] * 0.1 - 5, 10 - px[i * 2 + 1] * 0.1);
    off = Math.max(off, Math.hypot(pos[i * 3] - w[0], pos[i * 3 + 1] - w[1], pos[i * 3 + 2] - w[2]));
  }
  for (let t = 0; t < pos.length; t += 9) {
    const u = [0, 1, 2].map((k) => pos[t + 3 + k] - pos[t + k]);
    const v = [0, 1, 2].map((k) => pos[t + 6 + k] - pos[t + k]);
    area += Math.hypot(u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]) / 2;
  }
  ok(pos.length > 0 && off < 1e-6, `every corner lands where a line traced there would: ${off}`);
  ok(Math.abs(area - 30 * 20) < 1e-6, `nothing is lost, doubled or cut across the bend: ${area}`);
  // a run that only goes down has no direction: it stands north, as its lines do, and keeps its size
  const pit = standUp(grid, [{ s: 0, z: 0, at: [1, 2, 0] }, { s: 0, z: -30, at: [1, 2, -30] }]);
  ok(pit.pos.length === 18 && pit.pos.every((v, i) => i % 3 !== 0 || v === 1) && Math.max(...pit.pos.filter((_, i) => i % 3 === 1)) === 27, 'a pit stands facing one way');
  ok(standUp(grid, []).pos.length === 0, 'no stations: nothing');
}

if (bad) process.exit(1);
console.log('scan draw ok');
