// Builds the sheet for the cave that is open and turns it into a picture to save or print.

import { cave, changed } from './cave.svelte';
import { engine, type Pt, type Scene, type SheetPlan, type ProfileSketch3d, type SheetPassage, type LegendEntry, type ProfileScene, type RenderedSheet } from './engine';
import { layerOf, looks } from './ink';
import { printedLegend } from './frame-layers';
import { drawSheet, drawStoredSheet, type SheetExtras } from './sheet-draw';
import { geometryKey, needsPassage, TEXTURE_SEED, type PassageArt } from './sheet-passage-draw';
import { sheet, sheetInk, sheetShown } from './sheet.svelte';

/** The words for the title block's first line: what was typed, else the file's name made readable. */
export function sheetName(): string {
  if (sheet.name.trim()) return sheet.name.trim();
  const base = cave.fileName.replace(/\.[^.]+$/, '').replace(/[-_]+/g, ' ').trim();
  return base.replace(/\b\w/g, (c) => c.toUpperCase());
}

/** The passage floor last read, by the survey's shape: it takes tens of milliseconds, so once per change to it. */
let floor: { key: string; p: SheetPassage | null } | null = null;

/** How the sheet draws the passage (the cave's sheet look, its floor when the look needs it, the units). `scene` is
 * the scene the sheet draws (read here when not given). */
export function passageArt(scene?: Scene): PassageArt | null {
  let look;
  try {
    look = engine.sheetLook();
  } catch {
    return null;
  }
  let passage: SheetPassage | null = null;
  if (needsPassage(look)) {
    const key = `${cave.opened}|${cave.adjusted}|${geometryKey(scene ?? engine.scene(cave.adjusted))}`;
    if (floor?.key !== key) {
      let p: SheetPassage | null = null;
      try {
        p = engine.sheetPassage(cave.adjusted); // no filter, as the scene the sheet draws
      } catch {
        p = null;
      }
      floor = { key, p };
    }
    passage = floor.p;
  }
  return { look, passage, units: cave.units, seed: TEXTURE_SEED };
}

/** Legends, profile bands and the survey built without some trips, read by cave revision: each once per change. */
let extrasCache: {
  key: string;
  legends: Map<string, LegendEntry[]>;
  bands: Map<string, ProfileScene | null>;
  without: Map<string, { walls: Pt[][]; art: PassageArt | null }>;
} | null = null;
function cacheNow() {
  const key = `${cave.opened}|${cave.version}|${cave.adjusted}`;
  if (extrasCache?.key !== key) extrasCache = { key, legends: new Map(), bands: new Map(), without: new Map() };
  return extrasCache;
}

/** The survey walls in plan and the sheet's passage built without `trips` (a frame's trip overrides, or a print's
 *  Plot off: survey walls have no id of their own), kept until the cave changes. */
export function surveyWithout(trips: string[]): { walls: Pt[][]; art: PassageArt | null } {
  const c = cacheNow();
  const key = trips.join(',');
  let w = c.without.get(key);
  if (!w) {
    let walls: Pt[][] = [];
    let art: PassageArt | null = null;
    try {
      walls = engine.sheetSurveyWithout(cave.adjusted, trips);
      const look = engine.sheetLook();
      art = { look, passage: needsPassage(look) ? engine.sheetPassageWithout(cave.adjusted, trips) : null, units: cave.units, seed: TEXTURE_SEED };
    } catch {
      art = null;
    }
    w = { walls, art };
    c.without.set(key, w);
  }
  return w;
}

/** A run's profile band built without `trips`, kept until the cave changes. */
export function profileWithout(run: string, trips: string[]): ProfileScene | null {
  const c = cacheNow();
  const key = `${run}\u0000${trips.join(',')}`;
  if (!c.bands.has(key)) {
    let b: ProfileScene | null = null;
    try {
      b = engine.sheetBandWithout(run, cave.adjusted, trips);
    } catch {
      b = null;
    }
    c.bands.set(key, b);
  }
  return c.bands.get(key) ?? null;
}

/** A sheet's legend entries ('' the quick sheet's, from the whole map), kept until the cave changes. */
export function legendFor(id: string): LegendEntry[] {
  const c = cacheNow();
  let e = c.legends.get(id);
  if (!e) {
    try {
      e = engine.sheetLegend(id);
    } catch {
      e = [];
    }
    c.legends.set(id, e);
  }
  return e;
}

/** A run's extended profile band for a profile frame ('' the longest run), kept until the cave changes. */
export function profileFor(run: string): ProfileScene | null {
  const c = cacheNow();
  if (!c.bands.has(run)) {
    let b: ProfileScene | null = null;
    try {
      b = engine.profileBand(run, cave.adjusted);
    } catch {
      b = null;
    }
    c.bands.set(run, b);
  }
  return c.bands.get(run) ?? null;
}

/** A stored sheet drawn by the engine, with its legend's entry count from the cached legend (so drawing, and each
 * paint of a drag, never makes the engine read the whole map for it). */
export function storedRender(id: string): RenderedSheet | null {
  return engine.sheetRender(id, legendFor(id).length);
}

/** Whether the stored sheet `id` has the piece `kind` (read fresh). */
export function storedHasPiece(id: string, kind: string): boolean {
  return !!engine.sheetsList().find((d) => d.id === id)?.pieces.some((p) => p.kind === kind);
}

