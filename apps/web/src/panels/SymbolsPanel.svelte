<script lang="ts">
  // The symbol palette: every point symbol as a picture of itself, filed by category. Click one to
  // arm it, then click (or click and drag, to aim and size it) in the Map, Profile or Cross Section.
  import { onMount } from 'svelte';
  import { cave, setTool } from '../lib/cave.svelte';
  import { engine, loadEngine } from '../lib/engine';
  import type { SymbolDef } from '../lib/symbols';
  import { paletteGroups, symbolTitle, thumb, visibleSymbols } from '../lib/symbol-palette';
  import { phonePrefs, setSymbolStandard as setStandard } from '../lib/phone-prefs.svelte';
  import { isFavorite, sectionCollapsed, setSymbolView, symbolFavorites, symbolView, toggleFavorite, toggleSection } from '../lib/symbol-favorites.svelte';
  import { VIEW_MAX, VIEW_MIN } from '../lib/symbol-favorites';
  import { ChevronRight, LayoutGrid, List, Star } from '@lucide/svelte';

  let all = $state<SymbolDef[]>([]);
  let query = $state('');
  onMount(() => {
    loadEngine().then(() => (all = engine.symbols()));
  });

  // the stored standard, shared with the user window's Options > Symbols and the phone's picker (one $state, one key)
  const standard = $derived(phonePrefs.standard);
  const shown = $derived(visibleSymbols(all, query, standard));
  // Favorites first (the user's stars, kept on this device), then the categories; each section folds.
  const groups = $derived(paletteGroups(shown, '', symbolFavorites.keys));
</script>

