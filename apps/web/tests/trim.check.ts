// The Trim tool's geometry (src/lib/trim.ts): a tap removes the piece of a line between the nearest crossings.
import { trimAt } from '../src/lib/trim.ts';
import type { EraseLine, Pt } from '../src/lib/erase.ts';

const ok = (c: boolean, what: string) => {
  if (!c) throw new Error(what);
};
const near = (a: number, b: number, what: string, tol = 1e-6) => {
  if (Math.abs(a - b) > tol) throw new Error(`${what}: got ${a}, wanted ${b}`);
};
const first = (p: Pt[]) => p[0];
const last = (p: Pt[]) => p[p.length - 1];

// A wall crossed by two others: tapping between the crossings removes just that piece; the longer rest keeps the id.
{
  const wall: EraseLine = { id: 'w', kind: 'wall', points: [[0, 0], [10, 0]] };
  const a: EraseLine = { id: 'a', kind: 'wall', points: [[3, -2], [3, 2]] };
  const b: EraseLine = { id: 'b', kind: 'wall', points: [[5, -2], [5, 2]] };
  const before = JSON.stringify(wall);
  const r = trimAt([wall, a, b], [4, 0.1], 0.5);
  ok(JSON.stringify(wall) === before, 'input untouched');
  ok(r.remove.length === 0 && r.edits.length === 1 && r.adds.length === 1, 'one edit, one add');
  ok(r.edits[0].id === 'w', 'the longer piece keeps the id');
  near(first(r.edits[0].points)[0], 5, 'long piece starts at the right crossing');
  near(last(r.edits[0].points)[0], 10, 'long piece ends at the line end');
  ok(r.adds[0].from === 'w', 'the short piece copies the wall');
  near(first(r.adds[0].points)[0], 0, 'short piece starts at the line end');
  near(last(r.adds[0].points)[0], 3, 'short piece ends at the left crossing');
}

// No crossing on one side: trimmed out to that end.
{
  const wall: EraseLine = { id: 'w', kind: 'wall', points: [[0, 0], [10, 0]] };
  const a: EraseLine = { id: 'a', kind: 'ledge', points: [[6, -2], [6, 2]] };
  const r = trimAt([wall, a], [8, 0], 0.5);
  ok(r.edits.length === 1 && r.adds.length === 0 && r.remove.length === 0, 'one piece left');
  near(first(r.edits[0].points)[0], 0, 'kept from the start');
  near(last(r.edits[0].points)[0], 6, 'up to the crossing');
}

// Nothing crosses it: the whole line goes. Nothing in reach: nothing happens.
{
  const wall: EraseLine = { id: 'w', kind: 'wall', points: [[0, 0], [10, 0]] };
  const r = trimAt([wall], [4, 0], 0.5);
  ok(r.remove.length === 1 && r.remove[0] === 'w', 'lone line removed');
  const none = trimAt([wall], [4, 3], 0.5);
  ok(none.remove.length + none.edits.length + none.adds.length === 0, 'tap away from every line does nothing');
}

// The tap picks the nearest line; areas and symbols cut but are not trimmed; widths follow the cut.
{
  const wall: EraseLine = { id: 'w', kind: 'wall', points: [[0, 0], [12, 0]], widths: [1, 2] };
  const fill: EraseLine = { id: 'f', kind: 'fill-water', points: [[4, -1], [6, -1], [6, 1], [4, 1]] };
  const r = trimAt([wall, fill], [5, 0.2], 0.5);
  ok(r.remove.length === 0, 'the area is not trimmed');
  ok(r.edits.length === 1 && r.adds.length === 1, 'the wall is cut at both area sides');
  near(last(r.adds[0].points)[0], 4, 'short piece ends at the area edge');
  near(first(r.edits[0].points)[0], 6, 'long piece starts at the other edge');
  near(r.edits[0].widths![0], 1.5, 'width interpolated at the cut');
  const onFill = trimAt([fill], [6, 0], 0.5);
  ok(onFill.remove.length + onFill.edits.length === 0, 'tapping an area trims nothing');
}

