// Settings that follow the person to every device they sign in on: their preferences (units, theme, drawing options, what the
// Map's Show menu shows (walls, passage, fill gaps, measured tube, Adjusted, hidden types, the passage's kind and colour), snaps,
// symbol standard, favourite symbols, the Symbols panel's grid or list, size and folded sections, sketch switches, sheet ink,
// survey preferences (standard, accuracy check, backsights, X1 shot and sweep, X1 marks, hold to talk for voice notes), drawing scales, sheet set-up, compact ribbon, the cave shelf at startup) and the panel arrangement on
// screen. Each is kept in this browser as before; this file watches those keeps and sends them to the account, and on sign-in
// takes the account's copy when it is newer (Nathan's rule: the newer copy wins). Settings that belong to the hardware (draw
// with a finger, pen pressure, the pen button, the phone's hardware keys, the gimbal) stay on each device, and so do folder paths.
import { groupsForAccount, groupsFromAccount } from './cave-groups.svelte';
import { phone } from './phone.svelte';
import { SECTIONS_KEY, cave, reloadShowSections, reloadViewPrefs, setCompactRibbon, setUnits } from './cave.svelte';
import { apply as applyTheme, load as loadTheme } from './theme';
import { snap } from './snap.svelte';
import { INK_KEY, reloadSheetInk, sheet } from './sheet.svelte';
import { FAVORITE_ROOMS_KEY, LAST_CAVE_KEY, applyFavoriteRooms, shelf } from './shelf.svelte';
import { DOCK_KEY, applyDock } from './workspace.svelte';
import { COLLAPSED_KEY, FAVORITES_KEY, VIEW_KEY, parseFavorites } from './symbol-favorites';
import { applyStoredView, reloadCollapsed, symbolFavorites } from './symbol-favorites.svelte';
import { ACCURACY_KEY, STANDARD_KEY as SURVEY_STANDARD_KEY, reloadSurveyPrefs } from './survey.svelte';
import { SHOT_TYPE_KEY, SWEEP_KIND_KEY } from './phone-survey';
import { BACKSIGHTS_KEY, SURVEY_BACKSIGHTS_KEY } from './notebook-display';
import { reloadNotebookDisplay } from './notebook-display.svelte';
import { X1_MARKS_KEY, reloadX1Marks } from './x1-marks.svelte';
import { HOLD_TO_TALK_KEY, reloadPhonePrefs } from './phone-prefs.svelte';
import { account } from './account.svelte';
import { aliasesForAccount, aliasesFromAccount } from './aliases.svelte';
import { stylesForAccount, stylesFromAccount } from './map-style.svelte';
import { signedInPhase } from './gates';

/** Only a member's settings go to an account: a free user's (or the app's while it is still asking who this is) never do. */
const member = () => signedInPhase(account.phase);

/** The preferences kept with the account, by their key in this browser. */
const SETTINGS = [
  'cavecad.units',
  'cavecad.theme',
  'cavecad.options',
  'cavecad.snap.v1',
  'cavecad.symbolStandard',
  'cavecad.customScales',
  'cavecad.sheet',
  'cavecad.sheet.paperChosen',
  'cavecad.ribbon.compact',
  'cavecad.shelf.startup',
  FAVORITES_KEY, // the favourite symbols
  VIEW_KEY, // the Symbols panel's grid or list and picture size
  COLLAPSED_KEY, // the Symbols panel's folded sections
  SECTIONS_KEY, // show sketches and cross sections in the Map, the Profile and 3D
  INK_KEY, // print the sheet in colour or black
  SURVEY_STANDARD_KEY, // manual or digital surveying
  ACCURACY_KEY, // how touchy CaveCAD is about the X1's accuracy complaints
  SURVEY_BACKSIGHTS_KEY, // ask for a backsight after each leg
  BACKSIGHTS_KEY, // show backsights in the Notebook
  SHOT_TYPE_KEY, // the X1's default shot
  SWEEP_KIND_KEY, // the X1's default sweep
  X1_MARKS_KEY, // what each X1 shot class draws
  HOLD_TO_TALK_KEY, // the Note button: tap to start and stop, or hold to talk
  FAVORITE_ROOMS_KEY, // the favourite caves (by their room on the server)
  LAST_CAVE_KEY, // the cave this account opened last (the Cave Shelf starts on it)
];
/** Drawing options that belong to this device's hardware: never sent, never replaced. */
const DEVICE_OPTIONS = ['finger', 'pressure', 'penButtonErases'];

