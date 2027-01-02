// Writes caves.json: the sample caves as the app itself sums them up, with each trip's lines for the pictures.
// Usage (dev server running): node docs/prototypes/tools/cave-shelf/data.mjs http://localhost:5173/
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { openPage } from '../desktop-look/page.mjs';

const p = await openPage(1200, 800);
try {
  await p.send('Page.navigate', { url: process.argv[2] });
  for (let i = 0; i < 200 && !(await p.js(`!!(() => { try { return window.__engine.shelfSummarizeDemo('{}') !== undefined; } catch (e) { return !/__wbindgen/.test(String(e)) && !!window.__engine; } })()`)); i++) await new Promise((r) => setTimeout(r, 200));
  const got = await p.js(`(async () => {
    const { DEMOS } = await import('/src/lib/demos.ts');
    return JSON.stringify(DEMOS.filter((d) => d.id !== 'damaged').map((d) => {
      const c = JSON.parse(d.json), s = __engine.shelfSummarizeDemo(d.json), at = c.adjusted.stations, r = (v) => Math.round(v * 10) / 10;
      return { id: d.id, name: s.name, sum: s,
        lines: c.trips.map((_, t) => c.shots.filter((x) => x.trip === t && !x.splay && at[x.from] && at[x.to]).map((x) => [...at[x.from], ...at[x.to]].map(r))),
        ends: Object.fromEntries(s.ends.map((e) => [e.station, at[e.station].map(r)])) };
    }));
  })()`);
  writeFileSync(join(import.meta.dirname, 'caves.json'), got);
  for (const c of JSON.parse(got)) console.log(c.name, JSON.stringify({ ...c.sum, trips: c.sum.trips.length }).slice(0, 330), c.lines.map((l) => l.length).join());
} finally {
  p.close();
}
