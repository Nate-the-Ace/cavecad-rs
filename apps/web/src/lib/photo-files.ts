// Station photos without a browser in them: which files are photos, where a photo's picture is kept, the size rule, the
// words shown for heading and tilt, reading the camera's direction from the orientation sensors, and counting and
// grouping photos for the Map and the Photos panel. `photos.svelte.ts` does the browser side; the rules that change
// the cave are in crates/cave-photo.
import { MAX_CLIP_BYTES, MAX_PAGE_BYTES } from './local-pages.ts';

/** The package folder photos are kept in (crates/cave-photo `FOLDER`). */
export const PHOTO_DIR = 'images';
/** The largest picture kept: the same 25 MB as a scan page (crates/cave-photo `MAX_BYTES`). */
export const MAX_PHOTO_BYTES = MAX_PAGE_BYTES;
/** The picture types a photo may be (crates/cave-photo `EXTENSIONS`). */
export const PHOTO_EXTS = ['jpg', 'jpeg', 'png', 'heic', 'heif', 'webp'] as const;
/** The video types a clip may be (crates/cave-photo `VIDEO_EXTENSIONS`). */
export const CLIP_EXTS = ['mp4', 'mov'] as const;
/** The largest clip kept (crates/cave-photo `MAX_CLIP_BYTES`). */
export { MAX_CLIP_BYTES };
/** The longest clip kept, in seconds, and how far over it a recorder's own stop may read (crates/cave-photo). */
export const MAX_CLIP_SECONDS = 30;
const CLIP_SLACK = 0.5;
const BY_TYPE: Record<string, string> = { 'image/jpeg': 'jpg', 'image/png': 'png', 'image/heic': 'heic', 'image/heif': 'heif', 'image/webp': 'webp', 'video/mp4': 'mp4', 'video/quicktime': 'mov' };
const ALL_EXTS: readonly string[] = [...PHOTO_EXTS, ...CLIP_EXTS];

/** A picked or taken file's photo or clip extension, from its name, else its type; null for anything else. */
export function photoExt(name: string, type = ''): string | null {
  const dot = name.lastIndexOf('.');
  const ext = dot >= 0 ? name.slice(dot + 1).toLowerCase() : '';
  if (ALL_EXTS.includes(ext)) return ext;
  return BY_TYPE[type.toLowerCase()] ?? null;
}

const PHOTO_PATH = new RegExp(`^${PHOTO_DIR}/[0-7][0-9A-HJKMNP-TV-Z]{25}(-[0-9a-f]{8})?\\.(${ALL_EXTS.join('|')})$`, 'i');
/** True for a photo's picture as the cave names it (`images/<photo id>.<ext>`, or `images/<photo id>-<8 hex>.<ext>` after a retake). */
export const isPhotoPath = (path: string): boolean => PHOTO_PATH.test(path);

/** The picture's name inside the `images/` folder (`images/X.jpg` gives `X.jpg`). */
export const photoFileName = (path: string): string => path.slice(path.lastIndexOf('/') + 1);

/** Why a picture cannot be added, in words, or ''. */
export function photoProblem(name: string, size: number, type = ''): string {
  const ext = photoExt(name, type);
  if (!ext) return `${name} is not a photo or a clip (JPEG, PNG, HEIC, WebP, MP4 or MOV).`;
  if ((CLIP_EXTS as readonly string[]).includes(ext)) return size > MAX_CLIP_BYTES ? `${name} is over 100 MB, the largest clip kept, and was not added.` : '';
  if (size > MAX_PHOTO_BYTES) return `${name} is over 25 MB and was not added.`;
  return '';
}

/** True for a clip's file (`images/<id>.mp4` or `.mov`), by its extension. */
export const isClip = (path: string): boolean => /\.(mp4|mov)$/i.test(path);
/** Which media layer a photo entry is on: `clip` for a video file, else `photo`, by the file's extension alone (the rule
 *  the engine's layers use: `cave_layers::kind_of`), whether or not its length has been read yet. */
export const mediaLayerKind = (p: { path: string }): 'clip' | 'photo' => (isClip(p.path) ? 'clip' : 'photo');
/** A photo entry that is a clip: it has a length and a video file (the Videos view lists these). */
export const isClipInfo = (p: { seconds: number | null; path: string }): boolean => p.seconds !== null && isClip(p.path);
/** A photo entry that is a still picture (the Photos view lists these). */
export const isStill = (p: { seconds: number | null; path: string }): boolean => !isClipInfo(p);

/** The stations offered when a photo or clip asks where it was taken: the one stood at, then its neighbours, each once. */
export function stationChoices(standing: string, n: { forward: string; rear: string }): string[] {
  const out: string[] = [];
  for (const s of [standing, n.forward, n.rear]) if (s && !out.includes(s)) out.push(s);
  return out;
}

