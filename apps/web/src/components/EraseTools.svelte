<script lang="ts">
  // The Eraser. Pick it, then drag over linework in the Map (Top view), Profile or Cross Section: the part of a line
  // under the circle is cut away, and a fill, symbol, text or leader it touches goes whole. Pick it again, or press
  // Escape, to put it down. A pen's eraser end does the same without picking anything.
  import { Eraser, Scissors } from '@lucide/svelte';
  import { cave, setTool } from '../lib/cave.svelte';

  const on = $derived(cave.tool === 'eraser');
  // Trim: tap a line and the piece of it under the tap goes, out to where it crosses another line (or itself) on each side
  const trimOn = $derived(cave.tool === 'trim');
</script>

<div class="tools" role="group" aria-label="Erase">
  <button class="tool" class:pressed={on} aria-pressed={on} title={on ? 'Put the Eraser down (Esc)' : 'Eraser: drag over lines in the Map, Profile or Cross Section to cut them away'} onclick={() => setTool('eraser')}>
    <Eraser size={22} strokeWidth={1.6} />
    <span>Eraser</span>
  </button>
  <button class="tool" class:pressed={trimOn} aria-pressed={trimOn} title={trimOn ? 'Put Trim down (Esc)' : 'Trim: tap a line to remove the piece of it between the lines that cross it on each side (or out to its end)'} onclick={() => setTool('trim')}>
    <Scissors size={22} strokeWidth={1.6} />
    <span>Trim</span>
  </button>
</div>

<style>
  .tools { display: flex; align-items: center; gap: 4px; height: 100%; }
  .tool { display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 58px; box-sizing: border-box; height: calc(var(--ribbon-body) - 1px); justify-content: center; overflow: hidden; padding: 4px 8px; background: none; border: 0; border-radius: var(--radius); cursor: pointer; font-size: 12px; color: var(--text); }
  .tool:hover { background: var(--panel-2); }
  .tool.pressed { background: var(--accent-bg); outline: 1px solid var(--accent); }
</style>
