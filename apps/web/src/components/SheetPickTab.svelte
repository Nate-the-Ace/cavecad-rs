<script lang="ts">
  // The contextual tab "Picked on sheet" (Map Style redirect R4): lines, symbols and words picked on a sheet in the Sheet
  // panel get ONLY the registry's Look group (Colour, Thickness, Transparency; Mask and Mask size for symbols, words and
  // leaders), and Done. The subjects say they were picked on the sheet (`source: 'sheet'`), which is what lets the Look
  // apply (lib/style-props.ts); each change is one undo step in the Sheet panel's history (`sheets`) and the sheet redraws.
  import { Check } from '@lucide/svelte';
  import RegistryGroup from './RegistryGroup.svelte';
  import { cave } from '../lib/cave.svelte';
  import { loadSubjects } from '../lib/property-defs';
  import { clearSheetPick, sheetPicked } from '../lib/sheet-pick.svelte';

  let { part }: { part: string; kind?: string } = $props();
  const subjects = $derived.by(() => {
    void cave.version; // read again after a change
    return loadSubjects({ drawn: sheetPicked() }).map((s) => ({ ...s, source: 'sheet' as const }));
  });
</script>

{#if part === 'done'}
  <button class="tool" title="Let go of what is picked on the sheet (or Escape, or click empty paper)" onclick={clearSheetPick}><Check size={22} strokeWidth={1.6} /><span>Done</span></button>
{:else}
  <RegistryGroup {part} {subjects} />
{/if}

<style>
  .tool { display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 58px; box-sizing: border-box; height: calc(var(--ribbon-body) - 1px); justify-content: center; overflow: hidden; padding: 4px 8px; background: none; border: 0; border-radius: var(--radius); cursor: pointer; font-size: 12px; color: var(--text); }
  .tool:hover { background: var(--panel-2); }
</style>
