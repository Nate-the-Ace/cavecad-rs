import type { Action } from './registry';
import { cave, unsaved } from '../cave.svelte';
import { engine } from '../engine';
import { shelf } from '../shelf.svelte';
import { DEMOS } from '../demos';
import { openKept, openSample } from '../caves';

/** A sentence when opening something would throw away unsaved work and the caller did not say it may. */
function guard(discard: boolean | undefined): void {
  if (!discard && cave.hasCave && unsaved()) throw new Error('The open cave has unsaved changes. Pass discard: true to replace it anyway.');
}

const summary = () => engine.shelfSummary();

export const shelfActions: Action[] = [
  {
    id: 'shelf.list', title: 'List caves', phase: 1, mutates: false,
    description: 'The caves kept on this device (id, name, favourite, last saved, trips, length in metres, folder) and the Sample caves.',
    input: { type: 'object', additionalProperties: false },
    run: () => ({
      caves: shelf.records.map((r) => ({ id: r.id, name: r.name, favorite: r.favorite, updated: r.updated, trips: r.summary?.trips.length ?? null, lengthMetres: r.summary?.length_m ?? null, folder: r.home?.label ?? null })),
      samples: DEMOS.map((d) => ({ id: d.id, title: d.title })),
      currentId: shelf.currentId,
      sample: shelf.sample,
      open: shelf.open,
    }),
  },
  {
    id: 'shelf.open', title: 'Open a kept cave', phase: 1, mutates: true,
    description: 'Opens a cave from the shelf by its id (from shelf.list) and puts the shelf away. Fails when the open cave has unsaved changes unless discard is true.',
    input: { type: 'object', properties: { id: { type: 'string' }, discard: { type: 'boolean' } }, required: ['id'], additionalProperties: false },
    run: async (i: { id: string; discard?: boolean }) => {
      guard(i.discard);
      const problem = await openKept(i.id);
      if (problem) throw new Error(problem);
      shelf.open = false;
      return { summary: summary() };
    },
  },
  {
    id: 'shelf.openSample', title: 'Open a sample cave', phase: 1, mutates: true,
    description: 'Opens a Sample cave (pitfall, fingerprint, plumbline, stairstep) and puts the shelf away. The first change makes it the person\'s own copy.',
    input: { type: 'object', properties: { id: { type: 'string', enum: DEMOS.map((d) => d.id) }, discard: { type: 'boolean' } }, required: ['id'], additionalProperties: false },
    run: async (i: { id: string; discard?: boolean }) => {
      guard(i.discard);
      const problem = await openSample(i.id);
      if (problem) throw new Error(problem);
      shelf.open = false;
      return { summary: summary() };
    },
  },
  {
    id: 'shelf.show', title: 'Show the shelf', phase: 1, mutates: true,
    description: 'Brings the Cave Shelf up.', input: { type: 'object', additionalProperties: false },
    run: () => { shelf.open = true; return { open: true }; },
  },
  {
    id: 'shelf.close', title: 'Put the shelf away', phase: 1, mutates: true,
    description: 'Puts the Cave Shelf away without opening a cave.', input: { type: 'object', additionalProperties: false },
    run: () => { shelf.open = false; return { open: false }; },
  },
];