const get = (k: string): string | null => {
  try {
    return localStorage.getItem(k);
  } catch {
    return null;
  }
};
const set = (k: string, v: string | null) => {
  try {
    if (v === null) localStorage.removeItem(k);
    else localStorage.setItem(k, v);
  } catch {
    /* storage unavailable */
  }
};
const parse = (t: string | null): unknown => {
  try {
    return t ? JSON.parse(t) : null;
  } catch {
    return null;
  }
};

type Pref = { key: 'settings' | 'dock' | 'aliases' | 'styles' | 'cavegroups'; read(): unknown; write(v: unknown): void; /** A device with nothing of this kind (read gives null) sends nothing at all. */ silentWhenNone?: boolean };

const settings: Pref = {
  key: 'settings',
  read() {
    const out: Record<string, string | null> = {};
    for (const k of SETTINGS) out[k] = get(k);
    const opts = parse(out['cavecad.options']) as Record<string, unknown> | null;
    if (opts) {
      for (const d of DEVICE_OPTIONS) delete opts[d];
      out['cavecad.options'] = JSON.stringify(opts);
    }
    return out;
  },
  write(v) {
    const vals = (v ?? {}) as Record<string, string | null>;
    for (const k of SETTINGS) {
      if (!(k in vals)) continue;
      // a device that has never had a list of favourite caves sends none: that never clears this one's
      if ((k === FAVORITE_ROOMS_KEY || k === LAST_CAVE_KEY) && vals[k] === null) continue;
      if (k === 'cavecad.options') {
        // this device's hardware options stay as they are
        const mine = (parse(get(k)) ?? {}) as Record<string, unknown>;
        const theirs = (parse(vals[k]) ?? {}) as Record<string, unknown>;
        for (const d of DEVICE_OPTIONS) if (d in mine) theirs[d] = mine[d];
        set(k, JSON.stringify(theirs));
      } else set(k, vals[k]);
    }
    // put what came on screen now (the rest is read when its panel opens)
    setUnits(get('cavecad.units') === 'imperial' ? 'imperial' : 'metric');
    const opts = (parse(get('cavecad.options')) ?? {}) as Record<string, number | boolean | string>;
    for (const [k, val] of Object.entries(opts)) cave.options[k] = val;
    reloadViewPrefs();
    applyTheme(loadTheme());
    const sn = parse(get('cavecad.snap.v1')) as { on?: boolean; settings?: unknown; prefs?: unknown } | null;
    if (sn) Object.assign(snap, Object.fromEntries(Object.entries(sn).filter(([k]) => k in snap)));
    const sh = parse(get('cavecad.sheet')) as Record<string, unknown> | null;
    if (sh) Object.assign(sheet, Object.fromEntries(Object.entries(sh).filter(([k]) => k in sheet)));
    setCompactRibbon(get('cavecad.ribbon.compact') === '1');
    shelf.startup = get('cavecad.shelf.startup') !== '0';
    // the favourite symbols the account sent show at once (the store reads its key only when the app starts)
    symbolFavorites.keys = parseFavorites(get(FAVORITES_KEY));
    applyStoredView(); // and the Symbols panel's layout and size
    reloadCollapsed();
    reloadShowSections();
    reloadSheetInk();
    reloadSurveyPrefs();
    reloadNotebookDisplay();
    reloadX1Marks();
    reloadPhonePrefs();
    // and the favourite caves: the stars on this device's caves follow the account's list
    void applyFavoriteRooms();
  },
};

const dock: Pref = {
  key: 'dock',
  read: () => parse(get(DOCK_KEY)),
  write(v) {
    if (applyDock(v)) set(DOCK_KEY, JSON.stringify(v));
  },
};

// Aliases and keyboard shortcuts are kept apart from the other preferences, with their own "newer copy wins": they are
// something a person builds up, and a change to units or theme on a device that is behind must never replace them. A
// device that never had any sends null, which no device takes (lib/aliases.svelte.ts).
const aliasPrefs: Pref = {
  key: 'aliases',
  read: () => aliasesForAccount(),
  write: (v) => aliasesFromAccount(v),
  silentWhenNone: true,
};

