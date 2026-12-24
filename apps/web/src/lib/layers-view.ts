// Pure logic of the Layers panel: the display rows, who a click acts on, the mixed-set rule, theme colour.
// No Svelte and no engine here; the panel feeds it from the engine's layer doors.

/** The view a drawn thing (and its layers) belongs to. */
export type Plane = 'plan' | 'profile' | 'section';
/**
 * One listed layer (a layer with at least one live thing on it). `name` is what it reads inside its view's group
 * (`Wall`); `full` everywhere else (`Profile wall`; absent: the name); `plane` the view its things are drawn in (absent
 * or null: a survey or media layer, shared by every view).
 */
export interface LayerRow { id: string; name: string; full?: string; plane?: Plane | null; own: boolean; count: number; show: boolean; lock: boolean; plot: boolean; color: string; weight: number | null; linetype: string; opacity: number; groups: string[]; kinds: string[] }
/** A layer group; `parent` is another group's id (one level at most) or null; `plane` the view a Plan, Profile or
 *  Sections group (or a default group inside one) holds. */
export interface GroupRow { id: string; name: string; parent: string | null; plane?: Plane | null }

/** The view a viewframe shows, from its `shows`: a profile frame the profile, a section cell the sections, any other
 *  (plan frames, insets) the plan. */
export function framePlane(shows: string | undefined): Plane {
  const s = (shows ?? '').trim();
  return s.startsWith('profile:') ? 'profile' : s.startsWith('section:') ? 'section' : 'plan';
}

/** True when a viewframe showing `frame` can show a layer of view `layer` (absent or null: a survey or media layer,
 *  shown in every view): its VP cells are live; another view's layer never shows there, so its VP cells are dimmed. */
export function vpApplies(layer: Plane | null | undefined, frame: Plane | null | undefined): boolean {
  return !layer || !frame || layer === frame;
}

/** What a layer reads as in group `group` (null: outside any group): its short name inside a group of its own view,
 *  its full name anywhere else (Nathan, 2026-12-23: the group says the view). */
export function layerLabel(l: Pick<LayerRow, 'name' | 'full' | 'plane'>, group: Pick<GroupRow, 'plane'> | null | undefined): string {
  return l.plane && group?.plane === l.plane ? l.name : (l.full ?? l.name);
}
/** A trip's switches for the things it has on one layer. */
export interface TripLayerRow { layer: string; show: boolean; lock: boolean; plot: boolean; count: number }
/** An automatic Trips-section entry with its switches and the layers it has things on. */
export interface TripRow { id: string; name: string; date: string; show: boolean; lock: boolean; plot: boolean; layers: TripLayerRow[] }
/** The active viewframe's layer settings: layers hidden in it and its look overrides. */
export interface FrameState { vpHidden: Set<string>; vpOverrides: Record<string, { color?: string; weight?: number; opacity?: number }> }

export type Tri = boolean | 'mixed';
/**
 * One line of the table; `id` of a trip layer is `<trip id>|<layer id>`. A layer in several groups has a line under each
 * (same `id`, so picking it shows it picked under all of them); `key` is unique to the line (`<group id>/<layer id>`).
 */
export interface DisplayRow { type: 'group' | 'layer' | 'ungrouped' | 'trips' | 'trip' | 'triplayer'; id: string; key: string; depth: number; name: string; show: Tri; lock: Tri; plot: Tri; vpShow?: Tri; overridden?: boolean }

const roll = (v: boolean[]): Tri => (v.length === 0 ? false : v.every((x) => x) ? true : v.some((x) => x) ? 'mixed' : false);

/** True when the frame hides the layer (VP Show off) or overrides any of its looks. */
export function isOverridden(layerId: string, frame: FrameState | null): boolean {
  if (!frame) return false;
  if (frame.vpHidden.has(layerId)) return true;
  const o = frame.vpOverrides[layerId];
  return !!o && (o.color !== undefined || o.weight !== undefined || o.opacity !== undefined);
}

/** Which rows a switch click changes: the whole pick when the clicked row is in it, else only that row. */
export function toggleTargets(picked: Set<string>, clicked: string): string[] {
  return picked.has(clicked) ? [...picked] : [clicked];
}

/** The value to set on a mixed set in one go: any on turns all off, all off turns all on. */
export function decideOnce(states: boolean[]): boolean {
  return !states.some((s) => s);
}

/** Layer colour as shown on a view (spec C8, AutoCAD's colour 7): near-black reads as the theme's text colour on a dark
 *  view, near-white as it on a light one. `text` is the theme's text colour now (`--text`); the usual ones when unknown. */
export function colour7(hex: string, dark: boolean, text?: string): string {
  const m = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return hex;
  const h = m[1].length === 3 ? [...m[1]].map((c) => c + c).join('') : m[1];
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
  const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  const t = text?.trim();
  if (dark && lum < 0.12) return t || '#ecf5fe';
  if (!dark && lum > 0.9) return t || '#1a1a1a';
  return hex;
}

