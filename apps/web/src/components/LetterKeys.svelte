<script lang="ts">
  // The letters row of the iPad's name pads: every designation the cave's stations use (A, B, AA…), likeliest first, in
  // a strip that slides sideways; A–Z covers the pad with the alphabet, for one not used yet. Stands in a grid of keys
  // four across, which the alphabet covers.
  import { Delete } from '@lucide/svelte';

  let { letters, ontype, ondelete }: { letters: string[]; ontype: (text: string) => void; ondelete: () => void } = $props();
  let all = $state(false);
  /** The key under the finger; none once the strip slides. */
  let down = '';
  const press = (e: PointerEvent, l: string) => {
    e.preventDefault(); // the box being typed into keeps the cursor
    down = l;
  };
  const lift = (l: string) => {
    if (down === l) ontype(l);
    down = '';
  };
  const drop = () => (down = '');
  const keep = (e: Event) => e.preventDefault();
</script>

<div class="strip" class:more={letters.length > 3}>
  {#each letters as l (l)}
    <button class:long={l.length > 2} onpointerdown={(e) => press(e, l)} onpointerup={() => lift(l)} onpointercancel={drop} onpointerleave={drop} onmousedown={keep} onclick={(e) => e.detail === 0 && ontype(l)}>{l}</button>
  {/each}
</div>
<button class="letter" aria-label="All letters" onpointerdown={keep} onmousedown={keep} onclick={() => (all = true)}>A–Z</button>
{#if all}
  <div class="all" role="group" aria-label="Letters">
    {#each 'ABCDEFGHIJKLMNOPQRSTUVWXYZ' as c (c)}
      <button onpointerdown={(e) => (e.preventDefault(), ontype(c))} onmousedown={keep} onclick={(e) => e.detail === 0 && ontype(c)}>{c}</button>
    {/each}
    <button class="two" aria-label="Delete" onpointerdown={(e) => (e.preventDefault(), ondelete())} onmousedown={keep} onclick={(e) => e.detail === 0 && ondelete()}><Delete size={24} /></button>
    <button class="two back" onpointerdown={keep} onmousedown={keep} onclick={() => (all = false)}>123</button>
  </div>
{/if}

<style>
  button { min-height: 0; padding: 0; display: grid; place-items: center; border: 0; border-radius: 0; background: var(--panel); color: var(--text-strong, var(--text)); font: inherit; font-size: 25px; user-select: none; -webkit-user-select: none; -webkit-touch-callout: none; }
  button:active { background: var(--panel-2); }
  .strip { grid-column: span 3; min-width: 0; min-height: 56px; display: flex; gap: 1px; overflow-x: auto; overscroll-behavior: contain; scrollbar-width: none; background: var(--line); }
  .strip::-webkit-scrollbar { display: none; }
  .strip button { flex: 1 0 0; touch-action: pan-x; }
  /* the next one shows in part: the strip slides */
  .strip.more button { flex: 0 0 29%; }
  .strip .long { font-size: 19px; }
  .letter { font-size: 20px; touch-action: manipulation; }
  .all { position: absolute; inset: 0; z-index: 1; display: grid; grid-template-columns: repeat(6, 1fr); grid-auto-rows: 1fr; gap: 1px; background: var(--line); }
  .all button { font-size: 23px; touch-action: manipulation; }
  .all .two { grid-column: span 2; }
  .all .back { background: var(--accent); color: var(--on-accent, #fff); font-size: 20px; }
</style>
