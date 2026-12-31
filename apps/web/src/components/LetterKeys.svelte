<script lang="ts">
  // The letter keys of the iPad's name pads: a tap types the letter, a hold offers the whole alphabet for that key.
  // Stands in a grid of keys, whose looks its buttons take; the alphabet covers that grid.
  import { X } from '@lucide/svelte';
  import { chooseLetter } from '../lib/pad-letters.svelte';

  let { letters, ontype }: { letters: string[]; ontype: (letter: string) => void } = $props();
  const HOLD_MS = 450;
  let changing = $state(-1);
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** The key being pressed; -1 once the hold has been taken, or the finger has gone. */
  let down = -1;

  function press(e: PointerEvent, i: number) {
    e.preventDefault(); // the box being typed into keeps the cursor
    down = i;
    clearTimeout(timer);
    timer = setTimeout(() => {
      down = -1;
      changing = i;
    }, HOLD_MS);
  }
  function lift(i: number) {
    clearTimeout(timer);
    if (down === i) ontype(letters[i]);
    down = -1;
  }
  function drop() {
    clearTimeout(timer);
    down = -1;
  }
  $effect(() => () => clearTimeout(timer));
  const keep = (e: Event) => e.preventDefault();
</script>

{#each letters as l, i (i)}
  <button class="letter" aria-label="{l}, hold to change" onpointerdown={(e) => press(e, i)} onpointerup={() => lift(i)} onpointercancel={drop} onpointerleave={drop} oncontextmenu={keep} onmousedown={keep} onclick={(e) => e.detail === 0 && ontype(l)}>{l}</button>
{/each}
{#if changing >= 0}
  <div class="all" role="group" aria-label="Letter for this key">
    {#each 'ABCDEFGHIJKLMNOPQRSTUVWXYZ' as c (c)}
      <button class:on={letters[changing] === c} onpointerdown={keep} onmousedown={keep} onclick={() => (chooseLetter(letters, changing, c), (changing = -1))}>{c}</button>
    {/each}
    <button class="close" aria-label="Close" onpointerdown={keep} onmousedown={keep} onclick={() => (changing = -1)}><X size={22} /></button>
  </div>
{/if}

<style>
  button { min-height: 0; padding: 0; display: grid; place-items: center; border: 0; border-radius: 0; background: var(--panel); color: var(--text-strong, var(--text)); font: inherit; font-size: 25px; touch-action: manipulation; user-select: none; -webkit-user-select: none; -webkit-touch-callout: none; }
  button:active { background: var(--panel-2); }
  .all { position: absolute; inset: 0; z-index: 1; display: grid; grid-template-columns: repeat(6, 1fr); grid-auto-rows: 1fr; gap: 1px; background: var(--line); }
  .all button { font-size: 23px; }
  .all .close { grid-column: span 4; }
  .all .on { background: var(--accent); color: var(--on-accent, #fff); }
</style>
