<script lang="ts">
  // Registry properties (lib/property-defs.ts) drawn for a ribbon group: the settings the picked objects share, each
  // showing the value they hold alike or VARIOUS where they differ, and a change written to all of them as one undo
  // step. Sized for the ribbon's fixed height (two short rows at most). Nothing here is specific to a kind of object:
  // a contextual tab lists the property ids it shows, and the registry supplies the rest.
  import { changed } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { sharedValue, writeAll, type Prop, type Value } from '../lib/properties';
  import { sharedProps, type AnySubject } from '../lib/property-defs';

  let { subjects, ids }: { subjects: AnySubject[]; ids: string[] } = $props();

  const shown = $derived(sharedProps(subjects).filter((p) => ids.includes(p.id)).sort((a, b) => ids.indexOf(a.id) - ids.indexOf(b.id)));
  let message = $state('');
  /** A slider being dragged: shown at once, written when let go (one undo step, not one per pixel). */
  let drag = $state<Record<string, number>>({});

  function write(p: Prop, v: Value) {
    const r = engine.editGroup(() => writeAll(subjects, p, v));
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    changed();
  }
  const value = (p: Prop) => sharedValue(subjects, p);
  const num = (p: Prop): number => drag[p.id] ?? (value(p).value as number | null) ?? p.min ?? 0;
</script>

<div class="props">
  {#each shown as p (p.id)}
    {@const sv = value(p)}
    {#if p.control === 'toggle'}
      <label class="check" title={sv.various ? `${p.label}: various` : p.label}>
        <input type="checkbox" checked={sv.value === true} indeterminate={sv.various} onchange={(e) => write(p, e.currentTarget.checked)} />
        {p.label}
      </label>
    {:else if p.control === 'range'}
      <label class="range">
        <span class="lab">{p.label}</span>
        <input
          type="range"
          min={p.min ?? 0}
          max={p.max ?? 1}
          step={p.step ?? 0.05}
          value={num(p)}
          oninput={(e) => (drag = { ...drag, [p.id]: +e.currentTarget.value })}
          onchange={(e) => {
            const v = +e.currentTarget.value;
            const { [p.id]: _, ...rest } = drag;
            drag = rest;
            write(p, v);
          }}
        />
        <span class="val">{sv.various && drag[p.id] === undefined ? 'various' : p.format ? p.format(num(p)) : num(p)}</span>
      </label>
    {:else if p.control === 'select'}
      <label class="range">
        <span class="lab">{p.label}</span>
        <select value={sv.various ? '' : String(sv.value ?? '')} onchange={(e) => write(p, e.currentTarget.value)}>
          {#if sv.various}<option value="" disabled>various</option>{/if}
          {#each p.options?.(subjects) ?? [] as [v, label] (v)}<option value={v}>{label}</option>{/each}
        </select>
      </label>
    {/if}
  {/each}
  {#if message}<span class="msg" role="alert">{message}</span>{/if}
</div>

<style>
  .props { display: flex; flex-direction: column; justify-content: center; gap: 4px; height: 100%; font-size: 12px; }
  label { display: flex; align-items: center; gap: 8px; white-space: nowrap; }
  .lab { min-width: 88px; }
  input[type='range'] { width: 130px; margin: 0; }
  .val { color: var(--muted); min-width: 52px; }
  .msg { color: var(--danger); font-size: 11px; }
</style>
