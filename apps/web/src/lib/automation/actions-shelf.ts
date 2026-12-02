import type { Action } from './registry';
import { cave, unsaved } from '../cave.svelte';
import { engine } from '../engine';
import { forgetCave, shelf } from '../shelf.svelte';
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
    id: 'shelf.remove', title: 'Remove a kept cave', phase: 1, mutates: true,
    description: 'Removes a cave from the shelf: only the copy this device keeps (a cave\'s own folder and any copy on the server are untouched). Like the shelf\'s Remove, it asks for the cave\'s name as confirmation, and it will not remove the cave that is open.',
    input: { type: 'object', properties: { id: { type: 'string' }, name: { type: 'string', description: 'The cave\'s exact name, as confirmation.' } }, required: ['id', 'name'], additionalProperties: false },
    run: async (i: { id: string; name: string }) => {
      const rec = shelf.records.find((r) => r.id === i.id);
      if (!rec) throw new Error('That cave is not on this shelf.');
      if (i.name.trim().toLowerCase() !== rec.name.trim().toLowerCase()) throw new Error(`The name does not match: this cave is called "${rec.name}".`);
      if (cave.hasCave && shelf.currentId === rec.id) throw new Error('That cave is open. Close it first (cave.close).');
      await forgetCave(rec.id);
      return { removed: rec.id, name: rec.name };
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
