<script lang="ts">
  // The in-cave symbol shelf (spec 2026-12-31-ipad-cave-switch-design, "Symbols"): used last in a row, then a list that
  // starts with Faves. Tapping a category slides its grid open and the open one shut: one open at a time.
  import { slide } from 'svelte/transition';
  import { ChevronRight } from '@lucide/svelte';
  import type { SymbolDef } from '../lib/symbols';
  import { groupSymbols, thumb } from '../lib/symbol-palette';
  import { favoriteItems } from '../lib/symbol-favorites';
  import { symbolFavorites } from '../lib/symbol-favorites.svelte';
  import { DANGER } from '../lib/cave-mode';
  import { caveMode } from '../lib/cave-mode.svelte';
  import { cave } from '../lib/cave.svelte';

  let { symbols, onpick }: { symbols: SymbolDef[]; onpick: (key: string) => void } = $props();

  let width = $state(0);
  const cols = $derived(Math.max(4, Math.floor(width / (width > 500 ? 78 : 66))));
  const groups = $derived([{ name: 'Faves', items: favoriteItems(symbols, symbolFavorites.keys) }, ...groupSymbols(symbols)].filter((g) => g.items.length));
  const used = $derived([DANGER, ...caveMode.picks.filter((k) => k !== DANGER)].map((k) => symbols.find((s) => s.key === k)).filter((s) => !!s).slice(0, cols));
  let picked = $state<string | null>(null);
  const open = $derived(picked ?? (symbolFavorites.keys.length ? 'Faves' : 'Formations'));
</script>

{#snippet tile(s: SymbolDef)}
  <button class="tile" class:danger={s.key === DANGER} class:on={cave.tool === s.key} aria-pressed={cave.tool === s.key} onclick={() => onpick(s.key)}>
    <canvas use:thumb={s} aria-hidden="true"></canvas><span>{s.name}</span>
  </button>
{/snippet}

<div class="shelf" role="dialog" aria-label="Symbols" bind:clientWidth={width} style="--cols: {cols}">
  <div class="grid">{#each used as s (s.key)}{@render tile(s)}{/each}</div>
  {#each groups as g (g.name)}
    <button class="cat" class:on={open === g.name} aria-expanded={open === g.name} onclick={() => (picked = open === g.name ? '' : g.name)}>
      <span class="chev"><ChevronRight size={18} /></span>{g.name}<em>{g.items.length}</em>
    </button>
    {#if open === g.name}<div class="grid" transition:slide={{ duration: 220 }}>{#each g.items as s (s.key)}{@render tile(s)}{/each}</div>{/if}
  {/each}
</div>

<style>
  .shelf { overflow-y: auto; overscroll-behavior: contain; touch-action: pan-y; background: var(--panel); border: 1px solid var(--line); box-shadow: 0 8px 24px rgb(0 0 0 / 0.35); }
  button { font: inherit; color: var(--text); border: 0; background: none; cursor: pointer; }
  .grid { display: grid; grid-template-columns: repeat(var(--cols), 1fr); }
  .tile { height: 78px; min-width: 0; padding: 0 2px; overflow: hidden; display: flex; flex-direction: column; align-items: center; justify-content: center; font-size: 12px; line-height: 12.5px; text-align: center; }
  .tile span { max-width: 100%; overflow-wrap: break-word; hyphens: auto; -webkit-hyphens: auto; }
  .tile canvas { width: 38px; height: 38px; flex: none; }
  .tile.danger { color: var(--danger); }
  .tile.on { background: var(--accent-bg); box-shadow: inset 0 0 0 2px var(--accent); }
  .cat { width: 100%; height: 44px; display: flex; align-items: center; gap: 6px; padding: 0 10px; font-size: 18px; font-weight: 600; background: var(--field); border-top: 1px solid var(--line); }
  .cat em { margin-left: auto; font-style: normal; font-weight: 400; font-size: 15px; color: var(--muted); }
  .cat.on { color: var(--accent); background: var(--accent-bg); }
  .chev { display: inline-flex; transition: transform 0.22s; }
  .cat.on .chev { transform: rotate(90deg); }
</style>
