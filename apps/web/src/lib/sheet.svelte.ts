// What a person has chosen for the sheet (paper, way up, scale, the words of the title block and which
// pieces to show). Kept on this machine, like the other view settings: the sheet is a way of printing
// the cave, not part of the cave.

import type { SheetOptions, SheetSetup } from './engine';
import type { Units } from './units';

const KEY = 'cavecad.sheet';

/** The quick sheet's settings: what goes to the engine, and whether to show the legend (its entry count goes to the
 *  engine as `legend` when the plan is made). */
export type SheetWants = SheetSetup & { showLegend: boolean };

const DEFAULT: SheetWants = { paper: 8, turned: 2, feetPerInch: 0, name: '', lines: [], title: true, bar: true, north: true, key: false, showLegend: false };

function saved(): SheetWants {
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) ?? 'null');
    if (raw && typeof raw === 'object') return { ...DEFAULT, ...raw };
  } catch {
    // nothing saved
  }
  return { ...DEFAULT };
}

/** The plot scales of the units the cave is shown in (1:500 in metric, 1" = 40 ft in imperial), plus the one in use (`keep`, feet per inch) when it is of the other kind. Used by every scale dropdown. */
export function orderedScales(scales: SheetOptions['scales'], units: Units, keep = 0): SheetOptions['scales'] {
  return scales.filter((s) => s.metric === (units === 'metric') || s.feet_per_inch === keep);
}

/** How a plot scale (feet per inch) reads in the units the cave is shown in: `1:1000` or `1" = 80 ft`. */
export function scaleText(feetPerInch: number, units: Units): string {
  if (units === 'metric') return `1:${Math.round(feetPerInch * 12)}`;
  return `1" = ${feetPerInch < 10 ? feetPerInch.toFixed(2) : feetPerInch.toFixed(0)} ft`;
}

// The paper follows the units the cave is shown in (ANSI B, 17 x 11 in, for feet; ISO A3 for metres) until the
// person picks one. Indexes into the engine's paper list.
const CHOSEN_KEY = 'cavecad.sheet.paperChosen';
const PAPER_FOR: Record<Units, number> = { imperial: 1, metric: 8 };
let paperChosen = (() => {
  try {
    return localStorage.getItem(CHOSEN_KEY) === '1';
  } catch {
    return false;
  }
})();

/** Puts the paper of the units on the sheet, unless the person has picked a paper themself. */
export function followUnits(units: Units) {
  if (!paperChosen && sheet.paper !== PAPER_FOR[units]) sheet.paper = PAPER_FOR[units];
}

/** The person picked a paper: it stays, whatever the units. */
export function choosePaper(index: number) {
  paperChosen = true;
  try {
    localStorage.setItem(CHOSEN_KEY, '1');
  } catch {
    // remembered for this visit
  }
  setSheet({ paper: index });
}

/** The sheet's settings (the units' paper by default, the cave's name in the title block). */
export const sheet = $state<SheetWants>(saved());

/** The stored sheet shown in the Sheet panel ('' for the quick sheet): Print and PNG save it, the Page group adds
 *  frames to it and the Show group's Legend follows it. */
export const sheetShown = $state({ id: '' });

/** Changes some of the settings and remembers them. */
export function setSheet(patch: Partial<SheetWants>) {
  Object.assign(sheet, patch);
  try {
    localStorage.setItem(KEY, JSON.stringify($state.snapshot(sheet)));
  } catch {
    // not remembered
  }
}

// Colour or black: kept apart from the sheet's other settings, which go to the engine.
export const INK_KEY = 'cavecad.sheet.colour';

/** Print the sheet in colour (each kind of thing in its map colour) or in black. Black by default. */
export const sheetInk = $state({
  colour: (() => {
    try {
      return localStorage.getItem(INK_KEY) === '1';
    } catch {
      return false;
    }
  })(),
});

/** Puts the kept colour-or-black choice on screen (the account sent a newer one). */
export function reloadSheetInk() {
  try {
    sheetInk.colour = localStorage.getItem(INK_KEY) === '1';
  } catch {
    // storage unavailable: keep what is showing
  }
}

/** Chooses colour or black for the sheet, and remembers it. */
export function setSheetColour(colour: boolean) {
  sheetInk.colour = colour;
  try {
    localStorage.setItem(INK_KEY, colour ? '1' : '0');
  } catch {
    // remembered for this visit
  }
}
