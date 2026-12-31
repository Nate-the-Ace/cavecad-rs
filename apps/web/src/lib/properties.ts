// Every setting an object exposes, classified, so that a selection of any objects can show the settings they have in
// common. A property is one named setting (a note, a left wall distance, a shot's tape, the benchmark mark...) with the
// objects it applies to, how to read it from one and how to write it to one. The properties of a selection are the ones
// that apply to EVERY object in it; a value the objects share is shown, one they differ in is VARIOUS, and a change is
// written to all of them. The list of properties is in `property-defs.ts` (it needs the engine); this file is the
// engine-free part, so it can be tested.

/** What sort of thing an object is: where its settings live. */
export type SubjectType = 'station' | 'shot' | 'drawn' | 'scan' | 'photo' | 'voice' | 'measure' | 'caver' | 'trip' | 'member' | 'scanpage' | 'sketch' | 'viewframe' | 'sectiongrid' | 'sheet' | 'halo' | 'layer';
/** A setting's value: a number (a length in metres, an angle in degrees), a switch, words, or nothing set. */
export type Value = number | boolean | string | null;
/** How a property is edited. `press` is a switch shown as a button that changes it each press (Flip side). `info` is
 * read-only words; `datetime` a date and time typed in the item's own zone; `cliptime` a time in a clip (`m:ss.s`); `date` a date (`YYYY-MM-DD`, empty clears); `team` people as chips
 * (`Prop.team`); `multi` a tick per option (`Prop.has`, `Prop.tick`). */
export type Control = 'length' | 'angle' | 'toggle' | 'press' | 'text' | 'note' | 'select' | 'range' | 'color' | 'info' | 'datetime' | 'cliptime' | 'date' | 'team' | 'multi';

/** One object in a selection, with what the engine says about it (read once, when the selection changes). */
export interface Subject<D = unknown> {
  type: SubjectType;
  id: string;
  data: D;
  /** Where it was picked: `sheet` for a line, symbol or word picked on a sheet in the Sheet panel; a working view
   *  (the Map, a Profile, a Cross Section) otherwise (unset or `map`). A drawn thing's own Look is set only on a sheet. */
  source?: PickSource;
}

/** Where a thing was picked: in a working view (`map`) or on a sheet (`sheet`). */
export type PickSource = 'map' | 'sheet';

/** The groups settings are listed under, in order (spec 2026-12-14-survey-drawn-registry decision 5: Name first, Lead
 * and Trip after Mark, the read-only Info last; spec 2026-12-14-trips-scans-registry decision 9: Team, Start, Page and
 * Fit after Trip; spec 2026-12-14-sheets-frames-registry decision 7: Frame, Sections, Paper, Shows, Title block and Halo
 * after Leader; spec 2026-12-23-layers-design: Layer after Note). */
export const GROUPS = ['Clip', 'Name', 'Note', 'Layer', 'Symbol', 'Line', 'Look', 'Text format', 'Leader', 'Frame', 'Sections', 'Paper', 'Shows', 'Title block', 'Halo', 'Dimensions', 'Measured', 'Flags', 'Mark', 'Lead', 'Trip', 'Team', 'Start', 'Page', 'Sketch', 'Fit', 'Scan', 'Photo', 'Voice note', 'Aim', 'By', 'Caver', 'Info'] as const;
export type Group = (typeof GROUPS)[number];

/** One person on a trip, as a team setting lists them. `written`: a name only written on the trip so far. */
export interface TeamPerson {
  caver: string;
  name: string;
  role: string;
  written: boolean;
}

