<script lang="ts">
  // The red bar shown while a voice note records, under the phone's tab row on every screen (Survey, Sketch, Notebook),
  // so surveying and sketching carry on: the station it records at, a level meter, the time and Stop.
  import { Square } from '@lucide/svelte';
  import { recorder, stopNote } from '../lib/recorder.svelte';
  import { MAX_NOTE_SECONDS, clock } from '../lib/voice-files';

  /** `slim`: the phone in the cave: one flat row over the bottom of the sketch, so the drawing does not move. */
  let { slim = false }: { slim?: boolean } = $props();
</script>

<div class="recbar" class:slim role="status" aria-label="Recording at {recorder.label || 'the station'}">
  <span class="top">
    <span class="dot"></span><b>Recording at {recorder.label || 'the station'}</b>
    <span class="time">{clock(recorder.seconds)}{#if recorder.seconds > MAX_NOTE_SECONDS - 30} of {clock(MAX_NOTE_SECONDS)}{/if}</span>
    <button onclick={stopNote} aria-label="Stop recording"><Square size={14} /> Stop</button>
  </span>
  <span class="wave" aria-hidden="true">{#each recorder.levels as l, i (i)}<i style:height="{Math.max(8, Math.round(l * 100))}%"></i>{/each}</span>
</div>

<style>
  .recbar { flex: none; display: flex; flex-direction: column; gap: 6px; margin: 6px 8px 0; padding: 8px 10px; border-radius: var(--p-sq, 10px); background: #fdecea; color: #d92d20; }
  .top { display: flex; align-items: center; gap: 8px; font-size: 13px; }
  .top b { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dot { width: 10px; height: 10px; flex: none; border-radius: 50%; background: #d92d20; animation: blink 1s steps(2) infinite; }
  .time { font-variant-numeric: tabular-nums; }
  button { min-height: 36px; display: inline-flex; align-items: center; gap: 4px; padding: 0 10px; border: 0; border-radius: var(--p-sq, 8px); background: #d92d20; color: #fff; font: inherit; font-weight: 600; cursor: pointer; }
  .wave { height: 26px; display: flex; align-items: center; gap: 2px; }
  .wave i { flex: 1; background: #d92d20; opacity: 0.75; border-radius: var(--p-sq, 2px); }
  .slim { flex-direction: row-reverse; align-items: center; gap: 12px; height: 44px; margin: 0; padding: 0 0 0 12px; border-radius: 0; background: #d92d20; color: #fff; }
  .slim .top { flex: none; height: 100%; font-size: 17px; }
  .slim .top b { display: none; }
  .slim .dot { background: #fff; }
  .slim button { height: 100%; padding: 0 16px; border-radius: 0; background: #b42318; }
  .slim .wave { flex: 1; }
  .slim .wave i { background: #fff; border-radius: 0; }
  @keyframes blink { to { opacity: 0.3; } }
  @media (prefers-reduced-motion: reduce) { .dot { animation: none; } }
</style>
