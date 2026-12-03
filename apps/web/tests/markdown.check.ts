import { memberBlocks, renderMarkdown } from '../src/handbook/markdown.ts';
const resolve = (kind: 'link' | 'image', t: string) => (kind === 'link' ? (t === 'map' ? '#hb:map' : null) : t === 'map.png' ? '/shots/map.png' : t === 'erase.mp4' ? '/clips/erase.mp4' : null);
const cases: [string, string][] = [
  ['# Map', '<h1>Map</h1>'],
  ['Hello **you** and `x`', '<p>Hello <strong>you</strong> and <code>x</code></p>'],
  ['- a\n- b', '<ul><li>a</li><li>b</li></ul>'],
  ['1. a\n2. b', '<ol><li>a</li><li>b</li></ol>'],
  ['See [the map](map).', '<p>See <a href="#hb:map" data-page="map">the map</a>.</p>'],
  ['See [gone](nowhere).', '<p>See gone.</p>'],
  ['![The map](map.png)', '<p><img src="/shots/map.png" alt="The map"></p>'],
  ['![Erasing a line](erase.mp4)', '<p><video src="/clips/erase.mp4" aria-label="Erasing a line" title="Erasing a line" autoplay loop muted playsinline preload="auto"></video></p>'],
  ['![Missing](gone.mp4)', '<p>Missing</p>'],
  ['<script>x</script>', '<p>&lt;script&gt;x&lt;/script&gt;</p>'],
  ['| A | B |\n| --- | --- |\n| 1 | 2 |', '<table><thead><tr><th>A</th><th>B</th></tr></thead><tbody><tr><td>1</td><td>2</td></tr></tbody></table>'],
  // a lone pipe line is text, not a table (it once looped forever)
  ['| not a table', '<p>| not a table</p>'],
  ['Text\n| more', '<p>Text</p><p>| more</p>'],
];
let bad = 0;
for (const [md, want] of cases) {
  const got = renderMarkdown(md, resolve);
  if (got !== want) { bad++; console.log('FAIL', JSON.stringify(md), '\n got ', got, '\n want', want); }
}
// :::member blocks: dropped unless the reader is a member, and a list carries on across the gap
const memberMd = '- a\n:::member\n- secret\n:::\n- b\n\n:::member\nOnly for members.\n:::\n\nEnd';
for (const [member, want] of [
  [false, '<ul><li>a</li><li>b</li></ul><p>End</p>'],
  [true, '<ul><li>a</li><li>secret</li><li>b</li></ul><p>Only for members.</p><p>End</p>'],
] as [boolean, string][]) {
  const got = renderMarkdown(memberMd, resolve, member);
  if (got !== want) { bad++; console.log('FAIL member', member, '\n got ', got, '\n want', want); }
}
{
  const unterminated = 'Intro\n\n## One\n:::member\nsecret\n\n## Two\nStill visible\n';
  const free = memberBlocks(unterminated, false);
  if (free.includes('secret') || !free.includes('Still visible') || !free.includes('Intro') || !free.includes('## Two')) { bad++; console.log('FAIL unterminated block must end at the section', JSON.stringify(free)); }
  const tail = memberBlocks('A\n:::member\nsecret\nmore', false);
  if (tail !== 'A') { bad++; console.log('FAIL unterminated block at page end', JSON.stringify(tail)); }
  const fenced = 'A\n```\n:::member\nshown in code\n```\nB\n';
  const f2 = memberBlocks(fenced, false);
  if (!f2.includes('shown in code') || !f2.includes('B')) { bad++; console.log('FAIL markers inside a code fence are text', JSON.stringify(f2)); }
  const f3 = memberBlocks('A\n:::member\nx\n```\n:::\ny\n```\nz\n:::\nEnd', false);
  if (f3 !== 'A\nEnd') { bad++; console.log('FAIL fence inside block', JSON.stringify(f3)); }
}
if (renderMarkdown(memberMd, resolve) !== '<ul><li>a</li><li>b</li></ul><p>End</p>') { bad++; console.log('FAIL member default must drop the block'); }
// whatever the resolver answers is escaped into the attribute
const nasty = (kind: 'link' | 'image') => (kind === 'link' ? '#x" onclick="alert(1)' : '/a.png"><script>');
for (const [md, want] of [
  ['[a](p)', '<p><a href="#x&quot; onclick=&quot;alert(1)" data-page="p">a</a></p>'],
  ['![b](p.png)', '<p><img src="/a.png&quot;&gt;&lt;script&gt;" alt="b"></p>'],
] as [string, string][]) {
  const got = renderMarkdown(md, nasty);
  if (got !== want) { bad++; console.log('FAIL', md, '\n got ', got, '\n want', want); }
}
console.log(bad ? 'FAILED' : 'markdown ok');
process.exit(bad ? 1 : 0);
