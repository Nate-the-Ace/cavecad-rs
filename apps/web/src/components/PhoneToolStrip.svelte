<!-- apps/web/src/components/PhoneToolStrip.svelte -->
<script lang="ts">
  // The drawing tools as a horizontally scrolling strip of 44pt buttons. Same tools and same state as the
  // desktop Draw tab (`cave.tool`, `setTool`): picking one again puts it down.
  import { cave, setTool } from '../lib/cave.svelte';
  import type { SymbolDef } from '../lib/symbols';
  import { engine, loadEngine, type TypeStyle } from '../lib/engine';

  let { onSymbols }: { onSymbols: () => void } = $props();
  let tools = $state<TypeStyle[]>([]);
  let symbols = $state<SymbolDef[]>([]);
  loadEngine().then(() => {
    tools = engine.drawToolGroups().flatMap((g) => g.tools);
    symbols = engine.symbols();
  });
  const armed = $derived(cave.tool.startsWith('sym-') ? symbols.find((s) => s.key === cave.tool) : undefined);
</script>

<div class="strip" role="group" aria-label="Drawing tools">
  <button class="tool sym" class:pressed={cave.tool.startsWith('sym-')} aria-haspopup="dialog" aria-label={armed ? `Symbols, ${armed.name} armed` : 'Symbols'} onclick={onSymbols}>
    <svg width="18" height="18" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" aria-hidden="true"><path d="M9 2.5 15.5 14h-13z"/><circle cx="9" cy="10" r="1.2"/></svg>
    <span class="lbl">{armed ? armed.name : 'Symbols'}</span>
  </button>
  {#each tools as t (t.key)}
    <button class="tool" class:pressed={cave.tool === t.key} aria-pressed={cave.tool === t.key} onclick={() => setTool(t.key)}>{t.label}</button>
  {/each}
</div>

<style>
  .strip { display: flex; gap: 6px; overflow-x: auto; padding: 8px 10px; background: var(--panel); border-bottom: 1px solid var(--line); scrollbar-width: none; touch-action: pan-x; }
  .strip::-webkit-scrollbar { display: none; }
  .tool { flex: none; min-height: 44px; min-width: 56px; padding: 0 12px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); font-size: 14px; }
  .tool.pressed { background: var(--accent-bg); border-color: var(--accent); color: var(--accent); }
  .tool.sym { display: inline-flex; align-items: center; gap: 6px; max-width: 160px; }
  .tool.sym .lbl { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
