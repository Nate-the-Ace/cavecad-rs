import type { Action } from './registry';
import { cave, unsaved } from '../cave.svelte';
import { engine } from '../engine';
import { shelf } from '../shelf.svelte';
import { consent } from '../consent.svelte';
import { landing } from '../landing.svelte';
import { tour } from '../tour.svelte';

const gateState = () => ({
  privacyGate: consent.needed,
  landing: landing.show,
  tutorial: tour.active ? { step: tour.i + 1, of: tour.steps.length, id: tour.steps[tour.i]?.id ?? '', ended: tour.ended } : null,
});

export const stateActions: Action[] = [
  {
    id: 'state.describe', title: 'What is on screen', phase: 1, mutates: false, duringFirstRun: true,
    description: 'The open cave (name, units, counts, whether it has unsaved changes), what is up over the app (privacy gate, landing, tutorial, shelf) and the display units.',
    input: { type: 'object', additionalProperties: false },
    run: () => ({
      cave: cave.hasCave ? { name: cave.name, fileName: cave.fileName, unsaved: unsaved(), summary: engine.shelfSummary(), roomId: engine.roomId(), shelfId: shelf.currentId, sample: shelf.sample } : null,
      units: cave.units,
      shelfOpen: shelf.open,
      ...gateState(),
    }),
  },
  {
    id: 'app.gate', title: 'First-run state', phase: 1, mutates: false, duringFirstRun: true,
    description: 'Whether the privacy gate, the first-visit landing or the tutorial is up, and the tutorial step.',
    input: { type: 'object', additionalProperties: false },
    run: () => gateState(),
  },
];