<div class="panel">
  <div class="bar">
    <input type="search" placeholder="Search symbols" bind:value={query} aria-label="Search symbols" />
    <div class="standard" role="radiogroup" aria-label="Symbol standard">
      <button role="radio" aria-checked={standard === 'nss'} class:on={standard === 'nss'} title="The NSS symbols used on most US cave maps" onclick={() => setStandard('nss')}>US (NSS)</button>
      <button role="radio" aria-checked={standard === 'uis'} class:on={standard === 'uis'} title="The UIS symbols used on cave maps in much of the rest of the world" onclick={() => setStandard('uis')}>International (UIS)</button>
    </div>
    <!-- grid or list, and how big the pictures are: kept with the account, so every device shows the palette the same way -->
    <div class="view">
      <div class="layout" role="radiogroup" aria-label="Show symbols as">
        <button role="radio" aria-checked={symbolView.layout === 'grid'} class:on={symbolView.layout === 'grid'} title="Grid: pictures with their names under them" aria-label="Grid" onclick={() => setSymbolView({ layout: 'grid' })}><LayoutGrid size={14} /></button>
        <button role="radio" aria-checked={symbolView.layout === 'list'} class:on={symbolView.layout === 'list'} title="List: each picture beside its name" aria-label="List" onclick={() => setSymbolView({ layout: 'list' })}><List size={14} /></button>
      </div>
      <input class="size" type="range" min={VIEW_MIN} max={VIEW_MAX} step="2" value={symbolView.size} aria-label="Symbol size" title="How big the symbol pictures are" oninput={(e) => setSymbolView({ size: Number(e.currentTarget.value) })} />
    </div>
  </div>
  <div class="scroll" class:list={symbolView.layout === 'list'} style="--sz: {symbolView.size}px">
    {#each groups as g (g.name)}
      {@const closed = sectionCollapsed(g.name, false, query.trim() !== '')}
      <h3><button class="head" aria-expanded={!closed} onclick={() => toggleSection(g.name, groups.map((x) => x.name), false)}><span class="chev" class:open={!closed}><ChevronRight size={14} /></span>{g.name} ({g.items.length})</button></h3>
      {#if !closed}<div class="grid">
        {#each g.items as s (s.key)}
          <div class="cell">
            <button class="tile" class:armed={cave.tool === s.key} aria-pressed={cave.tool === s.key} title={symbolTitle(s)} onclick={() => setTool(s.key)}>
              <canvas use:thumb={s} aria-hidden="true"></canvas>
              <span class="name">{s.name}{#if s.set !== standard} <small>{s.set.toUpperCase()}</small>{/if}</span>
            </button>
            <button class="star" class:on={isFavorite(s.key)} aria-pressed={isFavorite(s.key)} aria-label={isFavorite(s.key) ? `Unfavorite ${s.name}` : `Favorite ${s.name}`} title={isFavorite(s.key) ? 'Remove from Favorites' : 'Add to Favorites'} onclick={(e) => { e.stopPropagation(); toggleFavorite(s.key); }}>
              <Star size={13} fill={isFavorite(s.key) ? 'currentColor' : 'none'} />
            </button>
          </div>
        {/each}
      </div>{/if}
    {:else}
      <p class="none">No symbol matches “{query}”</p>
    {/each}
  </div>
</div>

<style>
  .panel { display: flex; flex-direction: column; height: 100%; background: var(--panel); color: var(--text); }
  .bar { padding: 8px 10px; display: flex; flex-direction: column; gap: 4px; border-bottom: 1px solid var(--line); }
  input { font: inherit; padding: 5px 8px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); }
  .standard { display: flex; gap: 4px; }
  .standard button { flex: 1; font: inherit; font-size: var(--small, 11px); padding: 3px 6px; border: 1px solid var(--line); border-radius: var(--radius); background: none; color: var(--text); cursor: pointer; }
  .standard button.on { background: var(--accent-bg); border-color: var(--accent); }
  .scroll { overflow: auto; padding: 2px 8px 10px; flex: 1; }
  .head { display: flex; align-items: center; gap: 4px; width: 100%; padding: 4px 0; background: none; border: 0; color: inherit; font: inherit; text-transform: inherit; letter-spacing: inherit; cursor: pointer; text-align: left; }
  .chev { display: inline-flex; transition: transform 0.12s; }
  .chev.open { transform: rotate(90deg); }
  /* min-width 0: a long word (Archaeological) may not push a tile wider than its column and run into the next one */
  .cell { position: relative; display: flex; flex-direction: column; min-width: 0; }
  .cell .tile { flex: 1; }
  .star { position: absolute; top: 1px; right: 1px; display: grid; place-items: center; width: 20px; height: 20px; padding: 0; border: 0; border-radius: 50%; background: none; color: var(--muted); cursor: pointer; opacity: 0; }
  .cell:hover .star, .star:focus-visible, .star.on { opacity: 1; }
  .star.on { color: var(--accent); }
  h3 { margin: 6px 0 2px; font-size: var(--small, 11px); font-weight: 600; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); }
  /* tiles as narrow as their picture allows (a long name wraps), so more fit on a row */
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(calc(var(--sz) + 28px), 1fr)); gap: 2px; }
  .tile { display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 4px 2px; background: none; border: 1px solid transparent; border-radius: var(--radius); cursor: pointer; color: var(--text); font-size: var(--small, 11px); text-align: center; line-height: 1.15; }
  .tile:hover { background: var(--panel-2); }
  .tile.armed { background: var(--accent-bg); border-color: var(--accent); }
  .tile canvas { flex: none; width: var(--sz); height: var(--sz); color: var(--text); }
  /* List: each picture beside its name, one per row (two or more columns when the panel is wide) */
  .list .grid { grid-template-columns: repeat(auto-fill, minmax(calc(var(--sz) + 150px), 1fr)); gap: 0 4px; }
  .list .tile { flex-direction: row; justify-content: flex-start; gap: 8px; padding: 2px 26px 2px 4px; text-align: left; font-size: var(--small, 12px); }
  .list .star { top: 50%; transform: translateY(-50%); }
  .list small { display: inline; margin-left: 4px; }
  .view { display: flex; align-items: center; gap: 8px; }
  .layout { display: flex; gap: 2px; }
  .layout button { display: grid; place-items: center; width: 26px; height: 22px; padding: 0; border: 1px solid var(--line); border-radius: var(--radius); background: none; color: var(--text); cursor: pointer; }
  .layout button.on { background: var(--accent-bg); border-color: var(--accent); }
  .size { flex: 1; min-width: 60px; padding: 0; border: 0; background: none; accent-color: var(--accent); }
  /* a name too long for its tile is cut with an ellipsis (the tooltip has the full name) */
  .tile { min-width: 0; }
  .name { display: block; max-width: 100%; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .list .tile .name { flex: 1; min-width: 0; }
  small { display: block; font-size: 9px; color: var(--muted); letter-spacing: 0.05em; }
  .none { color: var(--muted); font-size: var(--fs, 13px); }
</style>
