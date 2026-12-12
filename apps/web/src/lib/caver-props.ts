// The setting of a caver that is not its Note (a caver's Note is the note kept about them, see note-prop.ts): the name.
// Engine-free (the engine comes in as `CaverIO`), so the rule is testable without the browser build.
import type { Prop, Subject } from './properties';

/** The engine call the Name write goes through. */
export interface CaverIO {
  caverRename(id: string, name: string): string;
}
/** What the Name reads from a caver subject. */
export interface CaverData {
  name: string;
}

/** A caver's Name: a rename keeps the caver (its id), its trips and its note. */
export function caverNameProp<S extends Subject>(io: CaverIO, data: (s: S) => CaverData): Prop<S> {
  return {
    id: 'caver.name',
    label: 'Name',
    group: 'Caver',
    control: 'text',
    applies: (s) => s.type === 'caver',
    read: (s) => data(s).name,
    write: (s, v) => {
      const name = String(v ?? '').trim();
      return name ? io.caverRename(s.id, name) : 'error: a caver needs a name';
    },
  };
}

/** The engine call the photo By write goes through. */
export interface PhotoByIO {
  photoSetBy(ids: string[], caver: string): string;
}
/** What the By reads from a photo subject. */
export interface PhotoByData {
  by: string | null;
}

/** Who took a photo: a choice of the cave's cavers ('' for not known); several photos can be credited at once. */
export function photoByProp<S extends Subject>(io: PhotoByIO, data: (s: S) => PhotoByData, cavers: () => [string, string][]): Prop<S> {
  return {
    id: 'photo.by',
    label: 'By',
    group: 'Photo',
    control: 'select',
    options: () => [['', 'Not known'], ...cavers()],
    applies: (s) => s.type === 'photo',
    read: (s) => data(s).by ?? '',
    write: (s, v) => io.photoSetBy([s.id], String(v ?? '')),
  };
}

/** The engine call the voice note By write goes through. */
export interface NoteByIO {
  noteSetBy(ids: string[], caver: string): string;
}

/** Who recorded a voice note: a choice of the cave's cavers ('' for not known); several notes can be changed at once. */
export function noteByProp<S extends Subject>(io: NoteByIO, data: (s: S) => PhotoByData, cavers: () => [string, string][]): Prop<S> {
  return {
    id: 'voice.by',
    label: 'By',
    group: 'Voice note',
    control: 'select',
    options: () => [['', 'Not known'], ...cavers()],
    applies: (s) => s.type === 'voice',
    read: (s) => data(s).by ?? '',
    write: (s, v) => io.noteSetBy([s.id], String(v ?? '')),
  };
}
