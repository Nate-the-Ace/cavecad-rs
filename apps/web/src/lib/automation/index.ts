// Builds the automation registry the debug bridge hands to the MCP server. Actions register themselves in actions-*.ts.
import { createRegistry, type Action } from './registry';
import { consent } from '../consent.svelte';
import { landing } from '../landing.svelte';
import { tour } from '../tour.svelte';
import { stateActions } from './actions-state';
import { shelfActions } from './actions-shelf';
import { caveActions } from './actions-cave';
import { miscActions } from './actions-misc';

/** What is covering the app, as a sentence, or null when nothing is. */
export function coverUp(): string | null {
  if (consent.needed) return 'The privacy gate is up: a person has to agree to it, or use app.acceptPolicy in a test.';
  if (landing.show) return 'The first-visit landing card is up. Finish it first (app.gate says how).';
  if (tour.active) return 'The tutorial is running. Skip it first (app.skipTour).';
  return null;
}

const blocked = (a: Action): string | null => (a.duringFirstRun ? null : coverUp());

export const registry = createRegistry({ blocked });
for (const a of [...stateActions, ...shelfActions, ...caveActions, ...miscActions]) registry.register(a);

/** What the debug bridge exposes as `window.__cavecadBridge.actions`. */
export const actions = {
  list: () => registry.list(),
  run: (id: string, input?: unknown) => registry.run(id, input),
};
