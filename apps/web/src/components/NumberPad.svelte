<script lang="ts">
  // The iPad Notebook's number pad: types into the reading being edited (the last one that had the cursor),
  // or the station name. Those boxes are read-only, so iPadOS never raises its keyboard; abc lets it, for a name.
  import { Check, Delete } from '@lucide/svelte';
  import { NUMBER_KEYS, typeKey, type NumberKey } from '../lib/pad-keys';

  let { cell, letters, onok }: { /** The reading or name being edited. */ cell: HTMLInputElement | null; letters: string[]; onok: () => void } = $props();
  const kind = $derived(!cell ? '' : !cell.matches('.num') ? 'name' : cell.closest('.lr') ? 'wall' : cell.getAttribute('aria-label')?.startsWith('Clino') ? 'clino' : 'plain');
  /** For a name these two keys are a dash and the keyboard. */
  const shown = (k: NumberKey) => (kind !== 'name' ? k : k === '±' ? 'abc' : k === 'P' ? '-' : k);
  const off = (k: NumberKey) => !cell || (kind === 'name' ? k === '/' : (k === '±' && kind !== 'clino') || ((k === 'P' || k === '/') && kind !== 'wall'));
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
    // a keyboard joined to the iPad types through the pad: the box itself takes no typing
    const typed = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      const name = !c.matches('.num');
      if (name && e.key.length === 1 && e.key !== ' ') put(c.value, e.key);
      else if (e.key === 'Backspace') press('del');
      else if (!name && /^[0-9./pP-]$/.test(e.key)) press((e.key === '-' ? '±' : e.key.toUpperCase()) as NumberKey);
      else return;
      e.preventDefault();
      e.stopPropagation();
    };
    c.addEventListener('blur', keep);
    c.addEventListener('keydown', typed);
    return () => {
      c.removeEventListener('blur', keep);
      c.removeEventListener('keydown', typed);
    };
  });
  /** Adds to a name, or starts it again when nothing was typed yet. */
  function put(was: string, key: string) {
    if (!cell) return;
    set(key === 'del' ? (fresh ? '' : was.slice(0, -1)) : (fresh ? '' : was) + key);
  }
  function set(text: string) {
    cell!.value = text;
    fresh = false;
    dirty = true;
    cell!.dispatchEvent(new Event('input', { bubbles: true })); // From and To follow what is typed
  }
  /** The system keyboard, for this name only: in a box of its own, as iPadOS raises no keyboard for one that already
   *  has the cursor. */
  let words = $state(false);
  const ready = (i: HTMLInputElement) => {
    i.focus({ preventScroll: true });
    i.select();
  };
  function take(text: string) {
    if (!words) return;
    words = false;
    if (!cell || text === cell.value) return;
    set(text);
    dirty = false;
    cell.dispatchEvent(new Event('change', { bubbles: true }));
  }
  /** On the way down: two keys pressed quickly are two presses, where a tap would be taken for half of a double tap. */
  function press(k: NumberKey) {
    if (off(k)) return;
    if (!cell) return;
    if (k === 'ok') return onok();
    if (kind === 'name') return k === '±' ? void (words = true) : put(cell.value, shown(k));
    set(typeKey(cell.value, k, fresh));
  }
</script>

{#if words && cell}<input class="words" use:ready value={cell.value} onkeydown={(e) => (e.stopPropagation(), e.key === 'Enter' ? take(e.currentTarget.value) : e.key === 'Escape' && (words = false))} onblur={(e) => take(e.currentTarget.value)} aria-label="Station name" autocomplete="off" autocapitalize="characters" spellcheck="false" maxlength="40" />{/if}
<div class="keys" role="group" aria-label="Number pad">
  {#if kind === 'name'}{#each letters as l (l)}<button onpointerdown={(e) => (e.preventDefault(), put(cell!.value, l))} onmousedown={(e) => e.preventDefault()} onclick={(e) => e.detail === 0 && put(cell!.value, l)}>{l}</button>{/each}{/if}
  {#each NUMBER_KEYS as k (k)}
    {@const lift = shown(k) === 'abc'}
    <button class:ok={k === 'ok'} disabled={off(k)} aria-label={lift ? 'Keyboard' : shown(k) === '-' ? 'Dash' : says[k]} onpointerdown={(e) => (e.preventDefault(), lift || press(k))} onmousedown={(e) => e.preventDefault()} onclick={(e) => (lift || e.detail === 0) && press(k)}>{#if k === 'del'}<Delete size={26} />{:else if k === 'ok'}<Check size={28} />{:else}{shown(k)}{/if}</button>
  {/each}
</div>

<style>
  /* clear of the keyboard, which covers the lower half of the screen */
  .words { position: fixed; z-index: 70; top: calc(env(safe-area-inset-top, 0px) + 52px); right: 0; width: 380px; height: 56px; box-sizing: border-box; padding: 0 12px; border: 2px solid var(--accent); border-radius: 0; outline: none; background: var(--field, var(--bg)); color: var(--text-strong, var(--text)); font: inherit; font-size: 24px; font-weight: 600; user-select: text; -webkit-user-select: text; }
  .keys { display: grid; grid-template-columns: repeat(4, 1fr); grid-auto-rows: 1fr; gap: 1px; background: var(--line); }
  button { min-height: 60px; padding: 0; display: grid; place-items: center; border: 0; border-radius: 0; background: var(--panel); color: var(--text-strong, var(--text)); font: inherit; font-size: 26px; touch-action: manipulation; user-select: none; -webkit-user-select: none; }
  button:active:not(:disabled) { background: var(--panel-2); }
  button:disabled { color: var(--muted); opacity: 1; }
  button:disabled :global(svg) { opacity: 0.5; }
  .ok { background: var(--accent); color: var(--on-accent, #fff); }
  .ok:active:not(:disabled) { background: var(--accent); filter: brightness(1.15); }
</style>
