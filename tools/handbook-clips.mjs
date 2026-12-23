// Records the Handbook's short clips: small looping videos, cropped close on what a step shows, that sit in the
// Handbook pages next to the text. Each clip is a script in tools/handbook-clips.defs.mjs. This drives headless Chrome
// over the DevTools protocol against a running dev server in clip mode (/?handbook-clip, lib/handbook-clip.ts), with
// real mouse and key input, photographs only the cropped area after every step of a gesture, and has ffmpeg join the
// frames into apps/web/src/handbook/clips/<id>.mp4. Frames are taken one by one rather than filmed, so a clip comes
// out the same however slow the machine is.
//
// Usage (from the repo root):
//   node tools/handbook-clips.mjs                     every clip, from a fresh build of the app made for recording
//   node tools/handbook-clips.mjs eraser,trim         only the clips whose id contains "eraser" or "trim"
//   node tools/handbook-clips.mjs http://localhost:5173 [ids]   against a running dev server instead (quicker to try a
//                                                     script, but any code edit reloads the page and spoils the clip)
//   KEEP_FRAMES=1 ...                                 keeps the PNG frames and says where
// A clip with `skip: '<why>'` in the definitions is left out of the Handbook: not recorded unless its full id is named.
// The recording build (VITE_HANDBOOK_CAPTURE=1, lib/capture-build.ts) is made in a temporary folder and served without
// watching files, so other work on the code during a recording cannot reload the page halfway through a clip.
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync, mkdirSync, mkdtempSync, rmSync, readdirSync, copyFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

// another script file can stand in for the clips (HB_CLIP_DEFS=path), to try a clip out
const defsFile = process.env.HB_CLIP_DEFS ?? 'tools/handbook-clips.defs.mjs';
const CLIPS = (await import(pathToFileURL(defsFile).href)).default;
const args = process.argv.slice(2);
const given = args[0]?.startsWith('http') ? args.shift() : null;
const only = args[0];
const chrome = process.env.CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const ffmpeg = process.env.FFMPEG ?? 'ffmpeg';
const out = 'apps/web/src/handbook/clips';
const FPS = 25;
const TICK = 1000 / FPS;
const SCALE = 2; // device pixels per CSS pixel: crisp text in a small inset
mkdirSync(out, { recursive: true });
const hold = mkdtempSync(join(tmpdir(), 'hb-clips-out-'));

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// --- Chrome over the DevTools protocol ---
async function openChrome() {
  const port = 9300 + Math.floor(Math.random() * 500);
  const proc = spawn(chrome, ['--headless=new', '--hide-scrollbars', '--window-size=1200,800', `--remote-debugging-port=${port}`,
    `--user-data-dir=${mkdtempSync(join(tmpdir(), 'hb-clips-'))}`, '--no-first-run', '--force-color-profile=srgb', 'about:blank'], { stdio: 'ignore' });
  let target;
  for (let i = 0; i < 50 && !target; i++) {
    await sleep(200);
    try { target = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === 'page'); } catch {}
  }
  if (!target) { proc.kill(); throw new Error('Chrome did not start'); }
  const sock = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((r, j) => { sock.onopen = r; sock.onerror = j; });
  let n = 0;
  const pending = new Map();
  sock.onmessage = (m) => { const d = JSON.parse(m.data); pending.get(d.id)?.(d); pending.delete(d.id); };
  const send = (method, params = {}) => new Promise((res, rej) => {
    const id = ++n;
    pending.set(id, (d) => (d.error ? rej(new Error(`${method}: ${d.error.message}`)) : res(d.result)));
    sock.send(JSON.stringify({ id, method, params }));
  });
  return { send, close: () => { sock.close(); proc.kill(); } };
}

// A cursor drawn into the page, so a viewer can follow the pointer (headless Chrome draws none). It follows the real
// pointer events the recorder sends, and shows a ring while the button is down.
const CURSOR = `(() => {
  if (document.getElementById('hb-cursor')) return;
  const c = document.createElement('div');
  c.id = 'hb-cursor';
  c.innerHTML = '<svg width="22" height="22" viewBox="0 0 22 22"><path d="M2 2 L2 17 L6.5 13 L9.5 20 L12.5 18.7 L9.6 12 L15.5 12 Z" fill="#fff" stroke="#111" stroke-width="1.4" stroke-linejoin="round"/></svg><span></span>';
  c.style.cssText = 'position:fixed;left:0;top:0;z-index:2147483647;pointer-events:none;transform:translate(-100px,-100px);';
  const ring = c.querySelector('span');
  ring.style.cssText = 'position:absolute;left:-11px;top:-11px;width:22px;height:22px;border-radius:50%;border:2.5px solid #ffcf33;background:rgba(255,207,51,.25);opacity:0;transition:opacity .08s;';
  c.querySelector('svg').style.cssText = 'position:absolute;left:-2px;top:-2px;filter:drop-shadow(0 1px 1.5px rgba(0,0,0,.6));';
  document.documentElement.appendChild(c);
  const at = (e) => { c.style.transform = 'translate(' + e.clientX + 'px,' + e.clientY + 'px)'; };
  addEventListener('pointermove', at, true);
  addEventListener('pointerdown', (e) => { at(e); ring.style.opacity = '1'; }, true);
  addEventListener('pointerup', (e) => { at(e); ring.style.opacity = '0'; }, true);
  window.__hbCursorHide = (h) => { c.style.display = h ? 'none' : ''; };
})()`;

