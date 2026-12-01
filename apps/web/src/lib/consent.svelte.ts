// Has this visitor accepted the current privacy policy? The gate (PolicyGate.svelte) reads this.
import { CONSENT_KEY, needsConsent, serializeConsent } from './consent';
import { POLICY_VERSION } from './policy';

const read = (): string | null => {
  try {
    return localStorage.getItem(CONSENT_KEY);
  } catch {
    return null;
  }
};

export const consent = $state({
  /** True until the current version is accepted: the gate covers the page. */
  needed: needsConsent(read(), POLICY_VERSION),
  /** True after Decline: the "needs your agreement" screen shows. */
  declined: false,
  /** False when the browser would not keep the acceptance (private mode): the visit goes on, the question comes back next time. */
  stored: true,
});

/** The visitor agreed. */
export function acceptPolicy() {
  try {
    localStorage.setItem(CONSENT_KEY, serializeConsent(POLICY_VERSION, new Date().toISOString()));
  } catch {
    consent.stored = false;
  }
  consent.needed = false;
  consent.declined = false;
}

/** The visitor declined. */
export const declinePolicy = () => (consent.declined = true);

/** Back from the declined screen to the policy. */
export const rereadPolicy = () => (consent.declined = false);