function matcher(text: string): ((name: string) => boolean) | null {
  const alts = text.split(',').map((a) => a.trim().toLowerCase()).filter(Boolean);
  if (alts.length === 0) return null;
  const tests = alts.map((a) => {
    if (!/[*?]/.test(a)) return (n: string) => n.includes(a);
    const re = new RegExp('^' + a.replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '.*').replace(/\?/g, '.') + '$');
    return (n: string) => re.test(n);
  });
  return (name) => tests.some((t) => t(name.toLowerCase()));
}

/** The table's flat display rows: groups with roll-up, Ungrouped, then Trips; a filter flattens to matching layers. */
export function tree(layers: LayerRow[], groups: GroupRow[], trips: TripRow[], filterText: string, frame: FrameState | null, collapsed: Set<string>): DisplayRow[] {
  const gById = new Map(groups.map((g) => [g.id, g]));
  const vp = (ls: LayerRow[]): Pick<DisplayRow, 'vpShow' | 'overridden'> =>
    frame ? { vpShow: roll(ls.map((l) => !frame.vpHidden.has(l.id))), overridden: ls.some((l) => isOverridden(l.id, frame)) } : {};
  const layerRow = (l: LayerRow, depth: number, under = ''): DisplayRow => ({ type: 'layer', id: l.id, key: `${under}/${l.id}`, depth, name: layerLabel(l, gById.get(under)), show: l.show, lock: l.lock, plot: l.plot, ...vp([l]) });
  const groupRow = (type: 'group' | 'ungrouped', id: string, depth: number, name: string, ls: LayerRow[]): DisplayRow =>
    ({ type, id, key: `${type}:${id}`, depth, name, show: roll(ls.map((l) => l.show)), lock: roll(ls.map((l) => l.lock)), plot: roll(ls.map((l) => l.plot)), ...vp(ls) });

  const match = matcher(filterText);
  if (match) {
    const groupNames = (id: string): string[] => { const g = gById.get(id); return g ? [g.name, ...(g.parent ? groupNames(g.parent) : [])] : []; };
    return layers.filter((l) => match(l.name) || match(l.full ?? l.name) || l.groups.some((g) => groupNames(g).some(match))).map((l) => layerRow(l, 0));
  }

  const out: DisplayRow[] = [];
  const inGroup = (id: string) => layers.filter((l) => l.groups.includes(id));
  const known = (l: LayerRow) => l.groups.some((g) => gById.has(g));
  for (const top of groups.filter((g) => !g.parent || !gById.has(g.parent))) {
    const kids = groups.filter((g) => g.parent === top.id);
    const own = inGroup(top.id);
    const all = [...own, ...kids.flatMap((k) => inGroup(k.id))].filter((l, i, a) => a.indexOf(l) === i);
    if (all.length === 0) continue;
    out.push(groupRow('group', top.id, 0, top.name, all));
    if (collapsed.has(top.id)) continue;
    for (const k of kids) {
      const kl = inGroup(k.id);
      if (kl.length === 0) continue;
      out.push(groupRow('group', k.id, 1, k.name, kl));
      if (!collapsed.has(k.id)) kl.forEach((l) => out.push(layerRow(l, 2, k.id)));
    }
    own.forEach((l) => out.push(layerRow(l, 1, top.id)));
  }
  const loose = layers.filter((l) => !known(l));
  if (loose.length) {
    out.push(groupRow('ungrouped', 'ungrouped', 0, 'Ungrouped', loose));
    if (!collapsed.has('ungrouped')) loose.forEach((l) => out.push(layerRow(l, 1, 'ungrouped')));
  }
  if (trips.length) {
    out.push({ type: 'trips', id: 'trips', key: 'trips:trips', depth: 0, name: 'Trips', show: roll(trips.map((t) => t.show)), lock: roll(trips.map((t) => t.lock)), plot: roll(trips.map((t) => t.plot)) });
    if (!collapsed.has('trips')) {
      const nameOf = new Map(layers.map((l) => [l.id, layerLabel(l, null)]));
      for (const t of trips) {
        out.push({ type: 'trip', id: t.id, key: `trip:${t.id}`, depth: 1, name: t.name, show: t.show, lock: t.lock, plot: t.plot });
        if (collapsed.has(t.id)) continue;
        for (const tl of t.layers) out.push({ type: 'triplayer', id: `${t.id}|${tl.layer}`, key: `triplayer:${t.id}|${tl.layer}`, depth: 2, name: nameOf.get(tl.layer) ?? tl.layer, show: tl.show, lock: tl.lock, plot: tl.plot });
      }
    }
  }
  return out;
}
