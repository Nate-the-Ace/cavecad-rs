// The first-run tutorial: its steps (what to point at, what to say) and how to move between them. Pure, no imports.
// The screen side is components/Tour.svelte; finding things on screen is lib/tour-ui.ts.
//
// A step's `target` is either `panel:<dock tab title>` (a dock panel, e.g. `panel:Map`) or a `data-tour` name put on
// an element in the app (e.g. `tab-Draw`, `tool-Wall`, `shelf-detail`).

/** Where the popup sits relative to its target (the popup must never cover what the person has to use). */
export type Place = 'below' | 'above' | 'side' | 'inside' | 'center' | 'corner' | 'shelf';

/** Things the tour does to the app so a step's target is on screen (when going back, or if the person wandered off). */
export type SetupName = 'openShelf' | 'drawTab' | 'homeTab' | 'openLinework' | 'endCommand' | 'clearSelection';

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
    text: 'Open opens the cave. New trip from… opens it and starts a fresh survey trip at an open end. Start empty (Close, if a cave is already open) puts the shelf away without opening a cave.',
  },
  {
    id: 'open', title: 'Open Pitfall Cave', target: 'shelf-open', click: true, hint: 'Pick Pitfall Cave, then click Open', place: 'shelf', setup: 'openShelf',
    text: 'Under Samples, pick Pitfall Cave, then click Open to see the rest of the screen.',
  },
  // ---- around the screen ----
  {
    id: 'welcome', title: 'Welcome to Pitfall Cave', target: 'panel:Map', next: true, place: 'center',
    text: 'A real sample cave, 71 stations. This is the Map: the cave seen from above. In a few clicks you will see where surveying and drawing happen.',
  },
  {
    id: 'notebook', title: 'Survey shots live in the Notebook', target: 'panel:Notebook', next: true, place: 'above',
    text: 'Each shot is a measured line: from station, to station, distance, compass, tilt. Type a new one at the bottom and a new leg appears on the Map.',
  },
  // ---- drawing ----
  {
    id: 'drawtab', title: 'Now, drawing', target: 'tab-Draw', click: true, hint: 'Click Draw', place: 'below',
    text: 'Survey lines are the skeleton. Walls and features are drawn on top. Open the Draw tab.',
  },
  {
    id: 'linework', title: 'Open the Linework tools', target: 'group-Linework', click: true, hint: 'Click Linework', place: 'side', setup: 'drawTab', skipWhen: 'wallVisible',
    text: 'Walls, ledges, pits and more are grouped here.',
  },
  {
    id: 'wall', title: 'Pick Wall', target: 'tool-Wall', click: true, hint: 'Click Wall', place: 'side', setup: 'openLinework',
    text: 'Wall draws the edge of the passage.',
  },
  {
    id: 'draw', title: 'Draw along the passage', target: 'panel:Map', completeWhen: 'mapStroke', next: true, escAdvances: true, hint: 'Press, drag along the passage, let go', place: 'corner',
    text: 'Press on the Map at the edge of the passage, drag along it and let go. The Wall tool puts itself down when you let go. Your first change makes your own copy of this sample.',
  },
  // ---- symbols ----
  {
    id: 'symbols-button', title: 'Symbols', target: 'tool-Symbols', click: true, hint: 'Click Symbols', place: 'below', setup: 'drawTab',
    text: 'Symbols are ready-made pictures for drips, pits, formations and other passage features. Open the Symbols panel.',
  },
  {
    id: 'symbols-panel', title: 'The Symbols panel', target: 'panel:Symbols', completeWhen: 'symbolArmed', next: true, hint: 'Click a symbol to arm it', place: 'above', setup: 'endCommand',
    text: 'Choose US (NSS) or International (UIS) with the two buttons at the top, then scroll the groups or type a name in Search symbols. Hover a symbol to see its full name, then click one: it stays highlighted while it is armed.',
  },
  {
    id: 'symbols-place', title: 'Place and scale it', target: 'panel:Map', completeWhen: 'symbolDragged', next: true, escAdvances: true, hint: 'Press, drag, then let go on the Map', place: 'corner',
    text: 'Press on the Map where the symbol goes, drag away from that point and let go. The distance you drag sets its size and the direction sets which way is up. (A plain click places it at the default size, pointing north.) Press Esc when you are done placing symbols.',
  },
  // ---- another view ----
  {
    id: 'profile', title: 'The same cave, from the side', target: 'panel:Profile', next: true, place: 'inside',
    text: 'The Profile shows depth along the passage. Anything you draw lives in the view you drew it in.',
  },
  // ---- multi-select ----
  {
    id: 'select', title: 'Select several things', target: 'panel:Map', completeWhen: 'multiSelected', next: true, hint: 'Click two or more stations on the Map', place: 'corner', setup: 'clearSelection', also: 'tab-context',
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

/** How far through the tour step `index` is, as a whole percent. */
export function progressPct(count: number, index: number): number {
  return count <= 0 ? 0 : Math.round(((index + 1) / count) * 100);
}
