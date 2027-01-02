// Photographs the screens the desktop's look must not change: the phone's, the iPad's in-cave screen and Get ready.
// Usage (dev server running): node …/guard.mjs http://localhost:5173/ <folder>; run it before and after, then guard.mjs diff <a> <b>.
import { existsSync, mkdirSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { mod, openCave, openPage, sleep } from './page.mjs';

const [base, out, other] = process.argv.slice(2);
const only = other ?? ''; // 'pad' or 'phone': that half alone
if (base === 'diff') {
  // compares in the browser: how many pixels differ, by more than a trace, in each picture
  const p = await openPage(400, 300);
  for (const f of readdirSync(out).filter((n) => n.endsWith('.png')).sort()) {
    if (!existsSync(join(other, f))) { console.log(f, 'missing'); continue; }
    const [a, b] = [out, other].map((d) => 'data:image/png;base64,' + readFileSync(join(d, f)).toString('base64'));
    console.log(f, await p.js(`(async () => { const get = async (u) => { const i = new Image(); i.src = u; await i.decode(); const c = new OffscreenCanvas(i.width, i.height).getContext('2d'); c.drawImage(i, 0, 0); return c.getImageData(0, 0, i.width, i.height); };
      const [a, b] = [await get(${JSON.stringify(a)}), await get(${JSON.stringify(b)})]; if (a.width !== b.width || a.height !== b.height) return 'size'; let n = 0, box = [1e9, 1e9, 0, 0]; for (let i = 0; i < a.data.length; i += 4) if (Math.abs(a.data[i] - b.data[i]) + Math.abs(a.data[i + 1] - b.data[i + 1]) + Math.abs(a.data[i + 2] - b.data[i + 2]) > 24) { n++; const x = (i / 4) % a.width, y = Math.floor(i / 4 / a.width); box = [Math.min(box[0], x), Math.min(box[1], y), Math.max(box[2], x), Math.max(box[3], y)]; } return n ? n + ' px in ' + box.join() : 'same'; })()`));
  }
  p.close();
} else {
  mkdirSync(out, { recursive: true });
  const say = (what) => (e) => { console.error(what, e.message); process.exitCode = 1; };
  const size = (p, width, height, touch) => Promise.all([p.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: touch }), p.send('Emulation.setTouchEmulationEnabled', { enabled: touch })]);
  // the colour of a guest's face is drawn by lot at every load
  const plain = (p) => p.js(`document.head.insertAdjacentHTML('beforeend', '<style>.face { background: #888 !important; }</style>')`);
  const phone = async (theme) => {
    const p = await openPage(1440, 900);
    try {
      await openCave(p, base, 'Pitfall Cave', theme);
      await plain(p);
      await size(p, 390, 844, true);
      await sleep(1500);
      for (const tab of ['caves', 'survey', 'sketch', 'notebook', 'settings']) {
        await p.js(`${mod('/src/lib/phone.svelte.ts')}.then((m) => { m.showPhoneTab('${tab}'); })`);
        await sleep(1200);
        await p.shot(join(out, `phone-${tab}-${theme}.png`));
      }
      await p.js(`${mod('/src/lib/phone.svelte.ts')}.then((m) => { m.showPhoneTab('caves'); })`);
      await sleep(400);
      await p.js(`document.querySelector('.more')?.click()`);
      await sleep(500);
      await p.shot(join(out, `phone-about-${theme}.png`));
      await p.js(`document.querySelector('.info-close')?.click(); document.querySelector('.top .me button')?.click()`);
      await sleep(700);
      await p.shot(join(out, `phone-you-${theme}.png`));
    } finally { p.close(); }
  };
  const pad = async (theme) => {
    const p = await openPage(1194, 834);
    try {
      await openCave(p, base, 'Pitfall Cave', theme);
      await plain(p);
      await p.js(`[...document.querySelectorAll('.switch button')].at(-1).click()`);
      await sleep(900);
      await p.shot(join(out, `ready-${theme}.png`));
      await p.js(`document.querySelector('.padready .ready button').click()`); // its close button
      await p.js(`${mod('/src/lib/pad-cave.svelte.ts')}.then((m) => { m.switchCave(true); })`);
      await sleep(2500);
      await p.shot(join(out, `cave-${theme}.png`));
      for (const v of ['Profile', 'Section']) {
        await p.js(`[...document.querySelectorAll('.views button')].find((b) => b.textContent.trim() === '${v}')?.click()`);
        await sleep(1200);
        await p.shot(join(out, `cave-${v.toLowerCase()}-${theme}.png`));
      }
      await p.js(`document.querySelector('.pad .user button')?.click()`);
      await sleep(700);
      await p.shot(join(out, `cave-you-${theme}.png`));
    } finally { p.close(); }
  };
  for (const t of ['dark', 'light']) await Promise.all([only !== 'pad' && phone(t).catch(say('phone ' + t)), only !== 'phone' && pad(t).catch(say('pad ' + t))]);
}
