// The running tutorial: which step, whether the skip question is up, whether the end card shows. Components/Tour.svelte draws it.
import { can } from './can.svelte';
import { versionSeen } from './consent';
import { phone } from './phone.svelte';
import { stepAfter, stepBefore, visibleSteps, type TourStep } from './tour';
import { click, find, runSetup, wallVisible } from './tour-ui';
import { LOOK_FROM, mapCommands } from './map-commands';
import { endTutorialLayout, tutorialLayout } from './workspace.svelte';

/** Bump to show the tutorial to everyone again (it starts by itself once per browser per version, including for people who used CaveCAD before it existed). */
export const TOUR_VERSION = '1';
const SEEN_KEY = 'cavecad.tour';
const readSeen = (): string | null => {
  try {
    return localStorage.getItem(SEEN_KEY);
  } catch {
    return null;
  }
};

export const tour = $state({
  /** False until this browser has been through (or skipped) the current tutorial: App.svelte starts it by itself. */
  seen: versionSeen(readSeen(), TOUR_VERSION),
  active: false,
  steps: [] as TourStep[],
  i: 0,
  /** "Skip the tutorial?" is showing. */
  confirming: false,
  /** The last step is done: the end card shows. */
  ended: false,
  /** A click on the highlighted button is being handled by the app; the overlay waits before moving on. */
  advancing: false,
  /** A short hint that replaces the step's own while it applies (a plain click placed a symbol at the default size). */
  nudge: '',
  /** Where the person dragged each step's popup to (by step id). */
  moved: {} as Record<string, { x: number; y: number }>,
});

const skip = (s: TourStep) => (s.skipWhen === 'wallVisible' && wallVisible()) || (s.skipWhen === 'noSelection' && !find('tab-context'));
/** Fits the Map to the cave a few times while `still()` holds: the Map may still be sizing to its cell, or the cave loading. */
const fitSoon = (still: () => boolean) => {
  for (const ms of [250, 800, 1600]) setTimeout(() => still() && mapCommands.fit?.(), ms);
};
/** Glides the Map, looking from the top (drawing works there), in to a stretch of passage to draw along, once the
 *  Wall click has settled (the step before fitted the whole cave, so this reads as a move in); placing a symbol
 *  frames the same stretch again, which leaves the view still when the person has not moved it. */
const zoomToDrawing = (still: () => boolean) => {
  setTimeout(() => {
    const box = still() ? mapCommands.drawingSection?.() : null;
    if (box) mapCommands.frame?.(box, { animate: true, from: LOOK_FROM.top });
  }, 150);
};
const arrive = () => {
  tour.nudge = '';
  const s = tour.steps[tour.i];
  if (s?.setup) runSetup(s.setup);
  if (s?.fit) {
    const i = tour.i;
    fitSoon(() => tour.active && tour.i === i);
  }
  if (s?.zoom === 'drawing') {
    const i = tour.i;
    zoomToDrawing(() => tour.active && tour.i === i);
  }
};

/** Starts the tutorial at step 1 (not on the phone layout, which gets its own). */
export function startTour() {
  if (phone.on) return;
  tour.steps = visibleSteps(can('server'));
  tour.i = 0;
  tour.confirming = false;
  tour.ended = false;
  tour.advancing = false;
  tour.moved = {};
  runSetup('clearSelection'); // Replay or Redo may start with a selection or a tool still active
  tutorialLayout(); // a clean grid of the panels the steps use; the person's own layout comes back when it ends
  fitSoon(() => tour.active);
  tour.active = true;
  arrive();
}

/** True on the last step this person will see (its Next button then says Finish). */
export const isLastStep = (): boolean => stepAfter(tour.steps, tour.i, skip) === null;

/** Moves to the next step, or to the end card after the last. */
export function nextStep() {
  const n = stepAfter(tour.steps, tour.i, skip);
  if (n === null) {
    tour.ended = true;
    return;
  }
  tour.i = n;
  arrive();
}

/** Moves back one step, putting the screen back as that step needs it. */
export function backStep() {
  tour.i = stepBefore(tour.steps, tour.i, skip);
  arrive();
}

export const askSkip = () => (tour.confirming = true);
export const keepGoing = () => (tour.confirming = false);

/** Stops the tutorial without counting it as seen (the layout became the phone's, which has its own tutorial later). */
export function stopTour() {
  endTutorialLayout();
  tour.active = false;
  tour.confirming = false;
  tour.ended = false;
}

/** The person finished or skipped the tutorial: it is remembered, so it does not start by itself again. */
export function skipNow() {
  stopTour();
  tour.seen = true;
  try {
    localStorage.setItem(SEEN_KEY, TOUR_VERSION);
  } catch {
    /* it starts again next visit */
  }
}

/** From the end card: back to the last step. */
export function backFromEnd() {
  tour.ended = false;
  arrive();
}

/** From the end card: the tutorial again from step 1. */
export function redoTour() {
  tour.ended = false;
  startTour();
}

/** The end card's button: put any tool down, go to Home, press New. */
export function startOwnCave() {
  skipNow();
  runSetup('clearSelection');
  setTimeout(() => {
    runSetup('homeTab');
    setTimeout(() => click('tool-New'), 150);
  }, 150);
}
