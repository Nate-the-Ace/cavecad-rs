<script lang="ts">
  // The phone app has no ribbon, so the Survey screen carries its own bar: connect (instrument or simulator),
  // which trip the shots go to, and the shot settings the desktop keeps in the ribbon's Shots group.
  // SurveyPanel already re-syncs when cave.trip changes, so choosing a trip here is enough.
  import { untrack } from 'svelte';
  import { cave } from '../lib/cave.svelte';
  import { engine, loadEngine } from '../lib/engine';
  import type { TripChoice } from '../lib/notebook';
  import * as live from '../lib/survey.svelte';
  import { survey } from '../lib/survey.svelte';

  let ready = $state(false);
  let trips = $state<TripChoice[]>([]);
  loadEngine().then(() => (ready = true));

  // The trips of the open cave; when none is chosen (an app-mode cave opens without one) the first is.
  $effect(() => {
    void cave.version;
    void cave.opened;
    void cave.trip;
    void ready;
    untrack(() => {
      if (!ready) return;
      trips = engine.notebookTrips();
      if (trips.length && !trips.some((t) => t.id === cave.trip)) cave.trip = trips[0]?.id ?? '';
    });
  });

  /** True while a link of this kind is up or coming up. */
  const using = (kind: live.LinkKind) => survey.kind === kind && (survey.status === 'connected' || survey.status === 'connecting' || survey.status === 'lost');
</script>

<div class="bar">
  <div class="row">
    <button class:on={using('auto')} aria-pressed={using('auto')} onclick={() => void live.connect('auto')}>Connect instrument</button>
    <button class:on={using('simulator')} aria-pressed={using('simulator')} onclick={() => void live.connect('simulator')}>Simulator</button>
    <button disabled={survey.status === 'idle'} onclick={live.disconnect}>Disconnect</button>
  </div>
  <div class="row">
    <select aria-label="Trip" value={cave.trip} onchange={(e) => (cave.trip = e.currentTarget.value)}>
      {#each trips as t (t.id)}<option value={t.id}>{t.name || 'Untitled trip'}</option>{/each}
    </select>
    <label class="opt">
      <input type="checkbox" checked={survey.state.backsights} onchange={(e) => live.setBacksights(e.currentTarget.checked)} />
      <span>Backsights</span>
    </label>
    <label class="opt">
      <input type="checkbox" bind:checked={survey.auto} />
      <span>Write at once</span>
    </label>
  </div>
</div>

<style>
  .bar { display: flex; flex-direction: column; gap: 6px; padding: 6px 8px; background: var(--panel); border-bottom: 1px solid var(--line); flex: none; }
  .row { display: flex; gap: 6px; align-items: center; min-width: 0; }
  button, select { min-height: 44px; font: inherit; font-size: 13px; padding: 0 8px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); min-width: 0; }
  button { flex: 1 1 0; cursor: pointer; }
  button.on { background: var(--accent); border-color: var(--accent); color: var(--on-accent, #fff); }
  button:disabled { opacity: 0.5; cursor: default; }
  select { flex: 1 1 0; }
  .opt { display: flex; align-items: center; gap: 4px; min-height: 44px; font-size: 13px; color: var(--text); flex: none; }
  .opt input { width: 20px; height: 20px; min-height: 0; margin: 0; }
</style>
