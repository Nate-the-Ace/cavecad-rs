<!-- apps/web/src/components/PhoneToolStrip.svelte -->
<script lang="ts">
  // One compact row: a drawing-type dropdown (the same tools, grouped as the desktop Draw tab groups them) and
  // the Symbols button. Both drive `cave.tool`; the dropdown sets it directly, so choosing the current type
  // again does not toggle it off (None does that).
  import { cave } from '../lib/cave.svelte';
  import type { SymbolDef } from '../lib/symbols';
  import { engine, loadEngine } from '../lib/engine';
  import { thumb } from '../lib/symbol-palette';
  import { favoriteItems } from '../lib/symbol-favorites';
  import { symbolFavorites } from '../lib/symbol-favorites.svelte';

  const SYM = '__symbol';
  let { onSymbols }: { onSymbols: () => void } = $props();
  let groups = $state<{ name: string; tools: { key: string; label: string }[] }[]>([]);
  let symbols = $state<SymbolDef[]>([]);
  loadEngine().then(() => {
    groups = engine.drawToolGroups();
    symbols = engine.symbols();
  });
  const armed = $derived(cave.tool.startsWith('sym-') ? symbols.find((s) => s.key === cave.tool) : undefined);
  // Up to the first six favourites as one-tap chips under the row.
  const chips = $derived(favoriteItems(symbols, symbolFavorites.keys).slice(0, 6));
  const value = $derived(cave.tool === '' ? '' : cave.tool.startsWith('sym-') ? SYM : cave.tool);

  function choose(e: Event) {
    const el = e.currentTarget as HTMLSelectElement;
    if (el.value === SYM) return;
    cave.tool = el.value;
  }
</script>

<div class="strip" role="group" aria-label="Drawing tools">
  <div class="row">
  <select class="type" class:pressed={cave.tool !== ''} aria-label="Drawing type" {value} onchange={choose}>
    <option value="">None (pan and zoom only)</option>
    {#if cave.tool.startsWith('sym-')}
      <option value={SYM}>Symbol: {armed?.name ?? cave.tool.slice(4)}</option>
    {/if}
    {#each groups as g}
      <optgroup label={g.name}>
        {#each g.tools as t (t.key)}<option value={t.key}>{t.label}</option>{/each}
      </optgroup>
    {/each}
  </select>
  <button class="sym" class:pressed={cave.tool.startsWith('sym-')} aria-haspopup="dialog" onclick={onSymbols}>
    <svg width="18" height="18" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" aria-hidden="true"><path d="M9 2.5 15.5 14h-13z"/><circle cx="9" cy="10" r="1.2"/></svg>
    <span>Symbols</span>
  </button>
  </div>
  {#if chips.length}
    <div class="chips" role="group" aria-label="Favourite symbols">
      {#each chips as s (s.key)}
        <button class="chip" class:pressed={cave.tool === s.key} aria-pressed={cave.tool === s.key} aria-label={s.name} title={s.name} onclick={() => (cave.tool = s.key)}>
          <canvas use:thumb={s} aria-hidden="true"></canvas>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .strip { display: flex; flex-direction: column; gap: 6px; padding: 8px 10px; background: var(--panel); border-bottom: 1px solid var(--line); }
  .row { display: flex; gap: 6px; }
  .chips { display: flex; gap: 6px; }
  .chip { flex: 1 1 0; min-width: 44px; max-width: 64px; min-height: 44px; display: grid; place-items: center; padding: 0; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); }
  .chip canvas { width: 40px; height: 40px; }
  .type { flex: 1; min-width: 0; min-height: 44px; box-sizing: border-box; padding: 0 8px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); font: inherit; font-size: 16px; }
  .sym { flex: none; display: inline-flex; align-items: center; gap: 6px; min-height: 44px; padding: 0 12px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); font-size: 14px; }
  .pressed { background: var(--accent-bg); border-color: var(--accent); color: var(--accent); }
</style>
