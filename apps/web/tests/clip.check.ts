import { centreOf, clipFrom, decodeClip, encodeClip, moved } from '../src/lib/clip.ts';
let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const clip = clipFrom('map', [
  { kind: 'wall', points: [[0, 0, 5], [10, 4, 5]], widths: [1, 2], closed: false },
  { kind: 'sym-pit', points: [[2, 2, 5], [2, 4, 5], [5, 2, 5]], text: '30' },
]);
ok(clip.lines[0].points[0].length === 2, 'height is left off');
ok(clip.lines[1].text === '30' && clip.lines[1].points.length === 3, 'a symbol keeps its words and its label note');
const c = centreOf(clip);
ok(c[0] === 5 && c[1] === 2, `middle of the box, got ${c}`);
const m = moved(clip.lines, 10, -1);
ok(m[0].points[1][0] === 20 && m[0].points[1][1] === 3 && clip.lines[0].points[1][0] === 10, 'moved copies, original untouched');
const back = decodeClip(encodeClip(clip));
ok(!!back && back.lines.length === 2 && back.view === 'map', 'survives the clipboard');
ok(decodeClip('hello') === null, 'other text is not a copy');
ok(decodeClip('cavecad-clip:{"v":1,"lines":[{"kind":"wall","points":[[0,0],[NaN,1]],"widths":null,"closed":false,"text":"","style":""}]}') === null, 'damaged text is refused');
ok(decodeClip('cavecad-clip:{"v":1,"view":"map","lines":[{"kind":"wall","points":[[0,0],[1,1]],"widths":null,"closed":false,"text":"","style":""}]}')?.lines.length === 1, 'a good one is read');
const lead = clipFrom('map', [{ kind: 'callout', points: [[0, 0], [5, 5]], style: ';1.00;1.00;arrow;;;1.00;0.0;;0=ABC#1', text: 'x' }]);
ok(!lead.lines[0].style.includes('ABC'), 'a leader is not fastened to the original it was copied from');
// straight stretches go with a copy, but only flags that fit its points
{
  const c = clipFrom('map', [
    { kind: 'wall', points: [[0, 0, 5], [1, 0, 5], [2, 1, 5]], straight: '100' },
    { kind: 'wall', points: [[0, 0], [1, 0]], straight: '100' },
    { kind: 'wall', points: [[0, 0], [1, 0], [2, 0]], straight: '000' },
    { kind: 'wall', points: [[0, 0], [1, 0], [2, 0]] },
  ]);
  ok(c.lines[0].straight === '100', 'a copy keeps which stretches are straight');
  ok(c.lines[1].straight === undefined && c.lines[2].straight === undefined && c.lines[3].straight === undefined, 'flags that do not fit, or mark nothing, are left out');
}
// the layer goes with a copy (a paste into its view keeps it); one that is not an id is dropped, never the copy
{
  const c = clipFrom('profile', [
    { kind: 'wall', points: [[0, 0], [1, 0]], layer: '6W2XJRXJ8A0N5HE1VJ7D4ME2WK' },
    { kind: 'wall', points: [[0, 0], [1, 0]], layer: 'not an id' },
    { kind: 'wall', points: [[0, 0], [1, 0]] },
  ]);
  ok(c.lines[0].layer === '6W2XJRXJ8A0N5HE1VJ7D4ME2WK' && c.lines[1].layer === undefined && c.lines[2].layer === undefined, 'a copy keeps its layer id');
  const back = decodeClip(encodeClip(c));
  ok(back?.lines[0].layer === '6W2XJRXJ8A0N5HE1VJ7D4ME2WK', 'the layer survives the clipboard');
  const odd = decodeClip('cavecad-clip:' + JSON.stringify({ v: 1, view: 'map', lines: [{ kind: 'wall', points: [[0, 0], [1, 1]], widths: null, closed: false, text: '', style: '', layer: { x: 1 } }] }));
  ok(!!odd && odd.lines[0].layer === undefined, 'a layer that is not an id is dropped, the line kept');
}
console.log(bad ? 'FAILED' : 'clip checks ok');
process.exit(bad ? 1 : 0);
