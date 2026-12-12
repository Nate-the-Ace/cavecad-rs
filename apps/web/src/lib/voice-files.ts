// Voice notes without a browser in them: which files are recordings, where a note's sound is kept, the size rule, the
// clock and the words lists show, grouping and counting notes, the type the recorder writes on this platform, what a
// press of the Note button does (tap or hold), the level meter, and the 16 kHz samples the on-device recognizer is fed.
// `voice.svelte.ts` and `recorder.svelte.ts` do the browser side; the rules that change the cave are in crates/cave-voice.
import { MAX_PAGE_BYTES } from './local-pages.ts';

/** The package folder voice notes are kept in (crates/cave-folder `AUDIO`). */
export const NOTE_DIR = 'audio';
/** The largest recording kept: the same 25 MB as a scan page (crates/cave-voice `MAX_BYTES`). */
export const MAX_NOTE_BYTES = MAX_PAGE_BYTES;
/** A recording stops by itself after this many seconds (Nathan: 5 minutes). */
export const MAX_NOTE_SECONDS = 300;
/** In hold-to-talk, a press shorter than this (ms) is not a note. */
export const MIN_HOLD_MS = 600;
/** The sample rate the on-device recognizer is fed. */
export const SPEECH_RATE = 16000;
/** The recording types a note may be (crates/cave-voice `EXTENSIONS`). */
export const NOTE_EXTS = ['m4a', 'aac', 'mp4', 'caf', 'wav', 'ogg', 'opus', 'webm', '3gp', 'amr', 'mp3', 'flac'] as const;
const BY_TYPE: Record<string, string> = { 'audio/mp4': 'm4a', 'audio/x-m4a': 'm4a', 'audio/m4a': 'm4a', 'audio/aac': 'aac', 'audio/x-caf': 'caf', 'audio/wav': 'wav', 'audio/x-wav': 'wav', 'audio/wave': 'wav', 'audio/ogg': 'ogg', 'audio/opus': 'opus', 'audio/webm': 'webm', 'audio/3gpp': '3gp', 'audio/amr': 'amr', 'audio/mpeg': 'mp3', 'audio/flac': 'flac' };
const MIME: Record<string, string> = { m4a: 'audio/mp4', aac: 'audio/aac', mp4: 'audio/mp4', caf: 'audio/x-caf', wav: 'audio/wav', ogg: 'audio/ogg', opus: 'audio/ogg', webm: 'audio/webm', '3gp': 'audio/3gpp', amr: 'audio/amr', mp3: 'audio/mpeg', flac: 'audio/flac' };

const extOf = (name: string): string => {
  const dot = name.lastIndexOf('.');
  return dot >= 0 ? name.slice(dot + 1).toLowerCase() : '';
};

/** A picked or recorded file's recording extension, from its name, else its type; null when it is not a recording. */
export function noteExt(name: string, type = ''): string | null {
  const ext = extOf(name);
  if ((NOTE_EXTS as readonly string[]).includes(ext)) return ext;
  return BY_TYPE[type.split(';')[0].trim().toLowerCase()] ?? null;
}

/** The type a player is told for a recording at `path`. */
export const noteMime = (path: string): string => MIME[extOf(path)] ?? 'application/octet-stream';

const NOTE_PATH = new RegExp(`^${NOTE_DIR}/[0-7][0-9A-HJKMNP-TV-Z]{25}(-[0-9a-f]{8})?\\.(${NOTE_EXTS.join('|')})$`, 'i');
/** True for a note's recording as the cave names it (`audio/<note id>.<ext>`, or `audio/<note id>-<8 hex>.<ext>` after a Re-record). */
export const isNotePath = (path: string): boolean => NOTE_PATH.test(path);

/** The recording's name inside the `audio/` folder. */
export const noteFileName = (path: string): string => path.slice(path.lastIndexOf('/') + 1);

/** Why a file cannot be added as a voice note, in words, or ''. */
export function noteProblem(name: string, size: number, type = ''): string {
  if (!noteExt(name, type)) return `${name} is not a recording (M4A, AAC, MP3, WAV, Ogg, Opus, WebM or FLAC).`;
  if (size > MAX_NOTE_BYTES) return `${name} is over 25 MB and was not added.`;
  return '';
}

