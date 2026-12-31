<script lang="ts">
  // One device's part in the trip, in the Phone sync window: who holds it and what they draw. The X1 device sets it for
  // every linked phone at any time in the trip (Nathan, 2026-12-31); a phone may set its own.
  import { cave, changed } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { crew } from '../lib/cave-mode.svelte';
  import { DRAWS, DRAW_NAME, joinDraws, toggleDraw, type Draw } from '../lib/cave-mode';
  import { peer, rolesChanged } from '../lib/peer-link.svelte';

  let { name, holder, trip, onhold, disabled = false }: { name: string; holder: string; trip: string; onhold: (caver: string) => void; disabled?: boolean } = $props();

  const team = $derived.by(() => {
    void cave.version;
    return crew(trip);
  });
  const who = $derived(team.find((m) => m.caver === holder));

  function flip(d: Draw) {
    if (!who) return;
    const r = engine.tripSetDraws(trip, who.caver, joinDraws(toggleDraw(who.draws, d)));
    if (r.startsWith('error')) return void (peer.error = r.replace(/^error: /, ''));
    changed();
    rolesChanged();
  }
</script>

<div class="role">
  <select value={who?.caver ?? ''} aria-label="{name}: held by" {disabled} onchange={(e) => e.currentTarget.value && onhold(e.currentTarget.value)}>
    {#if !who}<option value="">Held by…</option>{/if}
    {#each team as m (m.caver)}<option value={m.caver}>{m.name}</option>{/each}
  </select>
  {#each DRAWS as d (d)}
    <button class:lit={who?.draws.includes(d)} aria-pressed={!!who?.draws.includes(d)} disabled={disabled || !who} onclick={() => flip(d)}>{DRAW_NAME[d]}</button>
  {/each}
</div>

<style>
  .role { display: flex; }
  .role > * { min-height: 44px; border: 1px solid var(--line); border-radius: 0; background: var(--panel-2); color: var(--text); font: inherit; font-size: 16px; box-sizing: border-box; touch-action: manipulation; }
  .role > * + * { border-left: 0; }
  select { flex: 1 1 0; min-width: 0; padding: 0 6px; }
  button { flex: none; padding: 0 9px; }
  button.lit { background: var(--accent); color: var(--on-accent, #fff); font-weight: 600; }
  .role > :disabled { opacity: 0.45; }
</style>
