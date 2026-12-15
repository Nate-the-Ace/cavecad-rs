// The open cave's voice notes in this browser: the list from the engine, each recording found where the cave keeps it
// (this browser's page store for a local cave, the cave's own `audio/` folder in the desktop app, the CaveCAD server for
// a member's cave) and checked against the size and SHA-256 the cave recorded; keeping new recordings (the entry is one
// undoable edit in the panel that made it); Re-record; playing one note at a time; and the transcript, made on the
// device itself where the phone can (`speechAvailableNative`), never anywhere else. A missing or changed recording is a
// status (the list names the file), never damage. The rules are in voice-files.ts; the microphone is recorder.svelte.ts.
import { untrack } from 'svelte';
import { whoIsHere } from './identity';
import { engine, type Scope, type VoiceNoteInfo } from './engine';
import { cave, changed } from './cave.svelte';
import { shelf } from './shelf.svelte';
import { idbPages } from './local-pages-idb';
import { cannotAdd, fetchPage, onServer, pages, refreshPages } from './cave-pages.svelte';
import { flushHeld, forgetHeld, heldFile, keepFile } from './keep-file.svelte';
import { isDesktop, readAudioNative, speechAvailableNative, speechLanguagesNative, speechProgressNative, speechTranscribeNative, writeAudioNative } from './desktop';
import { currentHome, homeAudioPath } from './cavefolder.svelte';
import { setClipTranscriber, sha256Hex } from './photo-files';
import { photos } from './photos.svelte';
import { SPEECH_RATE, downsample, noteExt, noteFileName, noteMime, noteProblem } from './voice-files';
import { isoLocal } from './media-time';

export type NoteStatus = 'ok' | 'missing' | 'changed' | 'loading';

export const voice = $state({
  list: [] as VoiceNoteInfo[],
  /** Object URLs of the recordings found, by note id. */
  urls: {} as Record<string, string>,
  status: {} as Record<string, NoteStatus>,
  /** What the last add said, or ''. */
  message: '',
  busy: false,
  /** This device can make a transcript on the device itself (the phone apps where the OS can). */
  speech: false,
  /** The languages it can make one in (BCP-47), for a note's Language. */
  languages: [] as string[],
  /** The note whose transcript is being made ('' for none), and its text so far. */
  transcribing: '',
  partial: '',
  /** The note playing ('' for none) and how far in (seconds). */
  playing: '',
  position: 0,
  /** The note sheet shown by the phone shell after a recording, and the panel it was recorded in. */
  sheet: null as { id: string; scope: Scope } | null,
  /** Words heard in station video clips, by photo id, made on the device (the clip sheet offers them as the caption). */
  clipText: {} as Record<string, string>,
});

/** Recordings found this session, by path. */
const found = new Map<string, Blob>();

const typed = (blob: Blob, path: string): Blob => (blob.type ? blob : new Blob([blob], { type: noteMime(path) }));

async function findRecording(n: VoiceNoteInfo): Promise<Blob | null> {
  const mem = found.get(n.path) ?? heldFile(n.path);
  if (mem) return mem;
  if (shelf.currentId) {
    try {
      const got = await idbPages.get(shelf.currentId, n.path);
      if (got) return got.blob;
    } catch {
      /* storage blocked: try the folder */
    }
  }
  const home = currentHome();
  if (isDesktop() && home?.kind === 'path') {
    try {
      return new Blob([await readAudioNative(homeAudioPath(home), noteFileName(n.path))], { type: noteMime(n.path) });
    } catch {
      /* not in the folder */
    }
  }
  const page = pages.notes.find((pg) => pg.path === n.path);
  return page ? fetchPage(page) : null;
}

let seq = 0;

/** Reads the notes again and finds (and checks) the recordings not found yet. */
export async function refreshNotes(): Promise<void> {
  const mine = ++seq;
  let list: VoiceNoteInfo[] = [];
  try {
    list = engine.noteList();
  } catch {
    list = []; // the engine has not loaded yet
  }
  voice.list = list;
  const settled = (id: string) => voice.status[id] === 'ok' || voice.status[id] === 'changed';
  if (onServer() && list.some((n) => !settled(n.id) && !pages.notes.some((pg) => pg.path === n.path))) await refreshPages();
  for (const n of list) {
    if (settled(n.id)) continue;
    voice.status[n.id] = 'loading';
    const blob = await findRecording(n);
    if (mine !== seq) return;
    if (!blob) {
      voice.status[n.id] = 'missing';
      continue;
    }
    const sound = typed(blob, n.path);
    found.set(n.path, sound);
    voice.status[n.id] = sound.size === n.size && (await sha256Hex(sound)) === n.sha ? 'ok' : 'changed';
    voice.urls[n.id] ??= URL.createObjectURL(sound);
  }
}

