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

const fixed = (id: string) => !id.startsWith('\u0000');

/** A panel became active: its tab comes to the front unless a command, a pick or Walls from clips is on
 *  (`commandRunning`), which keeps the front; the panel tab then comes forward when that ends. */
export function onPanelActive(s: TabState, panel: string, o: { commandRunning: boolean; hasTab: boolean }): TabState {
  const before = fixed(s.active) ? s.active : s.before;
  if (o.commandRunning) return { active: s.active, before };
  if (!o.hasTab) return { active: s.active.startsWith(PANEL_PREFIX) ? before : s.active, before };
  return { active: PANEL_PREFIX + panel, before };
}

/** The panel stopped being active (closed, or no panel is active): its tab, if in front, gives way to the fixed tab. */
export function onPanelLeave(s: TabState, panel: string): TabState {
  return s.active === PANEL_PREFIX + panel ? { active: s.before, before: s.before } : s;
}