const KEYS = {
  Escape: { code: 'Escape', windowsVirtualKeyCode: 27 },
  Enter: { code: 'Enter', windowsVirtualKeyCode: 13, text: '\r' },
  Tab: { code: 'Tab', windowsVirtualKeyCode: 9 },
  Delete: { code: 'Delete', windowsVirtualKeyCode: 46 },
  Backspace: { code: 'Backspace', windowsVirtualKeyCode: 8 },
};

const ease = (t) => (t < 0.5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2);

/** One clip: lays the app out, runs the setup unfilmed, then films the steps. */
async function record(cdp, clip) {
  const { send } = cdp;
  const [vw, vh] = clip.viewport ?? [1280, 760];
  await send('Emulation.setDeviceMetricsOverride', { width: vw, height: vh, deviceScaleFactor: SCALE, mobile: false });
  await send('Emulation.setFocusEmulationEnabled', { enabled: true }); // headless pages are never focused otherwise: the keyboard focus would be lost
  // a fresh page each time, so no state leaks between clips (the cave is kept in browser storage)
  await send('Page.navigate', { url: 'about:blank' });
  await send('Storage.clearDataForOrigin', { origin: new URL(base).origin, storageTypes: 'all' });
  await send('Page.navigate', { url: `${base}/?handbook-clip` });
  let ready = false;
  for (let i = 0; i < 150 && !ready; i++) {
    await sleep(400);
    const r = await send('Runtime.evaluate', { expression: "document.body && document.body.dataset.clipReady === '1'" });
    ready = r.result.value === true;
  }
  if (!ready) throw new Error('the app never became ready');

  const evaluate = async (expression) => {
    const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(`in the page: ${r.exceptionDetails.exception?.description ?? r.exceptionDetails.text}`);
    return r.result.value;
  };
  const hb = (fn, ...args) => evaluate(`window.__hbClip.${fn}(${args.map((a) => JSON.stringify(a)).join(',')})`);
  await hb('arrange', clip.layout ?? { panels: ['map'] });
  await evaluate(CURSOR);

  const frames = mkdtempSync(join(tmpdir(), `hb-clip-${clip.id}-`));
  const [outW, outH] = clip.size ?? [640, 400]; // the finished clip's size in pixels
  let filming = false;
  let count = 0;
  let mouse = { x: vw / 2, y: vh / 2 };
  let buttons = 0;
  // The camera: the part of the page in view, in CSS pixels, always outW:outH in shape. A move between two views is
  // spread over the frames that follow it, so the clip glides from the button being pressed to where it acts.
  let cam = null;
  let move = null; // { from, to, frames, done }

  const view = () => {
    if (!move) return cam;
    const t = ease(Math.min(1, move.done / move.frames));
    const { from, to } = move;
    const lerp = (k) => from[k] + (to[k] - from[k]) * t;
    return { x: lerp('x'), y: lerp('y'), w: lerp('w'), h: lerp('h') };
  };
  const snap = async (n = 1) => {
    if (!filming) return;
    await hb('frames');
    for (let i = 0; i < n; i++) {
      const v = view();
      // `scale` makes every frame outW x outH pixels however much of the page is in view (deviceScaleFactor is 1 for
      // the capture's purposes: the page is laid out at SCALE, so text stays sharp when the view is small)
      const shot = await send('Page.captureScreenshot', { format: 'png', clip: { x: v.x, y: v.y, width: v.w, height: v.h, scale: outW / v.w / SCALE } });
      writeFileSync(join(frames, `${String(count++).padStart(5, '0')}.png`), Buffer.from(shot.data, 'base64'));
      if (move && ++move.done >= move.frames) { cam = move.to; move = null; }
    }
  };
  const mouseEvent = (type, x, y, extra = {}) =>
    send('Input.dispatchMouseEvent', { type, x, y, button: type === 'mouseMoved' ? (buttons ? 'left' : 'none') : 'left', buttons, pointerType: 'mouse', ...extra });

  const find = async (what, opts = {}) => {
    const r = await hb('reveal', what, opts.within);
    if (!r) throw new Error(`${clip.id}: nothing on screen matches "${what}"`);
    return r;
  };
  const point = async (what, opts = {}) => {
    if (Array.isArray(what)) return { x: what[0], y: what[1] };
    if (typeof what === 'object' && what.x !== undefined && what.w === undefined) return { x: what.x, y: what.y };
    const r = await find(what, opts);
    const [fx, fy] = opts.at ?? [0.5, 0.5];
    return { x: r.x + r.w * fx, y: r.y + r.h * fy };
  };

  /** The script's handle on the app. Every action is filmed once `film()` has been called. */
  const s = {
    /** Where something is: {x, y, w, h} in CSS pixels. */
    rect: find,
    /** A point inside something: `at` is [fx, fy] across it (default its middle). */
    point,
    /** A point inside a panel's content, as fractions across and down it. */
    at: (panel, fx, fy) => point(`panel:${panel}`, { at: [fx, fy] }),
    eval: evaluate,
    /** Moves the pointer there over `ms`, eased. */
    async move(to, ms = 450, opts = {}) {
      const p = await point(to, opts);
      const steps = Math.max(1, Math.round(ms / TICK));
      const from = { ...mouse };
      for (let i = 1; i <= steps; i++) {
        const t = ease(i / steps);
        mouse = { x: from.x + (p.x - from.x) * t, y: from.y + (p.y - from.y) * t };
        await mouseEvent('mouseMoved', mouse.x, mouse.y);
        if (filming) await snap(); else if (i === steps) await hb('frames');
      }
    },
    async down() { buttons = 1; await mouseEvent('mousePressed', mouse.x, mouse.y, { clickCount: 1 }); await snap(); },
    async up() { buttons = 0; await mouseEvent('mouseReleased', mouse.x, mouse.y, { clickCount: 1 }); await snap(); },
    /** Moves to something and clicks it, then lets the result show for `hold` ms. */
    async click(what, opts = {}) {
      await s.move(what, opts.ms ?? 450, opts);
      await s.hold(120);
      await s.down();
      await s.hold(60);
      await s.up();
      await s.hold(opts.hold ?? 400);
    },
    /** Moves to something and right-clicks it (a context menu opens), then holds `hold` ms. */
    async rightclick(what, opts = {}) {
      await s.move(what, opts.ms ?? 450, opts);
      await s.hold(120);
      await mouseEvent('mousePressed', mouse.x, mouse.y, { button: 'right', buttons: 2, clickCount: 1 });
      await s.hold(60);
      await mouseEvent('mouseReleased', mouse.x, mouse.y, { button: 'right', buttons: 0, clickCount: 1 });
      await s.hold(opts.hold ?? 400);
    },
    async dblclick(what, opts = {}) {
      await s.move(what, opts.ms ?? 450, opts);
      for (const c of [1, 2]) {
        buttons = 1; await mouseEvent('mousePressed', mouse.x, mouse.y, { clickCount: c });
        buttons = 0; await mouseEvent('mouseReleased', mouse.x, mouse.y, { clickCount: c });
      }
      await s.hold(opts.hold ?? 400);
    },
    /** Presses at the first point and drags through the rest, `ms` for the whole path. Points: [x, y] or targets. */
    async drag(points, ms = 1200) {
      const pts = [];
      for (const p of points) pts.push(await point(p));
      await s.move([pts[0].x, pts[0].y], 400);
      await s.hold(100);
      await s.down();
      // spread the time along the path by length, so the pointer moves at an even speed
      const lens = pts.slice(1).map((p, i) => Math.hypot(p.x - pts[i].x, p.y - pts[i].y));
      const total = lens.reduce((a, b) => a + b, 0) || 1;
      const steps = Math.max(2, Math.round(ms / TICK));
      for (let i = 1; i <= steps; i++) {
        let d = (i / steps) * total;
        let k = 0;
        while (k < lens.length - 1 && d > lens[k]) d -= lens[k++];
        const t = lens[k] ? Math.min(1, d / lens[k]) : 1;
        mouse = { x: pts[k].x + (pts[k + 1].x - pts[k].x) * t, y: pts[k].y + (pts[k + 1].y - pts[k].y) * t };
        await mouseEvent('mouseMoved', mouse.x, mouse.y);
        await snap();
      }
      await s.hold(80);
      await s.up();
    },
    /** Wheel turns at a point (negative `dy` zooms in on most views). */
    async wheel(at, dy, times = 1) {
      const p = await point(at);
      mouse = p;
      await mouseEvent('mouseMoved', p.x, p.y);
      for (let i = 0; i < times; i++) {
        await send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: p.x, y: p.y, deltaX: 0, deltaY: dy, pointerType: 'mouse' });
        await snap();
        if (!filming) await sleep(30);
      }
      await hb('frames');
    },
    /** Types text a key at a time, `ms` per key. */
    async type(text, ms = 70) {
      for (const ch of text) {
        await send('Input.dispatchKeyEvent', { type: 'keyDown', key: ch, text: ch, unmodifiedText: ch });
        await send('Input.dispatchKeyEvent', { type: 'keyUp', key: ch });
        await s.hold(ms);
      }
    },
    async key(name, hold = 300) {
      const k = KEYS[name] ?? { code: name };
      await send('Input.dispatchKeyEvent', { type: 'keyDown', key: name, ...k });
      await send('Input.dispatchKeyEvent', { type: 'keyUp', key: name, code: k.code, windowsVirtualKeyCode: k.windowsVirtualKeyCode });
      await s.hold(hold);
    },
    /** Lets the picture rest (or keep animating) for `ms`. */
    async hold(ms) {
      if (!filming) { await sleep(Math.min(ms, 300)); return; }
      for (let i = 0; i < Math.round(ms / TICK); i++) await snap();
    },
    /** Waits until the page says so (an expression), unfilmed. */
    async until(expression, ms = 8000) {
      for (let t = 0; t < ms; t += 100) { if (await evaluate(expression)) return; await sleep(100); }
      throw new Error(`${clip.id}: still waiting for ${expression}`);
    },
    /**
     * Points the camera at something: a target (a label, `css:...`, `panel:id`), several targets (an array: all of
     * them in view), or a literal {x, y, w, h}, with
     * `pad` around it and `at: [x0, y0, x1, y1]` to take part of it. The view widens to the clip's shape around the
     * middle of what was asked, and never shows more than `zoom` times smaller than it (so a small button is
     * shown close up). The first call starts filming; later ones glide there over `ms`.
     */
    async film(target, opts = {}) {
      let b;
      if (Array.isArray(target)) {
        // several things at once: the smallest box round them all
        const bs = [];
        for (const t of target) bs.push(await find(t));
        const x0 = Math.min(...bs.map((r) => r.x)), y0 = Math.min(...bs.map((r) => r.y));
        b = { x: x0, y: y0, w: Math.max(...bs.map((r) => r.x + r.w)) - x0, h: Math.max(...bs.map((r) => r.y + r.h)) - y0 };
      } else if (target.w !== undefined && target.x !== undefined) b = { ...target };
      else {
        const spec = typeof target === 'string' ? { of: target, ...opts } : { ...target, ...opts };
        b = await find(spec.of, spec);
        if (spec.at) {
          const [x0, y0, x1, y1] = spec.at;
          b = { x: b.x + b.w * x0, y: b.y + b.h * y0, w: b.w * (x1 - x0), h: b.h * (y1 - y0) };
        }
      }
      const pad = opts.pad ?? 10;
      b = { x: b.x - pad, y: b.y - pad, w: b.w + 2 * pad, h: b.h + 2 * pad };
      // the clip's shape, around the middle; at least outW/zoom wide, so close-ups are not blown up past sharpness
      const aspect = outW / outH;
      let w = Math.max(b.w, b.h * aspect, outW / (opts.zoom ?? 1.6));
      let h = w / aspect;
      if (w > vw) { w = vw; h = w / aspect; }
      if (h > vh) { h = vh; w = h * aspect; }
      const x = Math.min(Math.max(0, b.x + b.w / 2 - w / 2), vw - w);
      const y = Math.min(Math.max(0, b.y + b.h / 2 - h / 2), vh - h);
      const to = { x, y, w, h };
      if (!filming) {
        cam = to;
        filming = true;
        await s.hold(opts.lead ?? 500);
      } else {
        move = { from: view(), to, frames: Math.max(1, Math.round((opts.ms ?? 600) / TICK)), done: 0 };
        if (opts.wait !== false) await s.hold(opts.ms ?? 600);
      }
    },
  };

  try {
    if (clip.setup) await clip.setup(s);
    await clip.steps(s);
    await s.hold(clip.tail ?? 1200);
  } catch (e) {
    if (process.env.KEEP_FRAMES === '1') console.log(`  frames so far kept in ${frames}`);
    else rmSync(frames, { recursive: true, force: true });
    // what the page looked like when the script went wrong, to see why
    try {
      const shot = await send('Page.captureScreenshot', { format: 'png' });
      const at = join(tmpdir(), `hb-clip-${clip.id}-failed.png`);
      writeFileSync(at, Buffer.from(shot.data, 'base64'));
      e.message += ` (the page at that moment: ${at})`;
    } catch {}
    throw e;
  }
  if (!count) throw new Error(`${clip.id}: the script never called film()`);
  encode(clip, frames);
  if (process.env.KEEP_FRAMES === '1') console.log(`  frames kept in ${frames}`);
  else rmSync(frames, { recursive: true, force: true });
  return count;
}

