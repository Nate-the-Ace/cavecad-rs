// Keeps the host app's Caves tab in step with the shelf, and does what it asks (open, forget, new).
import { capability } from './native.ts';
import type { ShelfRecord } from './shelf.svelte.ts';

export interface CaveRow { id: string; name: string; subtitle: string; favorite: boolean; openNow: boolean }
export interface SampleRow { id: string; name: string; subtitle: string }

/** The shelf as the host's list rows (pure). */
export function rowsOf(records: ShelfRecord[], openName: string): CaveRow[] {
  return records.map((r) => {
    const s = r.summary;
    const bits = [s ? `${s.trips} trips` : '', new Date(r.updated).toLocaleDateString()].filter(Boolean);
    return { id: r.id, name: r.name, subtitle: bits.join(' · '), favorite: r.favorite, openNow: r.name === openName };
  });
}

/** The built-in sample caves as host rows, ids `sample:<id>` (pure). */
export function samplesOf(demos: { id: string; title: string }[]): SampleRow[] {
  return demos.map((d) => ({ id: `sample:${d.id}`, name: d.title.replace(/ \(.*\)$/, ''), subtitle: 'Sample' }));
}

/** Wires the shelf to the host: `push` sends the list (call again after each change), and the handlers answer the host's commands. */
export function bindShelf(handlers: { open(id: string): Promise<void>; forget(id: string): Promise<void>; create(): void }): { push(caves: CaveRow[], samples: SampleRow[]): void; off(): void } {
  const shelf = capability('shelf');
  const off = shelf.on((type, data) => {
    const id = (data as { id?: string } | null)?.id ?? '';
    if (type === 'openCave') void handlers.open(id);
    else if (type === 'forgetCave') void handlers.forget(id);
    else if (type === 'newCave') handlers.create();
  });
  return { push: (caves, samples) => shelf.send('list', { caves, samples }), off };
}
