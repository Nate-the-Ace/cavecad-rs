<script lang="ts">
  // Cave mode's drawing bar (spec docs/superpowers/specs/2026-12-23-phone-cave-mode-design.md, decisions 6 to 8): along
  // the bottom of the map, Undo / Redo (this view's own history), then two dropdown buttons, Lines and Symbols, and the
  // Eraser. Menus open upward and list this phone's recent picks first, then everything (Danger pinned first in Symbols).
  // A button reads "Lines" / "Symbols" until one is armed, then the armed item, highlighted. Choosing never toggles a tool
  // off: Done (top right of the map, PhoneCaveMode) puts it down. The tool stays armed after a line or symbol.
  import { untrack } from 'svelte';
  import { ChevronUp, Eraser, Check } from '@lucide/svelte';
  import PanelUndo from './PanelUndo.svelte';
  import { armTool, cave } from '../lib/cave.svelte';
  import type { SymbolDef } from '../lib/symbols';
  import { engine, loadEngine, type Scope } from '../lib/engine';
  import { thumb } from '../lib/symbol-palette';
  import { symbolFavorites } from '../lib/symbol-favorites.svelte';
  import { caveMode, notePick } from '../lib/cave-mode.svelte';
  import { DANGER, firstPicks } from '../lib/cave-mode';

  let { scope, label }: { scope: Scope; label: string } = $props();

  let groups = $state<{ name: string; tools: { key: string; label: string }[] }[]>([]);
  let symbols = $state<SymbolDef[]>([]);
  loadEngine().then(() => {
    groups = engine.drawToolGroups();
    symbols = engine.symbols();
  });
  const lineList = $derived(groups.flatMap((g) => g.tools));
  const lineName = (k: string) => lineList.find((t) => t.key === k)?.label ?? k;
  const symName = (k: string) => symbols.find((s) => s.key === k)?.name ?? k.replace(/^sym-/, '').replace(/-/g, ' ');

  let menu = $state<'' | 'lines' | 'symbols'>('');
  const isSym = $derived(cave.tool.startsWith('sym-'));
  const isLine = $derived(cave.tool !== '' && !isSym && cave.tool !== 'eraser' && cave.tool !== 'trim');

  // recent picks first (kept on this device); symbols also take the favourites
  const linePicks = $derived(firstPicks(caveMode.picks.filter((k) => !k.startsWith('sym-')), lineList.map((t) => t.key)));
  const symPicks = $derived(firstPicks([...caveMode.picks.filter((k) => k.startsWith('sym-')), ...symbolFavorites.keys], symbols.map((s) => s.key)).filter((k) => k !== DANGER));
  const danger = $derived(symbols.find((s) => s.key === DANGER));
  const byCategory = $derived.by(() => {
    const m = new Map<string, SymbolDef[]>();
    for (const s of symbols) if (s.key !== DANGER) (m.get(s.category) ?? m.set(s.category, []).get(s.category)!).push(s);
    return [...m.entries()];
  });

  function choose(key: string) {
    armTool(key);
    notePick(key);
    menu = '';
  }
  // the menu shuts when the tool is put down elsewhere (Done)
  $effect(() => {
    void cave.tool;
    untrack(() => {
      if (!cave.tool && menu) menu = '';
    });
  });
</script>

