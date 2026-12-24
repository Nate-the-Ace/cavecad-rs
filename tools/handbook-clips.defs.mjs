// The Handbook's clips: one entry per thing worth seeing done rather than read (tools/handbook-clips.mjs records them).
// Each clip: `id` (the file name, clips/<id>.mp4), `page` (the Handbook page it sits in), `title` (its caption and alt
// text), `layout` (the panels to show, lib/workspace.svelte.ts `Arrange`; the Map alone by default), `setup(s)` (run
// unfilmed: zoom, draw what the clip works on) and `steps(s)` (filmed from the first `s.film(...)` on; later ones glide
// the camera). Keep each clip short (4 to 10 s), close on what it shows, and about one thing. Targets are what a person
// sees: a button's label or tooltip, `panel:<id>`, or `css:<selector>`. Put a clip in its page with ![title](<id>.mp4).
//
// Places on the Map are fractions across and down the Map panel after `mapCloseUp()`, which frames one stretch of the
// Pitfall sample's passage (station B6, the passage running from upper right to lower left). If the sample or the Map's
// zoom changes, re-check these against the frames (KEEP_FRAMES=1).

/** Zooms the Map in close on a stretch of passage that sits clear of the others in the Pitfall sample. */
async function mapCloseUp(s) {
  await s.wheel(await s.at('map', 0.42, 0.42), -240, 40);
}

/**
 * Brings the Profile's own ribbon tab to the front (its Show switches, such as Sections, live there): a click in an
 * empty corner of the Profile switches to it when another panel was active, then its tab is pressed, which also covers
 * a Profile that was already the active panel (clicking into that does not bring its tab forward).
 */
async function profileTab(s) {
  await s.click(await s.at('profile', 0.97, 0.97));
  await s.click('css:[data-tour="tab-panel-profile"]');
}

/**
 * Waits a while for the "kept only in this browser" reminder and puts it off ("Not now"), so it does not push the
 * panels down mid-clip. It shows only once the open cave is on the shelf, that is, a moment after the cave's first save.
 */
async function notNowBanner(s, ms = 6000) {
  const put = await s.eval(`new Promise((done) => {
    const t0 = Date.now();
    const look = () => {
      const b = [...document.querySelectorAll('.banner button')].find((x) => x.textContent.trim() === 'Not now');
      if (b) { b.click(); done(true); } else if (Date.now() - t0 > ${ms}) done(false); else setTimeout(look, 100);
    };
    look();
  })`);
  if (put) await s.hold(400); // the panels settle back
}

/**
 * Keeps the "kept only in this browser" reminder out of a clip whose first edit is filmed: it would appear mid-clip
 * over the panels' tops (setup, unfilmed). The reminder is not what any clip is about.
 */
async function noCopyNudge(s) {
  await s.eval("document.head.appendChild(Object.assign(document.createElement('style'), { textContent: '.banner.mend { display: none !important; }' })) && true");
}

/** Picks a drawing tool on the Draw tab, opening its group's menu first when it has one. */
async function pickTool(s, tool, menu) {
  await s.click('Draw');
  if (menu) await s.click(menu);
  await s.click(tool);
}

/** Draws a line with a drawing tool, then puts the tool down (setup, unfilmed). */
async function drawLine(s, tool, points, menu) {
  await pickTool(s, tool, menu);
  await s.drag(points, 600);
  await s.key('Escape');
}

/**
 * Puts the practice cave for Repair in the Caves window, picked: the sample "Damaged Cave Test" (setup, unfilmed). The
 * sample damages its file at random; a recording asks for the same damage every time (lib/caves.ts): `how` is either a
 * seed for the random damage, or the text of the one note to garble (a value that can then be typed in again).
 */
async function damagedCave(s, how) {
  const ask = typeof how === 'number' ? `window.__damageSeed = ${how}` : `window.__damageNote = ${JSON.stringify(how)}`;
  await s.eval(`${ask}; window.__hbClip.showShelf()`);
  await s.click('css:[data-tour="shelf-sample-damaged"]', { hold: 300 });
  await s.click('css:[data-tour="shelf-open"]', { hold: 300 }); // the Caves window's own Open, not the ribbon's
  await s.until("!!document.querySelector('.damagebox .repair') && !!document.querySelector('.damagebox svg')", 40000);
}

