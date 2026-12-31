// The iPad's properties window: always whole inside its room, in the same place after a turn, and nothing odd kept breaks it.
import { along, placeAt, readPlace } from '../src/lib/pad-props.ts';
let bad = 0;
const eq = (a: unknown, b: unknown, m: string) => JSON.stringify(a) !== JSON.stringify(b) && (bad++, console.log('FAIL', m, JSON.stringify(a), JSON.stringify(b)));
const up: [number, number] = [750, 1080], side: [number, number] = [1110, 720], size: [number, number] = [304, 180];
eq(placeAt([0, 1], up, size), [0, 900], 'bottom left');
eq(placeAt([0, 1], side, size), [0, 540], 'still bottom left when turned');
eq(placeAt(along([120, 300], up, size), up, size), [120, 300], 'stays where it was dropped');
eq(placeAt(along([-50, 5000], up, size), up, size), [0, 900], 'dragged out stops at the edge');
eq(placeAt([1, 1], [300, 100], size), [0, 0], 'a room smaller than it: its bar stays in reach');
eq(placeAt([0, 1], up, [304, 44]), [0, 1036], 'folded at the bottom sits on the bottom');
for (const t of [null, '', '{', '{"at":[null,1]}', '{"at":"x"}']) eq(readPlace(t), { at: [0, 1], folded: false }, `kept ${t}`);
eq(readPlace('{"at":[3,0.5],"folded":true}'), { at: [1, 0.5], folded: true }, 'kept and clamped');
if (bad) process.exit(1);
console.log('pad props: all passed');