// A line that crosses itself: the loop it makes is a crossing on each side.
{
  // a figure: goes right, up, left, then down through its own first stretch and on
  const wall: EraseLine = { id: 'w', kind: 'wall', points: [[0, 0], [10, 0], [10, 4], [5, 4], [5, -4]] };
  const r = trimAt([wall], [10, 2], 0.5);
  ok(r.edits.length === 1 && r.adds.length === 1, 'the loop is cut out between the self-crossings');
  near(last(r.adds[0].points)[0], 5, 'first piece ends where it crosses itself');
  near(first(r.edits[0].points)[1], 0, 'second piece starts at the same crossing');
}

// A closed line crossed twice: the tapped side goes and the rest stays as one open line.
{
  const ring: EraseLine = { id: 'r', kind: 'stone', points: [[0, 0], [4, 0], [4, 4], [0, 4]], closed: true };
  const cut: EraseLine = { id: 'c', kind: 'wall', points: [[2, -2], [2, 6]] };
  const r = trimAt([ring, cut], [4, 2], 0.5);
  ok(r.edits.length === 1 && r.adds.length === 0 && r.remove.length === 0, 'one open line left');
  const p = r.edits[0].points;
  near(first(p)[0], 2, 'starts at a crossing');
  near(last(p)[0], 2, 'ends at the other crossing');
  ok(p.some((q) => q[0] === 0), 'keeps the untapped side');
  ok(!p.some((q) => q[0] === 4), 'drops the tapped side');
  const once = trimAt([ring], [4, 2], 0.5);
  ok(once.remove.length === 1, 'a closed line nothing crosses goes whole');
}

// A grid: once one line is trimmed back to a crossing, its end only touches the other line (and, once saved, sits a
// hair off it). Trimming that other line must still stop there, not run past to the next crossing.
{
  const h: EraseLine = { id: 'h', kind: 'wall', points: [[0, 5], [10, 5]] };
  // v was trimmed back to h: it now runs from h (a hair above, as saving leaves it) down to y=0
  const v: EraseLine = { id: 'v', kind: 'wall', points: [[4, 5.0004], [4, 0]] };
  const w: EraseLine = { id: 'w', kind: 'wall', points: [[7, 10], [7, 0]] };
  const r = trimAt([h, v, w], [5.5, 5], 0.5);
  ok(r.edits.length === 1 && r.adds.length === 1 && r.remove.length === 0, 'cut between the touching end and the crossing');
  const pieces = [r.edits[0].points, r.adds[0].points];
  const left = pieces.find((p) => first(p)[0] === 0)!;
  const right = pieces.find((p) => last(p)[0] === 10)!;
  near(last(left)[0], 4, 'stops at the line that only touches it', 1e-3);
  near(first(right)[0], 7, 'and at the one that crosses it');
  // the same touch a hair short of the line, from the other side
  const v2: EraseLine = { id: 'v', kind: 'wall', points: [[4, 4.9996], [4, 0]] };
  const r2 = trimAt([h, v2, w], [5.5, 5], 0.5);
  near(last(r2.adds.concat(r2.edits).map((e) => e.points).find((p) => first(p)[0] === 0)!)[0], 4, 'a touch just short counts too', 1e-3);
  // but a line ending clearly away from it does not
  const v3: EraseLine = { id: 'v', kind: 'wall', points: [[4, 5.3], [4, 6]] };
  const r3 = trimAt([h, v3, w], [5.5, 5], 0.5);
  ok(r3.edits.length === 1 && r3.adds.length === 0, 'a line ending well clear is not a crossing');
  near(last(r3.edits[0].points)[0], 10, 'kept piece runs to the end');
  near(first(r3.edits[0].points)[0], 7, 'from the real crossing');
}

// A locked layer's line is never cut, but still bounds a Trim (as AutoCAD lets a locked object be an edge).
{
  const wall: EraseLine = { id: 'w', kind: 'wall', points: [[0, 0], [10, 0]] };
  const edge: EraseLine = { id: 'e', kind: 'wall', points: [[6, -2], [6, 2]], locked: true };
  const r = trimAt([wall, edge], [8, 0], 0.5);
  ok(r.edits.length === 1 && r.edits[0].id === 'w', 'the unlocked wall is trimmed');
  near(last(r.edits[0].points)[0], 6, 'back to the locked edge');
  const r2 = trimAt([{ ...wall, locked: true }, { ...edge, locked: false }], [8, 0], 0.5);
  ok(r2.edits.every((e) => e.id !== 'w') && r2.adds.every((a) => a.from !== 'w') && !r2.remove.includes('w'), 'a locked wall is never the one cut');
}

console.log('trim checks ok');
