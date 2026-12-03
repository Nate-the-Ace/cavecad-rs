// Shared by the desktop SymbolsPanel and the phone symbol picker: filtering, grouping by category, and the
// tile picture. Pure helpers plus one Svelte action; no state of their own.
import { drawSymbol, type SymbolDef } from './symbols';
import { onTheme } from './theme';
import { favoriteItems } from './symbol-favorites';
import { anchorAndTip, growsOf } from './symbol-placement';

export interface SymbolGroup { name: string; items: SymbolDef[] }

/** Symbols whose name, UIS name or category contains the query (all of them for an empty query). */
export function filterSymbols(all: SymbolDef[], query: string): SymbolDef[] {
  const q = query.trim().toLowerCase();
  return q ? all.filter((s) => [s.name, s.uis, s.category].some((t) => t.toLowerCase().includes(q))) : all;
}

/** Files symbols under their category headings, in first-seen order. */
export function groupSymbols(shown: SymbolDef[]): SymbolGroup[] {
  const out: SymbolGroup[] = [];
  for (const s of shown) {
    let g = out.find((x) => x.name === s.category);
    if (!g) out.push((g = { name: s.category, items: [] }));
    g.items.push(s);
  }
  return out;
}

/** The tooltip / long name of a symbol, with its UIS name and set when they differ. */
export function symbolTitle(s: SymbolDef): string {
  return `${s.name}${s.uis !== s.name ? ` (UIS: ${s.uis})` : ''}${s.set !== 'nss' ? ` · ${s.set.toUpperCase()} set` : ''}`;
}

/** How far a symbol reaches from the middle of its tile, as a share of the tile's width (18 px in a 44 px tile). */
const REACH = 18 / 44;

/**
 * Svelte action: draws a symbol's picture into its tile canvas at whatever size CSS gives the canvas (the Symbols panel's
 * size slider, the phone's tiles and chips), sharp on any screen, following the theme.
 */
export function thumb(canvas: HTMLCanvasElement, def: SymbolDef) {
  let wait = 0;
  let drawn = '';
  const paint = (force = false) => {
    // A dock panel is mounted into a detached element and put on the page later (a background tab only when it is shown).
    // Off the page the canvas has no computed colour, and an empty strokeStyle leaves the canvas default black: unreadable
    // in dark mode. So wait until it is on the page and laid out, then read the theme's ink.
    cancelAnimationFrame(wait);
    const size = Math.round(canvas.getBoundingClientRect().width);
    if (!canvas.isConnected || size <= 0) {
      wait = requestAnimationFrame(() => paint(force));
      return;
    }
    const dpr = window.devicePixelRatio || 1;
    const key = `${def.key} ${size} ${dpr}`;
    if (!force && key === drawn) return; // a resize that did not change the size (the ResizeObserver's first call)
    drawn = key;
    canvas.width = size * dpr;
    canvas.height = size * dpr;
    const g = canvas.getContext('2d')!;
    g.scale(dpr, dpr);
    g.clearRect(0, 0, size, size);
    g.strokeStyle = getComputedStyle(canvas).color;
    g.lineWidth = Math.max(1.2, size / 32);
    g.lineCap = 'round';
    g.lineJoin = 'round';
    drawSymbol(g, def.key, [size / 2, size / 2], [size / 2, size / 2 - size * REACH]);
    // A symbol pressed by an end rather than its middle (a stalactite by its top): a dot where it attaches
    if (growsOf(def.key) !== 'center') {
      const [ax, ay] = anchorAndTip(def.key, def.prims).anchor;
      const k = size * REACH;
      g.fillStyle = getComputedStyle(canvas).getPropertyValue('--accent').trim() || '#2f81f7';
      g.beginPath();
      g.arc(size / 2 + ax * k, size / 2 - ay * k, Math.max(2, size / 14), 0, Math.PI * 2);
      g.fill();
    }
  };
  paint();
  const off = onTheme(() => paint(true));
  const ro = new ResizeObserver(() => paint());
  ro.observe(canvas);
  return {
    update(next: SymbolDef) {
      def = next;
      paint(true);
    },
    destroy: () => {
      cancelAnimationFrame(wait);
      ro.disconnect();
      off();
    },
  };
}

/**
 * The palette's sections: a "Favorites" section first (the favorites that match the search, in the order the
 * user favorited them; omitted when none do), then the usual categories. A favorite also stays in its category.
 */
export function paletteGroups(all: SymbolDef[], query: string, favoriteKeys: readonly string[]): SymbolGroup[] {
  const groups = groupSymbols(filterSymbols(all, query));
  const fav = filterSymbols(favoriteItems(all, favoriteKeys), query);
  return fav.length ? [{ name: 'Favorites', items: fav }, ...groups] : groups;
}

// Two symbol standards are carried: NSS (the US one) and UIS (the international one). The choice is a per-device setting.
export const STANDARD_KEY = 'cavecad.symbolStandard';
export type Standard = 'nss' | 'uis';

/** The stored standard (NSS when nothing is stored or storage is unavailable). */
export function readStandard(): Standard {
  try {
    return localStorage.getItem(STANDARD_KEY) === 'uis' ? 'uis' : 'nss';
  } catch {
    return 'nss';
  }
}

/** A symbol's name without its qualifier, so "Pit (depth mark)" and "Pit" are the same symbol. */
const base = (s: SymbolDef) => s.name.replace(/ \(.*\)$/, '').toLowerCase();

/**
 * What the palette shows: a search looks through both standards; otherwise only the chosen standard's version of a
 * shared symbol is shown (a symbol found only in the other standard still is).
 */
export function visibleSymbols(all: SymbolDef[], query: string, standard: Standard): SymbolDef[] {
  if (query.trim()) return filterSymbols(all, query);
  const preferred = new Set(all.filter((s) => s.set === standard).map(base));
  return all.filter((s) => s.set === standard || (s.set !== 'nss' && s.set !== 'uis') || !preferred.has(base(s)));
}
