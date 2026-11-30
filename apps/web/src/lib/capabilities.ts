// What a visitor may see. Free users (phase 'anonymous') hold no capabilities, and everything that belongs to members
// is absent for them, not greyed out: ask `can()` (can.svelte.ts) before rendering or registering a member-only thing.
// New panels and Handbook pages must be listed below; tests/capabilities.check.ts fails until they are.

export type Capability = 'server' | 'rooms' | 'admin';

const MEMBER_PHASES = ['ready', 'offline', 'offline-expired'];

/** The capabilities of someone in `phase` (an account phase) with `role`. Pure so it can be tested. */
export function capabilitiesFor(phase: string, role: string | undefined): ReadonlySet<Capability> {
  const out = new Set<Capability>();
  if (!MEMBER_PHASES.includes(phase)) return out;
  out.add('server'); // the member's caves on the CaveCAD server, the shelf's server lists, saved layouts and preferences
  if (phase === 'ready' || phase === 'offline') out.add('rooms');
  if (phase === 'ready' && role === 'admin') out.add('admin');
  return out;
}

/** Panels everyone gets (keys of PANELS in workspace.svelte.ts). */
export const FREE_PANELS: string[] = ['map', 'profile', 'section', 'symbols', 'stations', 'notebook', 'survey', 'scans', 'sheet', 'console', 'handbook'];
/** Panels only members get. */
export const MEMBER_ONLY_PANELS: string[] = ['rooms', 'patterns']; // patterns: the library syncs through /api/patterns (ambiguous, see report)
/** Handbook pages (file names without .md) everyone reads. */
export const FREE_HANDBOOK: string[] = [
  'bringing-survey-data-in', 'caves', 'cavway-x1', 'console', 'erasing', 'map', 'notebook', 'options', 'profile', 'scans', 'section', 'sheet', 'stations', 'survey', 'symbols',
];
/** Handbook pages only members read: they describe member-only features. */
export const MEMBER_ONLY_HANDBOOK: string[] = ['rooms', 'patterns'];

export const panelAllowed = (id: string, caps: ReadonlySet<Capability>): boolean => !MEMBER_ONLY_PANELS.includes(id) || caps.has('rooms');
export const pageAllowed = (id: string, caps: ReadonlySet<Capability>): boolean => !MEMBER_ONLY_HANDBOOK.includes(id) || caps.has('rooms');
