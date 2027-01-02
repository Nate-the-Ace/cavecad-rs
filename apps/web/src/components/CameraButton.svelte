<script lang="ts">
  // The phone's Photo button (Survey action strip, Sketch bar). In the phone apps it offers Photo and Video. Video
  // records with the phone's camera at 720p, with sound, stopping at 30 s, while the app samples heading and tilt (the
  // direction track). In the plain browser it opens the system chooser (camera for a photo or a video, or the
  // library); a clip chosen there gets no direction track, because the page cannot tell when the camera started and
  // stopped recording (only when the chooser came back, after the camera's own review), and a shifted track is worse
  // than none. The aim at the press is kept only for a picture made after it (`isFreshShot`). The photo or clip is saved at the station stood at (`survey.standing`) on the
  // session's trip, as one undo step in `scope`, then the sheet shows (caption, station, Retake, Done).
  // Spec 2026-12-14-notebook-videos ("Taking things for a station"): `station` saves at that station instead (the picked
  // station's slide-up on Sketch), with the recorder's guidance from it; `mode` offers only a photo or only a clip;
  // `ask` holds the picture and asks which station it is at (Notebook › Photos / Videos). A held picture is never
  // dropped: Cancel keeps it, with "Choose station" on the button's message to ask again.
  import { onMount } from 'svelte';
  import { Camera, Video } from '@lucide/svelte';
  import PhotoSheet from './PhotoSheet.svelte';
  import StationAsk from './StationAsk.svelte';
  import { engine, type Scope } from '../lib/engine';
  import { survey } from '../lib/survey.svelte';
  import { cave } from '../lib/cave.svelte';
  import { addPhotos, heldFor, holdPicture, photos, releasePicture, retakePhoto, type RawTrack } from '../lib/photos.svelte';
  import { cameraAim, isFreshShot, setLensFromFov, standingTarget, type OrientationSample } from '../lib/photo-files';
  import { deviceStorage, rememberedFor } from '../lib/photo-credit';
  import { clipRecorderAvailable, recordClipNative, takeClipNative } from '../lib/desktop';

  type Station = { id: string; label: string };
  let {
    scope,
    strip = false,
    station,
    mode = 'both',
    ask = false,
    label,
  }: { scope: Scope; strip?: boolean; station?: Station; mode?: 'both' | 'photo' | 'clip'; ask?: boolean; label?: string } = $props();
  /** The station's label the picture is for: the given station, else the one stood at. */
  const at = $derived(station?.label ?? survey.standing);
  /** Where a new picture is saved. */
  const target = (): { station: string; label: string; trip: string } => (station ? { station: station.id, label: '', trip: cave.trip } : standingTarget(survey, cave.trip));
  type Aim = { heading: number | null; tilt: number | null };
  const NONE: Aim = { heading: null, tilt: null };
  let input: HTMLInputElement;
  let pressedAt = 0;
  let aimNow: Promise<Aim> | null = null;
  let retaking = '';
  let sheet = $state('');
  let message = $state('');
  let recorder = $state(false);
  let choosing = $state(false);
  onMount(() => void clipRecorderAvailable().then((v) => (recorder = v)));

  type Permission = { requestPermission?: () => Promise<'granted' | 'denied'> };
  /** One reading of the orientation sensors (nothing after `ms` with none). Asks iOS for permission the first time. */
  async function readAim(ms = 600): Promise<Aim> {
    try {
      const D = (globalThis as unknown as { DeviceOrientationEvent?: Permission }).DeviceOrientationEvent;
      if (!D) return NONE;
      if (typeof D.requestPermission === 'function' && (await D.requestPermission()) !== 'granted') return NONE;
      const sample = await new Promise<OrientationSample | null>((resolve) => {
        const done = (s: OrientationSample | null) => {
          window.removeEventListener('deviceorientation', on);
          clearTimeout(timer);
          resolve(s);
        };
        const on = (e: Event) => done(e as unknown as OrientationSample);
        const timer = setTimeout(() => done(null), ms);
        window.addEventListener('deviceorientation', on);
      });
      return cameraAim(sample);
    } catch {
      return NONE;
    }
  }

  /** Opens the file chooser (`accept`: what it offers), reading the aim as it opens. `photo`: the photo to retake. */
  function open(photo: string, accept: string) {
    choosing = false;
    retaking = photo;
    pressedAt = Date.now();
    aimNow = readAim();
    input.accept = accept;
    input.click(); // in the same tap: the browser only opens the camera from a person's press
  }

  type Target = { station: string; label: string; trip: string };
  /** A picture or clip that could not be kept anywhere: held (never dropped) until Retry keeps it (at `to`, the station
   * it was meant for) or a new one replaces it. */
  let unkept = $state<{ file: File; aim: Aim; photo: string; raw: RawTrack | null; depth: Uint8Array | null; to?: Target } | null>(null);

  /** A picture or clip taken with `ask`, waiting for its station (`asking`: the question is open). Kept in `heldPictures`
   * (lib/photos.svelte.ts), not here, so it outlives this button: the same kind of button picks it up again. */
  const heldKey = $derived(`${scope}:${mode}`);
  const held = $derived(ask ? heldFor(heldKey) : null);
  let asking = $state(false);

  /** Saves a picture or clip: a new photo at `to` (default: the button's station; then the sheet), or the retake of `photo`. */
  async function save(file: File, aim: Aim, photo: string, raw: RawTrack | null, depth: Uint8Array | null = null, to?: Target) {
    if (photo) {
      message = await retakePhoto(photo, file, scope, aim, raw, depth);
      unkept = photos.unkept ? { file, aim, photo, raw, depth } : null;
      return;
    }
    // who took it: the trip's photographer; of several, the one picked last here for this trip (crates/cave-team)
    const by = cave.trip ? engine.tripPhotographer(cave.trip, rememberedFor(deviceStorage(), cave.trip)) : '';
    const r = await addPhotos([file], { ...(to ?? target()), by }, scope, aim, raw, depth);
    message = r.message;
    unkept = photos.unkept ? { file, aim, photo, raw, depth, to } : null;
    if (r.ids[0]) sheet = r.ids[0]; // saved already: the sheet only adds a caption or changes the station
    else if (message && !unkept) setTimeout(() => (message = ''), 6000);
  }

  /** Holds a new picture until its station is chosen (`ask`), or saves it. */
  async function keepNew(file: File, aim: Aim, raw: RawTrack | null, depth: Uint8Array | null) {
    if (ask) {
      holdPicture(heldKey, { file, aim, raw, depth });
      message = '';
      asking = true;
    } else await save(file, aim, '', raw, depth);
  }

  /** Saves the held picture at the chosen station, then the usual sheet. */
  async function keepAt(s: Station) {
    const h = held;
    if (!h) return;
    asking = false;
    await save(h.file, h.aim, '', h.raw, h.depth, { station: s.id, label: '', trip: cave.trip });
    // kept: no longer held; not kept: it stays held (one copy, not also an unkept one), and Choose station tries again
    if (unkept) unkept = null;
    else releasePicture(heldKey);
  }

  function retry() {
    const u = unkept;
    if (u) void save(u.file, u.aim, u.photo, u.raw, u.depth, u.to);
  }

  async function got() {
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    const measured = (await aimNow) ?? NONE;
    aimNow = null;
    const fresh = isFreshShot(file.lastModified, pressedAt);
    // no direction track from the chooser: when the clip started and stopped is unknown (see the top of this file)
    if (retaking) await save(file, fresh ? measured : NONE, retaking, null);
    else await keepNew(file, fresh ? measured : NONE, null, null);
  }

  /** The phone apps: records a clip with the native recorder and its direction samples. */
  async function recordVideo(photo: string) {
    choosing = false;
    const aim = readAim();
    try {
      // the cards' stations for the depth recorder's outlines and hints ("REAR: turn toward A3")
      let n = { forward: '', rear: '' };
      try {
        if (at) n = engine.stationNeighbours(at);
      } catch {
        /* no neighbours known */
      }
      const r = await recordClipNative({ current: at, forward: (station ? '' : survey.state.to.trim()) || n.forward, rear: n.rear });
      if (r.hfov) setLensFromFov((() => { try { return localStorage; } catch { return null; } })(), r.hfov);
      if (!r.path) return; // cancelled
      // the depth first (a phone that senses depth): taking a file deletes it, and a depth file that cannot be read
      // must never cost the clip, which is then kept without depth
      let depth: Uint8Array | null = null;
      if (r.depth_path) {
        try {
          depth = new Uint8Array(await takeClipNative(r.depth_path));
        } catch {
          depth = null;
        }
      }
      const bytes = await takeClipNative(r.path);
      const ext = r.path.toLowerCase().endsWith('.mov') ? 'mov' : 'mp4';
      const file = new File([bytes], `clip.${ext}`, { type: ext === 'mov' ? 'video/quicktime' : 'video/mp4', lastModified: Date.now() });
      const raw = r.ended !== null && r.samples.length >= 2 ? { samples: r.samples.map(([at, heading, tilt]) => ({ at, heading, tilt })), endAt: r.ended } : null;
      if (photo) await save(file, await aim, photo, raw, depth);
      else await keepNew(file, await aim, raw, depth);
    } catch (e) {
      message = e instanceof Error ? e.message : String(e);
    }
  }

  function press() {
    if (held) asking = true; // one held picture at a time: it is never replaced (or dropped) by the next
    else if (mode === 'photo') open('', 'image/*');
    else if (mode === 'clip') {
      if (recorder) void recordVideo('');
      else open('', 'video/*');
    } else if (recorder) choosing = !choosing;
    else open('', 'image/*,video/*');
  }
  const what = $derived(mode === 'photo' ? 'a photo' : mode === 'clip' ? 'a clip' : 'a photo or clip');
  const where = $derived(ask ? 'a station you choose after' : at || 'the station');
  function retake(id: string) {
    const p = photos.list.find((x) => x.id === id);
    if (p && p.seconds !== null && recorder) void recordVideo(id);
    else open(id, p && p.seconds !== null ? 'video/*' : 'image/*');
  }
