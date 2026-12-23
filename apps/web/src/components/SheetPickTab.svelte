<script lang="ts">
  // The contextual tab "Picked on sheet" (Map Style redirect R4): lines, symbols and words picked on a sheet in the Sheet
  // panel get ONLY the registry's Look group (Colour, Thickness, Transparency; Mask and Mask size for symbols, words and
  // leaders), and Done. The subjects say they were picked on the sheet (`source: 'sheet'`), which is what lets the Look
  // apply (lib/style-props.ts); each change is one undo step in the Sheet panel's history (`sheets`) and the sheet redraws.
  // The Command group also has Copy look (a toggle: each click on the sheet then gives what was clicked the first picked
  // item's look) and Use for kind (that look becomes its kind's Map Style look), spec 2026-12-23 K1 and K2.
  import { Check, ListChecks, Paintbrush } from '@lucide/svelte';
  import RegistryGroup from './RegistryGroup.svelte';
  import { cave } from '../lib/cave.svelte';
  import { loadSubjects } from '../lib/property-defs';
  import { clearSheetPick, copyingLook, lookToKind, setCopyingLook, sheetPicked } from '../lib/sheet-pick.svelte';

  let { part }: { part: string; kind?: string } = $props();
  const subjects = $derived.by(() => {
    void cave.version; // read again after a change
    return loadSubjects({ drawn: sheetPicked() }).map((s) => ({ ...s, source: 'sheet' as const }));
  });
</script>

{#if part === 'done'}
  <button class="tool" class:pressed={copyingLook()} aria-pressed={copyingLook()} title={copyingLook() ? 'Stop copying the look (or Escape)' : 'Copy look: then click lines, symbols or words on the sheet to give them this look'} onclick={() => setCopyingLook(!copyingLook())}><Paintbrush size={22} strokeWidth={1.6} /><span>Copy look</span></button>
  <button class="tool" title="Use this look for every one of its kind (Map Style), and put this one back to By Kind" onclick={lookToKind}><ListChecks size={22} strokeWidth={1.6} /><span>Use for kind</span></button>
  <button class="tool" title="Let go of what is picked on the sheet (or Escape, or click empty paper)" onclick={clearSheetPick}><Check size={22} strokeWidth={1.6} /><span>Done</span></button>
{:else}
  <RegistryGroup {part} {subjects} />
{/if}

<style>
  .tool { display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 58px; box-sizing: border-box; height: calc(var(--ribbon-body) - 1px); justify-content: center; overflow: hidden; padding: 4px 8px; background: none; border: 0; border-radius: var(--radius); cursor: pointer; font-size: 12px; color: var(--text); }
  .tool:hover { background: var(--panel-2); }
  .tool.pressed { background: var(--accent-bg); outline: 1px solid var(--accent); }
</style>
