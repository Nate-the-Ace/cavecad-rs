// The user's favorite symbols as a small reactive store. This is a per-device preference kept in localStorage
// (it travels with the WebView's web storage in the native apps). It is deliberately NOT stored in the cave
// file: favorites are the user's preference, not survey data.
import { COLLAPSED_KEY, FAVORITES_KEY, VIEW_KEY, isCollapsed, parseCollapsed, parseFavorites, parseView, serializeFavorites, toggleCollapsed, toggleKey, type SymbolView } from './symbol-favorites';

function load(): string[] {
  try { return parseFavorites(localStorage.getItem(FAVORITES_KEY)); } catch { return []; }
}

export const symbolFavorites = $state<{ keys: string[] }>({ keys: load() });

export const isFavorite = (key: string): boolean => symbolFavorites.keys.includes(key);

export function toggleFavorite(key: string): void {
  symbolFavorites.keys = toggleKey(symbolFavorites.keys, key);
  try { localStorage.setItem(FAVORITES_KEY, serializeFavorites(symbolFavorites.keys)); } catch { /* storage unavailable: keep it for this session */ }
}

/** Forgets every favorite symbol (Settings > Sketch). */
export function clearFavorites(): void {
  symbolFavorites.keys = [];
  try { localStorage.setItem(FAVORITES_KEY, serializeFavorites([])); } catch { /* storage unavailable */ }
}

// Collapsed palette sections (same storage idea; `null` = untouched, so the phone can default to collapsed).
function loadCollapsed(): string[] | null {
  try { return parseCollapsed(localStorage.getItem(COLLAPSED_KEY)); } catch { return null; }
}
export const symbolSections = $state<{ collapsed: string[] | null }>({ collapsed: loadCollapsed() });

/** Puts the kept folded sections on screen (the account sent newer ones). */
export function reloadCollapsed(): void {
  symbolSections.collapsed = loadCollapsed();
}

function saveCollapsed(): void {
  try { localStorage.setItem(COLLAPSED_KEY, JSON.stringify(symbolSections.collapsed)); } catch { /* storage unavailable */ }
}
export function sectionCollapsed(name: string, phone: boolean, searching: boolean): boolean {
  return isCollapsed(symbolSections.collapsed, name, phone, searching);
}
export function toggleSection(name: string, allNames: string[], phone: boolean): void {
  symbolSections.collapsed = toggleCollapsed(symbolSections.collapsed, name, allNames, phone);
  saveCollapsed();
}
/** Collapse every section (true) or expand every one (false). */
export function setAllSections(allNames: string[], collapse: boolean): void {
  symbolSections.collapsed = collapse ? [...allNames] : [];
  saveCollapsed();
}

// The Symbols panel's grid or list and picture size (kept with the account: account-sync.svelte.ts sends and applies it).
function loadView(): SymbolView {
  try { return parseView(localStorage.getItem(VIEW_KEY)); } catch { return parseView(null); }
}
export const symbolView = $state<SymbolView>(loadView());

/** Changes the Symbols panel's layout or picture size and keeps it. */
export function setSymbolView(change: Partial<SymbolView>): void {
  const v = parseView(JSON.stringify({ ...symbolView, ...change }));
  symbolView.layout = v.layout;
  symbolView.size = v.size;
  try { localStorage.setItem(VIEW_KEY, JSON.stringify(v)); } catch { /* storage unavailable: keep it for this session */ }
}

/** Puts the stored view on screen (the account sent a newer one). */
export function applyStoredView(): void {
  const v = loadView();
  symbolView.layout = v.layout;
  symbolView.size = v.size;
}