</script>

<span class="cam" class:strip>
  <button
    aria-label="Take {what} at {where}"
    title={ask ? `Take ${what}, then choose its station` : station ? `Take ${what} at ${station.label}` : `Take ${what} at the station you stand at`}
    disabled={!ask && !at}
    onclick={press}
  >
    {#if mode === 'clip'}<Video size={18} />{:else}<Camera size={18} />{/if}{#if strip}<span>{label ?? 'Photo'}</span>{/if}
  </button>
  {#if choosing}
    <span class="choose" role="group" aria-label="Photo or video">
      <button onclick={() => open('', 'image/*')}><Camera size={16} /> Photo</button>
      <button onclick={() => void recordVideo('')}><Video size={16} /> Video</button>
    </span>
  {/if}
  <input bind:this={input} type="file" accept="image/*,video/*" hidden onchange={() => void got()} />
  {#if message && !sheet}<span class="msg" role="status">{message}{#if unkept}<button class="retry" onclick={retry}>Retry</button>{:else if held && !asking}<button class="retry" onclick={() => (asking = true)}>Choose station</button>{/if}</span>
  {:else if held && !asking}<span class="msg" role="status">Not kept yet: choose its station<button class="retry" onclick={() => (asking = true)}>Choose station</button></span>{/if}
</span>
{#if held && asking}<StationAsk what={held.file.type.startsWith('video') ? 'clip' : 'photo'} onkeep={(s) => void keepAt(s)} oncancel={() => (asking = false)} />{/if}
{#if sheet}<PhotoSheet id={sheet} {scope} onretake={() => retake(sheet)} onclose={() => ((sheet = ''), (message = ''))} />{/if}

<style>
  .cam { position: relative; display: inline-flex; flex: none; }
  .cam.strip { flex: 1 1 0; min-width: 0; }
  .cam > button { min-width: var(--p-hit, 40px); min-height: var(--p-hit, 40px); display: inline-flex; align-items: center; justify-content: center; gap: 6px; touch-action: manipulation; cursor: pointer; }
  .cam:not(.strip) > button { padding: 0; border: 0; border-radius: var(--p-radius, 6px); background: none; color: var(--text); }
  .cam.strip > button { flex: 1; }
  .cam button:disabled { opacity: 0.35; }
  .choose { position: absolute; bottom: 100%; right: 0; z-index: 6; display: flex; gap: 6px; padding: 6px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--sq, 10px); box-shadow: 0 4px 14px rgba(0, 0, 0, 0.18); }
  .choose button { min-height: 40px; display: inline-flex; align-items: center; gap: 6px; padding: 0 12px; }
  .msg .retry { margin-left: 6px; min-height: 0; padding: 2px 8px; }
  .msg { position: absolute; bottom: 100%; left: 0; z-index: 5; width: max-content; max-width: 260px; padding: 4px 8px; border-radius: var(--sq, 6px); background: var(--panel); border: 1px solid var(--line); font-size: var(--small, 12px); }
</style>
