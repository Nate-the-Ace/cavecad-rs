<script lang="ts">
  // The direction overlay over a playing clip: a canvas the size of the video, redrawn every frame while it plays (and
  // when it seeks), from the clip's track at the video's current time, in true heading (the declination at its station).
  // The Direction toggle is on by default and remembered on this device. `onaim` hears the true heading now (the
  // desktop Photos panel moves the Map's line with it).
  import { onDestroy } from 'svelte';
  import { directionOn, setDirectionOn, trackAt, trueHeading, type ClipTrack, followIfPlaying } from '../lib/clip-track';
  import { drawDirection } from '../lib/clip-overlay';

  let { video, track, declination, onaim }: { video: HTMLVideoElement | null; track: ClipTrack; declination: number | null; onaim?: (trueHeading: number | null, tilt: number | null) => void } = $props();
  const storage = (() => {
    try {
      return localStorage;
    } catch {
      return null;
    }
  })();
  let on = $state(directionOn(storage));
  let canvas: HTMLCanvasElement;
  let frame = 0;

  function draw() {
    if (!video || !canvas) return;
    const a = trackAt(track, video.currentTime);
    const head = trueHeading(a.heading, declination);
    onaim?.(head, a.tilt);
    const r = video.getBoundingClientRect();
    // resize only when the box changed: setting a canvas's size every frame reallocates it
    const cw = Math.max(1, Math.round(r.width));
    const ch = Math.max(1, Math.round(r.height));
    if (canvas.width !== cw || canvas.height !== ch) {
      canvas.width = cw;
      canvas.height = ch;
    }
    const g = canvas.getContext('2d');
    if (!g) return;
    g.clearRect(0, 0, canvas.width, canvas.height);
    if (on) drawDirection(g, canvas.width, canvas.height, head, a.tilt);
  }
  function loop() {
    draw();
    if (video && !video.paused && !video.ended) frame = requestAnimationFrame(loop);
  }
  $effect(() => {
    const v = video;
    if (!v) return;
    const play = () => {
      cancelAnimationFrame(frame);
      loop();
    };
    v.addEventListener('play', play);
    v.addEventListener('seeked', draw);
    v.addEventListener('loadeddata', draw);
    // the box changes size while paused too (its size arrives with the clip's, the phone turns): draw to the new size
    const sized = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(() => draw());
    sized?.observe(v);
    draw();
    followIfPlaying(v, play); // it may appear after the clip began playing
    return () => {
      v.removeEventListener('play', play);
      v.removeEventListener('seeked', draw);
      v.removeEventListener('loadeddata', draw);
      sized?.disconnect();
      cancelAnimationFrame(frame);
    };
  });
  $effect(() => {
    void on;
    draw();
  });
  onDestroy(() => cancelAnimationFrame(frame));
  function toggle() {
    on = !on;
    setDirectionOn(storage, on);
  }
</script>

<canvas class="ov" bind:this={canvas} aria-hidden="true"></canvas>
<button class="tog" class:on aria-pressed={on} onclick={toggle}>Direction</button>

<style>
  .ov { position: absolute; inset: 0; z-index: 1; width: 100%; height: 100%; pointer-events: none; } /* over the depth tint */
  .tog { position: absolute; right: 8px; bottom: 44px; z-index: 2; min-height: 32px; padding: 0 10px; border-radius: var(--sq, 16px); border: 1px solid rgba(255, 255, 255, 0.6); background: rgba(0, 0, 0, 0.45); color: #fff; font: inherit; font-size: var(--small, 12px); cursor: pointer; }
  .tog.on { background: #2563eb; border-color: #2563eb; }
</style>
