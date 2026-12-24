<script lang="ts">
  // Survey timeline: plays the cave growing trip by trip, in survey order. It switches the trips' Show (the same switch
  // as the Layers panel's Trips section), each step one undo step in Layers; when it is closed those steps are undone, so
  // the trips shown before it started come back exactly as they were.
  import { onDestroy } from 'svelte';
  import { Play, Pause, X, SkipBack } from '@lucide/svelte';
  import { changed } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { edit } from '../lib/layers.svelte';

  let { trips, onChange, onClose }: { trips: { id: string; name: string }[]; onChange: () => void; onClose: () => void } = $props();

  /** How many steps the timeline put on the Layers history: undone on close, giving back the trips as they were. */
  let steps = 0;
  /** Dates from the notebook, by trip id (the scene lists names only). */
  const dates = new Map<string, string>();
  try {
    for (const t of engine.notebookTrips()) dates.set(t.id, t.date);
  } catch {
    // no notebook for this cave: the names are enough
  }

  let step = $state(1); // how many trips are showing
  let playing = $state(false);
  /** Seconds each trip stays before the next one appears. */
  let pace = $state(1.2);
  let timer: ReturnType<typeof setInterval> | undefined;

  function show(n: number) {
    step = Math.max(1, Math.min(trips.length, n));
    const was = engine.revision();
    edit(() => trips.map((t, i) => engine.tripSwitch(t.id, 'show', i < step)));
    if (engine.revision() !== was) steps++;
    onChange();
  }
  function stopTimer() {
    if (timer) clearInterval(timer);
    timer = undefined;
    playing = false;
  }
  function play() {
    if (playing) return stopTimer();
    if (step >= trips.length) show(1); // at the end: start over
    playing = true;
    timer = setInterval(() => {
      if (step >= trips.length) return stopTimer();
      show(step + 1);
    }, pace * 1000);
  }
  function close() {
    stopTimer();
    for (; steps > 0; steps--) engine.undo('layers');
    changed();
    onChange();
    onClose();
  }
  // starts at the first trip, playing
  show(1);
  play();
  onDestroy(stopTimer);

  const current = $derived(trips[step - 1]);
  const date = $derived(current ? (dates.get(current.id) ?? '') : '');
</script>

<div class="timeline" role="group" aria-label="Survey timeline">
  <button class="icon" title="Back to the first trip" onclick={() => (stopTimer(), show(1))}><SkipBack size={15} /></button>
  <button class="icon" title={playing ? 'Pause' : 'Play: each trip appears in turn'} onclick={play}>
    {#if playing}<Pause size={15} />{:else}<Play size={15} />{/if}
  </button>
  <input type="range" min="1" max={trips.length} step="1" value={step} aria-label="Trip" oninput={(e) => (stopTimer(), show(Number(e.currentTarget.value)))} />
  <div class="caption">
    <strong>Trip {step} of {trips.length}</strong>
    <span>{current?.name || 'Unnamed trip'}{date ? ` · ${date}` : ''}</span>
  </div>
  <label class="pace" title="Seconds each trip shows before the next appears">
    <select bind:value={pace} onchange={() => playing && (stopTimer(), play())}>
      <option value={0.5}>Fast</option>
      <option value={1.2}>Normal</option>
      <option value={2.5}>Slow</option>
    </select>
  </label>
  <button class="icon" title="Close the timeline and show the trips as they were" onclick={close}><X size={15} /></button>
</div>

<style>
  .timeline { position: absolute; left: 50%; bottom: 14px; transform: translateX(-50%); display: flex; align-items: center; gap: 8px; padding: 8px 10px; max-width: calc(100% - 32px); box-sizing: border-box; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); font-size: 12px; box-shadow: 0 4px 18px rgba(0, 0, 0, 0.25); z-index: 5; }
  .icon { display: inline-flex; align-items: center; justify-content: center; width: 28px; height: 28px; padding: 0; background: none; border: 1px solid var(--line); border-radius: var(--radius); color: var(--text); cursor: pointer; }
  .icon:hover { background: var(--panel-2); }
  input[type='range'] { width: 160px; min-width: 60px; flex: 1 1 auto; }
  .caption { display: flex; flex-direction: column; min-width: 0; max-width: 260px; }
  .caption span { color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  select { font-size: 12px; }
</style>
