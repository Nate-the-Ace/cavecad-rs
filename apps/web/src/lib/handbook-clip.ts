// Capture mode for the Handbook's short clips (tools/handbook-clips.mjs): /?handbook-clip opens the Pitfall sample with
// nothing in the way (no policy gate, tour or What's new), then hands the recorder `window.__hbClip` to lay out panels,
// find things by what they say and measure them. The recorder drives the page with real input from outside, so the
// app runs exactly as it does for a person. Development and capture builds only (lib/capture-build.ts).
import { account } from './account.svelte';
import { CAPTURE } from './capture-build';
import { openSample } from './caves';
import { consent } from './consent.svelte';
import { shelf } from './shelf.svelte';
import { tour } from './tour.svelte';
import { arrangePanels, type Arrange } from './workspace.svelte';

/** Is the page open in clip capture mode? Never in a production build. */
export function clipMode(): boolean {
  if (!CAPTURE) return false;
  return new URLSearchParams(location.search).has('handbook-clip');
}

/** Clears what would cover the app in a fresh browser. Shared with the screenshot mode. */
export function clearForCapture() {
  consent.needed = false; // the recorder's browser is a fresh profile; nothing is stored
  tour.seen = true;
  tour.active = false;
  window.confirm = () => true;
  const keep = () => {
    account.phase = 'ready';
    if (!shelfShown) shelf.open = false;
  };
  keep();
  setInterval(keep, 200);
}

/** A clip about the Caves window itself lets it show (`__hbClip.showShelf()`); otherwise it is kept out of the way. */
let shelfShown = false;

type Box = { x: number; y: number; w: number; h: number };

const PRESSABLE = 'button, a, [role=button], [role=tab], [role=menuitem], [role=radio], [role=checkbox], input, select, textarea, summary, label, option';

/** Everything an element is called: its visible text, aria-label, tooltip and placeholder. */
function labelsOf(el: Element): string[] {
  const h = el as HTMLElement;
  return [h.innerText, h.getAttribute('aria-label'), h.getAttribute('title'), (h as HTMLInputElement).placeholder]
    .map((t) => (t ?? '').trim().replace(/\s+/g, ' ').toLowerCase())
    .filter(Boolean);
}

function shown(el: Element): boolean {
  const r = el.getBoundingClientRect();
  if (r.width === 0 || r.height === 0) return false;
  const s = getComputedStyle(el);
  return s.visibility !== 'hidden' && s.display !== 'none';
}

const box = (el: Element): Box => {
  const r = el.getBoundingClientRect();
  return { x: r.x, y: r.y, w: r.width, h: r.height };
};

/** The element a step names: a CSS selector (`css:...` the first match, `last:...` the last), a panel (`panel:map`), `focus:` (what has the keyboard), or the label it shows (exact first). */
function locate(what: string, within?: string): Element | null {
  if (what === 'focus:') return document.activeElement && document.activeElement !== document.body ? document.activeElement : null;
  if (what.startsWith('css:')) return [...document.querySelectorAll(what.slice(4))].find(shown) ?? null;
  if (what.startsWith('last:')) return [...document.querySelectorAll(what.slice(5))].filter(shown).pop() ?? null;
  if (what.startsWith('panel:')) return panelBody(what.slice(6));
  const scope = within ? locate(within) : document;
  if (!scope) return null;
  const want = what.toLowerCase();
  const all = [...scope.querySelectorAll(PRESSABLE)].filter(shown);
  const exact = all.find((el) => labelsOf(el).includes(want));
  if (exact) return exact;
  const len = (el: Element) => Math.min(...labelsOf(el).filter((l) => l.includes(want)).map((l) => l.length));
  return all.filter((el) => labelsOf(el).some((l) => l.includes(want))).sort((a, b) => len(a) - len(b))[0] ?? null;
}

/** A panel's content area (below its tab strip). */
function panelBody(id: string): Element | null {
  const dock = (window as unknown as { __dock?: { getPanel(id: string): { view?: { content?: { element?: Element } }; group?: { element?: Element } } | undefined } }).__dock;
  const p = dock?.getPanel(id);
  return p?.view?.content?.element ?? p?.group?.element?.querySelector('.dv-content-container') ?? null;
}

const frames = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));

/** What the recorder calls through Runtime.evaluate. */
const api = {
  ready: false,
  arrange: async (spec: Arrange) => {
    arrangePanels(spec);
    await new Promise((r) => setTimeout(r, 600));
  },
  /** Where an element is, in CSS pixels, or null. */
  rect: (what: string, within?: string): Box | null => {
    const el = locate(what, within);
    return el ? box(el) : null;
  },
  /** Scrolls an element into view first, then says where it is. */
  reveal: async (what: string, within?: string): Promise<Box | null> => {
    const el = locate(what, within);
    if (!el) return null;
    el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    await frames();
    return box(el);
  },
  frames,
  /** Opens the Caves window and lets it stay open (for a clip that is about it). */
  showShelf: async () => {
    shelfShown = true;
    shelf.open = true;
    await frames();
  },
  /** Runs a little setup code in the page (the recorder passes it as a string). */
  eval: (code: string) => (0, eval)(code),
};

/** Call once the engine and the workspace are ready. */
export async function runClip(): Promise<void> {
  if (!CAPTURE) return;
  clearForCapture();
  await openSample('pitfall');
  shelf.open = false;
  (window as unknown as { __hbClip: typeof api }).__hbClip = api;
  await new Promise((r) => setTimeout(r, 1500));
  api.ready = true;
  document.body.dataset.clipReady = '1';
}