/** Forgets the recordings of the cave that was open. */
function forget() {
  stopPlaying();
  for (const u of Object.values(voice.urls)) URL.revokeObjectURL(u);
  voice.urls = {};
  voice.status = {};
  voice.list = [];
  voice.message = '';
  voice.sheet = null;
  found.clear();
  voice.clipText = {};
  clipsAsked.clear();
  forgetHeld();
}

/**
 * Follows the open cave: its notes are listed again after every change, and recordings added before a new local cave
 * had its shelf id are kept under it once it has one. Asks once whether this device can make transcripts. Call once,
 * at start-up.
 */
export function startVoice(): () => void {
  void speechAvailableNative().then((on) => {
    voice.speech = on;
    if (on) void speechLanguagesNative().then((l) => (voice.languages = l));
    setClipTranscriber(on ? clipWords : null); // the clip sheet offers words heard only where this device makes them
  });
  let opened = -1;
  return $effect.root(() => {
    $effect(() => {
      void cave.version;
      const now = cave.opened;
      untrack(() => {
        if (now !== opened) {
          forget();
          opened = now;
        }
        void refreshNotes();
      });
    });
    $effect(() => {
      const key = shelf.currentId;
      untrack(() => void flushHeld(key).then((m) => m && (voice.message = m)));
    });
  });
}

/** Keeps a recording where the open cave keeps its files. `kept` false when it is kept nowhere. */
async function keepRecording(path: string, file: Blob, sha: string): Promise<{ kept: boolean; message: string }> {
  found.set(path, file);
  // kept on this device first, always; a server cave has it uploaded from there (now, or when the network is back)
  let { kept, message } = await keepFile(path, file, sha, 'voice note');
  const home = currentHome();
  if (isDesktop() && home?.kind === 'path') {
    try {
      const name = noteFileName(path);
      const at = await writeAudioNative(homeAudioPath(home), name, new Uint8Array(await file.arrayBuffer()));
      kept = true;
      if (at !== name) message = `A different file already had this note’s name in the audio folder, so it was written as ${at}.`;
    } catch {
      message ||= 'The voice note could not be written to the cave’s audio folder.';
    }
  }
  return { kept, message };
}

/** Where new notes go: a station id (the Notes panel's picked station), or the label of the station stood at (the
 *  phone), and the trip (the phone: the survey session's trip; '' for the trip that reached the station). */
export interface NoteTarget {
  station: string;
  label: string;
  trip: string;
}

/** One recording to keep as a note: the file, its extension, its length (null: unknown) and when it was made. */
interface Sound {
  file: Blob;
  name: string;
  seconds: number | null;
  at: number;
}

async function keepNotes(sounds: Sound[], to: NoteTarget, scope: Scope): Promise<{ ids: string[]; message: string }> {
  const no = cannotAdd('voice notes');
  if (no) return { ids: [], message: (voice.message = no) };
  if (!to.station && !to.label.trim()) return { ids: [], message: (voice.message = 'Pick a station first: a voice note is kept at a station.') };
  const said: string[] = [];
  const ids: string[] = [];
  voice.busy = true;
  try {
    for (const s of sounds) {
      const problem = noteProblem(s.name, s.file.size, s.file.type);
      if (problem) {
        said.push(problem);
        continue;
      }
      const sha = await sha256Hex(s.file);
      const ext = noteExt(s.name, s.file.type)!;
      // The recording is kept first, then the note is added with the id it was kept under. Never an undo after an
      // await: another edit may have landed in the same panel's history meanwhile (a Bluetooth shot in the notebook).
      const plan = engine.noteNew(ext);
      const kept = await keepRecording(plan.path, typed(s.file, plan.path), sha);
      if (!kept.kept) {
        said.push(kept.message || 'The voice note could not be kept, so it was not added.');
        continue;
      }
      // the note and who recorded it (the person using this device; changeable) are one undo step (nothing awaited between);
      // with no account name and no typed name, NoteBy stays empty: a device name never becomes a caver
      const by = whoIsHere();
      const r = engine.editGroup(() => {
        const made = engine.noteAdd(
          { id: plan.id, ext, sha, size: s.file.size, station: to.station, label: to.label, trip: to.trip, title: '', text: '', seconds: s.seconds, recorded_at: isoLocal(new Date(s.at)) },
          scope,
        );
        if (typeof made !== 'string' && by) engine.noteSetByName([made.id], by, scope);
        return made;
      });
      if (typeof r === 'string') {
        said.push(r.replace(/^error: /, '')); // the recording stays kept, unused: never damage
        continue;
      }
      ids.push(r.id);
      if (kept.message) said.push(kept.message);
    }
  } finally {
    voice.busy = false;
    changed();
  }
  voice.message = said.join(' ');
  await refreshNotes(); // the sheet that opens next shows the new note at once
  return { ids, message: voice.message };
}

