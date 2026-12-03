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

const map = (s, fx, fy) => s.at('map', fx, fy);
/** The close-up of the passage around B6, for the camera. */
const PASSAGE = { of: 'panel:map', at: [0.25, 0.3, 0.67, 0.7] };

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
    title: 'Drawing on the Map: pick a line type on the Draw tab, then draw with the mouse or a pen',
    async setup(s) {
      await mapCloseUp(s);
    },
    async steps(s) {
      await s.film('Draw', { zoom: 1.8 });
      await s.click('Draw', { hold: 250 });
      await s.click('Linework', { hold: 250 });
      await s.click('Draw Wall', { hold: 300 });
      await s.film(PASSAGE.of, { at: PASSAGE.at, ms: 700 });
      await s.drag([await map(s, 0.56, 0.3), await map(s, 0.5, 0.39), await map(s, 0.47, 0.47), await map(s, 0.455, 0.57), await map(s, 0.445, 0.68)], 1800);
      await s.hold(700);
      await s.key('Escape', 400);
    },
  },
  {
    id: 'symbols-place',
    page: 'symbols',
    title: 'Placing symbols: a stalactite is dragged down from where it hangs, a stalagmite up from its base',
    layout: { panels: ['profile', 'symbols'], side: ['left'], size: [340] },
    async setup(s) {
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
    title: 'Sketching a cross section: pick a line type, then draw the real shape over the shaded guide',
    layout: { panels: ['section'] },
    async steps(s) {
      await s.film('Draw', { zoom: 1.8 });
      await s.click('Draw', { hold: 250 });
      await s.click('Linework', { hold: 250 });
      await s.click('Draw Wall', { hold: 300 });
      await s.film('panel:section', { at: [0.25, 0.1, 0.75, 0.9], ms: 700 });
      const p = (fx, fy) => s.at('section', fx, fy);
      await s.drag([await p(0.47, 0.6), await p(0.42, 0.62), await p(0.4, 0.55), await p(0.44, 0.42), await p(0.5, 0.3),
        await p(0.56, 0.42), await p(0.61, 0.55), await p(0.58, 0.62), await p(0.53, 0.61), await p(0.47, 0.6)], 2600);
      await s.hold(900);
      await s.key('Escape', 400);
    },
  },
  {
    id: 'profile-edit-line',
    page: 'profile',
    title: 'Editing a line: click it, drag a fit point, double-click the curve to add one, and lower Curve detail for fewer',
    layout: { panels: ['profile'] },
    async setup(s) {
      const p = (fx, fy) => s.at('profile', fx, fy);
      await s.click('Sections'); // the sketches beside stations would crowd the close-up
      // a wavy wall in the open space above the passage: many fit points, so a lower Curve detail visibly smooths it
      await pickTool(s, 'Draw Wall', 'Linework');
      const wave = [];
      for (let i = 0; i <= 24; i++) wave.push(await p(0.25 + i * 0.0125, 0.25 + 0.035 * Math.sin(i * 0.9)));
      await s.drag(wave, 1500);
      await s.key('Escape');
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
];
