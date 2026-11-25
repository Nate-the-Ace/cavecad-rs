<!-- apps/web/src/components/PhoneSheet.svelte -->
<script lang="ts">
  // A bottom sheet: content slides up from the bottom edge above the safe area, with a Done button. For a
  // running command's options on the phone (the ribbon's contextual tab does this on the desktop).
  import type { Snippet } from 'svelte';
  let { title, onDone, tall = false, compact = false, children }: { title: string; onDone: () => void; tall?: boolean; compact?: boolean; children: Snippet } = $props();
</script>

<div class="sheet" class:tall class:compact role="dialog" aria-label={title}>
  <header><strong>{title}</strong><button class="done" onclick={onDone}>Done</button></header>
  <div class="body">{@render children()}</div>
</div>

<style>
  .sheet { position: absolute; left: 0; right: 0; bottom: 0; max-height: 45%; display: flex; flex-direction: column; background: var(--panel); border-top: 1px solid var(--line); border-radius: 14px 14px 0 0; box-shadow: 0 -6px 20px rgba(0,0,0,.25); z-index: 20; touch-action: pan-y; }
  .sheet.tall { max-height: 75%; }
  header { display: flex; align-items: center; justify-content: space-between; padding: 10px 14px; }
  .done { min-height: 44px; min-width: 72px; border: 0; border-radius: var(--radius); background: var(--accent); color: #fff; font-weight: 600; }
  .body { overflow: auto; padding: 0 14px 12px; }
  /* ContextOptions is sized for the ribbon's fixed-height body: here it flows and has finger-sized rows. */
  .body :global(.opts) { height: auto; min-width: 0; gap: 10px; font-size: 15px; overflow: visible; }
  .body :global(.opt) { height: auto; min-height: 44px; }
  .body :global(.opt .name) { min-width: 110px; }
  .body :global(.opt.toggle .name) { min-width: 0; }
  .body :global(.row) { flex-wrap: wrap; gap: 8px 18px; }
  .body :global(input[type='range']) { flex: 1; width: auto; min-width: 0; min-height: 44px; }
  .body :global(input[type='checkbox']) { width: 22px; height: 22px; }
  .body :global(.words) { height: 40px; font-size: 16px; }
  .body :global(.val) { min-width: 64px; text-align: right; }
  /* Compact: a slim strip for the Sketch tab's tool options. Sizes to content (capped at 30%, scrolls beyond),
     no card shadow, rows 40px, range = label + slider + value on one line, toggles = one wrapping row of chips. */
  .sheet.compact { max-height: 30%; border-radius: 0; box-shadow: none; }
  .sheet.compact header { padding: 0 10px 0 12px; min-height: 40px; flex: none; }
  .sheet.compact .done { min-height: 40px; min-width: 64px; }
  .sheet.compact .body { padding: 0 4px 4px; }
  .sheet.compact .body :global(.opts) { gap: 2px; font-size: 13px; }
  .sheet.compact .body :global(.opt) { min-height: 40px; gap: 8px; }
  .sheet.compact .body :global(.opt .name) { min-width: 0; width: 90px; flex: none; overflow: hidden; text-overflow: ellipsis; }
  .sheet.compact .body :global(.opt.toggle .name) { width: auto; overflow: visible; }
  .sheet.compact .body :global(.row) { flex-wrap: wrap; gap: 2px 4px; }
  .sheet.compact .body :global(.opt.toggle) { min-height: 40px; padding: 0 6px; gap: 3px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); }
  .sheet.compact .body :global(input[type='range']) { min-height: 40px; margin: 0; }
  .sheet.compact .body :global(input[type='checkbox']) { width: 18px; height: 18px; margin: 0; }
  .sheet.compact .body :global(.words) { height: 40px; font-size: 16px; }
  .sheet.compact .body :global(.val) { min-width: 0; width: 70px; flex: none; text-align: right; }
</style>
