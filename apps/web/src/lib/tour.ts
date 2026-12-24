// The first-run tutorial: its steps (what to point at, what to say) and how to move between them. Pure, no imports.
// The screen side is components/Tour.svelte; finding things on screen is lib/tour-ui.ts.
//
// A step's `target` is either `panel:<dock tab title>` (a dock panel, e.g. `panel:Map`) or a `data-tour` name put on
// an element in the app (e.g. `tab-Draw`, `tool-Wall`, `shelf-detail`).

/** Where the popup sits relative to its target (the popup must never cover what the person has to use). */
export type Place = 'below' | 'above' | 'side' | 'inside' | 'center' | 'corner' | 'shelf';

/** Things the tour does to the app so a step's target is on screen (when going back, or if the person wandered off). */
export type SetupName = 'openShelf' | 'drawTab' | 'homeTab' | 'openLinework' | 'endCommand' | 'clearSelection' | 'showMap' | 'showNotebook' | 'showScans' | 'showProfile';

/** Conditions that end a step by themselves, watched while it shows. */
/** 'mapStroke' = a drag on the Map that changes the drawing (the Wall tool); 'symbolDragged' = the same, at least 24 px long (place and scale a symbol). Both put the tool down on release. */
export type CompleteName = 'multiSelected' | 'symbolArmed' | 'symbolDragged' | 'mapStroke';

export interface TourStep {
  id: string;
  title: string;
  /** One text for everyone, or wording for free visitors and for invited members. */
  text: string | { free: string; member: string };
  target: string;
  /** A read-only step: the Next button moves on. */
  next?: boolean;
  /** The person must click the target; the click moves on. */
  click?: boolean;
  /** With `click`: the element whose click moves on, when it is not the lit target (the Pitfall row inside the lit cave list). */
  clickTarget?: string;
  /** While this step shows, only this cave (a shelf pick id, e.g. `sample:pitfall`) can be picked on the cave shelf: the rest are greyed out. */
  lockShelfTo?: string;
  /** Moves on by itself when this becomes true (a Next button is also shown, in case). */
  completeWhen?: CompleteName;
  /** Pressing Esc (putting the tool down) moves on. */
  escAdvances?: boolean;
  /** A second thing to ring while this step shows (it only appears once the person acts): the ribbon's contextual tab on the multi-select step. */
  also?: string;
  /** More things to include in the highlight, as one box with the target (the ribbon's body beside its tab, so the tab AND its contents are lit). The popup then sits under the whole box. */
  union?: string[];
  /** The target is a ribbon tab: switch the ribbon to it (and keep it there) while this step shows, so the person sees its contents. */
  activate?: boolean;
  /** Pulse the highlight even though nothing has to be clicked (draws the eye to where the person should look). */
  pulse?: boolean;
  /** A short instruction shown in a blue strip, e.g. "Click Draw". */
  hint?: string;
  place?: Place;
  /** Shown to invited members only. */
  member?: boolean;
  setup?: SetupName;
  /** The step is about the Map: fit the Map to the cave when the step shows. */
  fit?: boolean;
  /** The step is about drawing on the Map: glide the Map (in the Top view) in to a stretch of passage when the step shows
   *  (the same stretch every time, so a later step brings back the view a person panned away from). */
  zoom?: 'drawing';
  /** Left out when this holds: 'wallVisible' = the Linework tools are already out on a wide ribbon; 'noSelection' = nothing is selected, so there is no Selection tab to point at. */
  skipWhen?: 'wallVisible' | 'noSelection';
}

