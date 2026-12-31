// Drives the running dev server in headless Chrome over the DevTools protocol (as tools/handbook-shots.mjs does).
import { spawn } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export async function openPage(width = 1440, height = 900) {
  const chrome = process.env.CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
  const port = 9300 + Math.floor(Math.random() * 500);
  const proc = spawn(chrome, ['--headless=new', '--hide-scrollbars', `--window-size=${width},${height}`, `--remote-debugging-port=${port}`,
    `--user-data-dir=${mkdtempSync(join(tmpdir(), 'desktop-look-'))}`, '--no-first-run', 'about:blank'], { stdio: 'ignore' });
  let target;
  for (let i = 0; i < 50 && !target; i++) {
    await sleep(200);
    try { target = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === 'page'); } catch {}
  }
  const sock = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((r, j) => { sock.onopen = r; sock.onerror = j; });
  let n = 0;
  const pending = new Map();
  sock.onmessage = (m) => { const d = JSON.parse(m.data); pending.get(d.id)?.(d); };
  const send = (method, params = {}) => new Promise((res, rej) => {
    const id = ++n;
    pending.set(id, (d) => (d.error ? rej(new Error(d.error.message)) : res(d.result)));
    sock.send(JSON.stringify({ id, method, params }));
  });
  await send('Page.enable');
  await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
  const js = async (expression) => {
    const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    return r.result.value;
  };
  const mouse = async (type, x, y, button = 'left') => {
    for (const t of type === 'move' ? ['mouseMoved'] : ['mouseMoved', 'mousePressed', 'mouseReleased'])
      await send('Input.dispatchMouseEvent', { type: t, x, y, button: t === 'mouseMoved' ? 'none' : button, clickCount: t === 'mouseMoved' ? 0 : 1 });
  };
  /** Clicks (for real) the first visible thing whose text or aria-label is `text`. */
  const click = async (text, sel = 'button, [role=tab], [role=menuitem], .dv-tab') => {
    const at = await js(`(() => { const e = [...document.querySelectorAll(${JSON.stringify(sel)})].find((e) => (e.innerText?.trim() === ${JSON.stringify(text)} || e.textContent.trim() === ${JSON.stringify(text)} || e.getAttribute('aria-label') === ${JSON.stringify(text)}) && e.getBoundingClientRect().width); if (!e) return null; const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
    if (!at) throw new Error(`nothing says "${text}"`);
    await mouse('click', ...at);
    await sleep(500);
  };
  const shot = async (file) => writeFileSync(file, Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64'));
  return { send, js, mouse, click, shot, close: () => { sock.close(); proc.kill(); } };
}

/** Past the policy, the welcome page and the tutorial, with a sample cave open and the shelf closed. */
export async function openCave(p, base, name = 'Pitfall Cave', theme = 'dark') {
  const until = async (test) => { for (let i = 0; i < 100; i++) { if (await p.js(`!!(${test})`)) return; await sleep(150); } throw new Error(`never: ${test}`); };
  const press = (test) => p.js(`[...document.querySelectorAll('button')].find((b) => ${test})?.click()`);
  await p.send('Page.navigate', { url: base });
  await until(`document.querySelector('[aria-label="Privacy policy text"]')`);
  await p.js(`(() => { const r = document.querySelector('[aria-label="Privacy policy text"]'); r.scrollTop = r.scrollHeight; r.dispatchEvent(new Event('scroll')); })()`);
  await sleep(300);
  await press(`/agree/i.test(b.innerText)`);
  await sleep(300);
  await p.js(`localStorage.setItem('cavecad.landed', '1'); localStorage.setItem('cavecad.guestId', '11111111-1111-4111-8111-111111111111'); localStorage.setItem('cavecad.theme', '${JSON.stringify({ mode: theme, id: 'ocean', custom: '#188cff' })}')`);
  await p.send('Page.reload');
  await sleep(1000);
  await until(`[...document.querySelectorAll('button')].some((b) => b.innerText === 'Skip tutorial')`);
  for (let i = 0; i < 2; i++) { await press(`b.innerText === 'Skip tutorial'`); await sleep(400); } // the second one is its "are you sure"
  await p.js(`[...document.querySelectorAll('.cave')].find((b) => b.innerText.startsWith(${JSON.stringify(name)}))?.click()`);
  await sleep(300);
  await p.js(`[...document.querySelectorAll('.acts button')].find((b) => b.innerText === 'Open')?.click()`);
  await until(`document.title && window.__view && [...document.querySelectorAll('.dv-tab')].some((t) => t.innerText.includes(${JSON.stringify(name)}))`);
  await sleep(1500);
}

/** The page's own copy of a module (after live edits the dev server serves it under a stamped address, and a plain import would be a second copy). */
export const mod = (path) => `import(performance.getEntriesByType('resource').map((r) => r.name).filter((n) => n.includes('${path}')).at(-1) ?? '${path}')`;