/** Joins the frames into an H.264 MP4 (plays everywhere, including Safari and the desktop app's WebKit). */
function encode(clip, frames) {
  // into a holding folder: a new file under src/ makes the dev server reload the page, which would break the next clip
  const file = join(hold, `${clip.id}.mp4`);
  const r = spawnSync(ffmpeg, ['-y', '-loglevel', 'error', '-framerate', String(FPS), '-i', join(frames, '%05d.png'),
    '-vf', 'pad=ceil(iw/2)*2:ceil(ih/2)*2,format=yuv420p', '-c:v', 'libx264', '-preset', 'slow', '-crf', '23', '-tune', 'animation',
    '-movflags', '+faststart', '-an', file], { stdio: 'inherit' });
  if (r.status !== 0) throw new Error(`${clip.id}: ffmpeg failed`);
}

/** Builds the app for recording into a temporary folder and serves it; resolves its address and a stop function. */
async function serveBuild() {
  const dir = mkdtempSync(join(tmpdir(), 'hb-clips-app-'));
  const env = { ...process.env, VITE_HANDBOOK_CAPTURE: '1', VITE_PASS_PUBLIC_KEY: process.env.VITE_PASS_PUBLIC_KEY || 'handbook-clips', VITE_NO_UPDATE: '1' };
  console.log('building the app for recording…');
  const b = spawnSync('npx', ['vite', 'build', '--outDir', dir, '--emptyOutDir', '--logLevel', 'error'], { cwd: 'apps/web', env, stdio: 'inherit' });
  if (b.status !== 0) throw new Error('the recording build failed');
  const port = 4300 + Math.floor(Math.random() * 500);
  const proc = spawn('npx', ['vite', 'preview', '--outDir', dir, '--port', String(port), '--strictPort'], { cwd: 'apps/web', env, stdio: 'ignore' });
  const url = `http://localhost:${port}`;
  for (let i = 0; i < 100; i++) {
    await sleep(200);
    try { if ((await fetch(url)).ok) return { url, stop: () => { proc.kill(); rmSync(dir, { recursive: true, force: true }); } }; } catch {}
  }
  proc.kill();
  throw new Error('the recording build would not serve');
}

