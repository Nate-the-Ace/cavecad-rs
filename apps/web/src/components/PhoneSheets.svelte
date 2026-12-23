<script lang="ts">
  // The phone's Sheets screen (Map Style redirect R5, mockup docs/prototypes/map-style-mockup.html section 3): the app's
  // own Sheet panel under one bar: [Style] … [undo redo]. Style opens a sheet from the bottom with the Sheets tab's Map
  // Style groups stacked, Style then Kind (MapStyleGroup `stacked`); each change is one undo step in Settings, as on the
  // desktop, and the undo pair in that sheet's header takes it back. Tapping a line, symbol or word on the paper picks it
  // (the Sheet panel's own `pickOnSheet`), and the settings strip (PhoneObjectSettings) shows its Look from the registry.
  import { onMount } from 'svelte';
  import { Palette } from '@lucide/svelte';
  import SheetPanel from '../panels/SheetPanel.svelte';
  import MapStyleGroup from './MapStyleGroup.svelte';
  import PhoneObjectSettings from './PhoneObjectSettings.svelte';
  import PanelUndo from './PanelUndo.svelte';
  import { onPalette } from '../lib/engine';

  let styleOpen = $state(false);
  // a Map Style change does not touch the cave's version: the Settings undo pair is read again on each one
  let styled = $state(0);
  onMount(() => onPalette(() => styled++));
</script>

<div class="sheets">
  <div class="bar">
    <button class="style" aria-expanded={styleOpen} onclick={() => (styleOpen = true)}><Palette size={20} /> Style</button>
    <div class="undo"><PanelUndo scope="sheets" label="sheets" /></div>
  </div>
  <div class="canvas">
    <div class="view"><SheetPanel /></div>
    <PhoneObjectSettings />
  </div>
</div>

{#if styleOpen}
  <div class="veil" role="presentation" onclick={() => (styleOpen = false)}></div>
  <div class="sheet" role="dialog" aria-label="Map style">
    <header>
      <b>Map style</b>
      <span class="acts">
        {#key styled}<span class="undo"><PanelUndo scope="settings" label="map style" /></span>{/key}
        <button class="done" onclick={() => (styleOpen = false)}>Done</button>
      </span>
    </header>
    <div class="body">
      <section><h4>Style</h4><MapStyleGroup part="style" stacked /></section>
      <section><h4>Kind</h4><MapStyleGroup part="kind" stacked /></section>
    </div>
  </div>
{/if}

<style>
  .sheets { display: flex; flex-direction: column; height: 100%; }
  .bar { display: flex; align-items: center; gap: var(--p-gap); padding: 0 var(--p-gap); min-height: var(--p-hit); flex: none; background: var(--panel); border-bottom: 1px solid var(--line); }
  .style { display: inline-flex; align-items: center; gap: 6px; min-height: var(--p-hit); padding: 0 10px; border: 0; border-radius: var(--p-radius); background: none; color: var(--text); font: inherit; cursor: pointer; touch-action: manipulation; }
  .undo { display: flex; flex: none; margin-left: auto; }
  .undo :global(button) {
    min-width: var(--p-hit); min-height: var(--p-hit); padding: 0; border: 0; border-radius: var(--p-radius); background: none; color: var(--text);
    display: inline-flex; align-items: center; justify-content: center; cursor: pointer; touch-action: manipulation;
  }
  .undo :global(svg) { width: 20px; height: 20px; }
  .undo :global(button:disabled) { opacity: 0.35; }
  .canvas { flex: 1; min-height: 0; position: relative; }
  .view { position: absolute; inset: 0; display: flex; flex-direction: column; overflow: hidden; }
  .view > :global(*) { flex: 1; min-height: 0; }
  /* the Sheet panel's own bar: its undo pair repeats the one above, and its buttons get a touch size and wrap */
  .view :global(.sheetpanel > .bar) { right: 8px; flex-wrap: wrap; }
  .view :global(.sheetpanel > .bar > button[aria-label^='Undo']), .view :global(.sheetpanel > .bar > button[aria-label^='Redo']) { display: none; }
  .view :global(.sheetpanel > .bar button) { min-height: 32px; padding: 0 10px; font-size: var(--p-font-small); }
  .view :global(.sheetpanel .list button) { min-height: 36px; }

  .veil { position: fixed; inset: 0; z-index: 50; background: rgba(0, 0, 0, 0.25); }
  .sheet {
    position: fixed; left: 0; right: 0; bottom: 0; z-index: 51; max-height: 70vh; display: flex; flex-direction: column; gap: var(--p-gap);
    padding: var(--p-gap) var(--p-pad) calc(var(--p-pad) + env(safe-area-inset-bottom)); box-sizing: border-box;
    background: var(--panel); color: var(--text); border-top: 1px solid var(--line); border-radius: 12px 12px 0 0;
  }
  header { display: flex; align-items: center; justify-content: space-between; padding-left: 4px; flex: none; }
  .acts { display: flex; align-items: center; gap: var(--p-gap); }
  .acts .undo { margin: 0; }
  .done { min-height: var(--p-row); min-width: 72px; padding: 0 8px; border: 1px solid var(--accent); border-radius: var(--p-radius); background: var(--accent); color: var(--on-accent, #fff); font: inherit; font-weight: 600; cursor: pointer; touch-action: manipulation; }
  .body { display: flex; flex-direction: column; gap: var(--p-pad); overflow-y: auto; min-height: 0; touch-action: pan-y; }
  section { display: flex; flex-direction: column; gap: 6px; }
  h4 { margin: 0; font-size: var(--p-font-small); font-weight: 600; color: var(--muted); }
</style>
