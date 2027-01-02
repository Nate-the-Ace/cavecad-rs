<script lang="ts">
  // On the phone's Caves screen with no cave open: the phone listens for trips near it by itself, and each one it hears
  // is a row with Join (Nathan, 2026-12-31; lib/peer-link.svelte.ts). It stops when a cave is opened or the app is put away.
  import { untrack } from 'svelte';
  import { LoaderCircle, TriangleAlert } from '@lucide/svelte';
  import { joinHeard, lookForTrips, peer, stopLooking } from '../lib/peer-link.svelte';

  let shown = $state(document.visibilityState === 'visible');
  $effect(() => {
    const on = () => (shown = document.visibilityState === 'visible');
    document.addEventListener('visibilitychange', on);
    return () => (document.removeEventListener('visibilitychange', on), void stopLooking());
  });
  $effect(() => {
    if (shown && peer.mode === 'off') untrack(() => void lookForTrips());
    else if (!shown) untrack(() => void stopLooking());
  });
</script>

{#if peer.mode === 'look' || peer.error}
  <div class="near" role="status">
    {#each peer.invites as i (i.link)}
      <div class="trip">
        <span class="what"><b>{i.about?.name || 'A cave'}</b><span>{[i.about?.tripName, i.tag].filter(Boolean).join(' · ')}</span></span>
        <button onclick={() => void joinHeard(i)} disabled={!!peer.joining}>{peer.joining !== i.link ? 'Join' : peer.asking ? `Asking ${i.tag || 'them'}` : 'Joining'}</button>
      </div>
    {:else}
      {#if !peer.error}<span class="wait"><LoaderCircle size={16} class="spin" /> Looking for a trip to join</span>{/if}
    {/each}
    {#if peer.error}<span class="wait warn"><TriangleAlert size={16} /> {peer.error}</span>{/if}
  </div>
{/if}

<style>
  .near { flex: none; border-bottom: 1px solid var(--line); background: var(--panel); }
  .trip { display: flex; align-items: stretch; min-height: 56px; }
  .trip + .trip, .trip + .wait { border-top: 1px solid var(--line); }
  .what { flex: 1; min-width: 0; padding: 6px 8px; display: flex; flex-direction: column; justify-content: center; }
  .what b { font-size: 18px; }
  .what b, .what span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .what span { font-size: var(--p-font-small); color: var(--muted); }
  button { min-width: 96px; padding: 0 12px; border: 0; border-radius: 0; background: var(--accent); color: var(--on-accent, #fff); font: inherit; font-size: 17px; font-weight: 600; touch-action: manipulation; }
  button:disabled { opacity: 0.6; }
  .wait { display: flex; align-items: center; gap: 6px; min-height: 36px; padding: 0 8px; font-size: var(--p-font-small); color: var(--muted); }
  .warn { color: var(--warn); }
  .wait :global(.spin) { animation: turn 1.6s linear infinite; }
  @keyframes turn { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .wait :global(.spin) { animation: none; } }
</style>
