// The iPad and the open cave's scan pages: how many are left to finish (told on the shelf, remembered for each cave), and
// the unfinished ones fetched while there is a signal, so they are there without one.
import { untrack } from 'svelte';
import { fetchPage, pages } from './cave-pages.svelte';
import { cave } from './cave.svelte';
import { engine } from './engine';
import { scans } from './scans.svelte';
import { scanKind } from './scan-tree';
import { shelf } from './shelf.svelte';

const KEY = 'cavecad.pad.pagesLeft';
function saved(): Record<string, number> {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? 'null');
    return v && typeof v === 'object' ? v : {};
  } catch {
    return {};
  }
}
/** Pages left to finish in each kept cave, as last seen on this iPad. */
export const pagesLeft = $state<Record<string, number>>(saved());

const got = new Set<string>();
let fetching = '';
/** One page after another; the copies are kept on the iPad by `fetchPage`. */
async function fetchAhead(done: Set<string>): Promise<void> {
  const from = pages.cave;
  if (!from || fetching === from) return;
  fetching = from;
  try {
    for (const p of pages.list.filter((q) => scanKind(q.path) && !done.has(q.path) && !got.has(q.sha))) {
      if (pages.cave !== from) return;
      if (!(await fetchPage(p))) return; // no signal: again when the list is next read
      got.add(p.sha);
    }
  } finally {
    if (fetching === from) fetching = '';
  }
}

/** Keeps both going while the app is open; gives back the way to stop. */
export function followPages(): () => void {
  let online = $state(0);
  const again = () => (online += 1);
  addEventListener('online', again);
  const stop = $effect.root(() => {
    $effect(() => {
      void cave.version;
      void cave.opened;
      void online;
      const [shown, id, list] = [scans.shown, shelf.currentId, pages.list];
      if (!cave.hasCave) return;
      untrack(() => {
        const done = new Set(engine.scanCompleted());
        if (list.length) void fetchAhead(done);
        const left = shown.filter((p) => !done.has(p)).length;
        if (!id || pagesLeft[id] === left) return;
        pagesLeft[id] = left;
        try {
          localStorage.setItem(KEY, JSON.stringify(pagesLeft));
        } catch {
          /* not remembered */
        }
      });
    });
  });
  return () => {
    removeEventListener('online', again);
    stop();
  };
}
