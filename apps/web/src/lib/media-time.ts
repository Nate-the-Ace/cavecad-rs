// The times of photos, clips and voice notes as a person types and shifts them (spec 2026-12-14-media-registry,
// decision 6). A time is stored as ISO 8601 with the offset the capturing device had at the cave
// (`2026-12-13T14:05:00-05:00`), so it is typed and shown in the cave's zone wherever it is edited. One written in UTC
// (`…Z`, as captures did before this) carries no cave offset and is read in this device's zone. Engine-free.

/** Minutes east of UTC that a time carries, or null when it carries none (`Z`, no offset, or no time of day). */
export function offsetOf(iso: string): number | null {
  if (!/T\d{2}:\d{2}/.test(iso)) return null;
  const m = iso.trim().match(/([+-])(\d{2}):?(\d{2})$/);
  if (!m) return null;
  return (m[1] === '-' ? -1 : 1) * (Number(m[2]) * 60 + Number(m[3]));
}

/** This device's offset from UTC at `d`, minutes east. */
export const deviceOffset = (d: Date = new Date()): number => -d.getTimezoneOffset();

const pad = (n: number) => String(Math.trunc(Math.abs(n))).padStart(2, '0');
const offsetText = (min: number) => `${min < 0 ? '-' : '+'}${pad(Math.floor(Math.abs(min) / 60))}:${pad(Math.abs(min) % 60)}`;

/** An instant (ms since 1970) written at `offset` minutes east: `2026-12-13T14:05:00-05:00`. */
export function isoAt(ms: number, offset: number): string {
  const d = new Date(ms + offset * 60000);
  return `${d.getUTCFullYear()}-${pad(d.getUTCMonth() + 1)}-${pad(d.getUTCDate())}T${pad(d.getUTCHours())}:${pad(d.getUTCMinutes())}:${pad(d.getUTCSeconds())}${offsetText(offset)}`;
}

/** `date` at this device's offset: what a capture writes, so its time keeps the zone it was taken in. */
export const isoLocal = (date: Date = new Date()): string => isoAt(date.getTime(), deviceOffset(date));

/** The zone a time is shown and typed in: its own offset, else the device's (`device`, minutes east). */
export const zoneOf = (iso: string, device: number): number => offsetOf(iso) ?? device;

/** What a `datetime-local` box shows for a stored time (`2026-12-13T14:05`), in its own zone; '' for none. */
export function localInput(iso: string, device: number): string {
  const ms = Date.parse(iso);
  if (!iso || Number.isNaN(ms)) return '';
  return isoAt(ms, zoneOf(iso, device)).slice(0, 16);
}

/** A typed `datetime-local` value as a stored time, in the zone of the time it replaces (`before`), else the device's. Null when it is not a date and time. */
export function fromLocalInput(text: string, before: string, device: number): string | null {
  const m = text.trim().match(/^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2}))?$/);
  if (!m) return null;
  const off = zoneOf(before, device);
  const utc = Date.UTC(+m[1], +m[2] - 1, +m[3], +m[4], +m[5], +(m[6] ?? 0)) - off * 60000;
  return Number.isNaN(utc) ? null : isoAt(utc, off);
}

/** A time moved by `minutes`, written in its own zone (one with no offset is written in the device's). '' stays ''. */
export function shiftIso(iso: string, minutes: number, device: number): string {
  const ms = Date.parse(iso);
  if (!iso || Number.isNaN(ms)) return iso;
  return isoAt(ms + minutes * 60000, zoneOf(iso, device));
}

/** A typed shift in minutes (`+1 h 05 min`, `-20 min`, `+1:05`, `90`, `-2 h`), or null when it is not one. */
export function parseShift(text: string): number | null {
  const t = text.trim().replace(/\s+/g, ' ').replace('−', '-');
  const sign = (s: string | undefined) => (s === '-' ? -1 : 1);
  let m = t.match(/^([+-])? ?(\d+):(\d{2})$/);
  if (m) return sign(m[1]) * (Number(m[2]) * 60 + Number(m[3]));
  m = t.match(/^([+-])? ?(?:(\d+(?:\.\d+)?) ?h)? ?(?:(\d+) ?min)?$/);
  if (m && (m[2] || m[3])) return sign(m[1]) * Math.round(Number(m[2] ?? 0) * 60 + Number(m[3] ?? 0));
  m = t.match(/^([+-])? ?(\d+)$/);
  return m ? sign(m[1]) * Number(m[2]) : null;
}

/** The calendar date (`YYYY-MM-DD`) of a time in its own zone, or ''. */
export const dateOf = (iso: string, device: number): string => localInput(iso, device).slice(0, 10);

/** A trip as far as its date goes. */
export interface TripDay {
  id: string;
  name: string;
  /** `YYYY-MM-DD`, or '' when not known. */
  date: string;
}

/** The items whose time is no longer on their trip's date (a trip with no date is never "off"), and the one other trip
 *  whose date fits them all, if exactly one does. Null when every item is on its trip's date. */
export function tripNote(items: { id: string; time: string; trip: string | null }[], trips: TripDay[], device: number): { ids: string[]; moveTo: TripDay | null } | null {
  const byId = new Map(trips.map((t) => [t.id, t]));
  const off = items.filter((i) => {
    const t = i.trip ? byId.get(i.trip) : undefined;
    const d = dateOf(i.time, device);
    return !!t && !!t.date && !!d && d !== t.date;
  });
  if (!off.length) return null;
  const days = new Set(off.map((i) => dateOf(i.time, device)));
  const fits = days.size === 1 ? trips.filter((t) => t.date === [...days][0]) : [];
  return { ids: off.map((i) => i.id), moveTo: fits.length === 1 ? fits[0] : null };
}
