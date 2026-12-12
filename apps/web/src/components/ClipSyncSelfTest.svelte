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
      log(`clip-sync: clip ${clip} found after ${Math.round(performance.now() - t0)} ms`);
      await tick();
      let video: HTMLVideoElement | null = null;
      for (let i = 0; i < 40 && !video; i++) {
        video = document.querySelector('.full .vwrap:not(.hidden) video');
        if (!video) await new Promise((r) => setTimeout(r, 100));
      }
      if (!video) log('clip-sync: the full view showed no player');
      else await runClipSync(video, log, ids.length > 1);
      if (alive) onclose();
    })();
    return () => { alive = false; };
  });
</script>

{#if clip}<PhotoView {ids} start={clip} onclose={() => onclose()} />{/if}
