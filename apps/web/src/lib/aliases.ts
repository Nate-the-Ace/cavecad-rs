// Aliases and keyboard shortcuts: what a person types (L, WALL) or presses (Ctrl+Shift+W) to run one of
// CaveCAD's own functions, optionally with some of its options already set ("Line, with Type = Wall").
// Pure: no storage, no screen. The store is `aliases.svelte.ts`, the window `components/AliasEditor.svelte`.
//
// What is kept is only what the person changed from the shipped set, so a default added by a later release still
// arrives, and an entry for a function or option this version does not know is carried, never dropped.

/** A value an option can be preset to. */
export type OptionValue = number | boolean | string;

/** One option of a function that an alias may preset. */
export type FunctionOption =
  | { id: string; label: string; hint?: string; kind: 'choice'; choices: { value: string; label: string; group?: string }[] }
  | { id: string; label: string; hint?: string; kind: 'toggle' }
  | { id: string; label: string; hint?: string; kind: 'range'; min: number; max: number; step: number; show?: (v: number) => string }
  | { id: string; label: string; hint?: string; kind: 'text'; placeholder?: string };

/** One function of the app that a shortcut can run. Its id is permanent: it is what a saved alias names. */
export interface FunctionDef {
  id: string;
  label: string;
  group: string;
  hint?: string;
  options: FunctionOption[];
}

/** One shortcut: a function, the options it starts with, and what runs it (typed letters, a key combination, or both). */
export interface Shortcut {
  id: string;
  fn: string;
  /** Typed letters, upper case; '' for none. Run with Enter or Space. */
  alias: string;
  /** A key combination such as `Mod+Shift+W` (Mod is Cmd on a Mac, Ctrl elsewhere); '' for none. */
  keys: string;
  /** Options set before the function starts. One not named keeps its current value. */
  options: Record<string, OptionValue>;
}

/** What is kept for a person: their own shortcuts (one with a default's id replaces that default) and the defaults they removed. */
export interface Stored {
  v: 1;
  mine: Shortcut[];
  removed: string[];
}

/** Nothing changed from the shipped set. */
export const emptyStored = (): Stored => ({ v: 1, mine: [], removed: [] });

/** Where a shortcut on screen came from. */
export type Origin = 'default' | 'changed' | 'mine';

/** A shortcut as the editor shows it. */
export interface Shown extends Shortcut {
  origin: Origin;
}

const d = (id: string, fn: string, alias: string, keys = '', options: Record<string, OptionValue> = {}): Shortcut => ({ id: `d.${id}`, fn, alias, keys, options });

/** The line types that get an alias of their own name out of the box (`WALL` runs Line with Type = Wall). */
const TYPE_ALIASES: [string, string][] = [
  ['wall', 'WALL'],
  ['ledge', 'LEDGE'],
  ['pit', 'PIT'],
  ['sketch', 'SK'],
  ['flowstone', 'FLOW'],
  ['rimstone', 'RIM'],
  ['slope', 'SLOPE'],
  ['stone', 'STONE'],
  ['presumed', 'PRES'],
  ['dripline', 'DRIP'],
  ['contour', 'CONT'],
];

/** The shortcuts CaveCAD ships with. Ids are permanent (a person's change to one is kept under its id). */
export const DEFAULTS: Shortcut[] = [
  d('line', 'draw.line', 'L'),
  ...TYPE_ALIASES.map(([type, alias]) => d(`line.${type}`, 'draw.line', alias, '', { type })),
  d('text', 'draw.text', 'T'),
  d('callout', 'draw.callout', 'LE'),
  d('fill', 'draw.fill', 'H'),
  d('symbol', 'draw.symbol', 'I'),
  d('brush', 'draw.brush', 'BR'),
  d('eraser', 'edit.eraser', 'E'),
  d('trim', 'edit.trim', 'TR'),
  d('join', 'edit.join', 'J'),
  d('freeze', 'edit.freeze', 'FR'),
  d('thaw', 'view.thaw-all', 'THAW'),
  d('copy', 'edit.copy', 'CO', 'Mod+C'),
  d('paste', 'edit.paste', 'PA', 'Mod+V'),
  d('delete', 'edit.delete', 'DEL', 'Delete'),
  d('undo', 'edit.undo', 'U', 'Mod+Z'),
  d('redo', 'edit.redo', 'RE', 'Mod+Shift+Z'),
  d('selectall', 'edit.select-all', 'AA', 'Mod+A'),
  d('zoom', 'view.zoom-extents', 'Z'),
  d('snap', 'snap.toggle', 'OS', 'F3'),
  d('top', 'view.look', 'PLAN', '', { direction: 'top' }),
  d('caves', 'file.caves', 'CAVES'),
  d('save', 'file.save-copy', 'SAVE', 'Mod+S'),
  d('aliases', 'app.aliases', 'AL'),
];

