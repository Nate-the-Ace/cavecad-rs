// Background masks (sheets only): a paper-coloured box, the symbol's or word's own extent scaled about its centre.
import { maskBox } from '../src/lib/mask.ts';

let failed = 0;
const near = (a: Record<string, number>, b: Record<string, number>, what: string) => {
  const keys = new Set([...Object.keys(a), ...Object.keys(b)]);
  for (const k of keys) {
    if (!(Math.abs((a[k] ?? NaN) - (b[k] ?? NaN)) <= 1e-9)) {
      failed++;
      console.error(`FAIL ${what}: ${JSON.stringify(a)} != ${JSON.stringify(b)}`);
      return;
    }
  }
};
near(maskBox({ x: 10, y: 20, w: 30, h: 10 }, 1), { x: 10, y: 20, w: 30, h: 10 }, 'scale 1 is its own border');
near(maskBox({ x: 10, y: 20, w: 30, h: 10 }, 1.1), { x: 8.5, y: 19.5, w: 33, h: 11 }, 'scale 1.1 is ten percent larger about the centre');
near(maskBox({ x: 10, y: 20, w: 30, h: 10 }, 0.5), { x: 10, y: 20, w: 30, h: 10 }, 'a scale below 1 acts as 1');
near(maskBox({ x: 0, y: 0, w: 0, h: 0 }, 2), { x: 0, y: 0, w: 0, h: 0 }, 'empty stays empty');
near(maskBox({ x: 0, y: 0, w: 10, h: 4, angle: 0.5 }, 2), { x: -5, y: -2, w: 20, h: 8, angle: 0.5 }, 'a turned box keeps its turn');
if (failed) process.exit(1);
console.log('mask: ok');
