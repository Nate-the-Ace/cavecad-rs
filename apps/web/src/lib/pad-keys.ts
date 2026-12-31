// What the iPad's own pads do to the text they type into (components/NumberPad.svelte and NamePad.svelte).
import { flipSign, keyText } from './numpad.ts';

/** The number pad's keys, four to a row. */
export const NUMBER_KEYS = ['7', '8', '9', 'del', '4', '5', '6', '±', '1', '2', '3', 'P', '.', '0', '/', 'ok'] as const;
export type NumberKey = (typeof NUMBER_KEYS)[number];

/** The text after a key. `fresh`: nothing was typed since the cell was entered, so a digit starts the number again. */
export function typeKey(text: string, key: NumberKey, fresh: boolean): string {
  if (key === 'ok') return text;
  if (key === 'del') return fresh ? '' : text.slice(0, -1);
  if (key === '±') return flipSign(text);
  if (key === 'P') return text.trim().endsWith('/') ? `${text.trim()}P` : keyText(text, 'P');
  if (key === '/') return keyText(text, '/');
  const now = fresh || /^p$/i.test(text.trim()) ? '' : text;
  if (key !== '.') return now + key;
  const part = now.slice(now.lastIndexOf('/') + 1); // each of two readings has its own point
  return part.includes('.') ? now : now + (/\d$/.test(part) ? '.' : '0.');
}

/** The letters station names in this cave begin with, the commonest four in order; A to D fill the places left. */
export function lettersOf(names: readonly string[]): string[] {
  const n = new Map<string, number>();
  for (const s of names) {
    const c = /^[A-Za-z]/.exec(s.trim())?.[0].toUpperCase();
    if (c) n.set(c, (n.get(c) ?? 0) + 1);
  }
  const out = [...n].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).slice(0, 4).map(([c]) => c);
  for (const c of 'ABCD') if (out.length < 4 && !out.includes(c)) out.push(c);
  return out.sort();
}

/** The letters with `letter` on the `i`th key; one already on another key changes places with it. */
export function swapLetter(now: readonly string[], i: number, letter: string): string[] {
  const out = [...now];
  const was = out.indexOf(letter);
  if (was >= 0) out[was] = out[i];
  out[i] = letter;
  return out;
}