/** An alias as it is kept: upper case letters and digits only. */
export function normalizeAlias(text: string): string {
  return normalizeTyped(text).slice(0, 12);
}

/** The longest thing that can be typed beside the cursor (the longest function name fits). */
export const MAX_TYPED = 40;

/** What was typed, as it is matched: upper case letters and digits only (a function's name is typed without its spaces). */
export function normalizeTyped(text: string): string {
  return text.toUpperCase().replace(/[^A-Z0-9]/g, '').slice(0, MAX_TYPED);
}

/**
 * Every function by its own full name, as shortcuts: typing a function's whole name runs it with its usual settings
 * (`LINE`, `SELECTALL`, `THAWALL`), with no alias needed. Their ids start `n.`; they are never kept or edited.
 */
export function nameShortcuts(catalog: FunctionDef[]): Shortcut[] {
  return catalog.map((f) => ({ id: `n.${f.id}`, fn: f.id, alias: normalizeTyped(f.label), keys: '', options: {} })).filter((s) => /^[A-Z]/.test(s.alias));
}

/** True for a function's own name (not a shortcut a person or CaveCAD made). */
export const isNameShortcut = (s: { id: string }): boolean => s.id.startsWith('n.');

/** Why typed letters cannot be an alias, or '' when they can. */
export function aliasProblem(alias: string): string {
  if (!alias) return '';
  if (!/^[A-Z]/.test(alias)) return 'An alias starts with a letter.';
  return '';
}

const MOD_ORDER = ['Mod', 'Ctrl', 'Alt', 'Shift'];
const NAMED: Record<string, string> = { Delete: 'Delete', Backspace: 'Backspace', Insert: 'Insert', Home: 'Home', End: 'End', PageUp: 'PageUp', PageDown: 'PageDown', ArrowUp: 'Up', ArrowDown: 'Down', ArrowLeft: 'Left', ArrowRight: 'Right', Minus: '-', Equal: '=', BracketLeft: '[', BracketRight: ']', Backslash: '\\', Semicolon: ';', Quote: "'", Comma: ',', Period: '.', Slash: '/', Backquote: '`' };

/** The key a physical key code names (`KeyW` is `W`), or '' for one that cannot be part of a shortcut (a modifier, Escape, Enter, Space, Tab). */
export function keyName(code: string): string {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  if (/^Numpad[0-9]$/.test(code)) return `Num${code.slice(6)}`;
  return NAMED[code] ?? '';
}