/** One setting. */
export interface Prop<S extends Subject = Subject> {
  id: string;
  label: string;
  group: Group;
  control: Control;
  /** Smallest a length or a slider may be. */
  min?: number;
  /** Largest a slider may be, and its step. */
  max?: number;
  step?: number;
  /** Offer a "By Kind" choice that writes ''. */
  byKind?: boolean;
  /** How a slider's value reads (`×1.50`). */
  format?: (v: number) => string;
  /** The choices of a select, as [value, label] (read when the panel is drawn, so the list can follow the cave and the
   * picked things: a choice that fits only some of them is left out). */
  options?(subjects?: S[]): [string, string][];
  /** How the desktop ribbon draws it: `button` (a toggle as a button, pressed when on), `segmented` (a select as a
   * row of small buttons, one per choice). Plain controls when unset. */
  look?: 'button' | 'segmented';
  /** A button's face: an icon the ribbon knows (`landmark`, `flip`) drawn big with the label, or a few letters (`B`) drawn small. */
  face?: string;
  /** While a slider is dragged, the drawn line's style text with `v` applied (the views redraw it at once), or null. */
  preview?(s: S, v: Value): string | null;
  /** Several picked: change each by an amount instead of setting one value on all (times move by minutes, headings turn
   * by degrees), so their differences are kept. Gives `ok` or `error: ...`. */
  shift?(s: S, delta: number): string;
  /** The words for that change (`Shift all by`, `Turn all by`). */
  several?: string;
  /** A value a person must ask for before it can be typed (a photo with no bearing): the words shown, the button that
   * opens the field, and which objects it holds for. */
  gate?: { text: string; press: string; when(s: S): boolean };
  /** A note under the setting about the picked things as they are now (a time off its trip's date), with a fix to offer. */
  hint?(subjects: S[]): { text: string; fix?: { label: string; run(): string } } | null;
  /** A setting only one thing at a time may take (a station's Name): left out when several things are picked. */
  one?: true;
  /** Why this setting cannot be changed on that object now (a locked frame's Scale), or null. Greyed, with the reason
   * as its tooltip, when EVERY picked thing gives one (spec 2026-12-14-sheets-frames-registry decision 12). */
  disabled?(s: S): string | null;
  /** Kept under its group's All fields… on the desktop ribbon (a title block's less used fields); the phone lists it. */
  more?: true;
  /** Emptying the length field takes the value away (otherwise an emptied length field changes nothing). */
  clears?: true;
  /** What an empty text field follows, shown in its place (a linked title field: the notebook's words), or ''. */
  placeholder?(subjects: S[]): string;
  /** Several picked: one call that writes `v` to all of them (one engine call for every picked page). `writeAll` uses it when present. */
  writeMany?(subjects: S[], v: Value): string;
  /** Several picked: the words a read-only row shows for all of them together (`132 in all`) instead of the shared value or VARIOUS. */
  total?(subjects: S[]): string;
  /** What a change does, said before it is made: a warning icon beside the setting (its words as the tooltip; under it on the phone). */
  warn?(subjects: S[]): string;
  /** After a change went through: what it did in words ("Turned 46 bearings by +1.5°. Undo turns them back."), read from
   * the picked things as they were before it; '' for nothing to say. For a `multi` setting `v` is `+<option>` or `-<option>`. */
  done?(subjects: S[], v: Value): string;
  /** A `team` setting: the people on one thing, and putting one on or taking one off. */
  team?: { list(s: S): TeamPerson[]; add(s: S, who: { caver?: string; name?: string }): string; remove(s: S, caver: string): string };
  /** A `multi` setting: whether one thing holds `option` (one of `options`). */
  has?(s: S, option: string): boolean;
  /** A `multi` setting: ticks or unticks `option` on one thing. */
  tick?(s: S, option: string, on: boolean): string;
  /** Whether this setting exists for that object. */
  applies(s: S): boolean;
  /** The value now, or null when it is not set. */
  read(s: S): Value;
  /** Changes it; `ok` or `error: ...`. */
  write(s: S, v: Value): string;
}

/** The properties every one of `subjects` has, in the order of `props` (a one-only setting only when one is picked). None when there are no subjects. */
export function commonProps<S extends Subject>(subjects: S[], props: Prop<S>[]): Prop<S>[] {
  return subjects.length ? props.filter((p) => !(p.one && subjects.length > 1) && subjects.every((s) => p.applies(s))) : [];
}

const same = (a: Value, b: Value): boolean => (typeof a === 'number' && typeof b === 'number' ? Math.abs(a - b) < 1e-9 : a === b);

/** What a property reads for ONE thing that holds some of each (a line with some straight and some curved stretches): shown VARIOUS. */
export const MIXED = '\u0000various';

/** The value the subjects share, or `various` when they differ (or one of them holds some of each). */
export function sharedValue<S extends Subject>(subjects: S[], p: Prop<S>): { value: Value; various: boolean } {
  const vals = subjects.map((s) => p.read(s));
  const various = vals.some((v) => v === MIXED) || (vals.length > 0 && !vals.every((v) => same(v, vals[0])));
  return { value: various || vals.length === 0 ? null : vals[0], various };
}

/** Why a setting is greyed for these subjects: the first reason when every one of them gives one, else null. */
export function disabledWhy<S extends Subject>(subjects: S[], p: Prop<S>): string | null {
  if (!p.disabled || !subjects.length) return null;
  const why = subjects.map((s) => p.disabled!(s));
  return why.every((w) => !!w) ? why[0] : null;
}

/** Writes `v` to every subject that does not already hold it (in one call when the property has `writeMany`). Returns `ok`, or the last error. */
export function writeAll<S extends Subject>(subjects: S[], p: Prop<S>, v: Value): string {
  const todo = subjects.filter((s) => !same(p.read(s), v));
  if (p.writeMany) return todo.length ? p.writeMany(todo, v) : 'ok';
  let out = 'ok';
  for (const s of todo) {
    const r = p.write(s, v);
    if (r !== 'ok') out = r;
  }
  return out;
}

