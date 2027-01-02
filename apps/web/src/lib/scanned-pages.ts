// Paper pages scanned with the device's camera that their cave does not have yet. A scanned page has no other original,
// so its file waits in the app's folder, listed here with the cave it is for, until the cave has it: a page scanned
// with no signal is still there after the app was closed. No engine, no browser: checked in tests/scannedpages.check.ts.

/** One waiting page: its file in the app's folder, its path in the cave, and the cave (server id, shelf id, or both). */
export type WaitingPage = { file: string; path: string; room: string; shelf: string };
type Store = Pick<Storage, 'getItem' | 'setItem'>;
const KEY = 'cavecad.scannedPages';

/** The pages that wait, oldest first. */
export function readWaiting(s: Store | null): WaitingPage[] {
  try {
    const got: unknown = JSON.parse(s?.getItem(KEY) ?? '[]');
    return Array.isArray(got) ? got.filter((w): w is WaitingPage => ['file', 'path', 'room', 'shelf'].every((k) => typeof w?.[k] === 'string')) : [];
  } catch {
    return [];
  }
}

/** Keeps the list of pages that wait. */
export const writeWaiting = (s: Store | null, list: readonly WaitingPage[]): void => s?.setItem(KEY, JSON.stringify(list));

/** The waiting pages of one cave, known by its server id or its shelf id (a cave put on the server later has both). */
export const waitingFor = (list: readonly WaitingPage[], room: string, shelf: string): WaitingPage[] =>
  list.filter((w) => (!!room && w.room === room) || (!!shelf && w.shelf === shelf));

/** Names for pages scanned at `at`: the time to the second, so two people scanning into one cave never take each other's
 * names, and the list keeps them in order. */
export function scannedNames(at: Date, count: number): string[] {
  const two = (n: number) => String(n).padStart(2, '0');
  const day = `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`;
  const time = [at.getHours(), at.getMinutes(), at.getSeconds()].map(two).join('.');
  return Array.from({ length: count }, (_, i) => `Scan ${day} ${time} p${String(i + 1).padStart(String(count).length, '0')}.jpg`);
}
