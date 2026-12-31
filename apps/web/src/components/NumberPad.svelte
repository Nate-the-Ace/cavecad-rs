<script lang="ts">
  // The iPad Notebook's number pad: types into the reading being edited (the last `input.num` that had the cursor).
  import { Check, Delete } from '@lucide/svelte';
  import { NUMBER_KEYS, typeKey, type NumberKey } from '../lib/pad-keys';

  let { cell, onok }: { /** The reading being edited. */ cell: HTMLInputElement | null; onok: () => void } = $props();
  const kind = $derived(!cell ? '' : cell.closest('.lr') ? 'wall' : cell.getAttribute('aria-label')?.startsWith('Clino') ? 'clino' : 'plain');
  const off = (k: NumberKey) => !cell || (k === '±' && kind !== 'clino') || ((k === 'P' || k === '/') && kind !== 'wall');
  const says: Partial<Record<NumberKey, string>> = { del: 'Delete', '±': 'Plus or minus', P: 'Open passage', '/': 'Ledge: near / far', ok: 'Next reading' };

  /** Nothing typed since the cell was entered. */
  let fresh = true;
  let dirty = false;
  $effect(() => {
    const c = cell;
    if (!c) return;
    fresh = true;
    dirty = false;
    // a value put in by a key sends no change of its own when the cell is left
    const keep = () => {
      if (!dirty) return;
      dirty = false;
      c.dispatchEvent(new Event('change', { bubbles: true }));
    };
    c.addEventListener('blur', keep);
    return () => c.removeEventListener('blur', keep);
  });
  /** On the way down: two keys pressed quickly are two presses, where a tap would be taken for half of a double tap. */
  function press(k: NumberKey) {
    if (off(k)) return;
    if (!cell) return;
    if (k === 'ok') return onok();
    cell.value = typeKey(cell.value, k, fresh);
    fresh = false;
    dirty = true;
  }
</script>

<div class="keys" role="group" aria-label="Number pad">
  {#each NUMBER_KEYS as k (k)}
    <button class:ok={k === 'ok'} disabled={off(k)} aria-label={says[k]} onpointerdown={(e) => (e.preventDefault(), press(k))} onmousedown={(e) => e.preventDefault()} onclick={(e) => e.detail === 0 && press(k)}>{#if k === 'del'}<Delete size={26} />{:else if k === 'ok'}<Check size={28} />{:else}{k}{/if}</button>
  {/each}
</div>

<style>
  .keys { display: grid; grid-template-columns: repeat(4, 1fr); grid-auto-rows: 1fr; gap: 1px; background: var(--line); }
  button { min-height: 60px; padding: 0; display: grid; place-items: center; border: 0; border-radius: 0; background: var(--panel); color: var(--text-strong, var(--text)); font: inherit; font-size: 26px; touch-action: manipulation; user-select: none; -webkit-user-select: none; }
  button:active:not(:disabled) { background: var(--panel-2); }
  button:disabled { color: var(--muted); opacity: 1; }
  button:disabled :global(svg) { opacity: 0.5; }
  .ok { background: var(--accent); color: var(--on-accent, #fff); }
  .ok:active:not(:disabled) { background: var(--accent); filter: brightness(1.15); }
</style>
