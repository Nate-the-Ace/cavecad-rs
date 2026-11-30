// What the browser remembers about the privacy policy: which version was accepted, and when. Pure (no imports).

/** The localStorage key holding the accepted policy. */
export const CONSENT_KEY = 'cavecad.policy';

export interface Consent {
  version: string;
  at: string;
}

/** The stored acceptance, or null when there is none or it is not readable. */
export function parseConsent(raw: string | null): Consent | null {
  if (!raw) return null;
  try {
    const v = JSON.parse(raw);
    return v && typeof v.version === 'string' && typeof v.at === 'string' ? { version: v.version, at: v.at } : null;
  } catch {
    return null;
  }
}

/** True when this visitor has not accepted the current version (so the gate shows). */
export function needsConsent(raw: string | null, currentVersion: string): boolean {
  return parseConsent(raw)?.version !== currentVersion;
}

/** What to store when the visitor accepts. */
export function serializeConsent(version: string, at: string): string {
  return JSON.stringify({ version, at });
}

/** True when a stored plain version string (the landing's, the tutorial's) is the current one. Bump the constant to ask everyone again. */
export function versionSeen(raw: string | null, current: string): boolean {
  return raw === current;
}
