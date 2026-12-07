import { joinLines, joinTitle, joinable, JOIN_TOLERANCE } from '../src/lib/join.ts';
import type { EraseLine, Pt } from '../src/lib/erase.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad++;
    console.log('FAIL', m);
  }
};
const line = (id: string, points: Pt[], more: Partial<EraseLine> = {}): EraseLine => ({ id, kind: 'wall', points, ...more });
const flat = (p: Pt[]) => p.map((q) => q.join(',')).join(' ');

// two lines, end to start
let r = joinLines([line('a', [[0, 0], [1, 0], [2, 0]]), line('b', [[2, 0], [3, 1]])]);
ok(r.made.length === 1 && r.made[0].keep === 'a' && r.made[0].joined.join() === 'b' && !r.made[0].closes, 'the line picked first is kept');
ok(flat(r.plan.edits[0].points) === '0,0 1,0 2,0 3,1' && r.plan.remove.join() === 'b' && r.plan.adds.length === 0, 'its points run on into the other; the shared vertex is there once');
ok(r.plan.edits[0].widths === null, 'no pen weights, none made up');

// the other line drawn the other way round is turned
r = joinLines([line('a', [[0, 0], [2, 0]]), line('b', [[3, 1], [2, 0]])]);
ok(flat(r.plan.edits[0].points) === '0,0 2,0 3,1', 'end to end: the second is turned');
// onto the kept line's start
r = joinLines([line('a', [[2, 0], [3, 0]]), line('b', [[0, 0], [2, 0]])]);
ok(flat(r.plan.edits[0].points) === '0,0 2,0 3,0', 'start to end: the second goes in front');
r = joinLines([line('a', [[2, 0], [3, 0]]), line('b', [[2, 0], [0, 0]])]);
ok(flat(r.plan.edits[0].points) === '0,0 2,0 3,0', 'start to start: turned and put in front');

// nothing shared, or not near enough
r = joinLines([line('a', [[0, 0], [1, 0]]), line('b', [[1.5, 0], [3, 0]])]);
ok(r.made.length === 0 && r.plan.edits.length === 0 && r.plan.remove.length === 0, 'lines that do not meet are left alone');
r = joinLines([line('a', [[0, 0], [1, 0]]), line('b', [[1 + JOIN_TOLERANCE / 2, 0], [3, 0]])]);
ok(r.made.length === 1 && flat(r.plan.edits[0].points) === '0,0 1,0 3,0', 'ends within the tolerance are one vertex, kept where the first line has it');
// a line that only touches the middle of another does not join
r = joinLines([line('a', [[0, 0], [1, 0], [2, 0]]), line('b', [[1, 0], [1, 5]])]);
ok(r.made.length === 0, 'only ends join, not a T');

// a chain of three, picked out of order
r = joinLines([line('b', [[2, 0], [4, 0]]), line('c', [[4, 0], [6, 0]]), line('a', [[0, 0], [2, 0]])]);
ok(r.made.length === 1 && r.made[0].keep === 'b' && r.made[0].joined.join() === 'c,a' && flat(r.plan.edits[0].points) === '0,0 2,0 4,0 6,0', 'a chain becomes one line');

// a chain that comes back to its start is a loop
r = joinLines([line('a', [[0, 0], [4, 0]]), line('b', [[4, 0], [4, 4]]), line('c', [[4, 4], [0, 0]])]);
ok(r.made[0].closes && flat(r.plan.edits[0].points) === '0,0 4,0 4,4', 'a ring closes, without its start twice');
r = joinLines([line('a', [[0, 0], [4, 0], [4, 4]]), line('b', [[4, 4], [0, 4], [0, 0]])]);
ok(r.made[0].closes && r.plan.edits[0].points.length === 4, 'two halves make a loop');

// two separate pairs in one selection
r = joinLines([line('a', [[0, 0], [1, 0]]), line('x', [[10, 0], [11, 0]]), line('b', [[1, 0], [2, 0]]), line('y', [[11, 0], [12, 0]])]);
ok(r.made.length === 2 && r.made.map((m) => m.keep).join() === 'a,x' && r.plan.remove.join() === 'b,y', 'each group that meets is joined on its own');

// three ends at one vertex: the two picked first join there
r = joinLines([line('a', [[0, 0], [1, 0]]), line('b', [[1, 0], [2, 0]]), line('c', [[1, 0], [1, 5]])]);
ok(r.made.length === 1 && r.made[0].joined.join() === 'b' && !r.plan.remove.includes('c'), 'a third line at the same vertex is left');

