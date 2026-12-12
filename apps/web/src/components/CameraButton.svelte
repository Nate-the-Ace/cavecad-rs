<script lang="ts">
  // The phone's Photo button (Survey action strip, Sketch bar). In the phone apps it offers Photo and Video. Video
  // records with the phone's camera at 720p, with sound, stopping at 30 s, while the app samples heading and tilt (the
  // direction track). In the plain browser it opens the system chooser (camera for a photo or a video, or the
  // library); a clip chosen there gets no direction track, because the page cannot tell when the camera started and
  // stopped recording (only when the chooser came back, after the camera's own review), and a shifted track is worse
  // than none. The aim at the press is kept only for a picture made after it (`isFreshShot`). The photo or clip is saved at the station stood at (`survey.standing`) on the
  // session's trip, as one undo step in `scope`, then the sheet shows (caption, station, Retake, Done).
  import { onMount } from 'svelte';
  import { Camera, Video } from '@lucide/svelte';
  import PhotoSheet from './PhotoSheet.svelte';
  import { engine, type Scope } from '../lib/engine';
  import { survey } from '../lib/survey.svelte';
  import { cave } from '../lib/cave.svelte';
  import { addPhotos, photos, retakePhoto, type RawTrack } from '../lib/photos.svelte';
  import { cameraAim, isFreshShot, setLensFromFov, standingTarget, type OrientationSample } from '../lib/photo-files';
  import { deviceStorage, rememberedFor } from '../lib/photo-credit';
  import { clipRecorderAvailable, recordClipNative, takeClipNative } from '../lib/desktop';

  let { scope, strip = false }: { scope: Scope; strip?: boolean } = $props();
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

  /** A picture or clip that could not be kept anywhere: held (never dropped) until Retry keeps it or a new one replaces it. */
  let unkept = $state<{ file: File; aim: Aim; photo: string; raw: RawTrack | null; depth: Uint8Array | null } | null>(null);

  /** Saves a picture or clip: a new photo at the standing station (then the sheet), or the retake of `photo`. */
  async function save(file: File, aim: Aim, photo: string, raw: RawTrack | null, depth: Uint8Array | null = null) {
    if (photo) {
      message = await retakePhoto(photo, file, scope, aim, raw, depth);
      unkept = photos.unkept ? { file, aim, photo, raw, depth } : null;
      return;
    }
    // who took it: the trip's photographer; of several, the one picked last here for this trip (crates/cave-team)
    const by = cave.trip ? engine.tripPhotographer(cave.trip, rememberedFor(deviceStorage(), cave.trip)) : '';
    const r = await addPhotos([file], { ...standingTarget(survey, cave.trip), by }, scope, aim, raw, depth);
    message = r.message;
    unkept = photos.unkept ? { file, aim, photo, raw, depth } : null;
    if (r.ids[0]) sheet = r.ids[0]; // saved already: the sheet only adds a caption or changes the station
    else if (message && !unkept) setTimeout(() => (message = ''), 6000);
  }

  function retry() {
    const u = unkept;
    if (u) void save(u.file, u.aim, u.photo, u.raw, u.depth);
  }

  async function got() {
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    const measured = (await aimNow) ?? NONE;
    aimNow = null;
    const fresh = isFreshShot(file.lastModified, pressedAt);
    // no direction track from the chooser: when the clip started and stopped is unknown (see the top of this file)
    await save(file, fresh ? measured : NONE, retaking, null);
  }

  /** The phone apps: records a clip with the native recorder and its direction samples. */
  async function recordVideo(photo: string) {
    choosing = false;
    const aim = readAim();
    try {
      // the cards' stations for the depth recorder's outlines and hints ("REAR: turn toward A3")
      const n = engine.stationNeighbours(survey.standing);
      const r = await recordClipNative({ current: survey.standing, forward: survey.state.to.trim() || n.forward, rear: n.rear });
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
      await save(file, await aim, photo, raw, depth);
    } catch (e) {
      message = e instanceof Error ? e.message : String(e);
    }
  }

  function press() {
    if (recorder) choosing = !choosing;
    else open('', 'image/*,video/*');
  }
  function retake(id: string) {
    const p = photos.list.find((x) => x.id === id);
    if (p && p.seconds !== null && recorder) void recordVideo(id);
    else open(id, p && p.seconds !== null ? 'video/*' : 'image/*');
  }
</script>

<span class="cam" class:strip>
  <button aria-label="Take a photo or clip at {survey.standing || 'the station'}" title="Take a photo or a clip at the station you stand at" disabled={!survey.standing} onclick={press}>
    <Camera size={18} />{#if strip}<span>Photo</span>{/if}
  </button>
  {#if choosing}
    <span class="choose" role="group" aria-label="Photo or video">
      <button onclick={() => open('', 'image/*')}><Camera size={16} /> Photo</button>
      <button onclick={() => void recordVideo('')}><Video size={16} /> Video</button>
    </span>
  {/if}
  <input bind:this={input} type="file" accept="image/*,video/*" hidden onchange={() => void got()} />
  {#if message && !sheet}<span class="msg" role="status">{message}{#if unkept}<button class="retry" onclick={retry}>Retry</button>{/if}</span>{/if}
</span>
{#if sheet}<PhotoSheet id={sheet} {scope} onretake={() => retake(sheet)} onclose={() => ((sheet = ''), (message = ''))} />{/if}

<style>
  .cam { position: relative; display: inline-flex; flex: none; }
  .cam.strip { flex: 1 1 0; min-width: 0; }
  .cam > button { min-width: var(--p-hit, 40px); min-height: var(--p-hit, 40px); display: inline-flex; align-items: center; justify-content: center; gap: 6px; touch-action: manipulation; cursor: pointer; }
  .cam:not(.strip) > button { padding: 0; border: 0; border-radius: var(--p-radius, 6px); background: none; color: var(--text); }
  .cam.strip > button { flex: 1; }
  .cam button:disabled { opacity: 0.35; }
  .choose { position: absolute; bottom: 100%; right: 0; z-index: 6; display: flex; gap: 6px; padding: 6px; background: var(--panel); border: 1px solid var(--line); border-radius: 10px; box-shadow: 0 4px 14px rgba(0, 0, 0, 0.18); }
  .choose button { min-height: 40px; display: inline-flex; align-items: center; gap: 6px; padding: 0 12px; }
  .msg .retry { margin-left: 6px; min-height: 0; padding: 2px 8px; }
  .msg { position: absolute; bottom: 100%; left: 0; z-index: 5; width: max-content; max-width: 260px; padding: 4px 8px; border-radius: 6px; background: var(--panel); border: 1px solid var(--line); font-size: 12px; }
</style>
