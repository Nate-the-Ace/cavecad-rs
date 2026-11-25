<script lang="ts">
  // Top tab row for the phone shell, drawn by the page itself when it is not inside the native app.
  import type { ScreenPlugin } from '../lib/screens';

  let { screens, current, onPick }: { screens: ScreenPlugin[]; current: string; onPick: (id: string) => void } = $props();
</script>

<div class="tabs" role="tablist">
  {#each screens as s (s.id)}
    <button type="button" role="tab" class:active={s.id === current} aria-selected={s.id === current} onclick={() => onPick(s.id)}>{s.title}</button>
  {/each}
</div>

<style>
  .tabs { display: flex; gap: 8px; padding: 6px 8px; flex: none; overflow-x: auto; overflow-y: hidden; scrollbar-width: none; touch-action: pan-x; border-bottom: 1px solid var(--line); background: var(--bg); }
  .tabs::-webkit-scrollbar { display: none; }
  button { flex: none; min-height: 44px; padding: 0 18px; border: 0; border-radius: 999px; font: inherit; white-space: nowrap; background: var(--panel-2); color: var(--text); cursor: pointer; }
  button.active { background: var(--accent); color: #fff; }
</style>