/** Puts a piece on the shown stored sheet or takes it off through the engine's one door (one undo step in Sheets,
 * nothing when it is already so). Returns `ok` or `error: ...`; `ok` with no stored sheet shown. */
export function setShownPiece(kind: 'key' | 'legend', on: boolean): string {
  const id = sheetShown.id;
  if (!id || storedHasPiece(id, kind) === on) return 'ok';
  const r = engine.sheetSetPiece(id, kind, on);
  if (r === 'ok') changed();
  return r;
}

/** What a sheet draws beyond the map: its legend's entries and its profile frames' bands. */
export function sheetExtras(id: string): SheetExtras {
  return { legend: legendFor(id), profile: profileFor, without: surveyWithout, profileWithout };
}

/** Everything the sheet needs, read fresh from the engine. */
export function currentSheet(): { plan: SheetPlan; scene: Scene; lines: ProfileSketch3d[]; art: PassageArt | null; extras: SheetExtras } {
  const scene = engine.scene(cave.adjusted);
  const b = scene.bounds;
  const [w, h] = b ? [b[3] - b[0], b[4] - b[1]] : [1, 1];
  const extras = sheetExtras('');
  const { showLegend, ...wants } = sheet;
  const plan = engine.sheetPlan(w, h, { ...wants, name: sheetName(), legend: showLegend ? (extras.legend?.length ?? 0) : 0 });
  return { plan, scene, lines: engine.mapLines(cave.adjusted), art: passageArt(scene), extras };
}

/** The stored sheet shown in the Sheet panel ('' for the quick sheet): Print and PNG save what is shown. */
export const shownSheet = sheetShown;

/** The paper of what Print and PNG save, inches. */
function paperSize(): [number, number] {
  const r = shownSheet.id ? storedRender(shownSheet.id) : null;
  if (r) return [r.w, r.h];
  const { plan } = currentSheet();
  return [plan.w, plan.h];
}

/** The sheet drawn at `dpi` dots per inch on a new canvas, to print (print, PDF and a saved picture leave out what does
 *  not plot; the Sheet panel's preview draws it). */
export function renderSheet(dpi: number, printing = true): HTMLCanvasElement {
  const { plan, scene, lines, art, extras: quick } = currentSheet();
  const noplot = printing ? engine.sheetNoPlot() : undefined;
  const extras: SheetExtras = { ...quick, legend: noplot ? printedLegend(quick.legend ?? [], true, noplot, (k) => layerOf(k)) : quick.legend, printing, noplot };
  // printed, the legend leaves out kinds whose layer does not plot (and is sized for what it lists)
  const printed = (id: string) => (noplot ? printedLegend(legendFor(id), true, noplot, (k) => layerOf(k)) : legendFor(id));
  const stored = shownSheet.id ? engine.sheetRender(shownSheet.id, printed(shownSheet.id).length) : null;
  if (stored) {
    // a stored sheet: its viewframes, each with its own map
    const c = document.createElement('canvas');
    c.width = Math.round(stored.w * dpi);
    c.height = Math.round(stored.h * dpi);
    const g = c.getContext('2d');
    if (g) drawStoredSheet(g, stored, scene, lines, dpi, looks({ pxPerMm: dpi / 25.4 }, true), '', sheetInk.colour, (station) => engine.sectionAt(true, station, false), art, { ...sheetExtras(shownSheet.id), legend: printed(shownSheet.id), printing, noplot });
    return c;
  }
  const c = document.createElement('canvas');
  c.width = Math.round(plan.w * dpi);
  c.height = Math.round(plan.h * dpi);
  const g = c.getContext('2d');
  if (g) drawSheet(g, plan, scene, lines, dpi, looks({ pxPerMm: dpi / 25.4 }, true), sheetInk.colour, art, extras); // on paper, a millimetre is a millimetre whatever the ground
  return c;
}

/** Saves the sheet as a PNG picture at 200 dots per inch. */
export function downloadSheet(): string {
  const c = renderSheet(200);
  const a = document.createElement('a');
  a.href = c.toDataURL('image/png');
  a.download = cave.fileName.replace(/\.[^.]+$/, '') + '-sheet.png';
  a.click();
  return `Saved ${a.download}`;
}

/** Opens the print dialog for the sheet (choose "Save as PDF" there for a PDF), on the right paper size. */
export function printSheet(): string {
  const [pw, ph] = paperSize();
  const plan = { w: pw, h: ph };
  const url = renderSheet(150).toDataURL('image/png');
  const f = document.createElement('iframe');
  f.style.cssText = 'position:fixed;width:0;height:0;border:0;right:0;bottom:0';
  document.body.appendChild(f);
  const d = f.contentDocument;
  if (!d) return 'Could not open the print dialog.';
  d.open();
  d.write(`<!doctype html><title>Sheet</title><style>@page{size:${plan.w}in ${plan.h}in;margin:0}html,body{margin:0}img{width:${plan.w}in;height:${plan.h}in;display:block}</style><img src="${url}">`);
  d.close();
  const img = d.querySelector('img');
  const go = () => {
    f.contentWindow?.focus();
    f.contentWindow?.print();
    setTimeout(() => f.remove(), 60_000);
  };
  if (img && !img.complete) img.onload = go;
  else go();
  return 'Print dialog opened.';
}
