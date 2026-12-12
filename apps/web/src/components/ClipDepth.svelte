<script lang="ts">
  // Depth over a clip with depth (spec Part G): the Depth switch tints the picture by distance (viridis: yellow near,
  // purple far) with a scale in the chosen units, off by default and remembered on this device; the Measure switch
  // takes taps on the paused clip: one for a distance from the camera, two for the distance between the points, each
  // with its uncertainty ("estimated" for ARCore's guess). Save as note keeps the picks as a ClipMeasure; the distance
  // is worked out from the depth file each time. The video is given by the page (full view or Photos panel). Picks are in
  // the clip's pixels as shown; crates/cave-depth turns them back to the sensor's way up.
  import { onDestroy } from 'svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { engine, type DepthInfo } from '../lib/engine';
  import { followIfPlaying } from '../lib/clip-track';
  import { depthImage, depthOn, measureWords, scaleLabels, setDepthOn, type DepthMeasure } from '../lib/depth-view';

  let { video, photo, info }: { video: HTMLVideoElement | null; photo: string; info: DepthInfo } = $props();
  const storage = (() => {
    try {
      return localStorage;
    } catch {
      return null;
    }
  })();
  let colour = $state(depthOn(storage));
  let measuring = $state(false);
  let picks = $state<[number, number][]>([]);
  let result = $state<DepthMeasure | null>(null);
  let missed = $state(false);
  let saving = $state(false);
  let words = $state('');
  let message = $state('');
  let canvas: HTMLCanvasElement;
  let frame = 0;
  /** The depth frame the tint was last built from (-1: none yet), and the reused pixels it was built into. */
  let tintFrame = -1;
  let tint: ImageData | null = null;
  const scratch = typeof document !== 'undefined' ? document.createElement('canvas') : null;

  /** The video's picture area on screen (object-fit: contain) and its pixel size. */
  function box() {
    if (!video) return null;
    const r = video.getBoundingClientRect();
    const vw = video.videoWidth || 1;
    const vh = video.videoHeight || 1;
    const k = Math.min(r.width / vw, r.height / vh);
    return { left: (r.width - vw * k) / 2, top: (r.height - vh * k) / 2, k, vw, vh, w: r.width, h: r.height };
  }

  function draw() {
    if (!canvas || !video) return;
    const b = box();
    if (!b) return;
    // resize only when the box changed: setting a canvas's size every frame reallocates it
    const cw = Math.round(b.w);
    const ch = Math.round(b.h);
    if (canvas.width !== cw || canvas.height !== ch) {
      canvas.width = cw;
      canvas.height = ch;
    }
    const g = canvas.getContext('2d');
    if (!g) return;
    g.clearRect(0, 0, canvas.width, canvas.height);
    if (colour && scratch) {
      // the tint is rebuilt only when the depth frame changes (about 10 times a second), into a reused buffer; between
      // changes the same tint is drawn again
      const at = engine.depthFrameIndex(photo, video.currentTime);
      if (at !== tintFrame) {
        const mm = engine.depthFrame(photo, video.currentTime);
        const sg = scratch.getContext('2d');
        if (mm.length === info.width * info.height && sg) {
          if (scratch.width !== info.width || scratch.height !== info.height) {
            scratch.width = info.width;
            scratch.height = info.height;
          }
          tint ??= new ImageData(info.width, info.height);
          depthImage(mm, info.width, info.height, 110, tint.data);
          sg.putImageData(tint, 0, 0);
          tintFrame = at;
        } else tintFrame = -1;
      }
      if (tintFrame >= 0) {
          g.imageSmoothingEnabled = true;
          // the depth is the sensor's way up and may cover more than the clip (a 16:9 clip is the middle of a 4:3
          // depth image): take the part under the clip, then turn it as the clip is shown (crates/cave-depth does the same
          // for picks)
          const s = Math.min(info.width / info.video_width, info.height / info.video_height);
          const sw = info.video_width * s;
          const sh = info.video_height * s;
          const turned = info.rotation % 180 !== 0;
          const [dw, dh] = turned ? [b.vh * b.k, b.vw * b.k] : [b.vw * b.k, b.vh * b.k];
          g.save();
          g.translate(b.left + (b.vw * b.k) / 2, b.top + (b.vh * b.k) / 2);
          g.rotate((info.rotation * Math.PI) / 180);
          g.drawImage(scratch, (info.width - sw) / 2, (info.height - sh) / 2, sw, sh, -dw / 2, -dh / 2, dw, dh);
          g.restore();
      }
    }
    // the picks and their labels
    const at = (p: [number, number]) => [b.left + p[0] * b.k, b.top + p[1] * b.k] as const;
    g.font = '13px system-ui, sans-serif';
    g.lineWidth = 2;
    g.strokeStyle = '#fff';
    g.fillStyle = '#fff';
    const w = result ? measureWords(result, cave.units) : null;
    picks.forEach((p, i) => {
      const [x, y] = at(p);
      g.beginPath();
      g.arc(x, y, 6, 0, Math.PI * 2);
      g.stroke();
      const label = w ? (i === 0 ? w.aLabel : w.bLabel) : '';
      if (label) g.fillText(label, x + 9, y - 9);
    });
    if (picks.length === 2) {
      const [x0, y0] = at(picks[0]);
      const [x1, y1] = at(picks[1]);
      g.setLineDash([6, 4]);
      g.beginPath();
      g.moveTo(x0, y0);
      g.lineTo(x1, y1);
      g.stroke();
      g.setLineDash([]);
      if (w?.mid) g.fillText(w.mid, (x0 + x1) / 2 + 6, (y0 + y1) / 2 - 8);
    }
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
      picks = [];
      result = null;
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
    void colour;
    void picks.length;
    void result;
    draw();
  });
  onDestroy(() => cancelAnimationFrame(frame));

  function toggleColour() {
    colour = !colour;
    setDepthOn(storage, colour);
  }
  function toggleMeasure() {
    measuring = !measuring;
    picks = [];
    result = null;
    missed = false;
    if (measuring) video?.pause();
  }
  function tap(e: MouseEvent) {
    if (!measuring || !video) return;
    const b = box();
    if (!b) return;
    const r = canvas.getBoundingClientRect();
    const x = (e.clientX - r.left - b.left) / b.k;
    const y = (e.clientY - r.top - b.top) / b.k;
    if (x < 0 || y < 0 || x > b.vw || y > b.vh) return;
    picks = picks.length >= 2 ? [[x, y]] : [...picks, [x, y]];
    result = engine.depthMeasure(photo, video.currentTime, picks[0], picks[1] ?? null);
    missed = result === null;
  }
  function save() {
    if (!video || !picks.length || !result) return;
    const r = engine.measureAdd({ photo, at: video.currentTime, a: picks[0], b: picks[1] ?? null, label: words });
    message = typeof r === 'string' ? r.replace(/^error: /, '') : 'Saved with the clip.';
    saving = false;
    words = '';
    changed();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions: taps on the picture are picks; the switches are buttons -->
<canvas class="dp" class:live={measuring} bind:this={canvas} onclick={tap}></canvas>
{#if colour}
  <div class="scale" aria-label="Depth scale">{#each scaleLabels(cave.units) as l}<span>{l}</span>{/each}</div>
{/if}
<div class="sw">
  <button class:on={colour} aria-pressed={colour} onclick={toggleColour}>Depth</button>
  <button class:on={measuring} aria-pressed={measuring} onclick={toggleMeasure}>Measure</button>
</div>
{#if measuring}
  <div class="line" role="status">
    {#if missed}No depth there. Tap somewhere else.
    {:else if result}{measureWords(result, cave.units).line} · <button class="link" onclick={() => (saving = true)}>Save as note</button>
    {:else}Tap a point on the paused clip.{/if}
    {#if saving}
      <span class="save"><input bind:value={words} placeholder="What is it? (chamber, pool…)" /><button onclick={save}>Save</button><button onclick={() => (saving = false)}>Cancel</button></span>
    {/if}
    {#if message}<span class="msg">{message}</span>{/if}
  </div>
{/if}

<style>
  .dp { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; }
  .dp.live { pointer-events: auto; cursor: crosshair; }
  .scale { position: absolute; right: 6px; top: 50%; transform: translateY(-50%); display: flex; flex-direction: column; justify-content: space-between; height: 40%; padding: 4px 4px 4px 14px; font-size: 11px; color: #fff; background: linear-gradient(#fde725, #35b779, #31688e, #440154) left / 8px 100% no-repeat; text-shadow: 0 1px 2px #000; }
  .sw { position: absolute; right: 100px; bottom: 44px; z-index: 2; display: flex; gap: 6px; }
  .sw button { min-height: 32px; padding: 0 10px; border-radius: 16px; border: 1px solid rgba(255, 255, 255, 0.6); background: rgba(0, 0, 0, 0.45); color: #fff; font: inherit; font-size: 12px; cursor: pointer; }
  .sw button.on { background: #2563eb; border-color: #2563eb; }
  .line { position: absolute; left: 8px; right: 8px; bottom: 82px; z-index: 2; padding: 6px 10px; border-radius: 8px; background: rgba(0, 0, 0, 0.6); color: #fff; font-size: 13px; }
  .link { border: 0; background: none; color: #9ec5ff; font: inherit; cursor: pointer; padding: 0; text-decoration: underline; }
  .save { display: flex; gap: 6px; margin-top: 6px; }
  .save input { flex: 1; min-height: 32px; font: inherit; }
  .msg { margin-left: 8px; color: #b8f5c8; }
</style>