/** `writeAll`, and what the change did in words (`done`, read before the change) when it went through. */
export function applyAll<S extends Subject>(subjects: S[], p: Prop<S>, v: Value): { result: string; said: string } {
  const said = p.done && subjects.some((s) => !same(p.read(s), v)) ? p.done(subjects, v) : '';
  const result = writeAll(subjects, p, v);
  return { result, said: result === 'ok' ? said : '' };
}

/** How many of the picked things hold a `multi` setting's option. */
export function multiState<S extends Subject>(subjects: S[], p: Prop<S>, option: string): { on: number; of: number } {
  return { on: subjects.filter((s) => !!p.has?.(s, option)).length, of: subjects.length };
}

/** Ticks (or unticks) an option on every picked thing that does not hold it that way yet. `ok`, or the last error. */
export function tickAll<S extends Subject>(subjects: S[], p: Prop<S>, option: string, on: boolean): string {
  if (!p.tick || !p.has) return 'error: this setting has nothing to tick';
  let out = 'ok';
  for (const s of subjects) {
    if (p.has(s, option) === on) continue;
    const r = p.tick(s, option, on);
    if (r !== 'ok') out = r;
  }
  return out;
}

/** `tickAll`, and what it did in words (`done` with `+<option>` or `-<option>`). */
export function applyTick<S extends Subject>(subjects: S[], p: Prop<S>, option: string, on: boolean): { result: string; said: string } {
  const said = p.done && subjects.some((s) => !!p.has?.(s, option) !== on) ? p.done(subjects, `${on ? '+' : '-'}${option}`) : '';
  const result = tickAll(subjects, p, option, on);
  return { result, said: result === 'ok' ? said : '' };
}

/** One person across the picked things' teams: on how many of them, and their role (null when it differs). */
export interface TeamChip {
  caver: string;
  name: string;
  role: string | null;
  written: boolean;
  on: number;
  of: number;
}

/** Everyone on any picked thing's team, in the order first met. */
export function teamChips<S extends Subject>(subjects: S[], p: Prop<S>): TeamChip[] {
  const out: TeamChip[] = [];
  for (const s of subjects)
    for (const m of p.team?.list(s) ?? []) {
      const c = out.find((x) => x.caver === m.caver);
      if (!c) out.push({ caver: m.caver, name: m.name, role: m.role, written: m.written, on: 1, of: subjects.length });
      else {
        c.on += 1;
        c.written ||= m.written;
        if (c.role !== m.role) c.role = null;
      }
    }
  return out;
}

/** A name with case and spaces ignored (the rule of crates/cave-team `name_key` and lib/caver-index.ts `nameKey`). */
const personKey = (n: string): string => n.replace(/\s+/g, '').toLowerCase();

/** Puts a person on every picked thing's team that does not have them (by caver id, or by name). `ok`, or the last error. */
export function addToAll<S extends Subject>(subjects: S[], p: Prop<S>, who: { caver?: string; name?: string }): string {
  if (!p.team) return 'error: this setting has no team';
  let out = 'ok';
  for (const s of subjects) {
    const now = p.team.list(s);
    if (now.some((m) => (who.caver ? m.caver === who.caver : personKey(m.name) === personKey(who.name ?? '')))) continue;
    const r = p.team.add(s, who);
    if (r !== 'ok') out = r;
  }
  return out;
}

/** Takes a person off every picked thing's team that has them. `ok`, or the last error. */
export function removeFromAll<S extends Subject>(subjects: S[], p: Prop<S>, caver: string): string {
  if (!p.team) return 'error: this setting has no team';
  let out = 'ok';
  for (const s of subjects) {
    if (!p.team.list(s).some((m) => m.caver === caver)) continue;
    const r = p.team.remove(s, caver);
    if (r !== 'ok') out = r;
  }
  return out;
}

/** The properties grouped, in the order of `GROUPS`. */
export function byGroup<S extends Subject>(props: Prop<S>[]): { group: Group; props: Prop<S>[] }[] {
  return GROUPS.map((group) => ({ group, props: props.filter((p) => p.group === group) })).filter((g) => g.props.length > 0);
}

/** How a switch drawn as a button shows: pressed, not pressed, or half-pressed when the picked things differ. */
export function pressState(sv: { value: Value; various: boolean }): 'on' | 'off' | 'mixed' {
  return sv.various ? 'mixed' : sv.value === true ? 'on' : 'off';
}

/** True when the property shows its relative change: several things picked and it has one. */
export const relative = <S extends Subject>(subjects: S[], p: Prop<S>): boolean => subjects.length > 1 && !!p.shift;

/** Changes every subject by `delta` through the property's relative change. Returns `ok`, or the last error. */
export function shiftAll<S extends Subject>(subjects: S[], p: Prop<S>, delta: number): string {
  if (!p.shift) return 'error: this setting cannot be changed by an amount';
  let out = 'ok';
  for (const s of subjects) {
    const r = p.shift(s, delta);
    if (r !== 'ok') out = r;
  }
  return out;
}
