<script lang="ts">
  // The phone's Photo button (Survey action strip, Sketch bar). It opens the phone's own chooser: take a photo with the
  // camera, or pick one from the library. The camera's heading and tilt are read from the orientation sensors as it
  // opens (iOS asks for permission once) and kept only for a picture made after the press (`isFreshShot`). The photo is
  // saved at the station stood at (`survey.standing`) as one undo step in `scope`, then the "Photo at <station>" sheet
  // shows: caption, station, Retake (a new picture for the same photo), Done (back to surveying).
  import { Camera } from '@lucide/svelte';
  import PhotoSheet from './PhotoSheet.svelte';
  import type { Scope } from '../lib/engine';
  import { survey } from '../lib/survey.svelte';
  import { cave } from '../lib/cave.svelte';
  import { addPhotos, retakePhoto } from '../lib/photos.svelte';
  import { cameraAim, isFreshShot, type OrientationSample } from '../lib/photo-files';

  let { scope, strip = false }: { scope: Scope; strip?: boolean } = $props();
  type Aim = { heading: number | null; tilt: number | null };
  const NONE: Aim = { heading: null, tilt: null };
  let input: HTMLInputElement;
  let pressedAt = 0;
  let aimNow: Promise<Aim> | null = null;
  let retaking = '';
  let sheet = $state('');
  let message = $state('');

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

  /** Opens the chooser (camera or library), reading the aim as it opens. `photo`: the photo to retake, or '' for a new one. */
  function open(photo = '') {
    retaking = photo;
    pressedAt = Date.now();
    aimNow = readAim();
    input.click(); // in the same tap: the browser only opens the camera from a person's press
  }

  async function got() {
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    const measured = (await aimNow) ?? NONE;
    aimNow = null;
    const aim = isFreshShot(file.lastModified, pressedAt) ? measured : NONE;
    if (retaking) {
      message = await retakePhoto(retaking, file, scope, aim);
      return;
    }
    const r = await addPhotos([file], { station: '', label: survey.standing, trip: cave.trip }, scope, aim); // the survey session's trip
    message = r.message;
    if (r.ids[0]) sheet = r.ids[0]; // saved already: the sheet only adds a caption or changes the station
    else if (message) setTimeout(() => (message = ''), 6000);
  }
</script>

<span class="cam" class:strip>
  <button aria-label="Take a photo at {survey.standing || 'the station'}" title="Take a photo at the station you stand at" disabled={!survey.standing} onclick={() => open()}>
    <Camera size={18} />{#if strip}<span>Photo</span>{/if}
  </button>
  <input bind:this={input} type="file" accept="image/*,video/*" hidden onchange={() => void got()} />
  {#if message && !sheet}<span class="msg" role="status">{message}</span>{/if}
</span>
{#if sheet}<PhotoSheet id={sheet} {scope} onretake={() => open(sheet)} onclose={() => ((sheet = ''), (message = ''))} />{/if}

<style>
  .cam { position: relative; display: inline-flex; flex: none; }
  .cam.strip { flex: 1 1 0; min-width: 0; }
  .cam button { min-width: var(--p-hit, 40px); min-height: var(--p-hit, 40px); display: inline-flex; align-items: center; justify-content: center; gap: 6px; touch-action: manipulation; cursor: pointer; }
  .cam:not(.strip) button { padding: 0; border: 0; border-radius: var(--p-radius, 6px); background: none; color: var(--text); }
  .cam.strip button { flex: 1; }
  .cam button:disabled { opacity: 0.35; }
  .msg { position: absolute; bottom: 100%; left: 0; z-index: 5; width: max-content; max-width: 260px; padding: 4px 8px; border-radius: 6px; background: var(--panel); border: 1px solid var(--line); font-size: 12px; }
</style>
