<script lang="ts">
  // The phone's four drawing tools in the cave (spec 2026-12-31-phone-simple-design): Wall, Other lines, Symbols (Danger
  // leads them) and the Eraser, down one side. A lit tool tapped again is put down.
  import { shade, up } from '../lib/motion';
  import { Eraser, Route, Shapes, Spline, X } from '@lucide/svelte';
  import PadShelf from './PadShelf.svelte';
  import { armTool, cave } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { notePick } from '../lib/cave-mode.svelte';
  import { phonePrefs } from '../lib/phone-prefs.svelte';
  import { thumb, visibleSymbols } from '../lib/symbol-palette';

  let { left = false }: { left?: boolean } = $props();
  const symbols = engine.symbols();
  const shelf = $derived(visibleSymbols(symbols, '', phonePrefs.standard).filter((s) => s.category !== 'Sheet'));
  const lines = engine.drawToolGroups().flatMap((g) => g.tools).filter((t) => t.key !== 'wall' && t.key !== 'eraser');
  let menu = $state<'' | 'lines' | 'symbols'>('');
  const symbol = $derived(symbols.find((s) => s.key === cave.tool));
  const line = $derived(lines.find((t) => t.key === cave.tool));

  function arm(key: string) {
    const next = cave.tool === key ? '' : key;
    armTool(next);
    if (next && next !== 'eraser') notePick(next);
    menu = '';
  }
  function open(which: 'lines' | 'symbols', armed: boolean) {
    if (armed) return arm(cave.tool);
    armTool('');
    menu = menu === which ? '' : which;
  }
</script>

<div class="tools" class:left role="toolbar" aria-label="Drawing">
  <button class:on={cave.tool === 'wall'} aria-pressed={cave.tool === 'wall'} aria-label="Wall" onclick={() => arm('wall')}><Spline size={24} /></button>
  <button class:on={!!line} class:open={menu === 'lines'} aria-pressed={!!line} aria-expanded={menu === 'lines'} aria-label={line?.label ?? 'Other lines'} onclick={() => open('lines', !!line)}><Route size={24} /></button>
  <button class:on={!!symbol} class:open={menu === 'symbols'} aria-pressed={!!symbol} aria-expanded={menu === 'symbols'} aria-label={symbol?.name ?? 'Symbols'} onclick={() => open('symbols', !!symbol)}>
    {#if symbol}{#key symbol.key}<canvas use:thumb={symbol} aria-hidden="true"></canvas>{/key}{:else}<Shapes size={24} />{/if}
  </button>
  <button class:on={cave.tool === 'eraser'} aria-pressed={cave.tool === 'eraser'} aria-label="Eraser" onclick={() => arm('eraser')}><Eraser size={24} /></button>
</div>
{#if line || symbol}<span class="armed" class:left>{line?.label ?? symbol?.name}</span>{/if}

{#if menu}
  <button class="scrim" transition:shade aria-label="Close" onclick={() => (menu = '')}></button>
  <div class="menu" transition:up>
    <div class="bar"><b>{menu === 'lines' ? 'Other lines' : 'Symbols'}</b><button aria-label="Close" onclick={() => (menu = '')}><X size={24} /></button></div>
    {#if menu === 'symbols'}<PadShelf symbols={shelf} onpick={arm} />
    {:else}<div class="lines">{#each lines as t (t.key)}<button onclick={() => arm(t.key)}>{t.label}</button>{/each}</div>{/if}
  </div>
{/if}

<style>
  button { font: inherit; color: var(--text); border-radius: 0; touch-action: manipulation; cursor: pointer; }
  .tools { position: absolute; right: 0; top: 0; z-index: 33; width: 44px; background: var(--panel); border: 1px solid var(--line); border-width: 0 0 1px 1px; }
  .tools.left { right: auto; left: 0; border-width: 0 1px 1px 0; }
  .tools button { display: grid; place-items: center; width: 100%; height: 44px; padding: 0; border: 0; background: none; }
  .tools button + button { border-top: 1px solid var(--line); }
  .tools .open { background: var(--accent-bg, var(--panel-2)); }
  .tools .on { background: var(--accent); color: var(--on-accent, #fff); }
  .tools canvas { width: 28px; height: 28px; }
  .armed { position: absolute; right: 52px; top: 8px; z-index: 32; padding: 6px 10px; background: var(--accent); color: var(--on-accent, #fff); font-weight: 600; pointer-events: none; }
  .armed.left { right: auto; left: 52px; }
  .scrim { position: absolute; inset: 0; z-index: 34; border: 0; background: rgba(0, 0, 0, 0.35); }
  .menu { position: absolute; left: 0; right: 0; bottom: 0; z-index: 35; max-height: 88%; display: flex; flex-direction: column; background: var(--panel); border-top: 2px solid var(--accent); }
  .menu > :global(.shelf) { min-height: 0; width: 100%; }
  .bar { flex: none; display: flex; align-items: center; height: 44px; padding-left: 12px; border-bottom: 1px solid var(--line); }
  .bar b { flex: 1; font-size: 19px; }
  .bar button { width: 52px; height: 44px; padding: 0; border: 0; background: none; display: grid; place-items: center; }
  .lines { overflow-y: auto; display: grid; grid-template-columns: 1fr 1fr; }
  .lines button { min-height: 46px; padding: 0 12px; border: 0; border-right: 1px solid var(--line); border-bottom: 1px solid var(--line); background: none; text-align: left; font-size: 17px; }
</style>
