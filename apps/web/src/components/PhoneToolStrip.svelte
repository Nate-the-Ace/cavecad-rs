<!-- apps/web/src/components/PhoneToolStrip.svelte -->
<script lang="ts">
  // The drawing tools as a horizontally scrolling strip of 44pt buttons. Same tools and same state as the
  // desktop Draw tab (`cave.tool`, `setTool`): picking one again puts it down.
  import { cave, setTool } from '../lib/cave.svelte';
  import { engine, loadEngine, type TypeStyle } from '../lib/engine';

  let tools = $state<TypeStyle[]>([]);
  loadEngine().then(() => (tools = engine.drawToolGroups().flatMap((g) => g.tools)));
</script>

<div class="strip" role="group" aria-label="Drawing tools">
  {#each tools as t (t.key)}
    <button class="tool" class:pressed={cave.tool === t.key} aria-pressed={cave.tool === t.key} onclick={() => setTool(t.key)}>{t.label}</button>
  {/each}
</div>

<style>
  .strip { display: flex; gap: 6px; overflow-x: auto; padding: 8px 10px; background: var(--panel); border-bottom: 1px solid var(--line); scrollbar-width: none; touch-action: pan-x; }
  .strip::-webkit-scrollbar { display: none; }
  .tool { flex: none; min-height: 44px; min-width: 56px; padding: 0 12px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); font-size: 14px; }
  .tool.pressed { background: var(--accent-bg); border-color: var(--accent); color: var(--accent); }
</style>