/** Minutes and seconds gone by (`0:41`, `5:00`); '' when unknown. */
export function clock(seconds: number | null): string {
  if (seconds === null || !Number.isFinite(seconds) || seconds < 0) return '';
  const s = Math.floor(seconds);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

/** A recording's path, short, for a missing-file line: `audio/…3K.m4a`. */
export function shortNotePath(path: string): string {
  const name = noteFileName(path);
  const dot = name.lastIndexOf('.');
  return `${NOTE_DIR}/…${name.slice(Math.max(0, (dot < 0 ? name.length : dot) - 2))}`;
}

/** A note's title, or `Voice note` when it has none. */
export const noteTitle = (n: { title: string }): string => n.title.trim() || 'Voice note';

/** The date a note was recorded (`Dec 13`), or '' when unknown. `locale` for tests; the person's own otherwise. */
function noteDate(iso: string, locale?: string): string {
  const t = Date.parse(iso);
  if (!iso || Number.isNaN(t)) return '';
  return new Date(t).toLocaleDateString(locale, { month: 'short', day: 'numeric' });
}

/** What the `note-by` slot shows for a note: who recorded it (`NoteBy`: the person using the phone when it was recorded,
 *  changeable; crates/cave-team), `by Dana Lee`, or '' when not known. Every place that names who recorded a note calls
 *  this. */
export function noteBy(n: { by_name?: string }): string {
  return n.by_name ? `by ${n.by_name}` : '';
}

/** The meta line under a note's title: `0:41 · Dec 13`, then the `note-by` slot when it has something. */
export function noteMeta(n: { id: string; trip: string | null; by_name?: string; seconds: number | null; recorded_at: string }, locale?: string): string {
  return [clock(n.seconds), noteDate(n.recorded_at, locale), noteBy(n)].filter(Boolean).join(' · ');
}

/** How many notes each station has (station id to count), for the Map's microphone marks. Waiting notes have none. */
export function noteCounts(list: { station: string | null }[]): Record<string, number> {
  const out: Record<string, number> = {};
  for (const n of list) if (n.station) out[n.station] = (out[n.station] ?? 0) + 1;
  return out;
}

/** Notes grouped for Notebook > Notes and the Notes panel, in the order given (the engine lists them by station in survey order, newest first). */
export function groupNotes<N extends { station: string | null; station_label: string; waiting: boolean }>(list: N[]): { key: string; title: string; notes: N[] }[] {
  const groups = new Map<string, { key: string; title: string; notes: N[] }>();
  for (const n of list) {
    const key = n.station ?? `waiting:${n.station_label}`;
    if (!groups.has(key)) groups.set(key, { key, title: '', notes: [] });
    groups.get(key)!.notes.push(n);
  }
  for (const g of groups.values()) {
    const n = g.notes[0];
    const name = n.station ? n.station_label : n.station_label ? `Waiting for ${n.station_label}` : 'No station';
    g.title = `${name} · ${g.notes.length} note${g.notes.length === 1 ? '' : 's'}`;
  }
  return [...groups.values()];
}

/** The type the recorder writes here (`MediaRecorder.isTypeSupported` passed in): m4a where the platform has it (iPhone, iPad, Safari), else WebM or Ogg with Opus (Android, Chrome). Null when none. */
export function recorderType(supported: (mime: string) => boolean): { mime: string; ext: string } | null {
  const tries: [string, string][] = [['audio/mp4', 'm4a'], ['audio/webm;codecs=opus', 'webm'], ['audio/webm', 'webm'], ['audio/ogg;codecs=opus', 'ogg']];
  for (const [mime, ext] of tries) if (supported(mime)) return { mime, ext };
  return null;
}

/** What one part of a press of the Note button does. Tap mode: a click starts or stops. Hold to talk: the press starts, the release stops. */
export function pressAction(hold: boolean, phase: 'down' | 'up' | 'click', recording: boolean): 'start' | 'stop' | 'none' {
  if (!hold) return phase === 'click' ? (recording ? 'stop' : 'start') : 'none';
  if (phase === 'down') return recording ? 'none' : 'start';
  if (phase === 'up') return recording ? 'stop' : 'none';
  return 'none';
}

/** The stored hold-to-talk switch: off unless turned on. */
export const parseHoldToTalk = (stored: string | null | undefined): boolean => stored === 'on';

/** How loud a block of samples is, 0 to 1, for the level meter. */
export function levelOf(samples: Float32Array): number {
  if (!samples.length) return 0;
  let sum = 0;
  for (const v of samples) sum += v * v;
  return Math.min(1, Math.sqrt(sum / samples.length) * 3);
}

/** Microphone samples (-1 to 1) at `from` Hz as 16-bit samples at `to` Hz (each output the mean of the inputs it covers). */
export function downsample(input: Float32Array, from: number, to = SPEECH_RATE): Int16Array {
  const ratio = from / to;
  const n = Math.floor(input.length / ratio);
  const out = new Int16Array(n);
  for (let i = 0; i < n; i++) {
    const start = Math.min(input.length - 1, Math.floor(i * ratio));
    const end = Math.max(start + 1, Math.min(input.length, Math.floor((i + 1) * ratio)));
    let sum = 0;
    for (let j = start; j < end; j++) sum += input[j];
    const v = Math.max(-1, Math.min(1, sum / (end - start)));
    out[i] = Math.round(v * 32767);
  }
  return out;
}

/** Sample blocks joined in order. */
export function joinPcm(parts: Int16Array[]): Int16Array {
  const out = new Int16Array(parts.reduce((s, p) => s + p.length, 0));
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
}
