// The in-cave fuzz test, started on a device by the link cavecad://selftest/in-cave?seed=1&steps=2000 (dev builds only,
// signed out only): a pretend surveyor works the iPad's real in-cave screen at random on a throwaway cave of its own.
// It fires the simulated X1 (with its quirks, dropped links and all), types good and bad readings, draws, places symbols,
// pinches, undoes, slides in and out of the cave and taps at random, and after every step it holds the rules a survey
// lives by: nothing written is lost, what is typed is what is kept, what is saved reads back the same, the Map sits
// exactly between the bars. The same seed does the same things again. What it finds goes to the diagnostic log.
import { tick } from 'svelte';
import { account } from './account.svelte';
import { cave, changed, option, setOption } from './cave.svelte';
import { openKept } from './caves';
import { pageErrors } from './diagnostics';
import { engine } from './engine';
import { startCave } from './files';
import { mapCommands } from './map-commands';
import { dlog } from './native-bluetooth';
import { padCave, switchCave } from './pad-cave.svelte';
import { wallsFor } from './pending-walls.svelte';
import { fault } from './readonly';
import { checkKept, flush, forgetCave, imageOf, shelf } from './shelf.svelte';
import * as live from './survey.svelte';
import { survey } from './survey.svelte';

/** What the test last knew to be safely saved, kept so a run that is killed can be checked by the next one. */
const KEPT_KEY = 'cavecad.selftest.inCave';
interface Kept { id: string; shots: number; features: number; step: number; seed: number; ops: string[] }

/** The stamp of every change in a list of ops (actor and clock: unique to each). */
const stampsOf = (ops: string): Set<string> => new Set((JSON.parse(ops) as { stamp?: { actor: number; counter: number } }[]).map((o) => `${o.stamp?.actor}.${o.stamp?.counter}`));

export interface FuzzReport {
  seed: number;
  steps: number;
  done: number;
  seconds: number;
  counts: Record<string, number>;
  shots: number;
  stations: number;
  features: number;
  saves: number;
  reopens: number;
  slides: number;
  /** The slowest step's own work, and the middle one of the first and last tenth, ms: does it slow down as the cave grows? */
  slowest: { ms: number; what: string };
  early: number;
  late: number;
  /** The middle time of each kind of step over the last half, ms. */
  byAction: Record<string, number>;
  worstSlide: string;
  problems: { step: number; rule: string; detail: string; before: string[] }[];
}

