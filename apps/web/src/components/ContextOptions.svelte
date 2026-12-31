<script lang="ts">
  // The settings of the running command, as a contextual group in the ribbon. Fits the ribbon's
  // fixed body height: a row for each range setting, and the on/off settings side by side on one row.
  import { cave, option, setOption } from '../lib/cave.svelte';
  import { optionsWithout } from '../lib/commands';

  // `omit`: option ids to leave out (the phone strip leaves out the drawing preferences it keeps in Settings > Sketch)
  let { omit = [] }: { omit?: readonly string[] } = $props();
  const defs = $derived(optionsWithout(cave.tool, omit));
  const ranges = $derived(defs.filter((d) => d.kind === 'range'));
  const toggles = $derived(defs.filter((d) => d.kind === 'toggle'));
  const texts = $derived(defs.filter((d) => d.kind === 'text'));
</script>

<div class="opts">
  {#each texts as d}
    {#if d.kind === 'text'}
      <label class="opt" title={d.hint}>
        <span class="name">{d.label}</span>
        <input class="words" type="text" value={option(d.id, d.default)} placeholder={d.placeholder} maxlength="200" oninput={(e) => setOption(d.id, e.currentTarget.value)} aria-label={d.label} />
      </label>
    {/if}
  {/each}
  {#each ranges as d}
    {#if d.kind === 'range'}
      {@const v = option(d.id, d.default)}
      <label class="opt" title={d.hint}>
        <span class="name">{d.label}</span>
        <input type="range" min={d.min} max={d.max} step={d.step} value={v} oninput={(e) => setOption(d.id, Number(e.currentTarget.value))} aria-label={d.label} aria-valuetext={d.show(v, cave.units)} />
        <span class="val">{d.show(v, cave.units)}</span>
      </label>
    {/if}
  {/each}
  <div class="row">
    {#each toggles as d}
      {#if d.kind === 'toggle'}
        <label class="opt toggle" title={d.hint}>
          <input type="checkbox" checked={option(d.id, d.default)} onchange={(e) => setOption(d.id, e.currentTarget.checked)} />
          <span class="name">{d.label}</span>
        </label>
      {/if}
    {/each}
  </div>
</div>

<style>
  .opts { min-width: 260px; }
  .words { flex: 1; min-width: 140px; }
  .opt { display: flex; align-items: center; height: var(--row); color: var(--text); white-space: nowrap; }
  .name { min-width: 92px; padding: 0 8px; }
  .toggle .name { min-width: 0; padding: 0; }
  .val { color: var(--muted); min-width: 70px; }
</style>
