// The phone's voice recorder (the Note button). It records from the microphone with the browser's MediaRecorder in the
// type this platform writes (`recorderType`: m4a on iPhone and iPad, WebM on Android), keeps the level meter and the
// time for the red bar, stops by itself at 5 minutes, and keeps what was said if the phone locks. Where this device can
// make an on-device transcript it also keeps the sound as 16 kHz samples for it. Nothing here blocks the screen: shots
// from the instrument keep landing while it records. When it stops, the note is saved at once (`saveRecording`, or
// `rerecordNote` for Re-record), its sheet opens (the phone shell shows `voice.sheet`) and its text is made.
import type { Scope } from './engine';
import { MAX_NOTE_SECONDS, downsample, joinPcm, levelOf, recorderType } from './voice-files';
import { rerecordNote, saveRecording, stopPlaying, transcribeNote, voice } from './voice.svelte';
import { cannotAdd } from './cave-pages.svelte';

export const recorder = $state({
  on: false,
  /** The station it records at (shown in the red bar). */
  label: '',
  /** Seconds gone by. */
  seconds: 0,
  /** The latest levels, 0 to 1, oldest first (the bar's meter). */
  levels: [] as number[],
  /** Why it could not record, or what saving said; ''. */
  message: '',
  /** A recording that could not be kept anywhere: held here (never dropped) until Retry keeps it or a new one replaces it. */
  unsaved: false,
});

/** The recording that could not be kept, with what it was for. */
let failed: { blob: Blob; ext: string; seconds: number; take: Take; samples: Int16Array } | null = null;

/** What a recording is for: the station stood at, the trip, the panel it is saved in, and the note it replaces ('' for a new one). */
export interface Take {
  label: string;
  trip: string;
  scope: Scope;
  rerecord: string;
}

let take: Take | null = null;
let media: MediaRecorder | null = null;
let stream: MediaStream | null = null;
let ctx: AudioContext | null = null;
let tap: ScriptProcessorNode | null = null;
let chunks: Blob[] = [];
let pcm: Int16Array[] = [];
let kind: { mime: string; ext: string } | null = null;
let started = 0;
let timer: ReturnType<typeof setInterval> | undefined;
let discard = false;
/** True from the press until the microphone is open (or refused): a second press meanwhile starts nothing. */
let starting = false;

const typeHere = () => (typeof MediaRecorder === 'undefined' ? null : recorderType((t) => MediaRecorder.isTypeSupported(t)));

/** True when this browser can record a voice note. */
export const canRecord = (): boolean => typeof navigator !== 'undefined' && !!navigator.mediaDevices?.getUserMedia && !!typeHere();

function release() {
  clearInterval(timer);
  timer = undefined;
  tap?.disconnect();
  tap = null;
  void ctx?.close().catch(() => {});
  ctx = null;
  for (const t of stream?.getTracks() ?? []) t.stop();
  stream = null;
  media = null;
  recorder.on = false;
  recorder.levels = [];
}