/** A small seeded random source (mulberry32). */
function seeded(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const middle = (n: number[]) => (n.length ? Math.round([...n].sort((a, b) => a - b)[n.length >> 1] * 10) / 10 : 0);
const $ = <T extends HTMLElement = HTMLElement>(q: string) => document.querySelector<T>(q);
const log = (line: string) => {
  console.log(line);
  dlog(line);
};

interface Shot { distance: number | null; az: number | null; inc: number | null }

/** Every shot written in the cave, by id. */
function shotsNow(): Map<string, Shot> {
  const all = new Map<string, Shot>();
  for (const t of engine.notebookTrips()) {
    for (const r of engine.notebookPage(t.id)?.rows ?? []) if (r.shot && (r.kind === 'shot' || r.kind === 'splay')) all.set(r.shot, { distance: r.distance, az: r.az_fs, inc: r.inc_fs });
  }
  return all;
}

/** How many things are drawn in the cave (what its layers of drawings hold). */
const drawnNow = () => engine.layersList().reduce((n, r) => n + (r.plane ? r.count : 0), 0);

/** Everything in the cave a person would miss, as text that must read the same after the cave is saved and opened again. */
const contents = () => JSON.stringify([engine.notebookTrips().map((t) => engine.notebookPage(t.id)), engine.shelfSummary(), drawnNow(), engine.scene(false).stations]);

export async function runInCave(params: URLSearchParams): Promise<FuzzReport | null> {
  if (account.member) {
    log('in-cave: signed in, so not run (the test cave would go to the server)');
    return null;
  }
  const seed = Number(params.get('seed') ?? 1) || 1;
  const steps = Math.min(200_000, Number(params.get('steps') ?? 1000) || 1000);
  const pace = Number(params.get('pace') ?? 0) || 0;
  const rnd = seeded(seed);
  let wide0 = innerWidth;
  let turnedAt = -Infinity;
  const textWas = option('inCaveText', true);
  const wallsWas = option('inCaveWalls', false);
  const int = (a: number, b: number) => a + Math.floor(rnd() * (b - a + 1));
  const pick = <T,>(list: readonly T[]): T => list[Math.floor(rnd() * list.length)];

  const problems: FuzzReport['problems'] = [];
  const recent: string[] = [];
  let step = 0;
  const problem = (rule: string, detail: string) => {
    if (problems.filter((p) => p.rule === rule).length >= 8) return;
    problems.push({ step, rule, detail: detail.slice(0, 600), before: recent.slice(-8) });
    log(`in-cave: PROBLEM step ${step} [${rule}] ${detail.slice(0, 600)} after ${recent.slice(-8).join(' ; ')}`);
  };

  // a run that was killed: the cave it was working on must open and hold at least what it had saved
  try {
    const left = JSON.parse(localStorage.getItem(KEPT_KEY) ?? 'null') as Kept | null;
    if (left && shelf.records.some((r) => r.id === left.id)) {
      const file = await imageOf(left.id, true);
      const there = file && 'image' in file ? stampsOf(engine.imageOps(file.image) ?? '[]') : new Set<string>();
      const gone = (left.ops ?? []).filter((o) => !there.has(o));
      const said = await openKept(left.id);
      const shots = said ? 0 : shotsNow().size;
      const features = said ? 0 : drawnNow();
      if (said || gone.length || !there.size) problem('killed run', `${said ?? ''} ${gone.length} of ${left.ops?.length} saved changes are gone; had ${left.shots} shots ${left.features} drawn, holds ${shots} and ${features}`);
      else log(`in-cave: killed run at step ${left.step} (seed ${left.seed}) came back whole: all ${left.ops?.length} saved changes there, ${there.size - (left.ops?.length ?? 0)} made since; ${shots} shots (saved ${left.shots}), ${features} drawn (saved ${left.features})`);
      await live.disconnect();
      await flush();
    }
  } catch (e) {
    problem('killed run', String(e));
  }

  shelf.open = false; // a window over the page keeps every field under it from being typed in
  await flush();
  const was = shelf.currentId;
  const old = JSON.parse(localStorage.getItem(KEPT_KEY) ?? 'null') as Kept | null;
  const started = await startCave(`Fuzz test ${seed}`, 'm', null, true);
  if (!started?.ok) {
    log(`in-cave: no test cave: ${started?.message}`);
    return null;
  }
  for (let i = 0; i < 100 && (!shelf.currentId || shelf.currentId === was); i++) await wait(50);
  const mine = shelf.currentId;
  if (!mine || mine === was) {
    log('in-cave: the test cave was not kept on the shelf');
    return null;
  }
  if (old && old.id !== mine) await forgetCave(old.id);

  // made-up fingers are unknown to the browser, which refuses to capture them; the view must not stop for that
  const capture = Element.prototype.setPointerCapture;
  Element.prototype.setPointerCapture = function (id: number) {
    try {
      capture.call(this, id);
    } catch {
      /* a made-up finger */
    }
  };

  const release = Element.prototype.releasePointerCapture;
  Element.prototype.releasePointerCapture = function (id: number) {
    try {
      release.call(this, id);
    } catch {
      /* a made-up finger */
    }
  };

  const t0 = performance.now();
  const errors0 = pageErrors().length;
  let errorsSeen = errors0;
  const counts: Record<string, number> = {};
  const times: number[] = [];
  const spent: Record<string, number[]> = {};
  let slowest = { ms: 0, what: '' };
  let saves = 0;
  let reopens = 0;
  let slides = 0;
  let worstMs = 0;
  let worstSlide = '';
  let known = shotsNow();
  let drawn = 0;
  /** This step may take shots away, or drawings (an undo, the eraser). */
  let mayLoseShots = false;
  let mayLoseDrawn = false;

  const tap = (el: Element | null | undefined) => {
    if (!el || (el as HTMLButtonElement).disabled) return false;
    (el as HTMLElement).click();
    return true;
  };
  const type = (q: string, text: string) => {
    const el = $<HTMLInputElement>(q);
    if (!el || el.disabled) return false;
    el.focus();
    const front = document.hasFocus(); // an app in the background gets no focus events of its own
    el.value = text;
    el.dispatchEvent(new InputEvent('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
    el.blur();
    if (!front) el.dispatchEvent(new FocusEvent('blur'));
    return true;
  };
  const room = () => $('.pad .slot')!.getBoundingClientRect();
  /** A place in the Map clear of the buttons over it. */
  const spot = () => {
    const r = room();
    return { x: r.left + 20 + rnd() * (r.width - 110), y: r.top + 60 + rnd() * (r.height - 90) };
  };
  let finger = 900;
  const point = (kind: string, id: number, p: { x: number; y: number }, pen: boolean, el?: Element | null) => {
    const at = el ?? document.elementFromPoint(p.x, p.y);
    const up = kind === 'pointerup' || kind === 'pointercancel';
    at?.dispatchEvent(new PointerEvent(kind, { bubbles: true, cancelable: true, composed: true, pointerId: id, pointerType: pen ? 'pen' : 'touch', isPrimary: true, clientX: p.x, clientY: p.y, button: kind === 'pointermove' ? -1 : 0, buttons: up ? 0 : 1, pressure: up ? 0 : 0.5, width: pen ? 1 : 24, height: pen ? 1 : 24 }));
    return at;
  };
  const press = async (a: { x: number; y: number }, b: { x: number; y: number }, pen: boolean, moves: number) => {
    const id = ++finger;
    const el = point('pointerdown', id, a, pen);
    for (let i = 1; i <= moves; i++) {
      point('pointermove', id, { x: a.x + ((b.x - a.x) * i) / moves + rnd() * 6 - 3, y: a.y + ((b.y - a.y) * i) / moves + rnd() * 6 - 3 }, pen, el);
      if (i % 4 === 0) await wait(0);
    }
    point(rnd() < 0.04 ? 'pointercancel' : 'pointerup', id, b, pen, el);
  };
  const history = (n: number) => tap(document.querySelectorAll('.pad .steps button')[n]);
  const tool = (n: number) => tap(document.querySelectorAll('.pad .tools button')[n]);

  const typeLeg = async (good: boolean) => {
    const d = good ? int(50, 3000) / 100 : pick(['-4', 'abc', '', '1e9', '99999999', '12.3.4', '  ', '-']);
    const az = good ? int(0, 3599) / 10 : pick(['361', '-1', 'north', '', '1e5', '360.01']);
    const inc = good ? int(-890, 890) / 10 : pick(['91', '-90.5', 'x', '', '1e3']);
    const splay = good && rnd() < 0.2;
    if (!type('#strip-tape', good ? `${d} m` : String(d))) return;
    await tick();
    const angle = document.querySelectorAll<HTMLInputElement>('.pad .nums label.big input');
    [az, inc].forEach((v, i) => {
      if (!angle[i]) return;
      angle[i].value = String(v);
      angle[i].dispatchEvent(new InputEvent('input', { bubbles: true }));
    });
    await tick();
    const before = shotsNow();
    const next = $<HTMLButtonElement>('.pad .next');
    const add = $<HTMLButtonElement>('.pad .row.add .go');
    if (good && !splay && next?.disabled === false) tap(next);
    else if (!tap(add)) return;
    await tick();
    const now = shotsNow();
    const fresh = [...now].filter(([id]) => !before.has(id));
    if (good) {
      if (fresh.length !== 1) {
        const why = $('.pad .row.add .warn')?.textContent || survey.message;
        if (fresh.length > 1 || !why) problem('typed leg', `wrote ${fresh.length} shots for one typed (${d} m ${az} ${inc}) ${survey.message}`);
        else counts.refused = (counts.refused ?? 0) + 1;
      } else {
        const s = fresh[0][1];
        if (Math.abs((s.distance ?? -1) - Number(d)) > 0.011 || Math.abs((s.az ?? -1) - Number(az)) > 0.051 || Math.abs((s.inc ?? -999) - Number(inc)) > 0.051) problem('typed leg', `typed ${d} ${az} ${inc}, kept ${s.distance} ${s.az} ${s.inc}`);
      }
    }
    if ($('.pad .row.add')) tap(document.querySelectorAll('.pad .row.add button')[1]);
  };

  const actions: [string, number, () => unknown][] = [
    ['x1 station', 22, () => survey.status === 'connected' && live.takeShot()],
    ['x1 single', 12, () => survey.status === 'connected' && (live.pressShot('single'), live.pressShot('single'))],
    ['x1 connect', 5, () => {
      const device = pick(live.simDevices());
      if (!device) return;
      survey.sim.device = device.kind;
      survey.sim.quirk = pick(device.quirks).id;
      survey.randomPassage = rnd() < 0.7;
      return live.connect('simulator');
    }],
    ['x1 link drops', 3, () => live.disconnect()],
    ['sweep', 3, async () => {
      if (survey.status !== 'connected') return;
      live.startSweep(pick(['lrud', 'room'] as never[]));
      for (let i = int(1, 8); i > 0; i--) live.takeShot();
      if (rnd() < 0.8) live.finishSweep();
    }],
    ['next', 8, () => tap($('.pad .next'))],
    ['previous', 4, () => tap([...document.querySelectorAll('.pad .strip .act')].find((b) => b.textContent?.includes('Previous')))],
    ['typed leg', 14, () => typeLeg(true)],
    ['typed nonsense', 5, () => typeLeg(false)],
    ['half typed', 3, () => type('#strip-tape', String(int(1, 40)))],
    ['wall', 9, async () => {
      const side = pick(['left', 'right', 'up', 'down'] as const);
      const at = $<HTMLInputElement>('.pad .names .at')?.value ?? ''; // the old shot's station while looking back
      const v = int(0, 900) / 100;
      if (!at.trim() || !type(`#strip-${side}`, `${v} m`)) return;
      await tick();
      if ($<HTMLInputElement>('.pad .names .at')?.value !== at) return;
      const got = wallsFor(at).walls[side];
      if (got === null || Math.abs(got - v) > 0.006) problem('wall', `${side} at ${at}: typed ${v} m, kept ${got}; the field reads ${$<HTMLInputElement>(`#strip-${side}`)?.value}, station walls ${JSON.stringify(wallsFor(at))}, now at ${survey.state.from}`);
    }],
    ['names', 3, () => {
      const labels = engine.scene(false).stations;
      const from = rnd() < 0.8 && labels.length ? pick(labels).label : pick(['', ' ', 'Å7', 'A1', '-', 'x'.repeat(40), '"<b>', 'B 1']);
      live.setNames(from, pick(['', `N${int(1, 999)}`, from, '-', survey.state.to]));
    }],
    ['take back', 3, () => {
      mayLoseShots = true;
      live.undoLast();
    }],
    ['draw', 14, async () => {
      if (rnd() < 0.7) tool(pick([1, 2, 4]));
      else if (tool(3)) {
        await tick();
        const all = document.querySelectorAll('.pad .menu.lines button');
        if (all.length) tap(pick([...all]));
      }
      await tick();
      for (let i = int(1, 3); i > 0; i--) await press(spot(), spot(), rnd() < 0.6, int(2, 24));
    }],
    ['symbol', 9, async () => {
      if (rnd() < 0.2) tool(5);
      else if (tool(6)) {
        await tick();
        const cats = [...document.querySelectorAll('.pad .shelf .cat')];
        if (cats.length) tap(pick(cats));
        await tick();
        const tiles = [...document.querySelectorAll('.pad .shelf .tile')];
        if (tiles.length) tap(pick(tiles));
      }
      await tick();
      const a = spot();
      await press(a, rnd() < 0.5 ? a : spot(), rnd() < 0.5, rnd() < 0.5 ? 0 : 6);
    }],
    ['erase', 4, async () => {
      mayLoseDrawn = true;
      tool(7);
      await tick();
      await press(spot(), spot(), rnd() < 0.5, 12);
    }],
    ['undo', 8, () => {
      mayLoseDrawn = true;
      for (let i = int(1, 5); i > 0; i--) history(0);
    }],
    ['redo', 6, () => {
      mayLoseDrawn = true; // putting an erase back takes the drawing away again
      for (let i = int(1, 5); i > 0; i--) history(1);
    }],
    ['latest', 4, () => tap((rnd() < 0.5 && $('.pad .ahead .next:last-child')) || $('.pad .back-to'))],
    ['done', 4, () => tap($('.pad .tools .go'))],
    ['pinch', 8, async () => {
      const c = spot();
      const a = ++finger;
      const b = ++finger;
      const wide = 40 + rnd() * 120;
      const k = 0.4 + rnd() * 1.8;
      const turn = rnd() - 0.5;
      const at = (r: number, w: number, s: number) => ({ x: c.x + Math.cos(r) * w * s, y: c.y + Math.sin(r) * w * s });
      const el = point('pointerdown', a, at(0, wide, 1), false);
      point('pointerdown', b, at(0, wide, -1), false, el);
      for (let i = 1; i <= 8; i++) {
        const w = wide * (1 + ((k - 1) * i) / 8);
        point('pointermove', a, at((turn * i) / 8, w, 1), false, el);
        point('pointermove', b, at((turn * i) / 8, w, -1), false, el);
      }
      point('pointerup', a, at(turn, wide * k, 1), false, el);
      if (rnd() < 0.95) point('pointerup', b, at(turn, wide * k, -1), false, el);
      else point('pointercancel', b, at(turn, wide * k, -1), false, el);
    }],
    ['fit', 4, () => mapCommands.fit?.()],
    ['slide', 4, async () => {
      if (rnd() < 0.5) padCave.way = padCave.way === 'once' ? 'each' : 'once';
      const tapAgain = rnd() < 0.3; // an impatient second tap while it slides
      const out = switchCave(false);
      if (tapAgain) void switchCave(true);
      await out;
      if (padCave.on) problem('slide', 'still in the cave after leaving');
      await switchCave(true);
      slides += 2;
      const ms = Number(/worst (\d+)/.exec(padCave.measured)?.[1] ?? 0);
      if (ms > worstMs) {
        worstMs = ms;
        worstSlide = `${padCave.way} ${padCave.measured}`;
      }
      if (!padCave.on || !padCave.open) problem('slide', 'not in the cave after going in');
    }],
    ['tap anywhere', 14, async () => {
      for (let i = int(1, 4); i > 0; i--) {
        const p = { x: rnd() * innerWidth, y: rnd() * innerHeight };
        const el = document.elementFromPoint(p.x, p.y);
        // left alone: what opens the camera, the microphone, Bluetooth or the account, and the way out of the cave
        if (!el || el.closest('.switch, .user, .link, .cam, .note, .strip .act, [role="dialog"]:not(.shelf)')) continue;
        if (el.closest('.tools, .steps')) mayLoseDrawn = true;
        const id = ++finger;
        point('pointerdown', id, p, false, el);
        point('pointerup', id, p, false, el);
        el.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, clientX: p.x, clientY: p.y }));
        await tick();
        if (cave.tool === 'eraser') mayLoseDrawn = true;
      }
    }],
    ['north up', 3, async () => {
      if (!tap($('.pad .compass'))) return;
      await wait(450);
      // north up, or a quarter turn on when it was square already: square either way
      if (Math.abs(Math.sin(2 * padCave.north)) > 0.02) problem('north up', `left at ${padCave.north} rad`);
    }],
    ['view', 5, async () => {
      const tabs = [...document.querySelectorAll('.pad .views button')];
      const tab = tabs[int(0, tabs.length - 1)];
      if (!tap(tab)) return;
      await tick();
      const pane = $('.pad .pane.on');
      if ((padCave.view === 'map') !== !pane) problem('view', `${padCave.view} chosen, ${pane ? 'a pane' : 'the Map'} shown`);
      // back to the Map most times: the other steps draw and pinch there
      if (rnd() < 0.7) tap(tabs[0]);
    }],
    ['button text', 2, async () => {
      if (rnd() < 0.5) setOption('inCaveText', !option('inCaveText', true));
      else setOption('inCaveWalls', !option('inCaveWalls', false));
      // the Map takes its new room when the page is next laid out, however long that frame takes
      for (let i = 0; i < 2; i++) await new Promise((r) => requestAnimationFrame(r));
    }],
    ['pause', 3, () => wait(int(100, 2600))],
  ];
  const total = actions.reduce((n, a) => n + a[1], 0);

  let openDialog: Element | null = null;
  /** The rules that hold after every step. */
  const check = (what: string) => {
    const seen = pageErrors();
    for (const e of seen.slice(errorsSeen)) problem('page error', e);
    errorsSeen = seen.length;
    if (fault.message) return problem('engine stopped', fault.message), false;
    const now = shotsNow();
    if (!mayLoseShots) {
      const gone = [...known.keys()].filter((id) => !now.has(id));
      if (gone.length) problem('shot lost', `${gone.length} of ${known.size} gone after "${what}"`);
    }
    for (const [id, s] of now) {
      if (known.has(id)) continue;
      const fine = (s.distance === null || (Number.isFinite(s.distance) && s.distance >= 0 && s.distance < 1e6)) && (s.az === null || (s.az >= 0 && s.az <= 360)) && (s.inc === null || Math.abs(s.inc) <= 90);
      if (!fine) problem('impossible shot', JSON.stringify(s));
    }
    known = now;
    const features = drawnNow();
    if (!mayLoseDrawn && features < drawn) problem('drawing lost', `${drawn} to ${features} after "${what}"`);
    drawn = features;
    if (innerWidth !== wide0) {
      wide0 = innerWidth;
      turnedAt = performance.now();
    }
    // a turned iPad has a second to settle; after that everything must be in place
    if (padCave.on && !padCave.moving && performance.now() - turnedAt > 1000) {
      const a = $('.mapdock')?.getBoundingClientRect();
      const b = room();
      if (!a || Math.abs(a.left - b.left) + Math.abs(a.top - b.top) + Math.abs(a.width - b.width) + Math.abs(a.height - b.height) > 2) problem('map out of place', `${JSON.stringify(a)} in ${JSON.stringify(b)}`);
      const wide = $('.pad .strip')?.scrollWidth ?? 0;
      if (wide > innerWidth + 1) problem('strip too wide', `${wide} in ${innerWidth}`);
    }
    if (!padCave.on && !padCave.moving) problem('left the cave', `after "${what}"`);
    const dialog = document.querySelector('[role="dialog"]:not(.shelf), dialog[open]');
    if (dialog && dialog !== openDialog) {
      problem('window opened', `after "${what}": ${(dialog.textContent ?? '').trim().slice(0, 120)}`);
      document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    }
    openDialog = dialog;
    return true;
  };

  /** Saves, reads the save back from the shelf and compares; now and then opens it again as a person would. */
  const saveAndRead = async (reopen: boolean) => {
    live.settleNow();
    await flush();
    if (shelf.problem) problem('save', shelf.problem);
    const kept = await imageOf(mine, true);
    if (!kept || 'error' in kept) return problem('save', `cannot be read back: ${kept ? kept.error : 'nothing kept'}`);
    if (kept.earlier) problem('save', 'the newest copy is damaged');
    // every change the cave holds is in the save (the save also keeps the history the open cave has let go of)
    const there = stampsOf(engine.imageOps(kept.image) ?? '[]');
    const unsaved = [...stampsOf(engine.syncSnapshot())].filter((o) => !there.has(o));
    if (unsaved.length) problem('save', `${unsaved.length} changes are not in the save: ${unsaved.slice(0, 3)}`);
    const damage = await checkKept(mine);
    if (damage) problem('save', `file check: ${damage.found}`);
    localStorage.setItem(KEPT_KEY, JSON.stringify({ id: mine, shots: shotsNow().size, features: drawnNow(), step, seed, ops: [...there] } satisfies Kept));
    saves += 1;
    if (!reopen) return;
    const before = contents();
    const said = await openKept(mine);
    if (said) return problem('reopen', said);
    await tick();
    const after = contents();
    if (after !== before) {
      const at = [...before].findIndex((c, i) => c !== after[i]);
      problem('reopen', `not the same: ...${before.slice(Math.max(0, at - 80), at + 80)}... became ...${after.slice(Math.max(0, at - 80), at + 80)}...`);
    }
    reopens += 1;
  };

  log(`in-cave: start seed ${seed}, ${steps} steps, ${innerWidth}x${innerHeight}, cave ${mine}`);
  try {
    await switchCave(true);
    await wait(300);
    for (step = 1; step <= steps; step++) {
      let n = rnd() * total;
      const [what, , run] = actions.find((a) => (n -= a[1]) < 0) ?? actions[0];
      counts[what] = (counts[what] ?? 0) + 1;
      recent.push(what);
      if (recent.length > 20) recent.shift();
      mayLoseShots = mayLoseDrawn = cave.tool === 'eraser';
      const s0 = performance.now();
      try {
        await run();
      } catch (e) {
        problem('action failed', `${what}: ${e instanceof Error ? `${e.message} ${e.stack?.split('\n')[1] ?? ''}` : e}`);
      }
      await tick();
      const ms = performance.now() - s0;
      if (what !== 'pause' && what !== 'slide') {
        times.push(ms);
        if (step > steps / 2) (spent[what] ??= []).push(ms);
        if (ms > slowest.ms) slowest = { ms: Math.round(ms), what: `${what} at step ${step}` };
      }
      if (!check(what)) break;
      if (step % 100 === 0) {
        await saveAndRead(step % 500 === 0);
        log(`in-cave: step ${step}/${steps}, ${known.size} shots, ${drawn} drawn, ${problems.length} problems, ${Math.round((performance.now() - t0) / 1000)} s`);
      }
      if (step % 5 === 0 || pace) await wait(pace); // the page's own timers and drawing get their turn
    }
    step = Math.min(step, steps);
    await saveAndRead(true);
  } catch (e) {
    problem('test stopped', e instanceof Error ? `${e.message} ${e.stack ?? ''}` : String(e));
  }
  live.disconnect();
  Element.prototype.setPointerCapture = capture;
  Element.prototype.releasePointerCapture = release;
  const tenth = Math.max(1, Math.floor(times.length / 10));
  const summary = engine.shelfSummary();
  const report: FuzzReport = {
    seed, steps, done: step, seconds: Math.round((performance.now() - t0) / 1000), counts, shots: known.size, stations: summary?.stations ?? 0, features: drawn,
    saves, reopens, slides, slowest, early: middle(times.slice(0, tenth)), late: middle(times.slice(-tenth)), worstSlide, problems,
    byAction: Object.fromEntries(Object.entries(spent).map(([k, v]) => [k, middle(v)])),
  };
  if (!fault.message) {
    await switchCave(false);
    if (was && shelf.records.some((r) => r.id === was)) {
      const said = await openKept(was); // back to the cave the person had open
      if (said) problem('put back', said);
      else if (!problems.length) {
        await forgetCave(mine); // a clean run leaves nothing behind; one with problems keeps its cave to look at
        localStorage.removeItem(KEPT_KEY);
      }
    }
    changed();
  }
  setOption('inCaveText', textWas);
  setOption('inCaveWalls', wallsWas);
  log(`in-cave: DONE ${JSON.stringify(report)}`);
  return report;
}
