// Gates: reasons the phone app shows nothing but one blocking screen. Checked in order, the first that holds wins,
// so a later task adds its reason (sign-in) to GATES before `cave` and nothing else has to change.
// `currentGate` is pure: it takes the state explicitly so it can be tested. The shell tells the host (`app.gate`).

export type GateReason = 'login' | 'cave';
export interface Gate { reason: GateReason; message: string }
export interface GateState {
  /** False when sign-in is required and not done. There is no sign-in yet, so this is always true today. */
  signedIn: boolean;
  /** A cave is open. */
  caveOpen: boolean;
}

/** One check: returns the gate it raises, or null when it lets the person through. */
export type GateCheck = (s: GateState) => Gate | null;

/** In order: `login` first (its check arrives with the sign-in task), then `cave`. */
export const GATES: GateCheck[] = [
  (s) => (s.signedIn ? null : { reason: 'login', message: 'Sign in to continue' }),
  (s) => (s.caveOpen ? null : { reason: 'cave', message: 'Pick or start a cave to continue' }),
];

/** The first gate that holds, or null when everything is open. */
export function currentGate(s: GateState, checks: GateCheck[] = GATES): Gate | null {
  for (const c of checks) { const g = c(s); if (g) return g; }
  return null;
}

/** What goes to the host as `app.gate` (pure). */
export const gateMessage = (g: Gate | null): { locked: boolean; reason?: GateReason; message?: string } =>
  g ? { locked: true, reason: g.reason, message: g.message } : { locked: false };
