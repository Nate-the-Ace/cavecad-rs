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

/** The letters a station's name has before its number (`AA` of `AA12`); '' for a name that is a word, or only a number. */
export const designationOf = (name: string): string => /^([A-Za-z]{1,4})[-_ ]?\d/.exec(name.trim())?.[1] ?? '';

/** Every designation in use, however many: those of `near` (the trip on the page) first, then the commonest. A, B and C
 *  fill the places left while there are fewer than three. */
export function designations(names: readonly string[], near: readonly string[] = []): string[] {
  const count = (list: readonly string[]) => {
    const n = new Map<string, number>();
    for (const s of list) {
      const d = designationOf(s);
      if (d) n.set(d, (n.get(d) ?? 0) + 1);
    }
    return n;
  };
  const here = count(near), cave = count(names);
  const out = [...new Set([...here.keys(), ...cave.keys()])].sort(
    (a, b) => (here.get(b) ?? 0) - (here.get(a) ?? 0) || (cave.get(b) ?? 0) - (cave.get(a) ?? 0) || a.length - b.length || a.localeCompare(b),
  );
  for (const c of 'ABC') if (out.length < 3 && !out.includes(c)) out.push(c);
  return out;
}
