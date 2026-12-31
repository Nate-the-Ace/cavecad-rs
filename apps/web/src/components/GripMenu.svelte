<script lang="ts">
  // The menu of the grip the pointer is resting on (lib/grip-menu.svelte.ts): what can be done there.
  import { gripMenu, overGripMenu, pickGripItem } from '../lib/grip-menu.svelte';

  let w = $state(0);
  let h = $state(0);
  // kept on the screen
  const x = $derived(Math.max(4, Math.min(gripMenu.x, (typeof window === 'undefined' ? 0 : window.innerWidth) - w - 4)));
  const y = $derived(Math.max(4, Math.min(gripMenu.y, (typeof window === 'undefined' ? 0 : window.innerHeight) - h - 4)));
</script>

{#if gripMenu.open}
  <div class="grip-menu menu-rows" role="menu" tabindex="-1" aria-label="This grip" style:left="{x}px" style:top="{y}px" bind:clientWidth={w} bind:clientHeight={h} onpointerenter={() => overGripMenu(true)} onpointerleave={() => overGripMenu(false)}>
    {#each gripMenu.items as item (item.id)}
      <!-- (the press is kept from taking the keyboard off the view: Undo, Delete and Escape go on working there after a pick) -->
      <button role="menuitem" title={item.hint} data-grip-action={item.id} onpointerdown={(e) => e.preventDefault()} onmousedown={(e) => e.preventDefault()} onclick={() => pickGripItem(item.id)}>{item.label}</button>
    {/each}
  </div>
{/if}

<style>
  .grip-menu { position: fixed; z-index: 44; display: flex; flex-direction: column; min-width: 130px; padding: 3px; background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: var(--sq, 6px); box-shadow: 0 6px 20px rgba(0, 0, 0, 0.35); }
  button { font: inherit; font-size: var(--fs, 13px); text-align: left; padding: 4px 10px; border: 0; border-radius: var(--sq, 4px); background: none; color: var(--text); cursor: pointer; white-space: nowrap; }
  button:hover { background: var(--accent); color: #fff; }
</style>
