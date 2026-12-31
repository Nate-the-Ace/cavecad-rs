// Photographs the running app as it is and with restyle.css laid over it, for desktop-visual-language-mockup.html.
// Usage: node docs/prototypes/tools/desktop-look/capture.mjs [http://localhost:5173/] [only this look: today|compact|roomy|icons|shelf]
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { openPage, openCave, sleep } from './page.mjs';

const base = process.argv[2] ?? 'http://localhost:5173/';
const only = process.argv[3];
const out = join(import.meta.dirname, '../../desktop-look');
mkdirSync(out, { recursive: true });
// over the components' own scoped rules
const css = readFileSync(join(import.meta.dirname, 'restyle.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '').replace(/([^{};\s][^{};]*:[^{};]+);/g, '$1 !important;');

async function run(look, theme) {
  const p = await openPage(1440, 900);
  const shot = async (name) => {
    await p.send('Emulation.setDeviceMetricsOverride', { width: 1440, height: 900, deviceScaleFactor: 2, mobile: false });
    await sleep(700);
    const { data } = await p.send('Page.captureScreenshot', { format: 'webp', quality: 72 });
    writeFileSync(join(out, `${name}-${theme}-${look}.webp`), Buffer.from(data, 'base64'));
  };
  const escape = async () => {
    for (const type of ['keyDown', 'keyUp']) await p.send('Input.dispatchKeyEvent', { type, key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
    await sleep(300);
  };
  try {
    await openCave(p, base, 'Pitfall Cave', theme);
    if (look !== 'today') {
      await p.js(`(() => { const s = document.createElement('style'); s.textContent = ${JSON.stringify(css)}; document.head.append(s); document.documentElement.classList.toggle('roomy', ${look === 'roomy'}); document.documentElement.classList.toggle('icons', ${look === 'icons'}); dispatchEvent(new Event('resize')); })()`);
      // the dock measures its tab rows once: a nudge of the window makes it lay out again
      await p.send('Emulation.setDeviceMetricsOverride', { width: 1440, height: 890, deviceScaleFactor: 1, mobile: false });
      await sleep(400);
    }
    await p.click('Map', 'nav.tabs button');
    await shot('map');
    await p.mouse('click', 620, 420, 'right');
    await sleep(400);
    await p.mouse('move', 680, 470);
    await shot('menu');
    await escape();
    await p.click('Home', 'nav.tabs button');
    await shot('home');
    await p.click('Layers', '.tool');
    await shot('layers');
    await p.js(`document.querySelector('.user .icon').click()`);
    await sleep(300);
    await p.click('Options', '.win button');
    await shot('settings');
  } finally {
    p.close();
  }
}
/** The Cave Shelf with a cave of one's own on it: on a computer, and on an iPad held upright. */
async function shelf(look, theme, pad) {
  const [width, height] = pad ? [834, 1194] : [1440, 900];
  const p = await openPage(1440, 900);
  try {
    await openCave(p, base, 'Pitfall Cave', theme);
    // a new trip makes the sample one's own cave
    await p.click('Home', 'nav.tabs button');
    await p.click('Caves', '.tool');
    await p.js(`[...document.querySelectorAll('.acts button')].find((b) => b.innerText.startsWith('New trip'))?.click()`);
    const until = async (test) => { for (let i = 0; i < 80; i++) { if (await p.js(`!!(${test})`)) return; await sleep(150); } throw new Error(`never: ${test}`); };
    const done = `[...document.querySelectorAll('button')].find((b) => b.innerText.trim() === 'Done' && b.closest('.shell') === null || b.innerText.trim() === 'Done' && b.closest('[role=dialog]'))`;
    await until(done);
    await p.js(`${done}.click()`);
    await sleep(1200);
    await p.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 2, mobile: false });
    if (pad) await p.send('Emulation.setEmulatedMedia', { features: [{ name: 'pointer', value: 'coarse' }] });
    await sleep(300);
    await p.js(`document.querySelector('.box .cave') || [...document.querySelectorAll('.tool')].find((b) => /^(Caves|File)/.test(b.innerText))?.click()`);
    await sleep(500);
    await p.js(`document.querySelector('.box .cave') || [...document.querySelectorAll('.more .tool')].find((b) => /^Caves/.test(b.innerText))?.click()`);
    await sleep(700);
    await p.js(`document.querySelector('.box .cave')?.click()`);
    await sleep(500);
    if (look !== 'today') {
      const cls = [look === 'roomy' && !pad && 'roomy', pad && 'touch', look === 'full' && 'full'].filter(Boolean);
      await p.js(`(() => { const s = document.createElement('style'); s.textContent = ${JSON.stringify(css)}; document.head.append(s); document.documentElement.classList.add(...${JSON.stringify(cls)}); dispatchEvent(new Event('resize'));
        // the one change of markup: the facts line becomes a grid
        const line = document.querySelector('.detail .stats'); const g = document.createElement('div'); g.className = 'facts';
        for (const t of line.innerText.split(' · ')) { const m = /^(.*) surveyed$/.exec(t) ? ['Surveyed', RegExp.$1] : /^(.*) deep$/.exec(t) ? ['Depth', RegExp.$1] : /^void (.*)$/.exec(t) ? ['Void', RegExp.$1] : /^worst loop (.*)$/.exec(t) ? ['Worst loop', RegExp.$1] : /^(\\d+) (\\w+)$/.exec(t) ? [RegExp.$2[0].toUpperCase() + RegExp.$2.slice(1), RegExp.$1] : ['', t]; const d = document.createElement('div'); d.innerHTML = '<span>' + m[0] + '</span><b>' + m[1] + '</b>'; g.append(d); }
        line.replaceWith(g); })()`);
    }
    await sleep(700);
    const { data } = await p.send('Page.captureScreenshot', { format: 'webp', quality: 72 });
    writeFileSync(join(out, `${pad ? 'pad' : 'shelf'}-${theme}-${look}.webp`), Buffer.from(data, 'base64'));
  } finally {
    p.close();
  }
}
const looks = ['today', 'compact', 'roomy', 'icons'].filter((l) => !only || l === only);
const say = (what) => (e) => { console.error(what, e.message); process.exitCode = 1; };
const themes = ['dark', 'light'];
const jobs = [
  ...looks.flatMap((l) => themes.map((t) => () => run(l, t).catch(say(`${l} ${t}`)))),
  ...(only && only !== 'shelf' ? [] : themes.flatMap((t) => [
    ...['today', 'compact', 'roomy'].map((l) => () => shelf(l, t, false).catch(say(`shelf ${l} ${t}`))),
    ...['today', 'full'].map((l) => () => shelf(l, t, true).catch(say(`pad ${l} ${t}`))),
  ])),
];
// three at a time: more and the dev server is too slow for some of them
await Promise.all([0, 1, 2].map(async () => { for (let j; (j = jobs.shift()); ) await j(); }));