// The caver's own Map Style presets, like the aliases: their own "newer copy wins", and a device that never had any
// sends nothing (lib/map-style.svelte.ts).
const stylePrefs: Pref = {
  key: 'styles',
  read: () => stylesForAccount(),
  write: (v) => stylesFromAccount(v),
  silentWhenNone: true,
};

// The person's own groups of caves on the Cave Shelf (lib/cave-groups.svelte.ts), in the same way.
const groupPrefs: Pref = {
  key: 'cavegroups',
  read: () => groupsForAccount(),
  write: (v) => groupsFromAccount(v),
  silentWhenNone: true,
};

const PREFS = [settings, dock, aliasPrefs, stylePrefs, groupPrefs];
const atKey = (p: Pref) => `cavecad.sync.${p.key}.at`;
const seen: Record<string, string> = {};

async function access() {
  const { serverAccess } = await import('./room.svelte');
  return serverAccess();
}

async function push(p: Pref): Promise<void> {
  if (!member()) return;
  if (p.silentWhenNone && p.read() === null) return; // nothing to say: never a blank over another device's copy
  const a = await access();
  if (!a) return;
  try {
    await a.fetch(`${a.base}/api/me/prefs/${p.key}`, {
      method: 'PUT',
      headers: { 'Content-Type': 'application/json', ...(a.headers?.() ?? {}) },
      body: JSON.stringify({ value: p.read(), updatedAt: Number(get(atKey(p)) ?? 0) || Date.now() }),
      credentials: 'same-origin',
    });
  } catch {
    /* offline: sent again at the next change or sign-in */
  }
}

/** Brings this device and the account into step (call on sign-in): the newer copy of each wins. */
export async function syncAccountSettings(): Promise<void> {
  if (!member()) return;
  const a = await access();
  if (!a) return;
  for (const p of PREFS) {
    try {
      const res = await a.fetch(`${a.base}/api/me/prefs/${p.key}`, { headers: a.headers?.() ?? {}, credentials: 'same-origin' });
      if (!res.ok) continue;
      const { pref } = (await res.json()) as { pref: { value: unknown; updatedAt: number } | null };
      const mine = Number(get(atKey(p)) ?? 0) || 0;
      if (pref && pref.updatedAt > mine) {
        p.write(pref.value);
        set(atKey(p), String(pref.updatedAt));
        seen[p.key] = JSON.stringify(p.read());
      } else if (!pref || mine > pref.updatedAt) {
        if (p.silentWhenNone && p.read() === null) continue;
        if (!mine) set(atKey(p), String(Date.now()));
        await push(p);
      }
    } catch {
      /* offline: this device keeps what it has */
    }
  }
}

let watching: ReturnType<typeof setInterval> | null = null;
/** Watches the settings kept in this browser and sends a change to the account a few seconds after it is made. Start it
 *  only for a member (App.svelte starts it when a member phase begins and stops it when it ends). */
export function startAccountSync(): () => void {
  // what is here now is the starting point: changes made before (free use, another person's session) are not sent
  for (const p of PREFS) seen[p.key] = JSON.stringify(p.read());
  const check = () => {
    for (const p of PREFS) {
      const now = JSON.stringify(p.read());
      if (now === seen[p.key]) continue;
      seen[p.key] = now;
      if (!member()) continue; // not stamped either, so a later sign-in does not take it for the member's change
      set(atKey(p), String(Date.now()));
      void push(p);
    }
  };
  watching = setInterval(check, phone.on ? 15_000 : 4000); // (the phone wakes less often)
  // a change made on another device arrives while this one stays open: when the app is shown again, and every 2 minutes
  const pull = () => {
    check(); // what changed here goes first, so it is not overwritten by an older copy
    void syncAccountSettings();
  };
  // (a phone without signal does not try: it pulls when it is shown again, which is when the signal is likely back)
  const pulling = setInterval(() => document.visibilityState === 'visible' && !(phone.on && navigator.onLine === false) && pull(), phone.on ? 10 * 60_000 : 120_000);
  const onHide = () => (document.visibilityState === 'hidden' ? check() : pull());
  document.addEventListener('visibilitychange', onHide);
  return () => {
    if (watching) clearInterval(watching);
    clearInterval(pulling);
    document.removeEventListener('visibilitychange', onHide);
  };
}
