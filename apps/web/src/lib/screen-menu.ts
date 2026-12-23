// The phone's one menu for its screens and their views (spec docs/superpowers/specs/2026-12-14-phone-screen-menu-design.md).
// One button at the top left names where you are ("Sketch › Profile"); its menu lists Caves, Survey, the Sketch views,
// Sheets, the Notebook views and every Settings section. Engine-free: the caller hands in what it knows (tests/screenmenu.check.ts).

import type { NotebookView, PhoneTab, SketchView } from './phone.svelte';

/** An icon the menu draws (ScreenMenu maps each to a lucide icon). */
export type MenuIcon = 'folder' | 'target' | 'map' | 'chart' | 'square' | 'sheet' | 'list' | 'table' | 'images' | 'film' | 'mic' | 'users' | 'gear';

/** Everything the menu needs to know. */
export interface MenuInput {
  tab: PhoneTab;
  sketch: SketchView;
  notebook: NotebookView;
  /** The Settings section chosen ('' for the first). */
  settings: string;
  /** The phone's settings sections, in order (`settingsSectionsFor('phone')`). */
  sections: { id: string; label: string }[];
  /** A gate is up (no cave open): only Caves works, and Caves shows (the shell shows nothing else under a gate). */
  gated: boolean;
  caveName: string;
  unsaved: boolean;
  /** An instrument is connected. */
  linked: boolean;
  /** The connected instrument's name ('' when none). */
  device: string;
  /** The label of the station the Section view is drawn at ('' when none). */
  sectionStation: string;
  /** Counts beside the Notebook views; a missing one is left blank. */
  counts: Partial<Record<'shots' | 'stations' | 'photos' | 'videos' | 'notes' | 'cavers', number>>;
}

/** One row of the menu. */
export interface MenuRow {
  /** A `showPhoneTab` id, or `settings:<section id>`. */
  id: string;
  label: string;
  icon: MenuIcon;
  group?: 'Sketch' | 'Notebook' | 'Settings';
  /** Words at the right of the row. */
  detail?: string;
  /** A dot after the detail: the unsaved dot, or the instrument link (hollow, or green when connected). */
  dot?: 'unsaved' | 'link' | 'link-on';
  current: boolean;
  locked: boolean;
}

const SKETCH: { id: SketchView; label: string; icon: MenuIcon }[] = [
  { id: 'map', label: 'Map', icon: 'map' },
  { id: 'profile', label: 'Profile', icon: 'chart' },
  { id: 'section', label: 'Section', icon: 'square' },
];
const NOTEBOOK: { id: NotebookView; label: string; icon: MenuIcon; count: keyof MenuInput['counts'] }[] = [
  { id: 'notebook', label: 'Shots', icon: 'list', count: 'shots' },
  { id: 'stations', label: 'Stations', icon: 'table', count: 'stations' },
  { id: 'photos', label: 'Photos', icon: 'images', count: 'photos' },
  { id: 'videos', label: 'Videos', icon: 'film', count: 'videos' },
  { id: 'notes', label: 'Notes', icon: 'mic', count: 'notes' },
  { id: 'cavers', label: 'Cavers', icon: 'users', count: 'cavers' },
];

/** The Settings section showing: the chosen one, or the first when none is chosen or it is gone. */
function sectionShown(i: MenuInput): string {
  return i.sections.some((s) => s.id === i.settings) ? i.settings : (i.sections[0]?.id ?? '');
}

/** The id of the row for where the phone is. */
function hereId(i: MenuInput): string {
  if (i.gated) return 'caves';
  if (i.tab === 'sketch') return i.sketch;
  if (i.tab === 'notebook') return i.notebook;
  if (i.tab === 'settings') return `settings:${sectionShown(i)}`;
  return i.tab;
}

/** The menu's rows, top to bottom. */
export function menuRows(i: MenuInput): MenuRow[] {
  const here = hereId(i);
  const row = (r: Omit<MenuRow, 'current' | 'locked'>, open = !i.gated): MenuRow => ({ ...r, current: r.id === here, locked: !open });
  const count = (n: number | undefined) => (n === undefined ? undefined : String(n));
  return [
    row({ id: 'caves', label: 'Caves', icon: 'folder', detail: i.caveName || undefined, dot: i.unsaved ? 'unsaved' : undefined }, true),
    row({ id: 'survey', label: 'Survey', icon: 'target', detail: i.linked ? i.device || 'connected' : 'no instrument', dot: i.linked ? 'link-on' : 'link' }),
    ...SKETCH.map((v) => row({ id: v.id, label: v.label, icon: v.icon, group: 'Sketch', detail: v.id === 'section' ? i.sectionStation || undefined : undefined })),
    row({ id: 'sheets', label: 'Sheets', icon: 'sheet' }),
    ...NOTEBOOK.map((v) => row({ id: v.id, label: v.label, icon: v.icon, group: 'Notebook', detail: count(i.counts[v.count]) })),
    ...i.sections.map((s) => row({ id: `settings:${s.id}`, label: s.label, icon: 'gear', group: 'Settings' })),
  ];
}

/** What the menu button says: the screen, and the view inside it where it has views. */
export function buttonText(i: MenuInput): { screen: string; view?: string; icon: MenuIcon } {
  const tab = i.gated ? 'caves' : i.tab;
  if (tab === 'caves') return { screen: 'Caves', icon: 'folder' };
  if (tab === 'survey') return { screen: 'Survey', icon: 'target' };
  if (tab === 'sheets') return { screen: 'Sheets', icon: 'sheet' };
  if (tab === 'sketch') {
    const v = SKETCH.find((x) => x.id === i.sketch) ?? SKETCH[0];
    return { screen: 'Sketch', view: v.label, icon: v.icon };
  }
  if (tab === 'notebook') {
    const v = NOTEBOOK.find((x) => x.id === i.notebook) ?? NOTEBOOK[0];
    return { screen: 'Notebook', view: v.label, icon: v.icon };
  }
  const s = i.sections.find((x) => x.id === sectionShown(i));
  return s ? { screen: 'Settings', view: s.label, icon: 'gear' } : { screen: 'Settings', icon: 'gear' };
}

/** Where a row goes: the id for `showPhoneTab`, and for a Settings row the section to show. */
export function goTo(id: string): { show: string; section?: string } {
  return id.startsWith('settings:') ? { show: 'settings', section: id.slice('settings:'.length) } : { show: id };
}