export const STEPS: TourStep[] = [
  // ---- the cave shelf ----
  {
    id: 'shelf', title: 'This is your cave shelf', target: 'shelf', next: true, place: 'shelf', setup: 'openShelf',
    text: {
      free: 'Every cave you work on is kept here, on this device. It opens at startup so you can pick up where you left off. Let us look at its parts.',
      member: 'Every cave you work on is kept here, and synced to the CaveCAD server so it also opens on your other devices. It opens at startup so you can pick up where you left off. Let us look at its parts.',
    },
  },
  {
    id: 'find', title: 'Find a cave', target: 'shelf-rail', next: true, place: 'shelf', setup: 'openShelf',
    text: {
      free: 'Search at the top, then pick from the list. Your own caves come first, then the Samples. A Sample is a practice cave: your first change makes your own copy.',
      member: 'Search at the top, then pick from the list. Your own caves come first, then the Samples. A Sample is a practice cave: your first change makes your own copy. Caves from your other devices, and caves other people shared with you, are listed here too.',
    },
  },
  {
    id: 'server', title: 'Caves on the server', target: 'shelf-list', next: true, place: 'shelf', setup: 'openShelf', member: true,
    text: 'A cave listed under "On your other devices" is on the CaveCAD server but not on this computer yet. Opening it fetches it and keeps a copy here. A cave shared with you shows the owner\'s name, and "watching" if you can look but not edit. One that says "still coming over" opens by itself when the device that has it comes online.',
  },
  {
    id: 'about', title: 'About the cave you picked', target: 'shelf-detail', next: true, place: 'shelf', setup: 'openShelf',
    text: 'How much is surveyed, how many stations and trips, and how well the loops close. Open ends are where surveying can continue. Each row is one trip: a survey session with its shots.',
  },
  {
    id: 'start', title: 'Start something new', target: 'shelf-new', next: true, place: 'shelf', setup: 'openShelf',
    text: 'New cave… begins a blank cave. Import file… brings one in from a file.',
  },
  {
    id: 'buttons', title: 'What the buttons do', target: 'shelf-foot', next: true, place: 'shelf', setup: 'openShelf',
    text: 'The buttons beside the cave\'s name act on it. Open opens the cave. New trip opens it and starts a fresh survey trip (pick an open end first and it reads New trip from…). Download a copy saves one of your own caves as a file. Start empty (Close, if a cave is already open) puts the shelf away without opening a cave. The rest, such as Back up all caves and Remove, is under More.',
  },
  {
    id: 'pick', title: 'Pick Pitfall Cave', target: 'shelf-list', also: 'shelf-sample-pitfall', clickTarget: 'shelf-sample-pitfall', click: true, hint: 'Click Pitfall Cave', place: 'shelf', setup: 'openShelf', lockShelfTo: 'sample:pitfall',
    text: 'For this tour we will use Pitfall Cave, one of the Samples. Click it in the list.',
  },
  {
    id: 'open', title: 'Open Pitfall Cave', target: 'shelf-open', click: true, hint: 'Click Open', place: 'shelf', setup: 'openShelf', lockShelfTo: 'sample:pitfall',
    text: 'Now click Open to see the rest of the screen.',
  },
  // ---- around the screen ----
  {
    id: 'welcome', fit: true, title: 'Welcome to Pitfall Cave', target: 'panel:Map', next: true, place: 'center', setup: 'showMap', also: 'tab-panel-map',
    text: 'A real sample cave, 71 stations. This is the Map: the cave seen from above. Its settings are in the Map tab on the ribbon; each panel has its own, shown while you work in that panel. In a few clicks you will see where surveying and drawing happen.',
  },
  {
    id: 'notebook', title: 'Survey shots live in the Notebook', target: 'panel:Notebook', next: true, place: 'above', setup: 'showNotebook',
    text: 'Each shot is a measured line: from station, to station, distance, compass, tilt. Type a new one at the bottom and a new leg appears on the Map.',
  },
  // ---- scans ----
  {
    id: 'scans-button', title: 'Your scanned pages', target: 'notebook-scans', click: true, hint: 'Click Scans', place: 'below', setup: 'showNotebook',
    text: 'Field-book pages and sketches from the cave go in the Scans panel, next to the notes they belong to. Open it from the Notebook\'s tab on the ribbon.',
  },
  {
    id: 'scans-add', title: 'Add scans', target: 'scans-add', next: true, place: 'below', setup: 'showScans',
    text: {
      free: 'Add scans… takes pictures or PDFs, or a whole folder of them. You can also drop files on the panel. They are kept with the cave in this browser and go inside its file when you save it. Once a page is matched to stations, it goes with the trips that surveyed them.',
      member: 'Add scans… takes pictures or PDFs, or a whole folder of them. You can also drop files on the panel. They are kept with the cave on the CaveCAD server, so your other devices and anyone you share the cave with see them too. Once a page is matched to stations, it goes with the trips that surveyed them.',
    },
  },
  {
    id: 'scans-align', title: 'Put the page on the Map', target: 'scans-align', next: true, place: 'below', setup: 'showScans',
    text: 'Align under map matches spots on the page to stations. Click a station mark on the scan, then click the same station on the Map (or choose it from the list). Two matches place the page under the Map, and the page now goes with the trips of the stations you matched (Pitfall Cave has no scans, so this button wakes up once you add one); with three or more you can choose how it fits: Rigid, Stretch or Rubber sheet. Click Done (or press Esc) when it lines up, and trace over it with the Draw tools.',
  },
  // ---- drawing ----
  {
    id: 'drawtab', fit: true, title: 'Now, drawing', target: 'tab-Draw', click: true, hint: 'Click Draw', place: 'below',
    text: 'Survey lines are the skeleton. Walls and features are drawn on top. Open the Draw tab.',
  },
  {
    id: 'linework', fit: true, title: 'Open the Linework tools', target: 'group-Linework', click: true, hint: 'Click Linework', place: 'side', setup: 'drawTab', skipWhen: 'wallVisible',
    text: 'Walls, ledges, pits and more are grouped here.',
  },
  {
    id: 'wall', fit: true, title: 'Pick Wall', target: 'tool-Wall', click: true, hint: 'Click Wall', place: 'side', setup: 'openLinework',
    text: 'Wall draws the edge of the passage.',
  },
  {
    id: 'draw', zoom: 'drawing', title: 'Draw along the passage', target: 'panel:Map', completeWhen: 'mapStroke', next: true, escAdvances: true, hint: 'Press, drag along the passage, let go', place: 'corner',
    text: 'Press on the Map at the edge of the passage, drag along it and let go. The Wall tool puts itself down when you let go. Your first change makes your own copy of this sample.',
  },
  // ---- symbols ----
  {
    id: 'symbols-button', title: 'Symbols', target: 'tool-Symbols', click: true, hint: 'Click Symbols', place: 'below', setup: 'drawTab',
    text: 'Symbols are ready-made pictures for drips, pits, formations and other passage features. Open the Symbols panel.',
  },
  {
    id: 'symbols-panel', title: 'The Symbols panel', target: 'panel:Symbols', completeWhen: 'symbolArmed', next: true, hint: 'Click a symbol to arm it', place: 'above', setup: 'endCommand',
    text: 'Type a name in Search symbols, or choose US (NSS) or International (UIS) with the two buttons under it and scroll the groups. Click a symbol: it stays highlighted while it is armed.',
  },
  {
    id: 'symbols-place', zoom: 'drawing', title: 'Place and scale it', target: 'panel:Map', completeWhen: 'symbolDragged', next: true, escAdvances: true, hint: 'Press, drag, then let go on the Map', place: 'corner',
    text: 'Press on the Map where the symbol goes, drag away from that point and let go. The distance you drag sets its size and the direction sets which way is up. (A plain click places it at the default size, pointing north.) Press Esc when you are done placing symbols.',
  },
  // ---- another view ----
  {
    id: 'profile', title: 'The same cave, from the side', target: 'panel:Profile', next: true, place: 'inside', setup: 'showProfile',
    text: 'The Profile shows depth along the passage. Anything you draw lives in the view you drew it in.',
  },
  // ---- multi-select ----
  {
    id: 'select', zoom: 'drawing', title: 'Select several things', target: 'panel:Map', completeWhen: 'multiSelected', next: true, hint: 'Click two or more stations on the Map', place: 'corner', setup: 'clearSelection', also: 'tab-context',
    text: 'Click a survey station on the Map to select it, then click more to add them to the selection. Shift-click a selected one to take it out. Esc clears the selection. Ctrl/Cmd+A selects everything in the view you used last.',
  },
  {
    id: 'selection-tab', title: 'Change them all at once', target: 'tab-context', union: ['ribbon-body'], next: true, pulse: true, activate: true, place: 'below', skipWhen: 'noSelection',
    text: 'This tab holds the settings your selection shares. Change one and it applies to every selected item. A setting that differs between them reads VARIOUS. Press Esc to clear the selection.',
  },
  // ---- members ----
  {
    id: 'rooms', title: 'Work on a cave together', target: 'tool-Rooms', next: true, place: 'below', setup: 'homeTab', member: true,
    text: "A cave's room is how you share it: only people you give a seat in it can open the cave, and you can edit it together at the same time. Open Rooms from the Home tab to manage who is in.",
  },
];

