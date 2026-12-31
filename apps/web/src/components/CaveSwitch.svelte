<script lang="ts">
  // Out of cave | In cave, at the top right of both screens (spec 2026-12-31-ipad-cave-switch-design).
  import { Flashlight, Mountain } from '@lucide/svelte';
  import { padCave, switchCave } from '../lib/pad-cave.svelte';
</script>

<div class="switch" role="radiogroup" aria-label="Where you are">
  <button role="radio" aria-checked={!padCave.open} class:on={!padCave.open} onclick={() => void switchCave(false)}><Mountain size={16} /> Out of cave</button>
  <button role="radio" aria-checked={padCave.open} class:on={padCave.open} onclick={() => void switchCave(true)}><Flashlight size={16} /> In cave</button>
</div>

<style>
  .switch { flex: none; display: flex; border: 1px solid var(--line); border-radius: 99px; background: var(--panel-2); overflow: hidden; }
  button { min-height: 34px; padding: 0 12px; border: 0; border-radius: 99px; background: none; color: var(--muted); font: inherit; font-size: 15px; display: inline-flex; align-items: center; gap: 6px; white-space: nowrap; cursor: pointer; touch-action: manipulation; }
  .on { background: var(--accent); color: var(--on-accent, #fff); font-weight: 600; }
</style>