// pen weights
r = joinLines([line('a', [[0, 0], [1, 0]], { widths: [1, 2] }), line('b', [[2, 0], [1, 0]], { widths: [5, 3] })]);
ok(r.plan.edits[0].widths?.join() === '1,2,5', 'weights follow their points (turned with the line; the shared vertex keeps the first line\'s)');
r = joinLines([line('a', [[0, 0], [1, 0]]), line('b', [[1, 0], [2, 0]], { widths: [3, 4] })]);
ok(r.plan.edits[0].widths?.join() === '1,1,4', 'a line drawn without pressure is the normal weight');
r = joinLines([line('a', [[1, 0], [2, 0]], { widths: [3, 4] }), line('b', [[0, 0], [1, 0]])]);
ok(r.plan.edits[0].widths?.join() === '1,3,4' && r.plan.edits[0].widths?.length === r.plan.edits[0].points.length, 'in front too, one weight for each point');

// what cannot be joined
ok(!joinable(line('f', [[0, 0], [1, 0], [1, 1]], { kind: 'fill-sand' })) && !joinable(line('s', [[0, 0], [1, 0]], { kind: 'sym-pit' })) && !joinable(line('t', [[0, 0], [1, 0]], { kind: 'text' })) && !joinable(line('c', [[0, 0], [1, 0]], { kind: 'callout' })), 'areas, symbols, texts and notes do not join');
ok(!joinable(line('o', [[0, 0], [1, 0], [1, 1]], { closed: true })) && joinable(line('w', [[0, 0], [1, 0]])), 'a closed loop has no ends to join');
r = joinLines([line('a', [[0, 0], [1, 0]]), line('s', [[1, 0], [2, 0]], { kind: 'sym-pit' }), line('b', [[1, 0], [3, 0]], { kind: 'ledge' })]);
ok(r.made.length === 1 && r.made[0].joined.join() === 'b', 'a symbol in the selection is passed over; a line of another type joins');
ok(joinLines([]).made.length === 0 && joinLines([line('a', [[0, 0], [1, 0]])]).made.length === 0, 'one line alone joins nothing');

// the input is not changed
const a = line('a', [[0, 0], [1, 0]]);
const b = line('b', [[2, 0], [1, 0]]);
joinLines([a, b]);
ok(flat(a.points) === '0,0 1,0' && flat(b.points) === '2,0 1,0', 'the lines handed in are left as they were');

// the button's words
ok(joinTitle(1, []).includes('select two or more') && joinTitle(2, []).includes('share an end') && joinTitle(2, [{ keep: 'a', joined: ['b'], closes: false }]).includes('one line'), 'the button says what it will do or why not');

// Freeze: which of the Map menu's types a selection stands for
import { freezeKeys } from '../src/lib/freeze.ts';
ok(freezeKeys(['wall', 'wall', 'sym-pit', undefined], []).join() === 'wall,sym-pit', 'each selected line\'s type, once');
ok(freezeKeys([], [{ kind: 'station', id: 'a' }, { kind: 'leg', id: 'b' }, { kind: 'splay', id: 'c' }, { kind: 'scan', id: 'd' }]).join() === 'station,centerline,splay', 'survey picks freeze the survey\'s own types; a scan has none');
ok(freezeKeys([], []).length === 0, 'nothing selected, nothing to freeze');

// Freeze and Thaw all can be undone and redone, until the cave is edited
import { ViewHistory } from '../src/lib/freeze.ts';
{
  const h = new ViewHistory();
  ok(!h.canUndo(5) && h.undo(5) === null, 'nothing done, nothing to undo');
  h.record([], ['wall'], 5);
  h.record(['wall'], ['wall', 'ledge'], 5);
  h.record(['wall', 'ledge'], ['ledge', 'wall'], 5);
  ok(h.canUndo(5) && h.undo(5)?.join() === 'wall' && h.canRedo(5), 'Undo takes back the last Freeze (a step that changed nothing is not one)');
  ok(h.redo(5)?.join() === 'wall,ledge' && !h.canRedo(5), 'Redo puts it back');
  ok(h.undo(5)?.join() === 'wall' && h.undo(5)?.length === 0 && h.undo(5) === null, 'each Freeze is its own step, back to everything shown');
  h.record([], ['pit'], 5);
  ok(!h.canRedo(5), 'a new step forgets what was undone');
  ok(!h.canUndo(6) && h.undo(6) === null && !h.canUndo(5), 'after an edit Undo is for the edit: the Freeze before it is let go, not undone out of order');
  h.record(['pit'], [], 6);
  ok(h.undo(6)?.join() === 'pit', 'Thaw all is undone the same way');
}

console.log(bad ? 'FAILED' : 'join checks ok');
process.exit(bad ? 1 : 0);
