<script lang="ts">
  // The symbol palette: every point symbol as a picture of itself, filed by category. Click one to
  // arm it, then click (or click and drag, to aim and size it) in the Map, Profile or Cross Section.
  import { onMount } from 'svelte';
  import { cave, setTool } from '../lib/cave.svelte';
  import { engine, loadEngine } from '../lib/engine';
  import type { SymbolDef } from '../lib/symbols';
  import { filterSymbols, groupSymbols, symbolTitle, thumb } from '../lib/symbol-palette';

  let all = $state<SymbolDef[]>([]);
  let query = $state('');
  onMount(() => {
    loadEngine().then(() => (all = engine.symbols()));
  });

  const groups = $derived(groupSymbols(filterSymbols(all, query)));
</script>

<div class="panel">
  <div class="bar">
    <input type="search" placeholder="Search symbols" bind:value={query} aria-label="Search symbols" />
    <span class="hint">{cave.tool.startsWith('sym-') ? 'Click to place, drag to aim and size. Esc to stop.' : 'Pick a symbol, then click in a view.'}</span>
  </div>
  <div class="scroll">
    {#each groups as g}
      <h3>{g.name}</h3>
      <div class="grid">
        {#each g.items as s (s.key)}
          <button class="tile" class:armed={cave.tool === s.key} aria-pressed={cave.tool === s.key} title={symbolTitle(s)} onclick={() => setTool(s.key)}>
            <canvas use:thumb={s} aria-hidden="true"></canvas>
            <span>{s.name}{#if s.set !== 'nss'} <small>{s.set.toUpperCase()}</small>{/if}</span>
          </button>
        {/each}
      </div>
    {:else}
      <p class="none">No symbol matches “{query}”.</p>
    {/each}
  </div>
</div>

<style>
  .panel { display: flex; flex-direction: column; height: 100%; background: var(--panel); color: var(--text); }
  .bar { padding: 8px 10px; display: flex; flex-direction: column; gap: 4px; border-bottom: 1px solid var(--line); }
  input { font: inherit; padding: 5px 8px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); }
  .hint { font-size: 11px; color: var(--muted); }
  .scroll { overflow: auto; padding: 4px 10px 12px; flex: 1; }
  h3 { margin: 12px 0 6px; font-size: 11px; font-weight: 600; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(78px, 1fr)); gap: 6px; }
  .tile { display: flex; flex-direction: column; align-items: center; gap: 3px; padding: 6px 4px; background: none; border: 1px solid transparent; border-radius: var(--radius); cursor: pointer; color: var(--text); font-size: 11px; text-align: center; line-height: 1.15; }
  .tile:hover { background: var(--panel-2); }
  .tile.armed { background: var(--accent-bg); border-color: var(--accent); }
  .tile canvas { width: 44px; height: 44px; color: var(--text); }
  small { display: block; font-size: 9px; color: var(--muted); letter-spacing: 0.05em; }
  .none { color: var(--muted); font-size: 13px; }
</style>