/** Keeps what the Note button recorded as a note at `to`, one undoable edit in `scope`. Its id (or '') and what to say. */
export async function saveRecording(blob: Blob, ext: string, seconds: number, to: NoteTarget, scope: Scope): Promise<{ id: string; message: string }> {
  const r = await keepNotes([{ file: blob, name: `note.${ext}`, seconds, at: Date.now() }], to, scope);
  return { id: r.ids[0] ?? '', message: r.message };
}

/** How long a recording is (seconds), from the browser's own player; null when it cannot tell. */
function lengthOf(file: Blob): Promise<number | null> {
  return new Promise((resolve) => {
    const a = new Audio();
    const url = URL.createObjectURL(file);
    const done = (v: number | null) => {
      URL.revokeObjectURL(url);
      clearTimeout(timer);
      resolve(v);
    };
    const timer = setTimeout(() => done(null), 4000);
    a.preload = 'metadata';
    a.onloadedmetadata = () => done(Number.isFinite(a.duration) ? a.duration : null);
    a.onerror = () => done(null);
    a.src = url;
  });
}

/** Adds audio files (the Notes panel's Add audio files…, or a drop) as notes at `to`, each one undoable edit in `scope`;
 *  where this device can, each one's text is made on the device. Gives back what to tell the person, or ''. */
export async function addNotes(files: File[], to: NoteTarget, scope: Scope): Promise<string> {
  const sounds: Sound[] = [];
  for (const f of files) sounds.push({ file: f, name: f.name, seconds: await lengthOf(f), at: f.lastModified || Date.now() });
  const r = await keepNotes(sounds, to, scope);
  if (voice.speech) {
    for (const id of r.ids) {
      const n = voice.list.find((x) => x.id === id);
      const blob = n ? found.get(n.path) : undefined;
      if (blob) await transcribeNote(id, await samplesOf(blob), scope);
    }
  }
  return r.message;
}

/**
 * Re-record: replaces the sound of note `id` with `blob` (same note, title, station and trip), one undoable edit in
 * `scope`. The recording it replaces stays in the package, so an undo brings it back. `ok` false when nothing changed
 * (the caller still has the recording and offers to try again); `message` is what to tell the person, or ''.
 */
export async function rerecordNote(id: string, blob: Blob, ext: string, seconds: number, scope: Scope): Promise<{ ok: boolean; message: string }> {
  const no = (message: string) => ({ ok: false, message });
  const problem = noteProblem(`note.${ext}`, blob.size, blob.type);
  if (problem) return no(problem);
  const sha = await sha256Hex(blob);
  // The new recording is kept first, then the Re-record is made (no undo after an await: see keepNotes).
  const path = engine.noteRerecordPath(id, sha, ext);
  if (path.startsWith('error')) return no(path.replace(/^error: /, ''));
  const kept = await keepRecording(path, typed(blob, path), sha);
  if (!kept.kept) return no(kept.message || 'The new recording could not be kept, so the note is unchanged.');
  const r = engine.noteRerecord(id, { ext, sha, size: blob.size, text: '', seconds, recorded_at: isoLocal() }, scope);
  if (typeof r === 'string') return no(r.replace(/^error: /, ''));
  if (voice.playing === id) stopPlaying();
  const old = voice.urls[id];
  if (old) URL.revokeObjectURL(old);
  delete voice.urls[id];
  delete voice.status[id]; // found afresh at its new path
  changed();
  await refreshNotes();
  return { ok: true, message: kept.message };
}

/** A recording's sound as 16 kHz samples (decoded by the browser), for the on-device transcript; empty when it cannot be decoded. */
export async function samplesOf(blob: Blob): Promise<Int16Array> {
  const ctx = new AudioContext();
  try {
    const buf = await ctx.decodeAudioData(await blob.arrayBuffer());
    return downsample(buf.getChannelData(0), buf.sampleRate);
  } catch {
    return new Int16Array(0);
  } finally {
    void ctx.close().catch(() => {});
  }
}

/** The transcripts asked for, one after another: the device makes one at a time (a second would be refused as busy). */
let speechTurn: Promise<unknown> = Promise.resolve();

/**
 * The on-device transcript of `pcm` (16 kHz samples), with the text so far in `onPartial` while it is made. Null where
 * this device cannot make one, or when nothing was recognised. Transcripts wait their turn (a clip's words being made
 * never makes a note's transcript fail). Never sends the sound anywhere.
 */