/** What a key press is, as far as a shortcut cares. */
export interface Press {
  code: string;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

/**
 * The combination a key press makes, as it is kept (`Mod+Shift+W`), or '' while only modifiers are down. `mac` says
 * which of Cmd and Ctrl is Mod, so one kept shortcut means Cmd on a Mac and Ctrl on Windows and Linux.
 */
export function comboOf(e: Press, mac: boolean): string {
  const key = keyName(e.code);
  if (!key) return '';
  const mods: string[] = [];
  if (mac ? e.metaKey : e.ctrlKey) mods.push('Mod');
  if (mac && e.ctrlKey) mods.push('Ctrl');
  if (e.altKey) mods.push('Alt');
  if (e.shiftKey) mods.push('Shift');
  return [...mods.sort((a, b) => MOD_ORDER.indexOf(a) - MOD_ORDER.indexOf(b)), key].join('+');
}

const isFunctionKey = (key: string) => /^F\d+$/.test(key);
const STANDS_ALONE = new Set(['Delete', 'Insert', 'Home', 'End', 'PageUp', 'PageDown']);

/** Why a combination cannot be a shortcut, or '' when it can. A bare letter is refused: letters are for typed aliases. */
export function comboProblem(combo: string): string {
  if (!combo) return '';
  const parts = combo.split('+');
  const key = parts[parts.length - 1];
  const mods = parts.slice(0, -1);
  if (isFunctionKey(key) || STANDS_ALONE.has(key)) return '';
  if (!mods.includes('Mod') && !mods.includes('Ctrl') && !mods.includes('Alt')) return 'Hold Ctrl, Cmd or Alt with it, or use a function key. Letters on their own are for typed aliases.';
  return '';
}

/** Combinations a web browser keeps for itself: they can only work in the desktop app. */
const BROWSER_KEEPS = new Set(['Mod+W', 'Mod+T', 'Mod+N', 'Mod+Q', 'Mod+R', 'Mod+L', 'Mod+Shift+W', 'Mod+Shift+T', 'Mod+Shift+N', 'Mod+Shift+R', 'Mod+Tab', 'F5', 'F11', 'F12', 'Mod+1', 'Mod+2', 'Mod+3', 'Mod+4', 'Mod+5', 'Mod+6', 'Mod+7', 'Mod+8', 'Mod+9']);

/** True for a combination a web browser acts on before a page can (close tab, new tab, reload, ...). */
export const browserKeeps = (combo: string): boolean => BROWSER_KEEPS.has(combo);

/** A combination as people read it on this kind of computer (`⌘⇧W` on a Mac, `Ctrl+Shift+W` elsewhere). */
export function comboLabel(combo: string, mac: boolean): string {
  if (!combo) return '';
  const parts = combo.split('+');
  if (!mac) return parts.map((p) => (p === 'Mod' ? 'Ctrl' : p)).join('+');
  const glyph: Record<string, string> = { Mod: '⌘', Ctrl: '⌃', Alt: '⌥', Shift: '⇧' };
  return parts.map((p) => glyph[p] ?? p).join('');
}

const clean = (s: Shortcut): Shortcut => ({ id: String(s.id), fn: String(s.fn), alias: normalizeAlias(String(s.alias ?? '')), keys: String(s.keys ?? ''), options: s.options && typeof s.options === 'object' ? { ...s.options } : {} });

/** Reads what was kept (from this browser or the account). Anything unreadable is nothing changed. */
export function parseStored(text: string | null): Stored {
  try {
    const v = text ? JSON.parse(text) : null;
    if (!v || typeof v !== 'object' || !Array.isArray(v.mine)) return emptyStored();
    return { v: 1, mine: v.mine.filter((s: Shortcut) => s && typeof s.id === 'string' && typeof s.fn === 'string').map(clean), removed: Array.isArray(v.removed) ? v.removed.filter((r: unknown) => typeof r === 'string') : [] };
  } catch {
    return emptyStored();
  }
}

const same = (a: Shortcut, b: Shortcut) => a.fn === b.fn && a.alias === b.alias && a.keys === b.keys && JSON.stringify(Object.entries(a.options).sort()) === JSON.stringify(Object.entries(b.options).sort());

/**
 * Every shortcut in force: the shipped set, less what the person removed, with their changes in place, then their
 * own. A person's alias or combination always wins: a default that would clash with one of theirs (a default added
 * by a later release, say) loses that trigger rather than taking it.
 */
export function effective(stored: Stored, defaults: Shortcut[] = DEFAULTS): Shown[] {
  const mine = new Map(stored.mine.map((s) => [s.id, s]));
  const removed = new Set(stored.removed);
  const defaultIds = new Set(defaults.map((s) => s.id));
  const takenAlias = new Set(stored.mine.map((s) => s.alias).filter(Boolean));
  const takenKeys = new Set(stored.mine.map((s) => s.keys).filter(Boolean));
  const out: Shown[] = [];
  for (const def of defaults) {
    if (removed.has(def.id)) continue;
    const changed = mine.get(def.id);
    if (changed) out.push({ ...changed, origin: same(changed, def) ? 'default' : 'changed' });
    else out.push({ ...def, alias: takenAlias.has(def.alias) ? '' : def.alias, keys: takenKeys.has(def.keys) ? '' : def.keys, options: { ...def.options }, origin: 'default' });
  }
  for (const s of stored.mine) if (!defaultIds.has(s.id)) out.push({ ...s, origin: 'mine' });
  return out;
}

/** The other shortcut that already has this alias or combination, if any. */
export function holder(list: Shortcut[], self: string, field: 'alias' | 'keys', value: string): Shortcut | undefined {
  return value ? list.find((s) => s.id !== self && s[field] === value) : undefined;
}

/** Keeps a new or changed shortcut. One equal to its default again stops being kept. */
export function put(stored: Stored, shortcut: Shortcut, defaults: Shortcut[] = DEFAULTS): Stored {
  const s = clean(shortcut);
  const def = defaults.find((x) => x.id === s.id);
  const rest = stored.mine.filter((m) => m.id !== s.id);
  return { v: 1, mine: def && same(def, s) ? rest : [...rest, s], removed: stored.removed.filter((r) => r !== s.id) };
}

/** Takes a shortcut away: one of the person's own is forgotten, a shipped one is marked removed. */
export function remove(stored: Stored, id: string, defaults: Shortcut[] = DEFAULTS): Stored {
  const isDefault = defaults.some((x) => x.id === id);
  return { v: 1, mine: stored.mine.filter((m) => m.id !== id), removed: isDefault ? [...new Set([...stored.removed, id])] : stored.removed };
}

/** Puts one shipped shortcut back as it came. */
export function restore(stored: Stored, id: string): Stored {
  return { v: 1, mine: stored.mine.filter((m) => m.id !== id), removed: stored.removed.filter((r) => r !== id) };
}

/** The shipped shortcuts the person removed, so the editor can offer them back. */
export function removedDefaults(stored: Stored, defaults: Shortcut[] = DEFAULTS): Shortcut[] {
  return defaults.filter((x) => stored.removed.includes(x.id));
}

/** The shortcut typed letters run (the whole alias, not a part of one), if any. */
export function matchAlias(list: Shortcut[], typed: string, names: Shortcut[] = []): Shortcut | undefined {
  const a = normalizeTyped(typed);
  return a ? (list.find((s) => s.alias === a) ?? names.find((s) => s.alias === a)) : undefined;
}

/**
 * What typed letters could run, best first: the alias that is exactly what was typed, then the aliases that start with
 * it, shortest first (then by letter). This is the list beside the cursor; Enter or Space runs the first.
 */
export function candidates(list: Shortcut[], typed: string, names: Shortcut[] = []): Shortcut[] {
  const a = normalizeTyped(typed);
  if (!a) return [];
  const aliases = list.filter((s) => s.alias.startsWith(a));
  // a function's full name runs it too; an alias spelled the same wins (it is the person's, or CaveCAD's, own choice),
  // and a name that would only repeat an alias already offered for that very function is left out
  const taken = new Set(aliases.map((s) => s.alias));
  const plain = new Set(aliases.filter((s) => !Object.keys(s.options).length).map((s) => s.fn));
  const named = names.filter((s) => s.alias.startsWith(a) && !taken.has(s.alias) && !(plain.has(s.fn) && s.alias !== a));
  const rank = (s: Shortcut) => (s.alias === a ? 0 : isNameShortcut(s) ? 2 : 1);
  return [...aliases, ...named].sort((x, y) => rank(x) - rank(y) || x.alias.length - y.alias.length || x.alias.localeCompare(y.alias));
}

/** How many typed commands are remembered for the Up arrow. */
export const HISTORY_MAX = 50;

/** The typed commands with one more run (oldest first). The same one twice running is kept once; the oldest go past `max`. */
export function remember(history: string[], entry: string, max = HISTORY_MAX): string[] {
  const e = normalizeTyped(entry);
  if (!e || history[history.length - 1] === e) return history;
  return [...history, e].slice(-max);
}

/** The command `back` steps before now (1 is the last one run), or '' past either end. */
export function recall(history: string[], back: number): string {
  return back >= 1 && back <= history.length ? history[history.length - back] : '';
}

/** Reads the kept history; anything unreadable is none. */
export function parseHistory(text: string | null): string[] {
  try {
    const v = text ? JSON.parse(text) : [];
    return Array.isArray(v) ? v.filter((x) => typeof x === 'string').map(normalizeTyped).filter(Boolean).slice(-HISTORY_MAX) : [];
  } catch {
    return [];
  }
}

/** The shortcut a key combination runs, if any. */
export function matchKeys(list: Shortcut[], combo: string): Shortcut | undefined {
  return combo ? list.find((s) => s.keys === combo) : undefined;
}

/** The label of an option's value as people read it (a choice's name, On or Off, a range's own wording). */
export function valueLabel(option: FunctionOption, value: OptionValue): string {
  if (option.kind === 'choice') return option.choices.find((c) => c.value === value)?.label ?? String(value);
  if (option.kind === 'toggle') return value ? 'On' : 'Off';
  if (option.kind === 'range') return typeof value === 'number' && option.show ? option.show(value) : String(value);
  return String(value);
}

/** What a shortcut does, in words: `Line · Type: Wall · Close curve: On`. An unknown function or option is named by its id. */
export function describe(shortcut: Shortcut, catalog: FunctionDef[]): string {
  const fn = catalog.find((f) => f.id === shortcut.fn);
  const parts = [fn?.label ?? shortcut.fn];
  for (const [id, value] of Object.entries(shortcut.options)) {
    const o = fn?.options.find((x) => x.id === id);
    parts.push(o ? `${o.label}: ${valueLabel(o, value)}` : `${id}: ${String(value)}`);
  }
  return parts.join(' · ');
}

/** The value an option starts at when a person adds it to a shortcut. */
export function firstValue(option: FunctionOption): OptionValue {
  if (option.kind === 'choice') return option.choices[0]?.value ?? '';
  if (option.kind === 'toggle') return true;
  if (option.kind === 'range') return Math.round(((option.min + option.max) / 2) / option.step) * option.step;
  return '';
}

/** An id for a shortcut a person adds (never clashes with a shipped one, which start `d.`). */
export function newId(existing: { id: string }[], seed: number): string {
  let n = seed;
  const ids = new Set(existing.map((s) => s.id));
  while (ids.has(`u.${n.toString(36)}`)) n++;
  return `u.${n.toString(36)}`;
}
