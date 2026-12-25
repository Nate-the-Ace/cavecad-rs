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
// A leader's note paints its own backing on the working views (old flag `f`, in backing() colours); on a sheet the look
// says mask: false (the sheet's mask pass paints the paper instead), so no dark or cream box is filled.
import { drawStamp, leaderLook, noteAlign, setCalloutSource } from '../src/lib/symbols.ts';
// a stand-in for the engine's layout: the note a box at the second point, one straight branch to the tip
setCalloutSource((tips, at, chars, _shape, height) => ({ height: height || 12, side: 'right', note: [at[0], at[1] - 6, at[0] + 7 * chars, at[1] + 6], branches: tips.map((t) => [t, at]), heads: tips.map(() => []) }));
function recorder() {
  const fills: string[] = [];
  const st: Record<string, unknown> = { strokeStyle: '#111111', fillStyle: '#000000', globalAlpha: 1, font: '12px sans-serif' };
  const stack: Record<string, unknown>[] = [];
  const g = new Proxy(st, {
    get(t, k: string) {
      if (k in t) return t[k];
      if (k === 'save') return () => stack.push({ ...t });
      if (k === 'restore') return () => Object.assign(t, stack.pop() ?? {});
      if (k === 'fill') return () => fills.push(String(t.fillStyle));
      if (k === 'measureText') return (s: string) => ({ width: 7 * s.length });
      return () => {};
    },
    set(t, k: string, v) {
      t[k] = v;
      return true;
    },
  }) as unknown as CanvasRenderingContext2D;
  return { g, fills };
}
const boxed = leaderLook(';;;;;box;1;;f;;;;', 4);
const screen = recorder();
drawStamp(screen.g, 'callout', [0, 0], [60, -40], 'Pool', boxed, []);
if (!screen.fills.includes('#fffdf8')) (failed++, console.error(`FAIL a working-view leader with flag f fills its backing: ${screen.fills}`));
const sheet = recorder();
drawStamp(sheet.g, 'callout', [0, 0], [60, -40], 'Pool', { ...boxed, mask: false }, []);
if (sheet.fills.some((f) => f === '#fffdf8' || f === '#14181d')) (failed++, console.error(`FAIL a sheet leader paints no backing of its own: ${sheet.fills}`));

// a leader's words sit against the leader, whichever side of the note it is on (they started at the left always, so a note
// left of what it points at had a gap before its leader)
const alignIs = (style: string, side: 'left' | 'right', want: string, what: string) => {
  const got = noteAlign(leaderLook(style), side);
  if (got !== want) (failed++, console.error(`FAIL ${what}: ${got || 'left'} != ${want || 'left'}`));
};
alignIs('', 'left', '', 'leader on the left: words start there');
alignIs('', 'right', 'right', 'leader on the right: words end there');
alignIs(';1;1;;;underline;1', 'right', 'right', 'underlined: the same');
alignIs(';1;1;;;box;1', 'right', 'center', 'in a frame: the middle');
alignIs(';1;1;;;;1;0;;;;;center', 'right', 'center', 'chosen: kept');

if (failed) process.exit(1);
console.log('mask: ok');
