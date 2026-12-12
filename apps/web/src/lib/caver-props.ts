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
