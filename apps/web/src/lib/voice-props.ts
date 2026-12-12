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
