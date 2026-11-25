<!-- apps/web/src/components/PhoneSketch.svelte -->
<script lang="ts">
  // The Sketch tab: the app's own Map, Profile and Cross Section panels (the same ones the desktop dock mounts),
  // drawn on with finger or pen. SketchPane is not used: it belongs to the survey-sketchpad harness and draws only
  // from sketch.setSource(), which the real app never calls. This adds only the phone chrome around the panels.
  // The panels each carry their own undo/redo pair in their toolbar; it is hidden here (see .canvas) so the phone
  // shows just the big pair in the bar.
  import PanelUndo from './PanelUndo.svelte';
  import PhoneSheet from './PhoneSheet.svelte';
  import PhoneSymbols from './PhoneSymbols.svelte';
  import PhoneToolStrip from './PhoneToolStrip.svelte';
  import ContextOptions from './ContextOptions.svelte';
  import MapPanel from '../panels/MapPanel.svelte';
  import ProfilePanel from '../panels/ProfilePanel.svelte';
  import SectionPanel from '../panels/SectionPanel.svelte';
  import { cave } from '../lib/cave.svelte';
  import { optionsFor } from '../lib/commands';
  import { engine, loadEngine, type Scope } from '../lib/engine';
  import type { SymbolDef } from '../lib/symbols';

  type View = 'map' | 'profile' | 'section';
  const VIEWS: { id: View & Scope; title: string }[] = [
    { id: 'map', title: 'Map' },
    { id: 'profile', title: 'Profile' },
    { id: 'section', title: 'Cross Section' },
  ];
  let view = $state<View>('map');
  const current = $derived(VIEWS.find((v) => v.id === view)!);
  let picking = $state(false);
  let symbols = $state<SymbolDef[]>([]);
  loadEngine().then(() => (symbols = engine.symbols()));
  // The sheet's heading: a symbol's display name, else the tool's label, else the raw key.
  const toolTitle = $derived.by(() => {
    const k = cave.tool;
    if (k.startsWith('sym-')) return symbols.find((s) => s.key === k)?.name ?? k;
    return engine.drawToolGroups().flatMap((g) => g.tools).find((t) => t.key === k)?.label ?? k;
  });
  const hasOptions = $derived(cave.tool !== '' && optionsFor(cave.tool).length > 0);
  const done = () => (cave.tool = '');
  const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') done(); };
</script>

<svelte:window onkeydown={onKey} />

<div class="sketch">
  <PhoneToolStrip onSymbols={() => (picking = true)} />
  <div class="bar">
    <div class="seg" role="tablist">
      {#each VIEWS as v}
        <button role="tab" aria-selected={view === v.id} class:on={view === v.id} onclick={() => (view = v.id)}>{v.title}</button>
      {/each}
    </div>
    <div class="undo"><PanelUndo scope={current.id} label={current.title} /></div>
  </div>
  <div class="canvas">
    {#key view}
      {#if view === 'map'}<MapPanel />{:else if view === 'profile'}<ProfilePanel />{:else}<SectionPanel />{/if}
    {/key}
  </div>
  {#if picking}
    <PhoneSymbols onClose={() => (picking = false)} />
  {:else if hasOptions}
    <PhoneSheet title={toolTitle} compact onDone={done}><ContextOptions /></PhoneSheet>
  {/if}
</div>

<style>
  .sketch { position: relative; display: flex; flex-direction: column; height: 100%; }
  .bar { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 6px 10px; background: var(--panel); border-bottom: 1px solid var(--line); }
  .seg { display: flex; border: 1px solid var(--line); border-radius: var(--radius); overflow: hidden; }
  .seg button { min-height: 44px; padding: 0 12px; border: 0; background: var(--panel-2); color: var(--text); }
  .seg button.on { background: var(--accent); color: #fff; }
  .undo { display: flex; gap: 4px; }
  .undo :global(button) { min-width: 44px; min-height: 44px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); display: inline-flex; align-items: center; justify-content: center; }
  .undo :global(button:disabled) { opacity: .4; }
  .canvas { flex: 1; min-height: 0; position: relative; }
  /* the panels' own undo/redo duplicate the big pair in the bar */
  .canvas :global(button[aria-label^='Undo']), .canvas :global(button[aria-label^='Redo']) { display: none; }
</style>