/** True once Repair has finished what it does by itself and its window says how it went. */
const REPAIRED = "(document.querySelector('.bench .head')?.textContent ?? '').startsWith('Repaired')";

const map = (s, fx, fy) => s.at('map', fx, fy);
/** The box around some page points, for the camera. */
const box = (pts) => {
  const xs = pts.map((q) => q[0]), ys = pts.map((q) => q[1]);
  return { x: Math.min(...xs), y: Math.min(...ys), w: Math.max(...xs) - Math.min(...xs), h: Math.max(...ys) - Math.min(...ys) };
};
/** A hand-drawn wall through some points, which it hits exactly: between each pair it bows by `bulge[i]` pixels
 * (+ to the stroke's left) and wanders a few pixels either way, as a real wall does between stations. */
function wallThrough(ends, bulge, wiggle = 7) {
  const out = [ends[0]];
  for (let i = 0; i < ends.length - 1; i++) {
    const a = ends[i], b = ends[i + 1], len = Math.hypot(b[0] - a[0], b[1] - a[1]);
    const nx = (b[1] - a[1]) / len, ny = -(b[0] - a[0]) / len;
    const steps = Math.max(4, Math.round(len / 9));
    for (let j = 1; j <= steps; j++) {
      const k = j / steps, env = Math.sin(k * Math.PI);
      // two waves of different lengths, fixed per gap: irregular, but the same on every recording
      const wave = 0.6 * Math.sin(k * Math.PI * 3 + i * 1.7) + 0.4 * Math.sin(k * Math.PI * 7 + i * 2.9);
      const off = j === steps ? 0 : (bulge[i] ?? 0) * env + wiggle * wave * env;
      out.push([a[0] + (b[0] - a[0]) * k + nx * off, a[1] + (b[1] - a[1]) * k + ny * off]);
    }
  }
  return out;
}
/** The close-up of the passage around B6, for the camera. */
const PASSAGE = { of: 'panel:map', at: [0.25, 0.3, 0.67, 0.7] };

// The clip for the Handbook page "Bring one cave into another" (record against the dev server:
// window.__handoff exists in dev builds only).
//
// Setup (unfilmed): the Pitfall sample is kept on the shelf ("yours"). A phone's own Pitfall Cave ("theirs": Ana's
// iPhone re-surveyed A1 to A3 and went on down a side passage, naming its stations A4 to A7 too) is made, kept, and
// turned into a sync file by the app's own buildSyncFile, then taken off the shelf again, as if it had been made on the
// phone. Pitfall is opened again and the sync file goes in through syncFromBytes, the real sync path: a same-name cave
// with another cave id is added as its own copy and the line offers "Bring it into Pitfall Cave…".

// theirs: A1 to A3 surveyed again (the readings differ a little), then a side passage off A3, named A4 to A7 as well
const THEIRS = [
  ['A1', 'A2', 28.3, 205.5, -11],
  ['A2', 'A3', 33.3, 218, -8.5],
  ['A3', 'A4', 21, 150, -4],
  ['A4', 'A5', 26, 128, -2],
  ['A5', 'A6', 18.5, 104, 3],
  ['A6', 'A7', 23, 131, -6],
];