/** The steps this person sees: member-only steps are left out for everyone else. */
export function visibleSteps(member: boolean, all: TourStep[] = STEPS): TourStep[] {
  return all.filter((s) => !s.member || member);
}

/** A step's text in the wording for this person. */
export function textOf(step: TourStep, member: boolean): string {
  return typeof step.text === 'string' ? step.text : member ? step.text.member : step.text.free;
}

/** The index of the next step to show after `from`, skipping those `skip` says to leave out, or null after the last. */
export function stepAfter(steps: TourStep[], from: number, skip: (s: TourStep) => boolean): number | null {
  for (let i = from + 1; i < steps.length; i++) if (!skip(steps[i])) return i;
  return null;
}

/** The index of the step before `from` that is not skipped; stays at 0 (the first step is never skipped). */
export function stepBefore(steps: TourStep[], from: number, skip: (s: TourStep) => boolean): number {
  for (let i = from - 1; i > 0; i--) if (!skip(steps[i])) return i;
  return 0;
}

/** A box on screen, in px. */
export interface Box { left: number; top: number; right: number; bottom: number }

/** How many square px two boxes share. */
export function overlapArea(a: Box, b: Box): number {
  return Math.max(0, Math.min(a.right, b.right) - Math.max(a.left, b.left)) * Math.max(0, Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top));
}

