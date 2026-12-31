<script lang="ts">
  // The Section view's At chip in cave mode (spec decision 20a): which station's cross section is drawn. Its dropdown
  // opens under it: the standing station (the default, which follows the survey), the latest surveyed stations, and at
  // the bottom a text box for a station the survey has not reached (Go or Enter). A section drawn there is kept by that
  // name (`ahead:<name>`, cave_draw::section_sketch_ahead) and lands on the station when one of that name arrives.
  import { untrack } from 'svelte';
  import { ChevronDown, Check } from '@lucide/svelte';
  import { cave } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { survey } from '../lib/survey.svelte';

  const AHEAD = 'ahead:';
  let open = $state(false);
  /** Following the survey's standing station (the default), or a station chosen here. */
  let follow = $state(true);
  let typed = $state('');

  // the standing station, while following
  $effect(() => {
    const st = survey.standingStation;
    const label = survey.standing;
    untrack(() => {
      if (!follow) return;
      if (st) cave.station = st;
      else if (label) cave.station = AHEAD + label;
    });
  });

  const recent = $derived.by(() => {
    void cave.version;
    if (!cave.trip) return [] as { id: string; label: string }[];
    try {
      const rows = engine.notebookPage(cave.trip)?.rows ?? [];
      const seen = new Set<string>();
      const out: { id: string; label: string }[] = [];
      for (let i = rows.length - 1; i >= 0 && out.length < 6; i--) {
        const r = rows[i];
        if (r.kind !== 'station' || !r.station || seen.has(r.station)) continue;
        seen.add(r.station);
        out.push({ id: r.station, label: r.label });
      }
      return out;
    } catch {
      return [];
    }
  });

  const shown = $derived.by(() => {
    void cave.version;
    if (cave.station.startsWith(AHEAD)) return cave.station.slice(AHEAD.length);
    return recent.find((r) => r.id === cave.station)?.label ?? (cave.station ? (engine.stationDetail(cave.station, cave.adjusted)?.label ?? '') : '');
  });
  const ahead = $derived(cave.station.startsWith(AHEAD));

  function pick(id: string) {
    follow = false;
    cave.station = id;
    open = false;
  }
  function standing() {
    follow = true;
    if (survey.standingStation) cave.station = survey.standingStation;
    else if (survey.standing) cave.station = AHEAD + survey.standing;
    open = false;
  }
  function go() {
    const name = typed.trim();
    if (!name) return;
    follow = false;
    cave.station = AHEAD + name; // the engine opens the real station if the survey already has one of this name
    typed = '';
    open = false;
  }
</script>

{#if open}<button class="scrim" aria-label="Close" onclick={() => (open = false)}></button>{/if}
<div class="at">
  <button class="chip" class:ahead aria-haspopup="menu" aria-expanded={open} onclick={() => (open = !open)}>At <b>{shown || '—'}</b><ChevronDown size={16} /></button>
  {#if open}
    <div class="menu" role="menu">
      <button role="menuitemradio" aria-checked={follow} class:on={follow} onclick={standing}>{#if follow}<Check size={16} />{/if}Standing · {survey.standing || survey.state.from || '—'}</button>
      {#each recent as r (r.id)}
        <button role="menuitemradio" aria-checked={!follow && cave.station === r.id} class:on={!follow && cave.station === r.id} onclick={() => pick(r.id)}>{#if !follow && cave.station === r.id}<Check size={16} />{/if}{r.label}</button>
      {/each}
      <form class="ahead" onsubmit={(e) => (e.preventDefault(), go())}>
        <input bind:value={typed} placeholder="Station ahead" aria-label="Station ahead" maxlength="40" autocapitalize="characters" autocomplete="off" spellcheck="false" />
        <button type="submit" disabled={!typed.trim()}>Go</button>
      </form>
    </div>
  {/if}
</div>

<style>
  .at { position: absolute; left: var(--p-gap); top: var(--p-gap); z-index: 33; }
  .scrim { position: absolute; inset: 0; z-index: 32; border: 0; padding: 0; background: transparent; }
  button { font: inherit; touch-action: manipulation; }
  .chip { min-height: var(--p-row); padding: 0 10px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel); color: var(--text); display: inline-flex; align-items: center; gap: 4px; cursor: pointer; }
  .chip.ahead { border-color: var(--warn); color: var(--warn); }
  .menu { position: absolute; left: 0; top: calc(100% + 6px); width: min(240px, 80vw); display: flex; flex-direction: column; padding: 4px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--p-radius); box-shadow: 0 6px 24px rgba(0, 0, 0, 0.35); }
  .menu > button { min-height: 40px; padding: 0 8px; border: 0; border-radius: var(--p-radius); background: none; color: var(--text); text-align: left; display: flex; align-items: center; gap: 6px; cursor: pointer; }
  .menu > button.on { color: var(--accent); background: var(--accent-bg, var(--panel-2)); }
  .ahead { display: flex; gap: 4px; padding: 4px 0 0; border-top: 1px solid var(--line); margin-top: 4px; }
  .ahead input { flex: 1; min-width: 0; font: inherit; font-size: 16px; min-height: 38px; padding: 0 8px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); }
  .ahead button { min-height: 38px; padding: 0 12px; border: 1px solid var(--accent); border-radius: var(--p-radius); background: var(--accent); color: var(--on-accent, #fff); font-weight: 600; cursor: pointer; }
  .ahead button:disabled { opacity: 0.45; }
</style>