/** Runs in the page: see the note at the top. */
const MAKE = `async (theirs) => {
  // the app's own module instances: Vite may serve an edited module under a ?t= URL, and only the URL the app imported
  // shares its state, so the URLs are read from what the app's own modules import
  const src = await (await fetch('/src/lib/handoff-flow.ts')).text() + await (await fetch('/src/lib/caves.ts')).text() + await (await fetch('/src/lib/shelf.svelte.ts')).text();
  const urlOf = (p) => { const m = src.match(new RegExp('["\\'](/src/lib/' + p.replace(/\\./g, '\\\\.') + '(?:\\\\?[^"\\']*)?)["\\']')); return m ? m[1] : '/src/lib/' + p; };
  const [shelfM, caveM, meM, engineM] = await Promise.all(['shelf.svelte.ts', 'cave.svelte.ts', 'me.svelte.ts', 'engine.ts'].map((p) => import(urlOf(p))));
  const { shelf, storeOpenCave, releaseCave, forgetCave } = shelfM;
  const { cave, markSaved } = caveM;
  const { me } = meM;
  const { engine } = engineM;
  const { buildSyncFile, syncFromBytes } = window.__handoff;
  const myName = me.name;
  // yours: the Pitfall sample, kept on the shelf
  if (!(await storeOpenCave())) throw new Error('Pitfall was not kept: ' + shelf.problem);
  const yours = shelf.currentId;
  // theirs: started on the phone as a new cave (the app's own New: ids of its own), its trip typed into the Notebook
  const { startCave } = await import(urlOf('files.ts'));
  const started = startCave('Pitfall Cave', 'ft', null, true);
  if (!started?.ok) throw new Error('new cave: ' + started?.message);
  const trip = engine.notebookTrips()[0].id;
  engine.notebookSetTripField(trip, 'name', 'Side passage');
  for (const [from, to, ft, az, inc] of theirs) {
    const r = engine.notebookAddShot(trip, from, to, false);
    if (r !== 'ok') throw new Error('shot ' + from + '-' + to + ': ' + r);
    const rows = engine.notebookPage(trip).rows.filter((x) => x.kind === 'shot');
    const shot = rows[rows.length - 1].shot;
    for (const [w, v] of [['distance', ft * 0.3048], ['az_fs', az], ['inc_fs', inc]]) {
      const r2 = engine.notebookSetReading(shot, w, v);
      if (r2 !== 'ok') throw new Error('reading ' + w + ': ' + r2);
    }
  }
  me.name = 'Ana';
  const ua = Object.getOwnPropertyDescriptor(navigator, 'userAgent');
  Object.defineProperty(navigator, 'userAgent', { configurable: true, get: () => 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)' });
  let file;
  try { file = await buildSyncFile(); } finally {
    if (ua) Object.defineProperty(navigator, 'userAgent', ua); else delete navigator.userAgent;
    me.name = myName;
  }
  if (typeof file === 'string') throw new Error(file);
  const theirsId = shelf.currentId;
  // back to yours; theirs leaves this shelf (it was only ever on the phone)
  const { openKept } = await import(urlOf('caves.ts'));
  const r1 = await openKept(yours);
  if (r1) throw new Error(r1);
  await forgetCave(theirsId);
  const r = await syncFromBytes(file.name, file.bytes);
  return r ? r.message : 'nothing';
}`;

