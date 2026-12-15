// The settings of a voice note that are not its Note (a voice note's Note is its title, see note-prop.ts): which station
// it is at, and its Text (what was said: the transcript the phone made on the device itself, editable). The Text applies
// only where this device makes transcripts or the note already has text, so a device that cannot shows nothing about a
// transcript. Engine-free (the engine comes in as `VoiceIO`), so the rules are testable without the browser build.
import type { Prop, Subject } from './properties';

/** The engine calls the writes go through. */
export interface VoiceIO {
  noteMove(ids: string[], station: string): string;
  setNoteText(id: string, text: string): string;
}
/** What the settings read from a voice-note subject. */
export interface VoiceData {
  station: string | null;
  text: string;
}

/** A voice note's Station: a choice of the cave's stations; a change moves the note there (and out of waiting for a label). */
export function voiceStationProp<S extends Subject>(io: VoiceIO, data: (s: S) => VoiceData, stations: () => [string, string][]): Prop<S> {
  return {
    id: 'voice.station',
    label: 'Station',
    group: 'Voice note',
    control: 'select',
    options: stations,
    applies: (s) => s.type === 'voice',
    read: (s) => data(s).station ?? '',
    write: (s, v) => (v ? io.noteMove([s.id], String(v)) : 'error: pick a station'),
  };
}

/** A voice note's Text. `transcribes`: this device makes transcripts on the device itself. */
export function voiceTextProp<S extends Subject>(io: VoiceIO, data: (s: S) => VoiceData, transcribes: () => boolean): Prop<S> {
  return {
    id: 'voice.text',
    label: 'Text',
    group: 'Voice note',
    control: 'note',
    applies: (s) => s.type === 'voice' && (transcribes() || data(s).text !== ''),
    read: (s) => data(s).text,
    write: (s, v) => io.setNoteText(s.id, String(v ?? '')),
  };
}

/** The engine call the Language write goes through. */
export interface LanguageIO {
  setNoteLanguage(id: string, lang: string): string;
}

/** A language tag in words (`fr-FR` → `French (France)`), or the tag itself where this device cannot name it. */
export function languageName(tag: string, locale?: string): string {
  try {
    return new Intl.DisplayNames(locale ? [locale] : undefined, { type: 'language' }).of(tag) ?? tag;
  } catch {
    return tag;
  }
}

/** The Language choices: the device's own first (''), then the languages this device transcribes in on the device, then
 *  any the cave's notes use that it cannot (named "not on this device": such a note keeps its text). */
export function languageChoices(device: string, here: string[], used: string[], locale?: string): [string, string][] {
  const out: [string, string][] = [['', `This device's (${languageName(device, locale)})`]];
  for (const l of here) out.push([l, languageName(l, locale)]);
  for (const l of [...new Set(used)].sort()) if (l && !here.includes(l)) out.push([l, `${languageName(l, locale)} (not on this device)`]);
  return out;
}

/** A voice note's transcript Language. A change does not touch the text: Transcribe again makes it anew. Shown where this
 *  device makes transcripts or the note already has a language. */
export function voiceLanguageProp<S extends Subject>(io: LanguageIO, data: (s: S) => { language: string }, transcribes: () => boolean, choices: () => [string, string][]): Prop<S> {
  return {
    id: 'voice.language',
    label: 'Language',
    group: 'Voice note',
    control: 'select',
    options: choices,
    applies: (s) => s.type === 'voice' && (transcribes() || data(s).language !== ''),
    read: (s) => data(s).language,
    write: (s, v) => io.setNoteLanguage(s.id, String(v ?? '')),
  };
}