/** A clip's length as m:ss (`0:24`). */
export function clipLength(seconds: number): string {
  const s = Math.round(seconds);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

/** A file size in words (`38 MB`, `0.4 MB`). */
export function sizeText(bytes: number): string {
  const mb = bytes / (1024 * 1024);
  return mb < 1 ? `${mb.toFixed(1)} MB` : `${Math.round(mb)} MB`;
}

/** Why a clip of this length cannot be kept, in words, or '' (`seconds` null: the browser could not read it). */
export function clipProblem(name: string, seconds: number | null): string {
  if (seconds === null || !Number.isFinite(seconds) || seconds <= 0) return `${name}: its length could not be read, so it was not added.`;
  if (seconds > MAX_CLIP_SECONDS + CLIP_SLACK) return `${name} is ${clipLength(seconds)} long; clips are kept up to ${clipLength(MAX_CLIP_SECONDS)}, so it was not added.`;
  return '';
}

type ClipTranscriber = (p: { id: string; seconds: number | null }) => string;
let clipTranscriber: ClipTranscriber | null = null;

/** Sets who fills the clip transcript slot: the voice notes' on-device transcript (voice.svelte.ts), only where this device can make one; null for nobody. */
export function setClipTranscriber(fn: ClipTranscriber | null): void {
  clipTranscriber = fn;
}

/**
 * The clip transcript slot: words heard in a clip, offered as its caption. Filled by the voice notes plan (Part F,
 * `setClipTranscriber` in voice.svelte.ts) where the device can transcribe on the device itself; '' everywhere else. The
 * clip sheet's Caption field shows an offer only when this gives something.
 */
export function clipTranscriptSlot(p: { id: string; seconds: number | null }): string {
  return clipTranscriber ? clipTranscriber(p) : '';
}

const deg = (v: number) => `${Math.round(v)}°`;
const tiltText = (tilt: number) => `tilt ${tilt > 0 ? '+' : ''}${deg(tilt)}`;
const norm = (v: number) => ((v % 360) + 360) % 360;

/**
 * The heading line after the shot: `Facing 216° true (212° magnetic + 4.2°) · tilt +5°` (the stored magnetic heading
 * plus the declination at the station). No declination known: `Facing 212° magnetic`. No heading (no sensor, or a pitch):
 * `No heading`, never an invented bearing. A clip (`clip`): `Facing 216° true at the start · tilt +5°`.
 */
export function facingLine(magnetic: number | null, declination: number | null, tilt: number | null, clip = false): string {
  let head = 'No heading';
  if (clip && magnetic !== null) {
    // a clip: the heading as it started (the mockup's short form)
    head = declination ? `Facing ${deg(norm(magnetic + declination))} true at the start` : `Facing ${deg(magnetic)} magnetic at the start`;
  } else if (magnetic !== null && declination) {
    const d = Math.abs(declination).toFixed(1);
    head = `Facing ${deg(norm(magnetic + declination))} true (${deg(magnetic)} magnetic ${declination > 0 ? '+' : '−'} ${d}°)`;
  } else if (magnetic !== null) head = `Facing ${deg(magnetic)} magnetic`;
  return tilt === null ? head : `${head} · ${tiltText(tilt)}`;
}

/** The short heading line (lists, full view, the Map's panel): `facing 216° · tilt +5°`, from the heading shown. */
export function facingShort(shown: number | null, tilt: number | null): string {
  const head = shown === null ? 'no heading' : `facing ${deg(shown)}`;
  return tilt === null ? head : `${head} · ${tiltText(tilt)}`;
}

/** The date a photo was taken (`Dec 13, 2026`), or '' when unknown. `locale` for tests; the person's own otherwise. */
export function photoDate(iso: string, locale?: string, year = true): string {
  const t = Date.parse(iso);
  if (!iso || Number.isNaN(t)) return '';
  return new Date(t).toLocaleDateString(locale, year ? { month: 'short', day: 'numeric', year: 'numeric' } : { month: 'short', day: 'numeric' });
}

/** What the `photo-by` slot shows for a photo: who took it (`PhotoBy`: the trip member tagged photographer when it was
 *  taken, or the one picked on the after-shot sheet; crates/cave-team), `by Ana Ruiz`, or '' when not known. Every
 *  place that names a photographer calls this. */
export function photoBy(p: { by_name?: string }): string {
  return p.by_name ? `by ${p.by_name}` : '';
}

/** The meta line under a caption: `facing 216° · tilt +5° · Dec 13`, then the `photo-by` slot when it has something. */
export function photoMeta(p: { id: string; trip: string | null; by_name?: string; shown_heading: number | null; tilt: number | null; shown_tilt?: number | null; taken_at: string }, locale?: string): string {
  return [facingShort(p.shown_heading, p.shown_tilt === undefined ? p.tilt : p.shown_tilt), photoDate(p.taken_at, locale, false), photoBy(p)].filter(Boolean).join(' · ');
}

/** A picture's path, short, for a missing-file placeholder: `images/…D9.jpg`. */
export function shortPhotoPath(path: string): string {
  const name = photoFileName(path);
  const dot = name.lastIndexOf('.');
  return `${PHOTO_DIR}/…${name.slice(Math.max(0, (dot < 0 ? name.length : dot) - 2))}`;
}

/**
 * What stands in for a picture that is not shown, naming its file ('' when the picture is shown): it is still loading,
 * missing, or changed (not the picture the cave recorded: never shown as if it were). A status, never damage.
 */
export function pictureNote(status: string | undefined, path: string, hasUrl: boolean): string {
  if (status === 'changed') return `${shortPhotoPath(path)} changed`;
  if (status === 'missing' || !hasUrl) return status === 'loading' ? 'Loading…' : `${shortPhotoPath(path)} missing`;
  return '';
}

/** True when a picture was made after the Photo button was pressed (a new shot, not one picked from the library): only then is the aim read at the press kept. */
export function isFreshShot(lastModified: number, pressedAt: number): boolean {
  return lastModified > 0 && lastModified >= pressedAt - 2000;
}

/** What the orientation sensors said (a `deviceorientation` event, with Safari's compass fields). */
export interface OrientationSample {
  alpha: number | null;
  beta: number | null;
  gamma: number | null;
  absolute?: boolean;
  webkitCompassHeading?: number;
  webkitCompassAccuracy?: number;
}

const RAD = Math.PI / 180;
const round1 = (v: number) => Math.round(v * 10) / 10 + 0; // + 0 turns -0 into 0

/**
 * Where the back camera points: its tilt above (+) or below (-) level, and its magnetic heading when the platform
 * measures one (Safari's compass, or an absolute reading elsewhere). More than 80° from level has no bearing, so the
 * heading is null there; no sensors, both null.
 */
export function cameraAim(s: OrientationSample | null): { heading: number | null; tilt: number | null } {
  if (!s || s.beta === null || s.gamma === null || !Number.isFinite(s.beta) || !Number.isFinite(s.gamma)) return { heading: null, tilt: null };
  const b = s.beta * RAD;
  const g = s.gamma * RAD;
  // the camera looks along the device's -z; in the earth frame (W3C Z-X'-Y'') its up part is -cos(beta)·cos(gamma)
  const tilt = Math.asin(Math.max(-1, Math.min(1, -Math.cos(b) * Math.cos(g)))) / RAD;
  if (Math.abs(tilt) > 80) return { heading: null, tilt: round1(tilt) };
  let heading: number | null = null;
  if (typeof s.webkitCompassHeading === 'number' && Number.isFinite(s.webkitCompassHeading) && (s.webkitCompassAccuracy ?? 0) >= 0) heading = s.webkitCompassHeading;
  else if (s.absolute && s.alpha !== null && Number.isFinite(s.alpha)) {
    const a = s.alpha * RAD;
    const x = -Math.sin(g);
    const y = Math.cos(g) * Math.sin(b);
    const east = Math.cos(a) * x - Math.sin(a) * y;
    const north = Math.sin(a) * x + Math.cos(a) * y;
    heading = (Math.atan2(east, north) / RAD + 360) % 360;
  }
  return { heading: heading === null ? null : round1(heading), tilt: round1(tilt) };
}

/** How many photos each station has (station id to count), for the Map's camera marks. Waiting photos have none. */
export function photoCounts(list: { station: string | null }[]): Record<string, number> {
  const out: Record<string, number> = {};
  for (const p of list) if (p.station) out[p.station] = (out[p.station] ?? 0) + 1;
  return out;
}

/** Photos grouped for the Photos panel, in the order given (the engine lists them by station in survey order). */
export function groupPhotos<P extends { station: string | null; station_label: string; waiting: boolean; seconds?: number | null }>(list: P[]): { key: string; title: string; photos: P[] }[] {
  const groups = new Map<string, { key: string; title: string; photos: P[] }>();
  for (const p of list) {
    const key = p.station ?? `waiting:${p.station_label}`;
    if (!groups.has(key)) groups.set(key, { key, title: '', photos: [] });
    groups.get(key)!.photos.push(p);
  }
  for (const g of groups.values()) {
    const p = g.photos[0];
    const name = p.station ? p.station_label : p.station_label ? `Waiting for ${p.station_label}` : 'No station';
    const clips = g.photos.filter((x) => x.seconds != null).length;
    const stills = g.photos.length - clips;
    const parts = [stills ? `${stills} photo${stills === 1 ? '' : 's'}` : '', clips ? `${clips} clip${clips === 1 ? '' : 's'}` : ''].filter(Boolean);
    g.title = `${name} · ${parts.join(', ')}`;
  }
  return [...groups.values()];
}

/** Which picture a photo names now: its path and fingerprint. What its cached status, URL and track were found for. */
export const pictureKey = (p: { path: string; sha: string }): string => `${p.path}#${p.sha}`;

/**
 * The photos whose cached status, picture URL and track belong to another picture than the one they name now (a retake,
 * its undo, or either from another device): to be found afresh. `cachedFor`: by photo id, the `pictureKey` cached.
 */
export function staleCached(list: { id: string; path: string; sha: string }[], cachedFor: Record<string, string>): string[] {
  return list.filter((p) => p.id in cachedFor && cachedFor[p.id] !== pictureKey(p)).map((p) => p.id);
}

/**
 * Where a photo taken at the standing station goes: that station's id once it is in the cave (labels can repeat, so a
 * label alone could land on another station), else its label (it waits for the station, the waiting-label rule).
 */
export function standingTarget(s: { standing: string; standingStation: string }, trip: string): { station: string; label: string; trip: string } {
  return s.standingStation ? { station: s.standingStation, label: '', trip } : { station: '', label: s.standing, trip };
}

/** SHA-256 of a picture, lower-case hex. */
export async function sha256Hex(blob: Blob): Promise<string> {
  const d = await crypto.subtle.digest('SHA-256', await blob.arrayBuffer());
  return Array.from(new Uint8Array(d), (b) => b.toString(16).padStart(2, '0')).join('');
}

/** The part of `localStorage` used here (passed in, so this runs in node). */
interface LensStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}
const LENS_KEY = 'cavecad.lens';
/** The camera's half-widths (degrees) for the direction cones: what this device's lens reported, else 32° by 24°. */
export function lensHalfWidths(storage: LensStorage | null): { h: number; v: number } {
  try {
    const v = JSON.parse(storage?.getItem(LENS_KEY) ?? 'null') as { h: number; v: number } | null;
    if (v && v.h > 0 && v.h < 90 && v.v > 0 && v.v < 90) return v;
  } catch {
    /* the default */
  }
  return { h: 32, v: 24 };
}
/** Keeps the half-widths of a lens whose full horizontal field of view is `fov` degrees (4:3 picture). */
export function setLensFromFov(storage: LensStorage | null, fov: number): void {
  if (!(fov > 0 && fov < 180)) return;
  const h = fov / 2;
  const v = (Math.atan(Math.tan((h * Math.PI) / 180) * 0.75) * 180) / Math.PI;
  try {
    storage?.setItem(LENS_KEY, JSON.stringify({ h: Math.round(h), v: Math.round(v) }));
  } catch {
    /* not kept */
  }
}