/** Starts recording a note. '' when it started, else why not (also in `recorder.message`). */
export async function startNote(t: Take): Promise<string> {
  if (recorder.on || starting) return '';
  kind = typeHere();
  if (!kind || !canRecord()) return (recorder.message = 'This device cannot record voice notes here.');
  const no = cannotAdd('voice notes'); // asked before recording: never a note that then has nowhere to go
  if (no) return (recorder.message = no);
  stopPlaying();
  starting = true;
  let got: MediaStream;
  try {
    got = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true } });
  } catch {
    return (recorder.message = 'CaveCAD may not use the microphone. Allow it in the phone’s settings, then try again.');
  } finally {
    starting = false;
  }
  if (recorder.on) {
    for (const tr of got.getTracks()) tr.stop(); // started meanwhile: this stream is not needed
    return '';
  }
  stream = got;
  take = t;
  chunks = [];
  pcm = [];
  discard = false;
  media = new MediaRecorder(stream, { mimeType: kind.mime });
  media.ondataavailable = (e) => {
    if (e.data.size) chunks.push(e.data);
  };
  media.onstop = () => void finished();
  // the phone locked, a call came or another app took the microphone: keep what was said
  for (const track of stream.getAudioTracks()) track.onended = () => stopNote();
  // the level meter, and (where this device makes transcripts) the sound as 16 kHz samples
  ctx = new AudioContext();
  void ctx.resume().catch(() => {});
  const keep = voice.speech;
  const rate = ctx.sampleRate;
  const source = ctx.createMediaStreamSource(stream);
  tap = ctx.createScriptProcessor(4096, 1, 1);
  tap.onaudioprocess = (e) => {
    const s = e.inputBuffer.getChannelData(0);
    recorder.levels = [...recorder.levels.slice(-23), levelOf(s)];
    if (keep) pcm.push(downsample(s, rate));
  };
  source.connect(tap);
  tap.connect(ctx.destination); // a ScriptProcessor only runs while connected; it writes silence
  media.start(1000);
  started = Date.now();
  recorder.on = true;
  recorder.label = t.label;
  recorder.seconds = 0;
  recorder.message = '';
  timer = setInterval(() => {
    recorder.seconds = (Date.now() - started) / 1000;
    if (recorder.seconds >= MAX_NOTE_SECONDS) stopNote(); // 5 minutes: stops by itself
  }, 200);
  return '';
}

/** Stops recording; the note is saved and its sheet opens. */
export function stopNote(): void {
  if (media && media.state !== 'inactive') media.stop();
  else release();
}

/** Stops recording and throws the recording away (a hold too short to be a note). */
export function cancelNote(): void {
  discard = true;
  stopNote();
}

async function finished() {
  const seconds = Math.min(MAX_NOTE_SECONDS, (Date.now() - started) / 1000);
  const t = take;
  const k = kind;
  const blob = new Blob(chunks, { type: k?.mime.split(';')[0] });
  const samples = joinPcm(pcm);
  chunks = [];
  pcm = [];
  take = null;
  release();
  if (discard || !t || !k || !blob.size) return;
  await keepTake(blob, k.ext, seconds, t, samples);
}

/** Keeps a recording as its note (or Re-record); when it could not be kept anywhere it is held for Retry. */
async function keepTake(blob: Blob, ext: string, seconds: number, t: Take, samples: Int16Array): Promise<void> {
  let id = t.rerecord;
  let ok: boolean;
  if (id) {
    const r = await rerecordNote(id, blob, ext, seconds, t.scope);
    recorder.message = r.message;
    ok = r.ok;
  } else {
    const r = await saveRecording(blob, ext, seconds, { station: '', label: t.label, trip: t.trip }, t.scope);
    recorder.message = r.message;
    id = r.id;
    ok = !!id;
  }
  if (!ok) {
    failed = { blob, ext, seconds, take: t, samples };
    recorder.unsaved = true;
    recorder.message = `${recorder.message || 'The voice note could not be kept.'} It is held here: tap Retry.`;
    return;
  }
  failed = null;
  recorder.unsaved = false;
  voice.sheet = { id, scope: t.scope };
  void transcribeNote(id, samples, t.scope);
}

/** Retry: tries again to keep the recording that could not be kept. */
export async function retrySave(): Promise<void> {
  const f = failed;
  if (!f || recorder.on) return;
  await keepTake(f.blob, f.ext, f.seconds, f.take, f.samples);
}

/** The sheet's Re-record: records again for the note on the sheet, keeping its title, station and trip. */
export async function rerecordSheet(): Promise<void> {
  const s = voice.sheet;
  if (!s) return;
  const n = voice.list.find((x) => x.id === s.id);
  voice.sheet = null;
  await startNote({ label: n?.station_label ?? '', trip: n?.trip ?? '', scope: s.scope, rerecord: s.id });
}
