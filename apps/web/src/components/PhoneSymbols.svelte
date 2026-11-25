<!-- apps/web/src/components/PhoneSymbols.svelte -->
<script lang="ts">
  // The symbol picker as a tall bottom sheet for the phone Sketch tab: sticky search, categories as headings, a
  // grid of tiles (4 across at 375pt). Picking a tile arms it (`setTool`, the same global tool the desktop
  // SymbolsPanel sets), closes the sheet and leaves the user in the drawing view to tap in Map, Profile or Section.
  import { onMount } from 'svelte';
  import { cave, setTool } from '../lib/cave.svelte';
  import { engine, loadEngine } from '../lib/engine';
  import type { SymbolDef } from '../lib/symbols';
  import { paletteGroups, symbolTitle, thumb } from '../lib/symbol-palette';
  import { isFavorite, sectionCollapsed, setAllSections, symbolFavorites, toggleFavorite, toggleSection } from '../lib/symbol-favorites.svelte';
  import { haptic } from '../lib/native-feel';
  import { ChevronRight, Star } from '@lucide/svelte';

  let { onClose }: { onClose: () => void } = $props();
  let all = $state<SymbolDef[]>([]);
  let query = $state('');
  onMount(() => { loadEngine().then(() => (all = engine.symbols())); });
  const groups = $derived(paletteGroups(all, query, symbolFavorites.keys));

  // Long-press (500ms, finger still) on a tile toggles its favourite. Any movement, lift or cancel (the browser
  // cancels the pointer when a scroll starts) aborts it, so scrolling and plain taps are unaffected; the click
  // that follows a completed long-press is swallowed so it does not also arm the symbol.
  let pressTimer: ReturnType<typeof setTimeout> | undefined;
  let pressFrom = { x: 0, y: 0 };
  let longPressed = false;
  const endPress = () => { clearTimeout(pressTimer); pressTimer = undefined; };
  function pressStart(e: PointerEvent, key: string) {
    if (e.pointerType === 'mouse') return;
    longPressed = false;
    pressFrom = { x: e.clientX, y: e.clientY };
    endPress();
    pressTimer = setTimeout(() => { pressTimer = undefined; longPressed = true; toggleFavorite(key); haptic('success'); }, 500);
  }
  function pressMove(e: PointerEvent) {
    if (pressTimer && Math.hypot(e.clientX - pressFrom.x, e.clientY - pressFrom.y) > 8) endPress();
  }

  const searching = $derived(query.trim() !== '');
  const names = $derived(groups.map((g) => g.name));
  const allClosed = $derived(groups.every((g) => sectionCollapsed(g.name, true, false)));

  function pick(key: string) {
    if (longPressed) { longPressed = false; return; }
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
    <button class="fold" disabled={searching} onclick={() => setAllSections(names, !allClosed)}>{allClosed ? 'Expand all' : 'Collapse all'}</button>
    <button class="close" onclick={onClose}>Cancel</button>
  </header>
  <div class="scroll">
    {#each groups as g (g.name)}
      {@const closed = sectionCollapsed(g.name, true, searching)}
      <h3><button class="head" aria-expanded={!closed} onclick={() => toggleSection(g.name, names, true)}><span class="chev" class:open={!closed}><ChevronRight size={16} /></span>{g.name} ({g.items.length})</button></h3>
      {#if !closed}<div class="grid">
        {#each g.items as s (s.key)}
          <div class="cell">
            <button class="tile" class:armed={cave.tool === s.key} aria-pressed={cave.tool === s.key} title={symbolTitle(s)} onclick={() => pick(s.key)}
              onpointerdown={(e) => pressStart(e, s.key)} onpointermove={pressMove} onpointerup={endPress} onpointercancel={endPress} oncontextmenu={(e) => e.preventDefault()}>
              <canvas use:thumb={s} aria-hidden="true"></canvas>
              <span>{s.name}{#if s.set !== 'nss'} <small>{s.set.toUpperCase()}</small>{/if}</span>
            </button>
            <button class="star" class:on={isFavorite(s.key)} aria-pressed={isFavorite(s.key)} aria-label={isFavorite(s.key) ? `Unfavourite ${s.name}` : `Favourite ${s.name}`} onclick={(e) => { e.stopPropagation(); toggleFavorite(s.key); }}>
              <Star size={14} fill={isFavorite(s.key) ? 'currentColor' : 'none'} />
            </button>
          </div>
        {/each}
      </div>{/if}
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
  .fold { min-height: 44px; padding: 0 8px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); font-size: 13px; }
  .fold:disabled { opacity: .5; }
  .head { display: flex; align-items: center; gap: 6px; width: 100%; min-height: 44px; padding: 0; background: none; border: 0; color: inherit; font: inherit; text-transform: inherit; letter-spacing: inherit; text-align: left; }
  .chev { display: inline-flex; transition: transform .12s; }
  .chev.open { transform: rotate(90deg); }
  h3 { margin: 4px 0 2px; font-size: 12px; font-weight: 600; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); }
  .grid { display: grid; grid-template-columns: repeat(4, minmax(52px, 1fr)); gap: 6px; }
  .cell { position: relative; display: flex; flex-direction: column; }
  .cell .tile { flex: 1; -webkit-touch-callout: none; user-select: none; -webkit-user-select: none; }
  /* 32pt hit area, drawn small in the tile's top-right corner */
  .star { position: absolute; top: -2px; right: -2px; display: grid; place-items: center; width: 32px; height: 32px; padding: 0; border: 0; background: none; color: var(--muted); }
  .star.on { color: var(--accent); }
  .tile { display: flex; flex-direction: column; align-items: center; justify-content: flex-start; gap: 3px; min-height: 52px; padding: 6px 2px; background: none; border: 1px solid transparent; border-radius: var(--radius); color: var(--text); font-size: 11px; text-align: center; line-height: 1.15; overflow-wrap: anywhere; }
  .tile.armed { background: var(--accent-bg); border-color: var(--accent); }
  .tile canvas { width: 44px; height: 44px; color: var(--text); }
  small { display: block; font-size: 9px; color: var(--muted); letter-spacing: 0.05em; }
  .none { color: var(--muted); font-size: 14px; }
</style>