let elsewhere: (path: string) => string = () => '';

/**
 * The freed-clip hook: where a clip freed from this device still is ("On Nathan's Mac"), shown by the clip views in
 * place of a player; '' when it is not freed. Sync (lib/handoff-flow.ts `freedClipLabel`) plugs in through
 * `setClipElsewhere`, so this file stays free of the browser.
 */
export function clipElsewhere(path: string): string {
  return elsewhere(path);
}

/** Sets what `clipElsewhere` answers (lib/handoff-flow.ts does when it loads). */
export function setClipElsewhere(fn: (path: string) => string): void {
  elsewhere = fn;
}

/**
 * The on-screen box for a clip in the full view: the largest rectangle with the clip's shape (`vw`×`vh`, its pixels)
 * that fits `pw`×`ph`. The box is sized from this, never by the video element itself (a box sized by its own video is
 * circular, and WebKit resolves it to a tiny box that crowds the overlays). Before the clip's size is known: the whole space.
 */
export function clipBox(pw: number, ph: number, vw: number, vh: number): { w: number; h: number } {
  if (pw <= 0 || ph <= 0) return { w: 0, h: 0 };
  if (vw <= 0 || vh <= 0) return { w: pw, h: ph };
  const ar = vw / vh;
  return pw / ph > ar ? { w: ph * ar, h: ph } : { w: pw, h: pw / ar };
}

/** How many clips' players the full view keeps alive (each holds its loaded clip; more would cost the phone memory). */
export const KEPT_CLIPS = 3;

/**
 * The clips whose players the full view keeps, oldest first, after `id` is shown: flipping away and back then shows the
 * same player instead of loading the clip again. The same array comes back when `id` is already the newest.
 */
export function recentClips(kept: string[], id: string, max = KEPT_CLIPS): string[] {
  if (kept[kept.length - 1] === id) return kept;
  return [...kept.filter((k) => k !== id), id].slice(-max);
}
