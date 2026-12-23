// Actions a panel offers its contextual tab (fit, previous / next): the panel registers them while it is open.
type Commands = {
  fit?: () => void;
  step?: (by: number) => void;
  /** The view's projection now (read reactively: the panel backs it with state). */
  projection?: () => 'perspective' | 'orthographic';
  /** Switches the view's projection. */
  setProjection?: (p: 'perspective' | 'orthographic') => void;
};
const registry: Record<string, Commands> = {};
/** Registers a panel's actions; returns the function that removes them (call it in onDestroy / effect cleanup). */
export function offerCommands(panel: string, c: Commands): () => void {
  registry[panel] = c;
  return () => {
    if (registry[panel] === c) delete registry[panel];
  };
}
/** A panel's registered actions ({} when it has none or is closed). */
export const panelCommands = (panel: string): Commands => registry[panel] ?? {};
