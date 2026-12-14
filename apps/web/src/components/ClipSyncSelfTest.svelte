<script lang="ts">
  // The clip playback self-test (lib/selftest-clip.ts), started by the link cavecad://selftest/clip-sync: waits for the
  // open cave's newest clip with depth, shows it in the real full view with Depth colour and Direction on, runs the test
  // and writes what it measured to the diagnostic log. Changes nothing in the cave.
  import { onMount, tick } from 'svelte';
  import PhotoView from './PhotoView.svelte';
  import { photos } from '../lib/photos.svelte';
  import { setDepthOn } from '../lib/depth-view';
  import { setDirectionOn } from '../lib/clip-track';
  import { dlog } from '../lib/native-bluetooth';
  import { runClipSync } from '../lib/selftest-clip';

  let { onclose }: { onclose: () => void } = $props();
  let clip = $state('');
  let ids = $state<string[]>([]);
  const log = (line: string) => {
    console.log(line);
    dlog(line);
  };

  onMount(() => {
    let alive = true;
    void (async () => {
      const storage = (() => { try { return localStorage; } catch { return null; } })();
      setDepthOn(storage, true);
      setDirectionOn(storage, true);
      const t0 = performance.now();
      while (alive && performance.now() - t0 < 60_000) {
        const found = [...photos.list].reverse().find((p) => p.seconds !== null && photos.depth[p.id] && photos.urls[p.id]);
        if (found) {
          clip = found.id;
          // a still photo to flip to and back, when there is one
          const still = photos.list.find((p) => p.seconds === null && photos.urls[p.id]);
          ids = still ? [still.id, found.id] : [found.id];
          break;
        }
        await new Promise((r) => setTimeout(r, 250));
      }
      if (!clip) {
        log(`clip-sync: no clip with depth loaded after 60 s (photos ${photos.list.length})`);
        onclose();
        return;
      }
      // a timeline of the opening: from the full view appearing to the first frame, and how busy the page was meanwhile
      const opened = performance.now();
      const marks: string[] = [];
      let worstRaf = 0;
      let lastRaf = opened;
      let watching = true;
      const raf = (now: number) => {
        worstRaf = Math.max(worstRaf, now - lastRaf);
        lastRaf = now;
        if (watching) requestAnimationFrame(raf);
      };
      requestAnimationFrame(raf);
      log(`clip-sync: clip ${clip} found after ${Math.round(opened - t0)} ms`);
      await tick();
      let video: HTMLVideoElement | null = null;
      for (let i = 0; i < 40 && !video; i++) {
        video = document.querySelector('.full .vwrap:not(.hidden) video');
        if (!video) await new Promise((r) => setTimeout(r, 100));
      }
      if (video) {
        const v = video as HTMLVideoElement & { requestVideoFrameCallback?: (cb: () => void) => number };
        for (const ev of ['loadedmetadata', 'loadeddata', 'canplay', 'playing']) v.addEventListener(ev, () => marks.push(`${ev} ${Math.round(performance.now() - opened)}`), { once: true });
        marks.push(`player found ${Math.round(performance.now() - opened)}`);
        if (v.readyState >= 1) marks.push(`(already had metadata at ${Math.round(performance.now() - opened)})`);
        await new Promise<void>((done) => {
          const stop = setTimeout(done, 3000);
          v.requestVideoFrameCallback?.(() => { marks.push(`first frame ${Math.round(performance.now() - opened)}`); clearTimeout(stop); done(); });
        });
        await new Promise((r) => setTimeout(r, 1000));
        watching = false;
        log(`clip-sync: opening timeline (ms after the full view appeared): ${marks.join(', ')}; worst page frame gap ${Math.round(worstRaf)} ms`);
      }
      if (!video) log('clip-sync: the full view showed no player');
      else {
        const info = photos.list.find((p) => p.id === clip);
        log(`clip-sync: clip facts: stored length ${info?.seconds ?? 'none'} s, span ${JSON.stringify(info?.span ?? null)}, poster ${info?.poster_at ?? 'none'}, mute ${!!info?.mute}, video duration ${video.duration.toFixed(2)} s`);
        await runClipSync(video, log, ids.length > 1);
      }
      if (alive) onclose();
    })();
    return () => { alive = false; };
  });
</script>

{#if clip}<PhotoView {ids} start={clip} onclose={() => onclose()} />{/if}