// --- run ---
let record_ = {};
try { record_ = JSON.parse(readFileSync('apps/web/src/handbook/clips.json', 'utf8')); } catch {}
const server = given ? null : await serveBuild();
const base = given ?? server.url;
const cdp = await openChrome();
const failed = [];
try {
  await cdp.send('Page.enable');
  // a clip marked `skip` (left out of the Handbook for now) is recorded only when its full id is named
  const names = only ? only.split(',') : [];
  for (const clip of CLIPS.filter((c) => (only ? names.some((o) => c.id.includes(o)) : true) && (!c.skip || names.includes(c.id)))) {
    try {
      const n = await record(cdp, clip);
      // what each clip shows and which script made it, so a page can be checked for a clip, and a stale one found
      const script = clip.steps.toString() + (clip.setup?.toString() ?? '') + JSON.stringify(clip.layout ?? {});
      record_[`${clip.id}.mp4`] = { page: clip.page, title: clip.title, script: createHash('sha256').update(script).digest('hex').slice(0, 16) };
      console.log(`clip ${clip.id}.mp4 (${(n / FPS).toFixed(1)} s)`);
    } catch (e) {
      console.log(`FAILED ${clip.id}: ${e.message}`);
      failed.push(clip.id);
    }
  }
} finally {
  cdp.close();
  server?.stop();
}
for (const f of readdirSync(hold)) copyFileSync(join(hold, f), join(out, f));
rmSync(hold, { recursive: true, force: true });
writeFileSync('apps/web/src/handbook/clips.json', JSON.stringify(record_, null, 2) + '\n');
if (failed.length) { console.log(`not recorded: ${failed.join(', ')}`); process.exitCode = 1; }
