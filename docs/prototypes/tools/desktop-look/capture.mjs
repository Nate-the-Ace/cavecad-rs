// Photographs the running app as it is and with restyle.css laid over it, for desktop-visual-language-mockup.html.
// Usage: node docs/prototypes/tools/desktop-look/capture.mjs [http://localhost:5173/] [only this look: today|compact|roomy|icons]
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
const looks = ['today', 'compact', 'roomy', 'icons'].filter((l) => !only || l === only);
const say = (what) => (e) => { console.error(what, e.message); process.exitCode = 1; };
const themes = ['dark', 'light'];
const jobs = [
  ...looks.flatMap((l) => themes.map((t) => () => run(l, t).catch(say(`${l} ${t}`)))),
];
// three at a time: more and the dev server is too slow for some of them
await Promise.all([0, 1, 2].map(async () => { for (let j; (j = jobs.shift()); ) await j(); }));
