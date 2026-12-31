// A sketch's settings as registry properties (Trim & Place, spec 2026-12-31-trim-and-place-design): what it is, whether
// it is complete, and the turn a person gave one that is placed on a single station. Its fit and look are the ones every
// placed scan has (lib/scan-props.ts). Engine-free (the engine comes in as `SketchIO`), checked in tests/place.check.ts.
import type { ScanSketch } from './engine';
import type { Prop, Subject } from './properties';

export interface SketchIO {
  setKind(id: string, kind: 'plan' | 'profile' | 'section'): string;
  setDone(id: string, done: boolean): string;
  setTurn(id: string, turn: number): string;
}

export function sketchProps<S extends Subject>(io: SketchIO, of: (s: S) => ScanSketch): Prop<S>[] {
  const is = (s: S) => s.type === 'sketch';
  /** Turned by hand only while it is a guess: a second station settles which way it goes. */
  const loose = (s: S) => is(s) && of(s).kind === 'plan' && of(s).state.state === 'estimated';
  return [
    {
      id: 'sketch.kind',
      label: 'Is a',
      group: 'Sketch',
      control: 'select',
      look: 'segmented',
      options: () => [
        ['plan', 'Plan'],
        ['profile', 'Profile'],
        ['section', 'Cross Section'],
      ],
      applies: is,
      read: (s) => of(s).kind,
      write: (s, v) => (v === 'plan' || v === 'profile' || v === 'section' ? io.setKind(of(s).id, v) : 'error: choose what it is'),
    },
    {
      id: 'sketch.done',
      label: 'Complete',
      group: 'Sketch',
      control: 'toggle',
      applies: is,
      disabled: (s) => (of(s).ready || of(s).done ? null : 'Not enough to place it yet'),
      read: (s) => of(s).done,
      write: (s, v) => (v && !of(s).ready ? 'error: not enough to place it yet' : io.setDone(of(s).id, !!v)),
    },
    {
      id: 'sketch.turn',
      label: 'Turn',
      group: 'Sketch',
      control: 'angle',
      applies: loose,
      read: (s) => Math.round((of(s).turn * 1800) / Math.PI) / 10,
      write: (s, v) => io.setTurn(of(s).id, ((Number(v) || 0) * Math.PI) / 180),
    },
  ];
}
