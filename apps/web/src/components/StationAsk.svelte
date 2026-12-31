<script lang="ts">
  // "Which station is this at?" (spec 2026-12-14-notebook-videos, decisions 7 and 8): after a photo or clip taken from
  // Notebook › Photos or Videos. Nothing is chosen: the station stood at and its neighbours are offered, Other… picks
  // any station; Keep is greyed until one is chosen. Cancel keeps the picture held by its button.
  import { engine } from '../lib/engine';
  import { cave } from '../lib/cave.svelte';
  import { survey } from '../lib/survey.svelte';
  import { stationChoices } from '../lib/photo-files';

  type Station = { id: string; label: string };
  let { what, onkeep, oncancel }: { what: 'photo' | 'clip'; onkeep: (station: Station) => void; oncancel: () => void } = $props();
  const all = $derived.by((): Station[] => {
    void cave.version;
    try {
      return engine.scene(cave.adjusted).stations.map((s) => ({ id: s.id, label: s.label }));
    } catch {
      return [];
    }
  });
  const chips = $derived.by(() => {
    let n = { forward: '', rear: '' };
    try {
      if (survey.standing) n = engine.stationNeighbours(survey.standing);
    } catch {
      /* none */
    }
    return stationChoices(survey.standing, n)
      .map((l) => all.find((s) => s.label === l))
      .filter((s): s is Station => !!s);
  });
  let chosen = $state<Station | null>(null);
  let other = $state(false);
  let find = $state('');
  const found = $derived(all.filter((s) => s.label.toLowerCase().includes(find.trim().toLowerCase())).slice(0, 40));
</script>

<div class="veil" role="presentation" onclick={oncancel}></div>
<div class="ask" role="dialog" aria-label="Which station">
  <div class="hd">
    <b>Which station is this {what === 'clip' ? 'clip ' : ''}at?</b>
    <span class="grow"></span>
    <button class="cancel" onclick={oncancel}>Cancel</button>
    <button class="keep" disabled={!chosen} onclick={() => chosen && onkeep(chosen)}>Keep</button>
  </div>
  <div class="chips">
    {#each chips as s (s.id)}
      <button class="chip" class:on={chosen?.id === s.id} onclick={() => ((chosen = s), (other = false))}>{s.label}{s.label === survey.standing ? ' (standing)' : ''}</button>
    {/each}
    <button class="chip" class:on={other} onclick={() => (other = !other)}>Other…</button>
  </div>
  {#if other}
    <input class="find" type="search" placeholder="Find a station" bind:value={find} aria-label="Find a station" />
    <div class="list">
      {#each found as s (s.id)}<button class="chip" class:on={chosen?.id === s.id} onclick={() => (chosen = s)}>{s.label}</button>{/each}
      {#if !found.length}<span class="none">No station matches.</span>{/if}
    </div>
  {/if}
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 70; background: rgb(0 0 0 / 0.45); }
  .ask { position: fixed; left: 0; right: 0; bottom: 0; z-index: 71; max-height: 70dvh; overflow-y: auto; padding: 8px 10px calc(14px + env(safe-area-inset-bottom)); background: var(--panel); border-top: 1px solid var(--line); border-radius: var(--sq, 16px 16px 0 0); color: var(--text); }
  .hd { display: flex; align-items: center; gap: 8px; min-height: 44px; }
  .grow { flex: 1; }
  .cancel, .keep { min-height: 44px; padding: 0 14px; border-radius: var(--sq, 22px); font: inherit; }
  .cancel { border: 1px solid var(--line); background: none; color: var(--text); }
  .keep { border: 0; background: var(--accent); color: #fff; font-weight: 600; }
  .keep:disabled { opacity: 0.4; }
  .chips, .list { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 8px; }
  .chip { min-height: 44px; padding: 0 14px; border: 1px solid var(--line); border-radius: var(--sq, 22px); background: none; color: var(--text); font: inherit; }
  .chip.on { background: var(--accent); border-color: var(--accent); color: #fff; }
  .find { box-sizing: border-box; width: 100%; margin-top: 8px; min-height: 44px; padding: 0 10px; border: 1px solid var(--line); border-radius: var(--sq, 8px); font-size: 16px; }
  .none { font-size: var(--fs, 13px); opacity: 0.7; }
</style>
