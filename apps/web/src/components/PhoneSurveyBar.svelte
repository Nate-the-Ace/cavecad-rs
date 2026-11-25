<script lang="ts">
  // The phone app has no ribbon, so the Survey screen carries its own bar: connect (instrument or simulator),
  // which trip the shots go to, and the shot settings the desktop keeps in the ribbon's Shots group.
  // SurveyPanel already re-syncs when cave.trip changes, so choosing a trip here is enough.
  import { untrack, type Snippet } from 'svelte';
  import { Settings2 } from '@lucide/svelte';
  import PanelUndo from './PanelUndo.svelte';
  import PhoneSheet from './PhoneSheet.svelte';
  import { cave } from '../lib/cave.svelte';
  import { engine, loadEngine } from '../lib/engine';
  import type { TripChoice } from '../lib/notebook';
  import * as live from '../lib/survey.svelte';
  import { survey } from '../lib/survey.svelte';

  // `extra` is the rest of the secondary controls (the session's shots, the instrument log) that live in the sheet.
  let { extra }: { extra?: Snippet } = $props();
  let ready = $state(false);
  let more = $state(false);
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

  const linked = $derived(survey.status === 'connected' || survey.status === 'connecting' || survey.status === 'lost');
  const pill = $derived(
    survey.status === 'connected' ? survey.device || 'Connected'
    : survey.status === 'connecting' ? 'Connecting…'
    : survey.status === 'lost' ? 'Reconnecting…'
    : survey.status === 'error' ? 'Could not connect'
    : 'No instrument'
  );
</script>

<!-- One 44pt row: undo/redo, what is connected, ONE connect/disconnect button, and More (the sheet below). -->
<div class="bar">
  <span class="undo"><PanelUndo scope="notebook" label="in the notebook" /></span>
  <span class="pill" class:on={survey.status === 'connected'} class:warn={survey.status === 'lost' || survey.status === 'error'} role="status">{pill}</span>
  {#if linked}
    <button class="main" onclick={live.disconnect}>Disconnect</button>
  {:else}
    <button class="main on" onclick={() => void live.connect('auto')}>Connect</button>
  {/if}
  <button class="more" aria-label="More survey controls" aria-expanded={more} onclick={() => (more = !more)}><Settings2 size={20} /></button>
</div>

{#if more}
  <PhoneSheet title="Survey" onDone={() => (more = false)}>
    <div class="sheetbody">
      <div class="row">
        <button class:on={using('simulator')} aria-pressed={using('simulator')} onclick={() => void live.connect('simulator')}>Simulator</button>
        <button class:on={using('auto')} aria-pressed={using('auto')} onclick={() => void live.connect('auto')}>Connect instrument</button>
      </div>
      <label class="trip">Trip
        <select aria-label="Trip" value={cave.trip} onchange={(e) => (cave.trip = e.currentTarget.value)}>
          {#each trips as t (t.id)}<option value={t.id}>{t.name || 'Untitled trip'}</option>{/each}
        </select>
      </label>
      <label class="opt">
        <input type="checkbox" checked={survey.state.backsights} onchange={(e) => live.setBacksights(e.currentTarget.checked)} />
        <span>Backsights</span>
      </label>
      <label class="opt">
        <input type="checkbox" bind:checked={survey.auto} />
        <span>Write at once</span>
      </label>
      {@render extra?.()}
    </div>
  </PhoneSheet>
{/if}

<style>
  .bar { display: flex; gap: 6px; align-items: center; padding: 4px 8px; height: 52px; box-sizing: border-box; background: var(--panel); border-bottom: 1px solid var(--line); flex: none; min-width: 0; }
  .undo { display: inline-flex; gap: 2px; flex: none; }
  .undo :global(button) { min-height: 44px; min-width: 40px; padding: 0; display: inline-flex; align-items: center; justify-content: center; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); }
  .undo :global(button:disabled) { opacity: 0.4; }
  .pill { flex: 1 1 0; min-width: 0; padding: 4px 10px; border: 1px solid var(--line); border-radius: 999px; color: var(--muted); font-size: 13px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; text-align: center; }
  .pill.on { border-color: var(--accent); color: var(--text); }
  .pill.warn { border-color: var(--warn); color: var(--warn); }
  button, select { min-height: 44px; font: inherit; font-size: 14px; padding: 0 10px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); min-width: 0; }
  button { cursor: pointer; touch-action: manipulation; }
  .main { flex: none; min-width: 92px; }
  .more { flex: none; width: 44px; padding: 0; display: inline-flex; align-items: center; justify-content: center; }
  button.on { background: var(--accent); border-color: var(--accent); color: var(--on-accent, #fff); }
  .sheetbody { display: flex; flex-direction: column; gap: 10px; }
  .row { display: flex; gap: 8px; }
  .row button { flex: 1 1 0; }
  .trip { display: flex; align-items: center; gap: 10px; font-size: 14px; }
  .trip select { flex: 1 1 0; font-size: 16px; }
  .opt { display: flex; align-items: center; gap: 8px; min-height: 44px; font-size: 15px; color: var(--text); }
  .opt input { width: 22px; height: 22px; min-height: 0; margin: 0; }
</style>