{#if menu}<button class="scrim" aria-label="Close the menu" onclick={() => (menu = '')}></button>{/if}

<div class="bar" role="toolbar" aria-label="Drawing">
  <span class="undo"><PanelUndo {scope} {label} /></span>
  <div class="dd">
    <button class="drop" class:on={isLine} aria-haspopup="menu" aria-expanded={menu === 'lines'} onclick={() => (menu = menu === 'lines' ? '' : 'lines')}>
      <span class="txt">{isLine ? lineName(cave.tool) : 'Lines'}</span><ChevronUp size={16} />
    </button>
    {#if menu === 'lines'}
      <div class="menu" role="menu" aria-label="Lines">
        {#each linePicks as k (k)}
          <button role="menuitemradio" aria-checked={cave.tool === k} class:on={cave.tool === k} onclick={() => choose(k)}>{#if cave.tool === k}<Check size={16} />{/if}{lineName(k)}</button>
        {/each}
        {#each groups as g (g.name)}
          <div class="sect">{g.name}</div>
          {#each g.tools as t (t.key)}
            <button role="menuitemradio" aria-checked={cave.tool === t.key} class:on={cave.tool === t.key} onclick={() => choose(t.key)}>{#if cave.tool === t.key}<Check size={16} />{/if}{t.label}</button>
          {/each}
        {/each}
      </div>
    {/if}
  </div>
  <div class="dd">
    <button class="drop" class:on={isSym} class:danger={cave.tool === DANGER} aria-haspopup="menu" aria-expanded={menu === 'symbols'} onclick={() => (menu = menu === 'symbols' ? '' : 'symbols')}>
      <span class="txt">{isSym ? symName(cave.tool) : 'Symbols'}</span><ChevronUp size={16} />
    </button>
    {#if menu === 'symbols'}
      <div class="menu right" role="menu" aria-label="Symbols">
        {#if danger}
          <button class="danger" role="menuitemradio" aria-checked={cave.tool === DANGER} onclick={() => choose(DANGER)}><canvas use:thumb={danger} aria-hidden="true"></canvas>Danger</button>
        {/if}
        {#each symPicks as k (k)}
          {@const s = symbols.find((x) => x.key === k)}
          {#if s}<button role="menuitemradio" aria-checked={cave.tool === k} class:on={cave.tool === k} onclick={() => choose(k)}><canvas use:thumb={s} aria-hidden="true"></canvas>{s.name}</button>{/if}
        {/each}
        {#each byCategory as [cat, list] (cat)}
          <div class="sect">{cat}</div>
          {#each list as s (s.key)}
            <button role="menuitemradio" aria-checked={cave.tool === s.key} class:on={cave.tool === s.key} onclick={() => choose(s.key)}><canvas use:thumb={s} aria-hidden="true"></canvas>{s.name}</button>
          {/each}
        {/each}
      </div>
    {/if}
  </div>
  <button class="erase" class:on={cave.tool === 'eraser'} aria-pressed={cave.tool === 'eraser'} aria-label="Eraser" onclick={() => (menu = '', armTool('eraser'))}><Eraser size={18} /></button>
</div>

<style>
  .bar { position: absolute; left: 0; right: 0; bottom: 0; z-index: 31; display: flex; align-items: center; gap: var(--p-gap); padding: var(--p-gap); background: color-mix(in srgb, var(--panel) 92%, transparent); border-top: 1px solid var(--line); }
  .undo { display: flex; flex: none; }
  .undo :global(button) { min-width: 40px; min-height: var(--p-row); padding: 0; border: 0; border-radius: var(--p-radius); background: none; color: var(--text); display: inline-flex; align-items: center; justify-content: center; cursor: pointer; }
  .undo :global(button:disabled) { opacity: 0.35; }
  .dd { position: relative; flex: 1; min-width: 0; display: flex; }
  button { font: inherit; touch-action: manipulation; }
  .drop, .erase { min-height: var(--p-row); border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); cursor: pointer; display: inline-flex; align-items: center; justify-content: center; gap: 4px; }
  .drop { flex: 1; min-width: 0; padding: 0 8px; font-weight: 600; }
  .txt { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .erase { flex: none; width: var(--p-hit); }
  .on { border-color: var(--accent); color: var(--accent); background: var(--accent-bg, var(--panel-2)); }
  .drop.danger { border-color: var(--danger, #e5484d); color: var(--danger, #e5484d); }
  .scrim { position: absolute; inset: 0; z-index: 30; border: 0; padding: 0; background: transparent; }
  .menu { position: absolute; left: 0; bottom: calc(100% + 6px); z-index: 32; width: min(260px, 80vw); max-height: 55vh; overflow-y: auto; touch-action: pan-y; display: flex; flex-direction: column; padding: 4px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--p-radius); box-shadow: 0 6px 24px rgba(0, 0, 0, 0.35); }
  .menu.right { left: auto; right: 0; }
  .menu button { min-height: 40px; padding: 0 8px; border: 0; border-radius: 6px; background: none; color: var(--text); text-align: left; display: flex; align-items: center; gap: 8px; cursor: pointer; }
  .menu button.on { color: var(--accent); background: var(--accent-bg, var(--panel-2)); }
  .menu button.danger { color: var(--danger, #e5484d); font-weight: 700; }
  .menu canvas { width: 22px; height: 22px; flex: none; }
  .sect { padding: 8px 8px 2px; font-size: 11px; color: var(--muted); text-transform: uppercase; letter-spacing: 0.04em; }
</style>
