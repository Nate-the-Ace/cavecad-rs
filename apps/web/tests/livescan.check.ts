// Run: node --experimental-strip-types --import ./tests/ts-resolve.mjs tests/livescan.check.ts
import assert from 'node:assert/strict';
import { liveScans } from '../src/lib/live-scan.ts';
const m = (n: number) => [n, 0, 0, 0, n, 0] as [number, number, number, number, number, number];
const at = (view: string, n: number) => ({ view, matrix: m(n), bend: null, rms: 0, stations: ['a'] });
const placed = [{ trip: 't', path: 'old.png', piece: 2, matrix: m(1), used: 2, rms: 0, mode: 'rigid', trim: null }, { trip: '', path: 'p.png', piece: 1000, sketch: 's', matrix: m(1), used: 2, rms: 0, mode: 'rubber', trim: null }] as any[];
const sk = (o = {}) => ({ id: 's', page: 'p.png', outline: [], fit: 'rubber', older: null, look: undefined, ...o }) as any;
assert.equal(liveScans(placed, 'map', null), placed, 'nothing dragged: the same list');
const now = liveScans(placed, 'map', { sketch: sk(), spot: at('map', 9) });
assert.equal(now[0], placed[0], 'the others are the same objects');
assert.deepEqual([now[1].matrix[0], now[1].piece, now.length], [9, 1000, 2]);
assert.equal(liveScans(placed, 'map', { sketch: sk(), spot: null }).length, 1, 'no longer placed: gone while it is so');
assert.equal(liveScans([], 'profile:r', { sketch: sk(), spot: at('profile:r', 3) }).length, 1, 'placed by the drag itself');
assert.equal(liveScans(placed, 'section:x', { sketch: sk({ id: 'z' }), spot: at('map', 3) }).length, 2, 'another view is left alone');
const old = sk({ id: 'o', page: 'old.png', older: { trip: 't', view: 'map', path: 'old.png|#2' } });
assert.equal(liveScans(placed, 'map', { sketch: old, spot: at('map', 5) })[0].matrix[0], 5);
console.log('live scan: ok');
