// Phone cave mode (spec docs/superpowers/specs/2026-12-23-phone-cave-mode-design.md): the pure parts, with no engine
// and no Svelte, so tests/cave-mode.check.ts can run them. What a member draws (Plan, Profile, Section) is kept in the
// cave on the trip member (`MemberDraws`, crates/cave-team), so it reaches every phone with the ordinary sync.

/** The views a phone can draw in cave mode, in the order they are kept and shown. */
export const DRAWS = ['plan', 'profile', 'section'] as const;
export type Draw = (typeof DRAWS)[number];

/** What each view is called on the phone. */
export const DRAW_NAME: Record<Draw, string> = { plan: 'Plan', profile: 'Profile', section: 'Section' };

/** The phone sketch view that draws it (`phone.sketch`). */
export const DRAW_VIEW: Record<Draw, 'map' | 'profile' | 'section'> = { plan: 'map', profile: 'profile', section: 'section' };

/** A member's kept draws (`plan,section`) as a list, known views only, in order. */
export function parseDraws(text: string | null | undefined): Draw[] {
  const named = new Set(
    (text ?? '')
      .toLowerCase()
      .split(/[\s,]+/)
      .filter(Boolean),
  );
  return DRAWS.filter((d) => named.has(d));
}

/** A list of draws as it is kept (`plan,section`). */
export const joinDraws = (draws: readonly Draw[]): string => DRAWS.filter((d) => draws.includes(d)).join(',');

/** One view switched on or off in a list of draws. */
export function toggleDraw(draws: readonly Draw[], d: Draw): Draw[] {
  return draws.includes(d) ? draws.filter((x) => x !== d) : DRAWS.filter((x) => x === d || draws.includes(x));
}

/**
 * The first new station of a trip: one more than the highest number already used with `prefix` (X1 gives X1.1 when the
 * prefix ends in a digit, so X1 then 6 never reads X16). With no prefix, the plain numbered stations count.
 */
export function nextName(prefix: string, labels: readonly string[]): string {
  const p = prefix.trim();
  const sep = /\d$/.test(p) ? '.' : '';
  const head = (p + sep).toLowerCase();
  let top = 0;
  for (const l of labels) {
    const low = l.trim().toLowerCase();
    if (!low.startsWith(head)) continue;
    const rest = low.slice(head.length);
    if (/^\d+$/.test(rest)) top = Math.max(top, Number(rest));
  }
  return `${p}${sep}${top + 1}`;
}

/** The letters a station's name is numbered after (`D10` gives `D`, `X1.6` gives `X1`, `12` gives ''). */
export function prefixOf(label: string): string {
  const t = label.trim();
  const m = /^(.*?)(\.?)(\d+)$/.exec(t);
  return m ? m[1] : t;
}

/** Why a typed first station cannot be used ('' when it can): empty, or a name the survey already has. */
export function firstNameProblem(name: string, labels: readonly string[]): string {
  const n = name.trim();
  if (!n) return 'Name the first new station';
  const low = n.toLowerCase();
  return labels.some((l) => l.trim().toLowerCase() === low) ? `${n} is already in the survey` : '';
}

/** A trip member as the pre-trip needs them. */
export interface CrewMember {
  caver: string;
  name: string;
  draws: Draw[];
}

/** A phone on the trip as the Check step sees it. */
export interface CrewPhone {
  name: string;
  upToDate: boolean;
}

/** What the Check step warns about. Warnings never stop Start survey (spec decision 18). */
export interface CheckInput {
  x1: 'connected' | 'connecting' | 'off';
  team: readonly CrewMember[];
  /** This phone's holder ('' when nobody is chosen). */
  holder: string;
  phones: readonly CrewPhone[];
  /** The typed first station's problem, if any. */
  firstProblem: string;
}

export interface Warning {
  /** A stable key (for the list and tests). */
  key: string;
  text: string;
}

