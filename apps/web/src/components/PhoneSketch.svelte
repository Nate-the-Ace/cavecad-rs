<!-- apps/web/src/components/PhoneSketch.svelte -->
<script lang="ts">
  // The Sketch tab: the survey's plan, profile and cross section, drawn on with finger or pen. The panes are the
  // app's own SketchPane (one component, three views); this adds only the phone chrome around it.
  import PanelUndo from './PanelUndo.svelte';
  import PhoneSheet from './PhoneSheet.svelte';
  import PhoneToolStrip from './PhoneToolStrip.svelte';
  import ContextOptions from './ContextOptions.svelte';
  import SketchPane from '../panels/SketchPane.svelte';
  import { cave } from '../lib/cave.svelte';
  import { optionsFor } from '../lib/commands';
  import { PANES, PANE_SCOPE, PANE_TITLE, type Pane } from '../lib/sketch.svelte';

  let pane = $state<Pane>('plan');
  const hasOptions = $derived(cave.tool !== '' && optionsFor(cave.tool).length > 0);
  const done = () => (cave.tool = '');
  const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') done(); };
</script>

<svelte:window onkeydown={onKey} />

<div class="sketch">
  <PhoneToolStrip />
  <div class="bar">
    <div class="seg" role="tablist">
      {#each PANES as p}
        <button role="tab" aria-selected={pane === p} class:on={pane === p} onclick={() => (pane = p)}>{PANE_TITLE[p]}</button>
      {/each}
    </div>
    <div class="undo"><PanelUndo scope={PANE_SCOPE[pane]} label={PANE_TITLE[pane]} /></div>
  </div>
  <div class="canvas">
    {#key pane}<SketchPane {pane} />{/key}
  </div>
  {#if hasOptions}
    <PhoneSheet title={cave.tool} onDone={done}><ContextOptions /></PhoneSheet>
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
</style>
