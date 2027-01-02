// Which contextual ribbon tabs are listed and which tab is in front (spec 2026-12-23-panel-tabs-design).
// Contextual tabs sit right of the fixed tabs: the running command, the pick, the active panel's own tab.

/** The command and pick tab's id in the ribbon (one tab shows either, as today). */
export const CONTEXT_ID = '\u0000command';
/** A panel tab's id is this plus the panel id. */
export const PANEL_PREFIX = '\u0000panel:';

export interface ContextTab {
  id: string;
  label: string;
}

/** The contextual tabs to list, in order. `command` and `pick` are names ('' when none); `panel` is the active panel
 *  when it has a tab. */
export function contextTabs(o: { command: string; pick: string; panel: { id: string; title: string } | null }): ContextTab[] {
  const out: ContextTab[] = [];
  if (o.command) out.push({ id: CONTEXT_ID, label: o.command });
  else if (o.pick) out.push({ id: CONTEXT_ID, label: o.pick });
  if (o.panel) out.push({ id: PANEL_PREFIX + o.panel.id, label: o.panel.title });
  return out;
}

/** The ribbon's tab in front and the fixed tab to go back to. */
export interface TabState {
  active: string;
  before: string;
}

/** While a command or pick tab is on: the tab that was in front when it took over (`back`), and the panel switched into
 *  while it was in front (`switched`, '' when none or when that panel has no tab). */
export interface Ctx {
  back: string;
  switched: string;
}
/** No command or pick on. */
export const NO_CTX: Ctx = { back: '', switched: '' };

const fixed = (id: string) => !id.startsWith('\u0000');
const remember = (s: TabState) => (fixed(s.active) ? s.active : s.before);

/** A panel was made active in earnest: the person switched into it (`real`), or showPanel / Go to brought it forward.
 *  Its tab comes to the front, unless the command or pick tab is in front while one is on (`busy`): that stays, and the
 *  panel is remembered so its tab comes forward when the command or pick ends. */
export function onPanelActive(s: TabState, panel: string, o: { busy: boolean; hasTab: boolean }, ctx: Ctx = NO_CTX): [TabState, Ctx] {
  const before = remember(s);
  if (o.busy && s.active === CONTEXT_ID) return [{ active: s.active, before }, { ...ctx, switched: o.hasTab ? panel : '' }];
  if (!o.hasTab) return [{ active: s.active.startsWith(PANEL_PREFIX) ? before : s.active, before }, ctx];
  return [{ active: PANEL_PREFIX + panel, before }, ctx];
}

/** The panel stopped being active (closed, or no panel is active): its tab, if in front, gives way to the fixed tab. */
export function onPanelLeave(s: TabState, panel: string): TabState {
  return s.active === PANEL_PREFIX + panel ? { active: s.before, before: s.before } : s;
}

/** The active panel changed from `from` to `to` ('' for none), or showPanel ran. `real`: the person switched panels (or
 *  showPanel ran); otherwise it came from loading a layout, closing a panel or opening one from View > Panels, and only
 *  moves the front when the panel that was active had its tab in front (the next active panel's tab takes its place). */
export function onActiveChange(s: TabState, ctx: Ctx, o: { from: string; to: string; real: boolean; busy: boolean; hasTab: boolean }): [TabState, Ctx] {
  if (o.real && o.to) return onPanelActive(s, o.to, o, ctx);
  if (!o.from || o.from === o.to || s.active !== PANEL_PREFIX + o.from) return [s, ctx];
  return [{ active: o.to && o.hasTab ? PANEL_PREFIX + o.to : s.before, before: s.before }, ctx];
}

/** The things a panel picks as part of its own work: picking them there leaves the panel's own tab in front (their
 *  settings are the tab beside it). A page clicked in Scans is turned to, and Next, Turn and Page complete stay at hand. */
const OWN: Record<string, readonly string[]> = { scans: ['scanpage'] };

/** Whether a pick of these kinds leaves the tab in front where it is. */
export const keepsPanelTab = (active: string, kinds: readonly string[]): boolean =>
  active.startsWith(PANEL_PREFIX) && kinds.length > 0 && kinds.every((k) => OWN[active.slice(PANEL_PREFIX.length)]?.includes(k));

/** A command or pick took over (or one gave way to another): its tab comes to the front. The tab that was in front is
 *  where its end goes back to; a change from one to another with the context tab still in front keeps that. */
export function onContextStart(s: TabState, ctx: Ctx, wasOn: boolean): [TabState, Ctx] {
  const next = wasOn && s.active === CONTEXT_ID ? ctx : { back: s.active, switched: wasOn ? ctx.switched : '' };
  return [{ active: CONTEXT_ID, before: remember(s) }, next];
}

/** The command or pick ended. If its tab was in front: the panel switched into while it was in front, when that panel
 *  is still the active one (`panel`: the active panel with a tab, '' when none); else the tab that was in front when it
 *  took over, if still there (a fixed tab, or the active panel's tab); else the fixed tab. */
export function onContextEnd(s: TabState, ctx: Ctx, panel: string): TabState {
  if (s.active !== CONTEXT_ID) return s;
  const to = ctx.switched && ctx.switched === panel ? PANEL_PREFIX + panel : fixed(ctx.back) && ctx.back ? ctx.back : panel && ctx.back === PANEL_PREFIX + panel ? ctx.back : s.before;
  return { active: to, before: s.before };
}

/** Whether a change of dockview's active panel is the person switching panels: a pointer went down in the dock just
 *  before, the panel did change, and the panel that was active is still open (closing one is not a switch). */
export function isRealSwitch(o: { prev: string; next: string; prevOpen: boolean; pointerRecent: boolean }): boolean {
  return o.pointerRecent && !!o.next && o.prev !== o.next && (!o.prev || o.prevOpen);
}
