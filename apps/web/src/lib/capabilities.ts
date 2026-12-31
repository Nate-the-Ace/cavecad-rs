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
export const FREE_PANELS: string[] = ['map', 'profile', 'section', 'symbols', 'stations', 'notebook', 'survey', 'scans', 'place', 'sheet', 'console', 'handbook', 'patterns', 'photos', 'videos', 'notes', 'cavers', 'layers'];
/** Panels only members get. */
export const MEMBER_ONLY_PANELS: string[] = ['rooms', 'chat'];
/** Handbook pages (file names without .md) everyone reads. */
export const FREE_HANDBOOK: string[] = [
  'bringing-survey-data-in', 'caves', 'repairing-a-damaged-cave', 'bring-cave-in', 'walls-from-clips', 'cavway-x1', 'console', 'erasing', 'map', 'notebook', 'options', 'profile', 'scans', 'place', 'section', 'sheet', 'stations', 'survey', 'symbols', 'patterns', 'photos', 'videos', 'notes', 'cavers', 'layers',
];
/** Handbook pages only members read: they describe member-only features. */
export const MEMBER_ONLY_HANDBOOK: string[] = ['rooms', 'chat'];

// Fail closed: anything not listed as free needs the member capability, so an unclassified panel or page is never shown to free users.
export const panelAllowed = (id: string, caps: ReadonlySet<Capability>): boolean => FREE_PANELS.includes(id) || caps.has('rooms');
export const pageAllowed = (id: string, caps: ReadonlySet<Capability>): boolean => FREE_HANDBOOK.includes(id) || caps.has('rooms');

/**
 * The panel ids declared in the source of the PANELS registry (workspace.svelte.ts): every `key: { ... }` or `'key': { ... }`
 * whose own body (not nested objects) has a `title:` property, whatever the key quoting, line breaks or property order.
 * Used by tests/capabilities.check.ts to make sure every panel is classified.
 */
export function panelKeysFromSource(src: string): string[] {
  const at = src.indexOf('PANELS');
  const text = at < 0 ? src : src.slice(at);
  const keys: string[] = [];
  for (const m of text.matchAll(/(?:^|[\s,{(?])(?:([A-Za-z_$][\w$]*)|'([^'\n]+)'|"([^"\n]+)")\s*:\s*\{/g)) {
    const key = m[1] ?? m[2] ?? m[3];
    const open = m.index! + m[0].length - 1;
    let depth = 0;
    let own = '';
    for (let i = open; i < text.length; i++) {
      const c = text[i];
      if (c === '{') {
        depth += 1;
        if (depth === 1) continue;
      } else if (c === '}') {
        depth -= 1;
        if (depth === 0) break;
      }
      if (depth === 1) own += c;
    }
    if (/(?:^|[\s,])(?:title|'title'|"title")\s*:/.test(own) && !keys.includes(key)) keys.push(key);
  }
  return keys;
}
