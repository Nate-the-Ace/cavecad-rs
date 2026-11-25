<!-- apps/web/src/components/PhoneSheet.svelte -->
<script lang="ts">
  // A bottom sheet: content slides up from the bottom edge above the safe area, with a Done button. For a
  // running command's options on the phone (the ribbon's contextual tab does this on the desktop).
  import type { Snippet } from 'svelte';
  let { title, onDone, tall = false, children }: { title: string; onDone: () => void; tall?: boolean; children: Snippet } = $props();
</script>

<div class="sheet" class:tall role="dialog" aria-label={title}>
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
</style>
