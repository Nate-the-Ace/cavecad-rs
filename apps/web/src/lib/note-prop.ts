// The Note: the property every thing in the cave has (not a viewframe, section grid, sheet or the rock halo: paper and view settings), so any mix of them shares at least a Note.
// Where each kind keeps it (the engine's stored fields; an old cave that has none reads as empty):
//  - a station: the note written on the shot (or trip start) that reaches it; a station nothing is written on keeps the
//    team's own note instead
//  - a shot: its note
//  - a symbol, text or callout: its words (the label drawn on the map)
//  - any other drawn line or area (wall, ledge, fill ...): its own note, apart from the words drawn on the map
//  - a placed scan or a scan page: the team's note on that page
//  - a station photo: its caption
//  - a voice note: its title
//  - a saved clip measurement: its label
//  - a caver (the Cavers panel): the note kept about them
// A trip and a trip member have no Note (spec 2026-12-14-trips-scans-registry decision 7).
// This file knows no engine (the engine comes in as `NoteIO`), so the rules are testable without the browser build.
import type { Prop, Subject } from './properties';

/** The engine calls the Note writes through. */
export interface NoteIO {
  setStationNote(source: string, text: string): string;
  setStationTeamNote(id: string, text: string): string;
  setLineText(id: string, text: string): string;
  setLineNote(id: string, text: string): string;
  setScanNote(path: string, text: string): string;
  scanNote(path: string): string;
  setPhotoCaption(id: string, text: string): string;
  setNoteTitle(id: string, text: string): string;
  setMeasureLabel(id: string, text: string): string;
  setCaverNote(id: string, text: string): string;
}

/** What the Note reads from each kind of subject (loaded with the selection). */
export interface NoteData {
  station?: { id: string; notes: { source: string; on?: string; text: string }[]; team_note: string };
  shot?: { note: string };
  drawn?: { kind: string; text: string; note: string };
  scan?: { path: string };
  photo?: { caption: string };
  voice?: { title: string };
  measure?: { label: string };
  caver?: { note: string };
}

/** A drawn kind whose words ARE its note: a symbol's label, a text, a callout. */
export type WordsKind = (kind: string) => boolean;

/** The page a scan's note is kept on: its path without the `|#n` piece mark. */
export const scanPage = (path: string): string => path.split('|#')[0];

/** Kinds with no Note: trips and members (spec 2026-12-14-trips-scans-registry decision 7), settings of paper and
 * view, not things in the cave (spec 2026-12-14-sheets-frames-registry), and layers (their own Note, lib/layer-props.ts). */
const NO_NOTE = new Set<string>(['trip', 'member', 'viewframe', 'sectiongrid', 'sheet', 'halo', 'layer']);

/** The Note property, reading and writing through `io`; `data` picks the part of a subject's data it needs. */
export function noteProp<S extends Subject>(io: NoteIO, data: (s: S) => NoteData, isWords: WordsKind): Prop<S> {
  const text = (v: unknown): string => String(v ?? '');
  return {
    id: 'note',
    label: 'Note',
    group: 'Note',
    control: 'note',
    applies: (s) => !NO_NOTE.has(s.type),
    read: (s) => {
      const d = data(s);
      if (s.type === 'station') return d.station!.notes[0]?.text ?? d.station!.team_note;
      if (s.type === 'shot') return d.shot!.note;
      if (s.type === 'measure') return d.measure!.label;
      if (s.type === 'photo') return d.photo!.caption;
      if (s.type === 'voice') return d.voice!.title;
      if (s.type === 'caver') return d.caver!.note;
      if (s.type === 'scan' || s.type === 'scanpage' || s.type === 'sketch') return io.scanNote(scanPage(d.scan!.path));
      return isWords(d.drawn!.kind) ? d.drawn!.text : d.drawn!.note;
    },
    write: (s, v) => {
      const d = data(s);
      if (s.type === 'station') return d.station!.notes.length ? io.setStationNote(d.station!.notes[0].source, text(v)) : io.setStationTeamNote(s.id, text(v));
      if (s.type === 'shot') return io.setStationNote(s.id, text(v));
      if (s.type === 'measure') return io.setMeasureLabel(s.id, text(v));
      if (s.type === 'photo') return io.setPhotoCaption(s.id, text(v));
      if (s.type === 'voice') return io.setNoteTitle(s.id, text(v));
      if (s.type === 'caver') return io.setCaverNote(s.id, text(v));
      if (s.type === 'scan' || s.type === 'scanpage' || s.type === 'sketch') return io.setScanNote(scanPage(d.scan!.path), text(v));
      return isWords(d.drawn!.kind) ? io.setLineText(s.id, text(v)) : io.setLineNote(s.id, text(v));
    },
  };
}

/** The notes of ONE picked station written on two or more shots, for the ribbon's which-shot list beside the Note
 * (spec 2026-12-13, decision 2). Empty for anything else: then the Note edits each one's first note. */
export function stationNoteChoices(subjects: { type: string; data: unknown }[]): { source: string; on: string; text: string }[] {
  if (subjects.length !== 1 || subjects[0].type !== 'station') return [];
  const notes = (subjects[0].data as { notes?: { source: string; on?: string; text: string }[] }).notes ?? [];
  return notes.length > 1 ? notes.map((n) => ({ source: n.source, on: n.on ?? '', text: n.text })) : [];
}
