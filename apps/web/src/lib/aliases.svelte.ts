// The person's aliases and shortcuts, kept in this browser (and with their account: `account-sync.svelte.ts` sends
// this key), and whether the Aliases window is open. The rules are in `aliases.ts`.
import { emptyStored, parseStored, put, remove, restore, type Shortcut, type Stored } from './aliases.ts';

/** Where the person's changes to the shipped shortcuts are kept in this browser. */
export const ALIASES_KEY = 'cavecad.aliases';
/**
 * Set once this browser has ever held a change to the shipped shortcuts. It tells "back to the shipped set on purpose"
 * (Reset all: goes to the account, and from there to the other devices) from "never had any" (a device that must not
 * clear the shortcuts made on another one). See `aliasesForAccount`.
 */
export const ALIASES_HAD_KEY = 'cavecad.aliases.had';

function read(): Stored {
  try {
    return parseStored(localStorage.getItem(ALIASES_KEY));
  } catch {
    return emptyStored();
  }
}

/** The Aliases window and what it edits. */
export const aliases = $state<{ open: boolean; stored: Stored }>({ open: false, stored: read() });

function keep(next: Stored) {
  aliases.stored = next;
  try {
    if (next.mine.length || next.removed.length) {
      localStorage.setItem(ALIASES_KEY, JSON.stringify(next));
      localStorage.setItem(ALIASES_HAD_KEY, '1');
    } else localStorage.removeItem(ALIASES_KEY); // nothing changed from the shipped set
  } catch {
    // private window: lasts until the page closes
  }
}

/** Keeps a new or changed shortcut. */
export const putShortcut = (s: Shortcut) => keep(put($state.snapshot(aliases.stored), s));
/** Takes a shortcut away. */
export const removeShortcut = (id: string) => keep(remove($state.snapshot(aliases.stored), id));
/** Puts one shipped shortcut back as it came. */
export const restoreShortcut = (id: string) => keep(restore($state.snapshot(aliases.stored), id));
/** Back to the shipped set: every change and every shortcut of the person's own is forgotten. */
export const resetAliases = () => keep(emptyStored());
/** Reads the kept shortcuts again (the account sent a newer copy). */
export const reloadAliases = () => (aliases.stored = read());

/**
 * What this device sends the account: its changes to the shipped shortcuts; an explicit empty set when it once had
 * changes and has none now (Reset all); null when it never had any, which says nothing and so can clear nothing.
 */
export function aliasesForAccount(): Stored | null {
  const now = read();
  if (now.mine.length || now.removed.length) return now;
  let had = false;
  try {
    had = localStorage.getItem(ALIASES_HAD_KEY) === '1';
  } catch {
    // storage unavailable: treated as never had
  }
  return had ? now : null;
}

/** Takes the account's copy (another device's is newer). Null (a device that never had any) changes nothing here. */
export function aliasesFromAccount(value: unknown): void {
  if (value === null || value === undefined) return;
  keep(parseStored(JSON.stringify(value)));
  try {
    localStorage.setItem(ALIASES_HAD_KEY, '1'); // this account has a set of its own now, even when it is the shipped one
  } catch {
    // storage unavailable
  }
}
