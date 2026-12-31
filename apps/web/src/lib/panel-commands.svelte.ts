// Actions a panel offers its contextual tab (fit, previous / next, the Map's projection): the panel registers them while
// it is open. The registry is reactive, so a tab always reaches the panel on screen now, even after it was made again.
import { untrack } from 'svelte';

type Commands = {
  fit?: () => void;
  step?: (by: number) => void;
  /** The view's projection now (read reactively: the panel backs it with state). */
  projection?: () => 'perspective' | 'orthographic';
  /** Switches the view's projection. */
  setProjection?: (p: 'perspective' | 'orthographic') => void;
};
let registry = $state.raw<Record<string, Commands>>({});
/** Registers a panel's actions; returns the function that removes them (call it in onDestroy / effect cleanup). */
export function offerCommands(panel: string, c: Commands): () => void {
  // read without tracking: a panel registers from an effect, which must not re-run when the registry changes
  const was = untrack(() => registry[panel]); // the dock's own panel, while the in-cave screen has another
  untrack(() => (registry = { ...registry, [panel]: c }));
  return () =>
    untrack(() => {
      if (registry[panel] !== c) return;
      const { [panel]: _gone, ...rest } = registry;
      registry = was ? { ...rest, [panel]: was } : rest;
    });
}
/** A panel's registered actions ({} when it has none or is closed). */
export const panelCommands = (panel: string): Commands => registry[panel] ?? {};