/**
 * Where the popup (pw x ph) goes so it covers as little of the lit box `lit` as it can: the step's own spot `pref` if that is clear,
 * else beside the box on the side with the most room (right, left, below or above), kept inside the window (vw x vh, 8 px margin).
 * When every spot covers some of it, the one that covers least wins.
 */
export function placeClear(pref: { x: number; y: number }, lit: Box, pw: number, ph: number, vw: number, vh: number, gap = 14): { x: number; y: number } {
  const clamp = (p: { x: number; y: number }) => ({ x: Math.max(8, Math.min(p.x, vw - pw - 8)), y: Math.max(8, Math.min(p.y, vh - ph - 8)) });
  const midX = (lit.left + lit.right) / 2 - pw / 2;
  const midY = (lit.top + lit.bottom) / 2 - ph / 2;
  const sides = [
    { room: vw - lit.right, p: { x: lit.right + gap, y: midY } },
    { room: lit.left, p: { x: lit.left - gap - pw, y: midY } },
    { room: vh - lit.bottom, p: { x: midX, y: lit.bottom + gap } },
    { room: lit.top, p: { x: midX, y: lit.top - gap - ph } },
  ].sort((a, b) => b.room - a.room);
  let best = clamp(pref);
  const covers = (p: { x: number; y: number }) => overlapArea({ left: p.x, top: p.y, right: p.x + pw, bottom: p.y + ph }, lit);
  let least = covers(best);
  for (const s of sides) {
    if (least === 0) break;
    const p = clamp(s.p);
    const c = covers(p);
    if (c < least) [best, least] = [p, c];
  }
  return best;
}

/** How far through the tour step `index` is, as a whole percent. */
export function progressPct(count: number, index: number): number {
  return count <= 0 ? 0 : Math.round(((index + 1) / count) * 100);
}
