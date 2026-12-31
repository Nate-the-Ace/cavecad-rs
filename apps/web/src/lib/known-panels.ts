// A saved arrangement of panels that names a panel this version does not have (Trim & Place became part of Scans) opens
// with everything else where it was. Engine- and Svelte-free: tests/docktidy.check.ts.

type Node = { type: string; data: any; size?: number };
interface Saved {
  grid: { root: Node; maximizedNode?: unknown };
  panels: Record<string, unknown>;
  activeGroup?: string;
  floatingGroups?: { data: { views: string[]; activeView?: string } }[];
  popoutGroups?: { data: { views: string[]; activeView?: string } }[];
}

/** A saved layout without the panels `known` does not have; the layout itself when it has them all, null when none are left. */
export function knownPanels<T>(layout: T, known: (id: string) => boolean): T | null {
  const l = layout as unknown as Saved;
  const ids = Object.keys(l?.panels ?? {});
  if (!l?.grid?.root || !ids.length) return null;
  if (ids.every(known)) return layout;
  const group = <G extends { views: string[]; activeView?: string }>(g: G): G | null => {
    const views = (g.views ?? []).filter(known);
    return views.length ? { ...g, views, activeView: views.includes(g.activeView ?? '') ? g.activeView : views[0] } : null;
  };
  const groups = new Set<string>();
  const trim = (n: Node): Node | null => {
    if (n.type === 'leaf') {
      const data = group(n.data);
      if (data?.id) groups.add(data.id);
      return data && { ...n, data };
    }
    const data = (n.data as Node[]).map(trim).filter(Boolean);
    return data.length ? { ...n, data } : null;
  };
  const loose = <F extends { data: { views: string[]; activeView?: string } }>(list?: F[]) =>
    list?.flatMap((f) => {
      const data = group(f.data);
      return data ? [{ ...f, data }] : [];
    });
  const [floating, popout] = [loose(l.floatingGroups), loose(l.popoutGroups)];
  const root = trim(l.grid.root) ?? (floating?.length || popout?.length ? { ...l.grid.root, data: [] } : null);
  if (!root) return null;
  // a maximized panel is kept by its place in the grid, which may have shifted: it comes back at its own size
  const { maximizedNode: _, ...grid } = l.grid;
  const out: Saved = { ...l, grid: { ...grid, root }, panels: Object.fromEntries(Object.entries(l.panels).filter(([id]) => known(id))) };
  if (floating) out.floatingGroups = floating;
  if (popout) out.popoutGroups = popout;
  if (l.activeGroup && !groups.has(l.activeGroup)) delete out.activeGroup;
  return out as unknown as T;
}
