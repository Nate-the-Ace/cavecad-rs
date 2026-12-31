// The letters on the iPad's station name pads: the ones this cave's stations begin with, until a person holds a key and
// chooses another. A choice is kept on the device, for that cave.
import { lettersOf, swapLetter } from './pad-keys';
import { shelf } from './shelf.svelte';

const KEY = 'cavecad.pad.letters';
function load(): Record<string, string[]> {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(KEY) ?? '{}');
    return v && typeof v === 'object' ? (v as Record<string, string[]>) : {};
  } catch {
    return {};
  }
}
const chosen = $state(load());

/** The four letters to show, for a cave with these station names. */
export function padLetters(names: readonly string[]): string[] {
  const own = chosen[shelf.currentId ?? ''];
  return Array.isArray(own) && own.length === 4 && own.every((c) => /^[A-Z]$/.test(c)) ? own : lettersOf(names);
}

/** Puts `letter` on the `i`th key. */
export function chooseLetter(now: readonly string[], i: number, letter: string): void {
  chosen[shelf.currentId ?? ''] = swapLetter(now, i, letter);
  try {
    localStorage.setItem(KEY, JSON.stringify(chosen));
  } catch {
    /* kept until the app closes */
  }
}
