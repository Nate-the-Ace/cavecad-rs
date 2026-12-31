<script lang="ts" module>
  /** What a picker on a Layers table cell chooses. */
  export type PickerKind = 'color' | 'linetype' | 'weight' | 'opacity';
  /** An open picker: where, what for, the value now, and whether it offers By layer (a viewframe override). */
  export interface PickerAt { kind: PickerKind; x: number; y: number; title: string; value: string; byLayer: boolean }
</script>

<script lang="ts">
  // The colour, linetype, weight and transparency pickers of the Layers panel's cells (spec 2026-12-23-layers-design):
  // a small popover at the cell. `onpick` gets the value as the engine takes it (`#rrggbb`, a linetype key, paper mm,
  // opacity 0 to 1), or null for By layer (clears a viewframe's override).
  import { engine } from '../lib/engine';

  let { at, onpick, onclose }: { at: PickerAt; onpick: (v: string | null) => void; onclose: () => void } = $props();

  const HUES = [0, 30, 50, 90, 150, 190, 210, 260, 300];
  const hsl = (h: number, s: number, l: number): string => {
    const a = (s * Math.min(l, 1 - l)) / 1;
    const f = (n: number) => {
      const k = (n + h / 30) % 12;
      const c = l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1));
      return Math.round(c * 255).toString(16).padStart(2, '0');
    };
    return `#${f(0)}${f(8)}${f(4)}`;
  };
  const COLOURS = [...[0.35, 0.5, 0.7].flatMap((l) => HUES.map((h) => hsl(h, 0.7, l))), '#000000', '#333333', '#555555', '#777777', '#999999', '#bbbbbb', '#dddddd', '#eeeeee', '#ffffff'];
  /** The usual pen weights, paper mm (AutoCAD's list). */
  const WEIGHTS = [0.05, 0.09, 0.13, 0.18, 0.25, 0.35, 0.5, 0.7, 1, 1.4, 2];
  const OPACITIES = [1, 0.9, 0.8, 0.7, 0.6, 0.5, 0.4, 0.3, 0.2, 0.1];
  const linetypes = $derived.by(() => {
    try {
      return engine.linetypes().types.map((t) => t.key);
    } catch {
      return ['solid'];
    }
  });

  let box = $state<HTMLDivElement>();
  const left = $derived(Math.max(4, Math.min(at.x, (typeof window === 'undefined' ? 1000 : window.innerWidth) - 232)));

  function outside(e: PointerEvent) {
    if (box && !box.contains(e.target as Node)) onclose();
  }
</script>

<svelte:window onpointerdown={outside} onkeydown={(e) => e.key === 'Escape' && onclose()} onresize={onclose} />

<div class="pop" bind:this={box} style:left="{left}px" style:top="{at.y}px" role="dialog" aria-label={at.title}>
  <div class="t">{at.title}</div>
  {#if at.kind === 'color'}
    <div class="grid">
      {#each COLOURS as c (c)}
        <button class="sw" class:on={at.value.toLowerCase() === c} style:background={c} title={c} aria-label={c} onclick={() => onpick(c)}></button>
      {/each}
    </div>
    <label class="own">Other <input type="color" value={/^#[0-9a-f]{6}$/i.test(at.value) ? at.value : '#000000'} onchange={(e) => onpick(e.currentTarget.value)} /></label>
  {:else}
    <div class="list">
      {#if at.kind === 'linetype'}
        {#each linetypes as l (l)}<button class:on={at.value === l} onclick={() => onpick(l)}>{l}</button>{/each}
      {:else if at.kind === 'weight'}
        {#each WEIGHTS as w (w)}<button class:on={Number(at.value) === w} onclick={() => onpick(String(w))}><span class="bar" style:height="{Math.max(1, w * 3)}px"></span>{w.toFixed(2)} mm</button>{/each}
      {:else}
        {#each OPACITIES as o (o)}<button class:on={Math.abs(Number(at.value) - o) < 0.01} onclick={() => onpick(String(o))}>{Math.round((1 - o) * 100)}%</button>{/each}
      {/if}
    </div>
  {/if}
  {#if at.byLayer}<button class="by" onclick={() => onpick(null)}>By layer</button>{/if}
</div>

<style>
  .pop { position: fixed; z-index: 60; width: 224px; padding: 8px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35); font-size: var(--small, 12px); color: var(--text); }
  .t { font-size: var(--small, 11px); color: var(--muted); margin-bottom: 6px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .grid { display: grid; grid-template-columns: repeat(9, 1fr); gap: 4px; }
  .sw { width: 18px; height: 18px; padding: 0; border-radius: var(--sq, 3px); border: 1px solid rgba(0, 0, 0, 0.4); cursor: pointer; }
  .sw.on { outline: 2px solid var(--accent); outline-offset: 1px; }
  .own { display: flex; align-items: center; gap: 6px; margin-top: 6px; color: var(--muted); }
  .own input { width: 40px; height: 20px; padding: 0; border: 0; background: none; }
  .list { display: flex; flex-direction: column; max-height: 240px; overflow: auto; }
  .list button, .by { display: flex; align-items: center; gap: 8px; height: 22px; padding: 0 6px; background: none; border: 0; border-radius: var(--radius); color: var(--text); font: inherit; text-align: left; cursor: pointer; }
  .list button:hover, .by:hover { background: var(--panel-2); }
  .list button.on { background: var(--accent-bg); }
  .bar { display: inline-block; width: 28px; background: currentColor; }
  .by { width: 100%; margin-top: 6px; border-top: 1px solid var(--line); border-radius: 0; padding-top: 4px; color: var(--muted); }
</style>
