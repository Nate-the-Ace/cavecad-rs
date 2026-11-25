<!-- apps/web/src/components/PhoneSymbols.svelte -->
<script lang="ts">
  // The symbol picker as a tall bottom sheet for the phone Sketch tab: sticky search, categories as headings, a
  // grid of tiles (4 across at 375pt). Picking a tile arms it (`setTool`, the same global tool the desktop
  // SymbolsPanel sets), closes the sheet and leaves the user in the drawing view to tap in Map, Profile or Section.
  import { onMount } from 'svelte';
  import { cave, setTool } from '../lib/cave.svelte';
  import { engine, loadEngine } from '../lib/engine';
  import type { SymbolDef } from '../lib/symbols';
  import { filterSymbols, groupSymbols, symbolTitle, thumb } from '../lib/symbol-palette';

  let { onClose }: { onClose: () => void } = $props();
  let all = $state<SymbolDef[]>([]);
  let query = $state('');
  onMount(() => { loadEngine().then(() => (all = engine.symbols())); });
  const groups = $derived(groupSymbols(filterSymbols(all, query)));

  function pick(key: string) {
    if (cave.tool !== key) setTool(key); // already armed: keep it armed rather than toggling it off
    onClose();
  }
  const onKey = (e: KeyboardEvent) => {
    if (e.key === 'Escape') { e.stopImmediatePropagation(); onClose(); }
  };
</script>

<svelte:window onkeydowncapture={onKey} />

<div class="sheet" role="dialog" aria-label="Symbols">
  <header>
    <input type="search" placeholder="Search symbols" bind:value={query} aria-label="Search symbols" />
    <button class="close" onclick={onClose}>Cancel</button>
  </header>
  <div class="scroll">
    {#each groups as g}
      <h3>{g.name}</h3>
      <div class="grid">
        {#each g.items as s (s.key)}
          <button class="tile" class:armed={cave.tool === s.key} aria-pressed={cave.tool === s.key} title={symbolTitle(s)} onclick={() => pick(s.key)}>
            <canvas use:thumb={s} aria-hidden="true"></canvas>
            <span>{s.name}{#if s.set !== 'nss'} <small>{s.set.toUpperCase()}</small>{/if}</span>
          </button>
        {/each}
      </div>
    {:else}
      <p class="none">{all.length ? `No symbol matches “${query}”.` : 'Loading symbols…'}</p>
    {/each}
  </div>
</div>

<style>
  .sheet { position: absolute; left: 0; right: 0; bottom: 0; height: 70%; display: flex; flex-direction: column; background: var(--panel); border-top: 1px solid var(--line); border-radius: 14px 14px 0 0; box-shadow: 0 -6px 20px rgba(0,0,0,.25); z-index: 30; touch-action: pan-y; }
  header { display: flex; align-items: center; gap: 8px; padding: 10px 12px; border-bottom: 1px solid var(--line); }
  input { flex: 1; min-width: 0; min-height: 44px; box-sizing: border-box; font: inherit; font-size: 16px; padding: 0 10px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); }
  .close { min-height: 44px; min-width: 72px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); font-size: 15px; }
  .scroll { flex: 1; min-height: 0; overflow-y: auto; padding: 0 12px calc(12px + env(safe-area-inset-bottom, 0px)); overscroll-behavior: contain; }
  h3 { margin: 14px 0 6px; font-size: 12px; font-weight: 600; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); }
  .grid { display: grid; grid-template-columns: repeat(4, minmax(52px, 1fr)); gap: 6px; }
  .tile { display: flex; flex-direction: column; align-items: center; justify-content: flex-start; gap: 3px; min-height: 52px; padding: 6px 2px; background: none; border: 1px solid transparent; border-radius: var(--radius); color: var(--text); font-size: 11px; text-align: center; line-height: 1.15; overflow-wrap: anywhere; }
  .tile.armed { background: var(--accent-bg); border-color: var(--accent); }
  .tile canvas { width: 44px; height: 44px; color: var(--text); }
  small { display: block; font-size: 9px; color: var(--muted); letter-spacing: 0.05em; }
  .none { color: var(--muted); font-size: 14px; }
</style>
