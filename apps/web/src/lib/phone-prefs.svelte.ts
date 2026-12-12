// Phone preferences: Settings > Sketch's symbol standard the phone picker shows (the same stored key the desktop Symbols
// panel reads) and whether the Sketch screen shows the live shot strip at all, and Settings > Survey's hold to talk for
// voice notes (which follows the account, lib/account-sync.svelte.ts). The strip's
// own fold state is separate (LiveStrip keeps it). The dock's Map panel shows the same strip under the same switch
// (user window > Options > Survey there).
import { readStandard, STANDARD_KEY, type Standard } from './symbol-palette';
import { parseHoldToTalk } from './voice-files';

export const LIVE_STRIP_KEY = 'cavecad.phone.liveStripEnabled';
/** Settings > Survey > Hold to talk: the Note button records while held instead of tap to start and stop. Follows the account. */
export const HOLD_TO_TALK_KEY = 'cavecad.phone.holdToTalk';

function loadHoldToTalk(): boolean {
  try {
    return parseHoldToTalk(localStorage.getItem(HOLD_TO_TALK_KEY));
  } catch {
    return false;
  }
}

/** The stored live-strip switch: on unless it was turned off. */
export const parseLiveStrip = (stored: string | null | undefined): boolean => stored !== 'off';

function loadLiveStrip(): boolean {
  try {
    return parseLiveStrip(localStorage.getItem(LIVE_STRIP_KEY));
  } catch {
    return true;
  }
}

export const phonePrefs = $state<{ standard: Standard; liveStrip: boolean; holdToTalk: boolean }>({ standard: readStandard(), liveStrip: loadLiveStrip(), holdToTalk: loadHoldToTalk() });

export function setSymbolStandard(s: Standard): void {
  phonePrefs.standard = s;
  try {
    localStorage.setItem(STANDARD_KEY, s);
  } catch {
    /* just not remembered */
  }
}

export function setLiveStrip(on: boolean): void {
  phonePrefs.liveStrip = on;
  try {
    localStorage.setItem(LIVE_STRIP_KEY, on ? 'on' : 'off');
  } catch {
    /* just not remembered */
  }
}

export function setHoldToTalk(on: boolean): void {
  phonePrefs.holdToTalk = on;
  try {
    localStorage.setItem(HOLD_TO_TALK_KEY, on ? 'on' : 'off');
  } catch {
    /* just not remembered */
  }
}

/** Reads the kept preferences again (the account sent its copy). */
export function reloadPhonePrefs(): void {
  phonePrefs.standard = readStandard();
  phonePrefs.liveStrip = loadLiveStrip();
  phonePrefs.holdToTalk = loadHoldToTalk();
}