export default [
  {
    id: 'erasing-eraser',
    page: 'erasing',
    title: 'The Eraser: pick it on the Draw tab, drag across a line, and the part under the circle goes',
    async setup(s) {
      await mapCloseUp(s);
      await drawLine(s, 'Draw Joint / fracture', [await map(s, 0.3, 0.55), await map(s, 0.62, 0.45)]);
      await s.click('Draw');
    },
    async steps(s) {
      await s.film('css:[aria-label=Erase]', { zoom: 2.2 });
      await s.click('Eraser', { hold: 300 });
      await s.film(PASSAGE.of, { at: PASSAGE.at, ms: 700 });
      await s.drag([await map(s, 0.44, 0.36), await map(s, 0.47, 0.5), await map(s, 0.5, 0.64)], 1400);
      await s.hold(900);
      await s.key('Escape', 400);
    },
  },
  {
    id: 'erasing-trim',
    page: 'erasing',
    title: 'Trim: tap the piece of a line you want gone, and it goes back to the lines that cross it',
    async setup(s) {
      await mapCloseUp(s);
      await drawLine(s, 'Draw Joint / fracture', [await map(s, 0.3, 0.5), await map(s, 0.64, 0.5)]);
      await drawLine(s, 'Draw Joint / fracture', [await map(s, 0.4, 0.4), await map(s, 0.4, 0.6)]);
      await drawLine(s, 'Draw Joint / fracture', [await map(s, 0.54, 0.4), await map(s, 0.54, 0.6)]);
      await s.click('Draw');
    },
    async steps(s) {
      await s.film('css:[aria-label=Erase]', { zoom: 2.2 });
      await s.click('Trim', { hold: 300 });
      await s.film(PASSAGE.of, { at: PASSAGE.at, ms: 700 });
      await s.click(await map(s, 0.47, 0.5), { hold: 900 });
      await s.click(await map(s, 0.34, 0.5), { hold: 900 });
      await s.key('Escape', 400);
    },
  },
  {
    id: 'map-draw-wall',
    page: 'map',
    title: 'Drawing on the Map: pick a line type on the Draw tab, then draw the wall through the ends of the LRUD dimensions',
    async setup(s) {
      await mapCloseUp(s);
    },
    async steps(s) {
      await s.film('Draw', { zoom: 1.8 });
      await s.click('Draw', { hold: 250 });
      await s.click('Linework', { hold: 250 });
      await s.click('Draw Wall', { hold: 300 });
      // one wall of the passage, through where B5, B6 and B7's LRUD dimensions end on that side; it starts and stops
      // part way to B4's and B8's, so it never runs out into the passage where it turns
      const end = {};
      for (const label of ['B4', 'B5', 'B6', 'B7', 'B8']) {
        const lrud = await s.eval(`JSON.stringify(__view.lrudOnScreen(${JSON.stringify(label)}))`).then(JSON.parse);
        end[label] = lrud.find((t) => t.side === 'left').at;
      }
      const part = (a, b, k) => [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k];
      const ends = [part(end.B4, end.B5, 0.8), end.B5, end.B6, end.B7, part(end.B7, end.B8, 0.2)];
      await s.film(box(ends.slice(1, 4)), { pad: 66, ms: 700 });
      await s.hold(300);
      await s.drag(wallThrough(ends, [0, 4, -3, 0]), 2800);
      await s.hold(900);
      await s.key('Escape', 400);
    },
  },
  {
    id: 'symbols-place',
    page: 'symbols',
    title: 'Placing symbols: a stalactite is dragged down from where it hangs, a stalagmite up from its base',
    layout: { panels: ['profile', 'symbols'], side: ['left'], size: [340] },
    async setup(s) {
      await profileTab(s);
      await s.click('Sections'); // the sketches beside stations would crowd the close-up
      await s.wheel(await s.at('profile', 0.566, 0.609), -240, 7); // close on A8 to A11, ceiling and floor in view
    },
    async steps(s) {
      const p = (fx, fy) => s.at('profile', fx, fy);
      const PASSAGE = { at: [0.147, 0.314, 0.873, 0.764] };
      // one symbol at a time: find it, arm it, then place it in the Profile with a drag
      async function place(search, name, from, to) {
        await s.click('Search symbols', { hold: 150 });
        for (let i = 0; i < 8; i++) await s.key('Backspace', 20);
        await s.type(search, 80);
        await s.hold(300);
        await s.click(name, { hold: 300 });
        await s.film('panel:profile', { ...PASSAGE, ms: 700 });
        await s.drag([await p(...from), await p(...to)], 800);
        await s.hold(800);
      }
      await s.film('panel:symbols', { at: [0, 0, 1, 0.4] });
      await place('stalac', 'Stalactite', [0.4, 0.479], [0.4, 0.566]); // from the ceiling between A8 and A9, down
      await s.film('panel:symbols', { at: [0, 0, 1, 0.4], ms: 700 });
      await place('stalag', 'Stalagmite', [0.621, 0.632], [0.621, 0.57]); // from the floor near A10, up
      await s.key('Escape', 400);
    },
  },
  {
    id: 'notebook-add-shot',
    page: 'notebook',
    title: 'Entering a shot: the To station, Enter, then tape, compass and clino with Tab between them',
    // a short Notebook, so the new shot sits right under the column titles
    layout: { panels: ['notebook', 'map'], side: ['below'], size: [330] },
    async setup(s) {
      await s.eval("for (const el of document.querySelectorAll('.scroll')) el.scrollTop = 1e9"); // down to the last station
    },
    async steps(s) {
      // the cell being typed in, with its column title above it
      const titled = async (what) => {
        const head = await s.rect('css:thead'), f = await s.rect(what);
        return { x: f.x - 50, y: head.y, w: f.w + 100, h: f.y + f.h - head.y };
      };
      // open on the Station column and the From / To boxes, then follow the cursor along the new leg
      await s.film(['css:th.st', 'last:input[aria-label="Station name"]', 'Shot ends at'], { zoom: 2, pad: 24 });
      await s.hold(600);
      await s.click('Shot ends at', { hold: 250 });
      await s.key('Enter', 500);
      await s.film(['css:th.st', 'last:input[aria-label="Station name"]', 'focus:'], { zoom: 2, pad: 30, ms: 700 });
      // the sample trip takes backsights, so after the compass a second Tab steps over the backsight cell
      for (const [text, tabs] of [['12.5', 1], ['145', 2], ['-8', 0]]) {
        await s.type(text, 140);
        await s.hold(350);
        for (let i = 0; i < tabs; i++) await s.key('Tab', 120);
        if (tabs) await s.film(await titled('focus:'), { zoom: 2, pad: 20, ms: 750 });
      }
      await s.key('Enter', 400);
      await s.film(['css:th.st', 'last:input[aria-label="Station name"]', 'focus:'], { zoom: 2, pad: 30, ms: 800 });
      await s.hold(700);
    },
  },
  {
    id: 'section-sketch',
    page: 'section',
    title: 'Sketching a cross section: draw the real shape through the LRUD points, then hang a stalactite from the roof and stand a stalagmite on the floor',
    layout: { panels: ['section', 'symbols'], side: ['left'], size: [340] },
    async setup(s) {
      // A7: measured LRUD and no sketches yet. Most stations of the sample already have a sketched outline, and
      // drawing the walls again over one doubles them.
      const ok = await s.eval(`(async () => {
        const sel = document.querySelector('select[aria-label="Station"]');
        const o = [...sel.options].find((x) => x.textContent.trim() === 'A7');
        if (!o) return false;
        sel.value = o.value;
        sel.dispatchEvent(new Event('change', { bubbles: true }));
        await new Promise((d) => setTimeout(d, 300));
        return __sectionWalls().length >= 4;
      })()`);
      if (!ok) throw new Error('section-sketch: A7 is not a station with no sketches and its LRUD in the sample any more');
      await noCopyNudge(s); // the wall drawn in the clip is the cave's first edit
    },
    async steps(s) {
      await s.film('Draw', { zoom: 1.8 });
      await s.click('Draw', { hold: 250 });
      await s.click('Linework', { hold: 250 });
      await s.click('Draw Wall', { hold: 300 });
      // the measured points: left, right and up from the station; down is the station itself here (on the floor)
      const pts = await s.eval('JSON.stringify(__sectionWalls())').then(JSON.parse);
      const L = pts.reduce((a, q) => (q[0] < a[0] ? q : a)), R = pts.reduce((a, q) => (q[0] > a[0] ? q : a));
      const U = pts.reduce((a, q) => (q[1] < a[1] ? q : a)), D = pts.reduce((a, q) => (q[1] > a[1] ? q : a));
      const cx = U[0], floor = D[1], H = floor - U[1];
      // a cave's shape in fractions of the measured widths and height: it passes through L, U, R and D exactly
      const at = ([fx, fy]) => [cx + fx * (fx > 0 ? R[0] - cx : cx - L[0]), floor - fy * H];
      const shape = [[-1, 0], [-0.7, -0.04], [-0.35, 0.03], [0, 0], [0.35, -0.03], [0.7, 0.03], [1, 0], [1.05, 0.14], [0.97, 0.32],
        [0.84, 0.52], [0.62, 0.72], [0.32, 0.92], [0, 1], [-0.24, 0.96], [-0.5, 0.86], [-0.74, 0.66], [-0.92, 0.42], [-1.04, 0.2], [-1, 0]];
      await s.film(box(pts), { pad: 70, ms: 700 });
      await s.drag(shape.map(at), 3000);
      await s.hold(400);
      await s.key('Escape', 200);
      // then the symbols, each dragged from where it attaches: down from the roof, up from the floor
      await s.film('panel:symbols', { at: [0, 0, 1, 0.4], ms: 600 });
      await s.click('Search symbols', { hold: 100 });
      await s.type('stala', 70);
      await s.hold(250);
      const place = async (name, from, to, first) => {
        if (!first) await s.film('panel:symbols', { at: [0, 0, 1, 0.4], ms: 600 });
        await s.click(name, { hold: 250 });
        await s.film(box(pts), { pad: 70, ms: 600 });
        await s.drag([at(from), at(to)], 700);
        await s.hold(400);
      };
      await place('Stalactite', [0, 0.83], [0, 0.5], true);
      await place('Stalagmite', [-0.45, 0.01], [-0.45, 0.34]);
      await s.key('Escape', 200);
      await s.move(at([0.75, 0.5]), 400); // out of the way, so the stalagmite shows
      await s.hold(900);
    },
  },
  {
    id: 'profile-edit-line',
    page: 'profile',
    title: 'Editing a line: click it, drag a fit point, double-click the curve to add one, and lower Curve detail for fewer',
    layout: { panels: ['profile'] },
    async setup(s) {
      const p = (fx, fy) => s.at('profile', fx, fy);
      await profileTab(s);
      await s.click('Sections'); // the sketches beside stations would crowd the close-up
      // a wavy wall in the open space above the passage: many fit points, so a lower Curve detail visibly smooths it
      await pickTool(s, 'Draw Wall', 'Linework');
      const wave = [];
      for (let i = 0; i <= 24; i++) wave.push(await p(0.25 + i * 0.0125, 0.25 + 0.035 * Math.sin(i * 0.9)));
      await s.drag(wave, 1500);
      await s.key('Escape');
      // the wave is the cave's first edit: saving it puts the cave on the shelf, and the "kept only in this browser"
      // banner then appears over the workspace and pushes the Profile down, so the click on the wave would miss it
      await notNowBanner(s);
      // the grip menu opens when the pointer rests on a grip (lib/grip-menu.svelte.ts). A person's quick press never
      // waits that long, but frames are taken slower than real time, so here it opened on every grip and covered the
      // line. The clip is about dragging and adding points, so the menu is kept out of it.
      await s.eval("document.head.appendChild(Object.assign(document.createElement('style'), { textContent: '.grip-menu { display: none !important; }' })) && true");
    },
    async steps(s) {
      const p = (fx, fy) => s.at('profile', fx, fy);
      const handles = () => s.eval('JSON.stringify(window.__profileHandles())').then(JSON.parse);
      const LINE = { at: [0.2, 0.13, 0.6, 0.4] };
      await s.film('panel:profile', LINE);
      // select: the fit points show
      await s.click(await p(0.25, 0.25), { hold: 700 });
      // drag one of them
      let h = await handles();
      if (!h.length) throw new Error('the click selected no line: is something pushing the Profile about?');
      const k = Math.floor(h.length / 2);
      await s.drag([h[k], [h[k][0], h[k][1] - 22]], 900);
      await s.hold(500);
      // double-click the curve between two points to add one, then drag the new point
      h = await handles();
      const j = Math.min(h.length - 2, k + 1);
      const mid = [(h[j][0] + h[j + 1][0]) / 2, (h[j][1] + h[j + 1][1]) / 2];
      const before = h.length;
      await s.dblclick(mid, { hold: 600 });
      h = await handles();
      if (h.length === before) throw new Error('the double-click added no point: move `mid` onto the curve');
      const added = h.reduce((best, q) => (Math.hypot(q[0] - mid[0], q[1] - mid[1]) < Math.hypot(best[0] - mid[0], best[1] - mid[1]) ? q : best));
      await s.drag([added, [added[0], added[1] + 20]], 800);
      await s.hold(600);
      // fewer points: pull back so the ribbon's Curve detail and the line are both in view, then lower it
      const SLIDER = 'css:input[aria-label="Curve detail"]';
      const r = await s.rect(SLIDER);
      h = await handles();
      const xs = h.map((q) => q[0]).concat([r.x, r.x + r.w]), ys = h.map((q) => q[1]).concat([r.y, r.y + r.h]);
      const wide = { x: Math.min(...xs), y: Math.min(...ys), w: Math.max(...xs) - Math.min(...xs), h: Math.max(...ys) - Math.min(...ys) };
      await s.film(wide, { pad: 40, ms: 900 });
      const at = (v) => [r.x + 8 + ((r.w - 16) * (v - 1)) / 9, r.y + r.h / 2];
      await s.drag([at(5), at(1)], 1200);
      await s.hold(1800);
    },
  },
  // ---- Repairing a damaged cave. Both clips start from the sample "Damaged Cave Test", which puts a cave whose file is
  // damaged on purpose in the Caves window (lib/caves.ts `makeDamagedSample`).
  {
    id: 'repair-start',
    page: 'repairing-a-damaged-cave',
    title: 'A damaged cave in the Caves window, then one press of Repair and what it says',
    size: [720, 450],
    async setup(s) {
      // a lost stretch of the newest part of the file: everything in it is found again in the copy kept before
      await damagedCave(s, 11);
    },
    async steps(s) {
      // the damaged cave's entry and its card: the badge, the plan of where the damage is, the one button
      await s.film(['css:.caverow .damaged', 'css:.damagebox'], { pad: 28, zoom: 1.2, lead: 900 });
      await s.hold(1100);
      await s.click('css:.damagebox .repair', { hold: 200 });
      await s.until(REPAIRED, 60000);
      // the summary: what was wrong, what was put back, and that nothing was lost
      await s.film('css:.bench .sum', { pad: 22, zoom: 1.25, ms: 900 });
      await s.hold(3200);
    },
    tail: 1500,
  },
  {
    id: 'repair-decide',
    page: 'repairing-a-damaged-cave',
    title: 'Typing a lost value in again',
    size: [720, 450],
    async setup(s) {
      // one note garbled past what a copy or the hash search can give back: the one thing Repair leaves to the person
      await damagedCave(s, 'Bolt needs replacing');
      await s.click('css:.damagebox .repair', { hold: 200 });
      await s.until(`${REPAIRED} && !!document.querySelector('.bench .lost input')`, 60000);
    },
    async steps(s) {
      // what Repair says, and the one change it could not save, with what is left of it
      await s.film(['css:.bench .sum .head', 'css:.bench .lost li'], { pad: 20, zoom: 1.15, lead: 900 });
      await s.hold(1400);
      // the value is typed in again and saved: it goes into the cave as a new edit
      await s.film('css:.bench .lost li', { pad: 26, zoom: 1.5, ms: 800 });
      await s.click('css:.bench .lost input', { hold: 300 });
      await s.type('Bolt needs replacing', 60);
      await s.hold(400);
      await s.click('css:.bench .lost .type button', { hold: 300 });
      await s.until("!document.querySelector('.bench .lost')", 30000);
      await s.film('css:.bench .sum', { pad: 22, zoom: 1.25, ms: 800 });
      await s.hold(2400);
    },
    tail: 1500,
  },
  {
    id: 'bring-cave-in',
    skip: 'left out of the Handbook for now (Nathan, 2026-12-23): to be redone once the feature is in use and the steps show where people get confused',
    page: 'bring-cave-in',
    title: "Bringing a phone's own Pitfall Cave into yours: what comes in, tie A1 and A2, rename the other names with a prefix, Bring in",
    size: [720, 450],
    async setup(s) {
      const said = await s.eval(`(${MAKE})(${JSON.stringify(THEIRS)})`);
      // the reminder that a cave is kept only in this browser is not what the clip is about
      await s.eval("[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Not now')?.click()");
      await s.until("!!document.querySelector('.syncbar') && /Bring it into/.test(document.querySelector('.syncbar').textContent)", 30000);
    },
    async steps(s) {
      // the sync line: a same-name cave came in as its own, and the line offers to bring it in
      await s.film('css:.syncbar', { pad: 24, zoom: 1.3, lead: 900 });
      await s.hold(1200);
      await s.click('Bring it into', { hold: 300 });
      await s.until("!!document.querySelector('.win .cv')", 20000);
      // step 1: what comes in, side by side
      await s.film('css:.win', { pad: 6, zoom: 1, ms: 800 });
      await s.hold(2200);
      await s.click('Next: tie stations', { hold: 600 });
      // step 2: the suggested ties; the entrance first, then A2 closes a loop
      await s.hold(900);
      await s.click('css:.win .tie.sugg .mini', { hold: 1200 });
      await s.click('css:.win .tie.sugg .mini', { hold: 1800 });
      await s.click('Next: clashes', { hold: 600 });
      // step 3: the clashes, with the prefix offered; then Bring in
      await s.hold(2600);
      await s.click('Bring in', { hold: 300 });
      await s.until("/Brought/.test(document.querySelector('.syncbar')?.textContent ?? '')", 30000);
      await s.film('css:.syncbar', { pad: 24, zoom: 1.3, ms: 800 });
      await s.hold(3000);
    },
    tail: 1200,
  },
  // The clip for "Walls from station clips" (record against the dev server: window.__clipWallsDemo, which adds a
  // synthetic clip with depth at a station, exists in dev builds only, lib/clip-walls-dev.ts).
  {
    id: 'walls-from-clips',
    skip: 'left out of the Handbook for now (Nathan, 2026-12-23): a hard idea to show; to be redone when the feature is more fleshed out',
    page: 'walls-from-clips',
    title: 'Walls from clips at A4: right-click the clip\'s points, the guides in the Map, Profile and Cross Section, Make wall lines, Done',
    size: [720, 450],
    layout: { panels: ['map', 'profile', 'section'], side: ['right', 'below'], size: [460, 300] },
    async setup(s) {
      // the reminder that a cave is kept only in this browser is not what the clip is about
      await s.eval("[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Not now')?.click()");
      const id = await s.eval("window.__clipWallsDemo('A4')");
      if (!/^[0-9A-Z]{26}$/.test(id)) throw new Error('walls-from-clips: ' + id);
      const a4 = await s.eval("JSON.stringify(__view.centreOnLabel('A4'))").then(JSON.parse);
      await s.wheel(a4, -240, 30);
      // the Profile close on A4, where the passage drops
      await s.wheel(await s.at('profile', 0.24, 0.6), -240, 12);
    },
    async steps(s) {
      const a4 = await s.eval("JSON.stringify(__view.labelOnScreen('A4'))").then(JSON.parse);
      // the clip's points round A4 on the Map; right-click them
      await s.film({ x: a4[0] - 170, y: a4[1] - 110, w: 340, h: 220 }, { pad: 0, lead: 600 });
      await s.hold(700);
      await s.rightclick([a4[0] + 3, a4[1] + 3], { hold: 900 });
      await s.click('Walls from clips at A4', { hold: 500 });
      // the tab, and the guides in all three views
      await s.film({ x: 0, y: 0, w: 1280, h: 760 }, { pad: 0, ms: 900 });
      await s.hold(1500);
      await s.film(['Plan', 'Done'], { pad: 30, zoom: 1.3, ms: 800 });
      await s.hold(1200);
      await s.click('Make wall lines', { hold: 1600 });
      await s.film({ x: 0, y: 0, w: 1280, h: 760 }, { pad: 0, ms: 900 });
      await s.hold(1600);
      await s.click('Done', { hold: 1200 });
    },
    tail: 1000,
  },
];
