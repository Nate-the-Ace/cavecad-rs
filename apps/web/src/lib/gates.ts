// Gates: reasons the phone layout offers nothing but one screen. They are checked in order and the first that holds
// wins: a cave must be open (only the Caves tab works until then). Sign-in is not a gate: CaveCAD works without an
// account. A later gate is one more entry in GATES. `currentGate` is pure so it can be tested (tests/gates.check.ts).

export type GateReason = 'cave';
export interface Gate {
  reason: GateReason;
  message: string;
}
export interface GateState {
  /** A cave is open. */
  caveOpen: boolean;
}

/** One check: the gate it raises, or null when it lets the person through. */
export type GateCheck = (s: GateState) => Gate | null;

/** In order: a cave. */
export const GATES: GateCheck[] = [(s) => (s.caveOpen ? null : { reason: 'cave', message: 'Pick or start a cave to continue' })];

/** The first gate that holds, or null when everything is open. */
export function currentGate(s: GateState, checks: GateCheck[] = GATES): Gate | null {
  for (const c of checks) {
    const g = c(s);
    if (g) return g;
  }
  return null;
}

/** The account phases of a signed-in member (also working offline on a stored pass). */
export const signedInPhase = (phase: string): boolean => phase === 'ready' || phase === 'offline' || phase === 'offline-expired';
