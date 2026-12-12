<script lang="ts">
  // The red bar shown while a voice note records, under the phone's tab row on every screen (Survey, Sketch, Notebook),
  // so surveying and sketching carry on: the station it records at, a level meter, the time and Stop.
  import { Square } from '@lucide/svelte';
  import { recorder, stopNote } from '../lib/recorder.svelte';
  import { MAX_NOTE_SECONDS, clock } from '../lib/voice-files';
</script>

<div class="recbar" role="status" aria-label="Recording at {recorder.label || 'the station'}">
  <span class="top">
    <span class="dot"></span><b>Recording at {recorder.label || 'the station'}</b>
    <span class="time">{clock(recorder.seconds)}{#if recorder.seconds > MAX_NOTE_SECONDS - 30} of {clock(MAX_NOTE_SECONDS)}{/if}</span>
    <button onclick={stopNote} aria-label="Stop recording"><Square size={14} /> Stop</button>
  </span>
  <span class="wave" aria-hidden="true">{#each recorder.levels as l, i (i)}<i style:height="{Math.max(8, Math.round(l * 100))}%"></i>{/each}</span>
</div>

<style>
  .recbar { flex: none; display: flex; flex-direction: column; gap: 6px; margin: 6px 8px 0; padding: 8px 10px; border-radius: 10px; background: #fdecea; color: #d92d20; }
  .top { display: flex; align-items: center; gap: 8px; font-size: 13px; }
  .top b { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dot { width: 10px; height: 10px; flex: none; border-radius: 50%; background: #d92d20; animation: blink 1s steps(2) infinite; }
  .time { font-variant-numeric: tabular-nums; }
  button { min-height: 36px; display: inline-flex; align-items: center; gap: 4px; padding: 0 10px; border: 0; border-radius: 8px; background: #d92d20; color: #fff; font: inherit; font-weight: 600; cursor: pointer; }
  .wave { height: 26px; display: flex; align-items: center; gap: 2px; }
  .wave i { flex: 1; background: #d92d20; opacity: 0.75; border-radius: 2px; }
  @keyframes blink { to { opacity: 0.3; } }
  @media (prefers-reduced-motion: reduce) { .dot { animation: none; } }
</style>