/** The warnings, in the order the Check step lists them. */
export function checks(i: CheckInput): Warning[] {
  const out: Warning[] = [];
  if (i.x1 !== 'connected') out.push({ key: 'x1', text: i.x1 === 'connecting' ? 'X1 still connecting' : 'X1 not connected' });
  if (!i.team.length) out.push({ key: 'team', text: 'Nobody on the trip' });
  for (const d of DRAWS) {
    const who = i.team.filter((m) => m.draws.includes(d));
    if (!who.length) out.push({ key: `none-${d}`, text: `Nobody draws ${DRAW_NAME[d]}` });
    else if (who.length > 1) out.push({ key: `two-${d}`, text: `${DRAW_NAME[d]}: ${who.map((m) => m.name).join(' and ')}` });
  }
  if (!i.holder) out.push({ key: 'holder', text: 'Who holds this phone?' });
  for (const p of i.phones) if (!p.upToDate) out.push({ key: `phone-${p.name}`, text: `${p.name}'s phone is not up to date` });
  if (i.firstProblem) out.push({ key: 'first', text: i.firstProblem });
  return out;
}

/** The draws that more than one member holds (shown outlined amber on the Team step: allowed, called out). */
export function doubled(team: readonly CrewMember[]): Set<Draw> {
  return new Set(DRAWS.filter((d) => team.filter((m) => m.draws.includes(d)).length > 1));
}

/** The member a phone is guessed to be held by: the signed-in name, matched without case or spacing. */
export function guessHolder(team: readonly CrewMember[], signedIn: string): string {
  const key = (s: string) => s.toLowerCase().replace(/\s+/g, '');
  const k = key(signedIn);
  if (!k) return '';
  return (team.find((m) => key(m.name) === k) ?? team.find((m) => key(m.name).startsWith(key(signedIn.split(/\s+/)[0] ?? ''))))?.caver ?? '';
}

/** Stations offered for Start at: marked leads first, then the rest, each in survey order. */
export function startChoices<T extends { station: string; kinds: readonly string[]; status: string }>(rows: readonly T[]): { leads: T[]; others: T[] } {
  // a lead still to push: marked a lead (or given an open-ish status) and not closed or "not a lead"
  const isLead = (r: T) => (r.kinds.includes('lead') || ['open', 'assigned', 'pushed'].includes(r.status)) && r.status !== 'closed' && r.status !== 'not a lead';
  return { leads: rows.filter(isLead), others: rows.filter((r) => !isLead(r)) };
}

/** The views a phone shows, from its holder's draws; a phone with none shows Plan (to follow the survey). */
export const viewsOf = (draws: readonly Draw[]): Draw[] => (draws.length ? [...draws] : ['plan']);

/** How long End trip is held before it ends (a bump never ends it). */
export const HOLD_MS = 1200;
/** How long Out of cave | In cave is held before it switches: a tap never does (Nathan, 2026-12-31). */
export const SWITCH_HOLD_MS = 600;

/** The Danger symbol (spec decision 22): pinned first in Symbols, marked by any phone. */
export const DANGER = 'sym-danger';

/** How many recent picks lead each drawing menu. */
export const PICKS = 5;

/** The picks that lead a menu: each once, newest first, only ones the list still has, at most [`PICKS`]. */
export function firstPicks(picks: readonly string[], known: readonly string[]): string[] {
  const have = new Set(known);
  const out: string[] = [];
  for (const k of picks) if (have.has(k) && !out.includes(k) && out.length < PICKS) out.push(k);
  return out;
}

/** The recent picks after choosing `key`: it moves to the front; the list keeps at most twice [`PICKS`]. */
export const withPick = (picks: readonly string[], key: string): string[] => [key, ...picks.filter((k) => k !== key)].slice(0, PICKS * 2);

/** How long between sync stops: 30 minutes, no setting (Nathan, 2026-12-23). */
export const SYNC_STOP_MS = 30 * 60 * 1000;

/** A sync stop is due: 30 minutes or more since the last full sync. */
export const syncDue = (lastFull: number, now: number): boolean => now - lastFull >= SYNC_STOP_MS;

/** "17:33" for a time on the phone's clock. */
export function clockText(t: number): string {
  const d = new Date(t);
  return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
}

/** Minutes since a time, whole. */
export const minutesSince = (t: number, now: number): number => Math.max(0, Math.floor((now - t) / 60000));

/**
 * A typed angle in degrees, or undefined when it is not one or lies outside `lo`..`hi` (a compass reading of 360 reads 0).
 * Accepts a comma for the decimal point.
 */
export function parseAngle(text: string, lo: number, hi: number): number | undefined {
  const t = text.trim().replace(',', '.');
  if (!/^-?\d+(\.\d+)?$/.test(t)) return undefined;
  let v = Number(t);
  if (hi === 360 && v === 360) v = 0;
  return v >= lo && v <= hi && (hi !== 360 || v < 360) ? v : undefined;
}