export function transcribeSamples(pcm: Int16Array, onPartial: (text: string) => void, lang = ''): Promise<string | null> {
  if (!voice.speech || !pcm.length) return Promise.resolve(null);
  const mine = speechTurn.then(async () => {
    const poll = setInterval(() => void speechProgressNative().then(onPartial, () => {}), 400);
    try {
      return await speechTranscribeNative(new Uint8Array(pcm.buffer, pcm.byteOffset, pcm.byteLength), SPEECH_RATE, lang);
    } catch {
      return null;
    } finally {
      clearInterval(poll);
    }
  });
  speechTurn = mine.catch(() => null);
  return mine;
}

/** Makes note `id`'s text on the device (nothing where it cannot) and writes it, one undoable edit in `scope`; while it
 *  is made the sheet shows `voice.partial`. */
export async function transcribeNote(id: string, pcm: Int16Array, scope: Scope, lang = ''): Promise<void> {
  if (!voice.speech || !pcm.length) return;
  voice.transcribing = id;
  voice.partial = '';
  const text = await transcribeSamples(
    pcm,
    (t) => {
      if (voice.transcribing === id) voice.partial = t;
    },
    lang,
  );
  voice.transcribing = '';
  voice.partial = '';
  if (text?.trim() && voice.list.some((n) => n.id === id)) {
    engine.setNoteText(id, text, scope);
    changed();
    await refreshNotes();
  }
}

/** Transcribe again: note `id`'s text made anew on the device in its Language (one undo step in `scope`; a hand-edited
 *  text is only replaced when a person asks for this). Gives what to tell them, or '' when it was done. */
export async function transcribeAgain(id: string, scope: Scope = 'notes'): Promise<string> {
  const n = voice.list.find((x) => x.id === id);
  const url = voice.urls[id];
  if (!voice.speech) return 'This device cannot make transcripts.';
  if (!n || !url) return 'The recording is not on this device.';
  if (n.language && !voice.languages.includes(n.language)) return 'This device cannot make text in that language.';
  const pcm = await samplesOf(await (await fetch(url)).blob()); // an object URL of this browser: nothing leaves the device
  if (!pcm.length) return 'This device cannot read that recording.';
  await transcribeNote(id, pcm, scope, n.language);
  return '';
}

/** Clips whose words were asked for this session (each is transcribed once). */
const clipsAsked = new Set<string>();

/** The words heard in clip `p` for the clip sheet's Caption: '' until its on-device transcript is done (it is started the
 *  first time the sheet asks, outside the sheet's reactive read), and '' when nothing was recognised. */
function clipWords(p: { id: string; seconds: number | null }): string {
  if (!clipsAsked.has(p.id)) {
    clipsAsked.add(p.id);
    setTimeout(() => void heardIn(p.id), 0); // never write state while the sheet is reading it
  }
  return voice.clipText[p.id] ?? '';
}

async function heardIn(id: string): Promise<void> {
  const url = photos.urls[id];
  if (!url) {
    clipsAsked.delete(id); // not found yet: asked again when the sheet reads it next
    return;
  }
  const clip = await (await fetch(url)).blob(); // an object URL of this browser: nothing leaves the device
  const text = await transcribeSamples(await samplesOf(clip), () => {});
  if (text?.trim()) voice.clipText[id] = text.trim();
}

let player: HTMLAudioElement | null = null;
/** Where to start the note being loaded (a scrub on a note that was not playing), or null. */
let pendingSeek: number | null = null;

/** Moves note `id`'s playhead to `t` seconds, starting it when it is not the one playing. */
export function seekNote(id: string, t: number): void {
  if (voice.playing !== id) {
    pendingSeek = t;
    playNote(id);
    return;
  }
  if (player) player.currentTime = t;
  voice.position = t;
}

/** Plays note `id` (or stops it when it is the one playing). One note plays at a time. */
export function playNote(id: string): void {
  if (voice.playing === id) {
    stopPlaying();
    return;
  }
  const url = voice.urls[id];
  if (!url) return;
  player ??= new Audio();
  player.pause();
  player.ontimeupdate = () => (voice.position = player?.currentTime ?? 0);
  player.onloadedmetadata = () => {
    if (pendingSeek !== null && player) player.currentTime = pendingSeek;
    pendingSeek = null;
  };
  player.onended = () => ((voice.playing = ''), (voice.position = 0));
  player.onerror = () => {
    voice.playing = '';
    voice.message = 'This device cannot play that recording’s type.';
  };
  player.src = url;
  voice.position = 0;
  voice.playing = id;
  void player.play().catch(() => (voice.playing = ''));
}

/** Stops whatever note is playing. */
export function stopPlaying(): void {
  player?.pause();
  voice.playing = '';
  voice.position = 0;
}
