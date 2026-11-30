<script lang="ts">
  // The ribbon's tab for several things selected on the Map (stations, legs, splays, scans, drawn lines: a click adds):
  // one group per registry group they share (lib/property-defs.ts), each setting showing the value they hold alike or
  // VARIOUS, and a change written to all of them as one undo step. Laid out in two short rows to fit the fixed ribbon.
  import { untrack } from 'svelte';
  import LengthField from './LengthField.svelte';
  import { changed } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { sharedValue, writeAll, type Prop, type Value } from '../lib/properties';
  import { sharedProps, type AnySubject } from '../lib/property-defs';

  let { part, subjects }: { part: string; subjects: AnySubject[]; kind?: string } = $props();

  const list = $derived(part === 'what' ? [] : sharedProps(subjects).filter((p) => p.group === part));
  /** A length with its "open" box beside it is one cell; every other setting is a cell of its own. */
  const cells = $derived(list.filter((p) => !(p.id.endsWith('_open') && list.some((q) => q.id === p.id.slice(0, -5)))).map((p) => ({ p, open: list.find((q) => q.id === `${p.id}_open`) })));
  let message = $state('');

  function write(p: Prop, v: Value) {
    const r = engine.editGroup(() => writeAll(subjects, p, v));
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    changed();
  }
  // length fields hold what is typed and are written when it differs from what the picked things hold
  // (filled before the first render: a length field handed `undefined` has nothing to show)
  const lensNow = (): Record<string, number | null> => Object.fromEntries(list.filter((p) => p.control === 'length').map((p) => [p.id, sharedValue(subjects, p).value as number | null]));
  let lens = $state<Record<string, number | null>>(untrack(lensNow));
  $effect(() => {
    const lengths = list.filter((p) => p.control === 'length');
    const subs = subjects;
    untrack(() => (lens = Object.fromEntries(lengths.map((p) => [p.id, sharedValue(subs, p).value as number | null]))));
  });
  /** A length typed in: written to every picked thing that does not already hold it. */
  function setLength(p: Prop, v: number | null) {
    lens[p.id] = v;
    if (v === null) return;
    const sv = sharedValue(subjects, p);
    if (sv.various || sv.value !== v) write(p, v);
  }
  const angleText = (p: Prop): string => {
    const sv = sharedValue(subjects, p);
    return sv.various || sv.value === null ? '' : String(Math.round((sv.value as number) * 100) / 100);
  };
  function angle(p: Prop, text: string) {
    const t = text.trim().replace('°', '');
    if (t === '') return write(p, null);
    const n = Number(t);
    if (Number.isFinite(n)) write(p, n);
  }
  const counts = $derived.by(() => {
    const n = { station: 0, shot: 0, scan: 0, drawn: 0 };
    for (const s of subjects) n[s.type as keyof typeof n] += 1;
    return n;
  });
  const what = $derived(
    [counts.station && `${counts.station} station${counts.station === 1 ? '' : 's'}`, counts.shot && `${counts.shot} shot${counts.shot === 1 ? '' : 's'}`, counts.scan && `${counts.scan} scan${counts.scan === 1 ? '' : 's'}`, counts.drawn && `${counts.drawn} drawn`].filter(Boolean).join(' · '),
  );
</script>

{#if part === 'what'}
  <div class="what">
    <span>{what}</span>
    {#if !sharedProps(subjects).length}<span class="muted">No settings in common</span>{:else}<span class="muted">Click adds · Shift-click removes · Esc clears</span>{/if}
  </div>
{:else}
  <div class="grid" style="--cols:{Math.max(1, Math.ceil(cells.length / 2))}">
    {#each cells as { p, open } (p.id)}
      {@const sv = sharedValue(subjects, p)}
      <span class="cell">
        {#if p.control === 'toggle'}
          <label class="chk"><input type="checkbox" checked={sv.value === true} indeterminate={sv.various} onchange={(e) => write(p, e.currentTarget.checked)} />{p.label}</label>
        {:else if p.control === 'length'}
          <LengthField id={`picks-${p.id}`} label={p.label} min={p.min} placeholder={sv.various ? 'VARIOUS' : ''} bind:value={() => lens[p.id] ?? null, (v) => setLength(p, v)} />
          {#if open}
            {@const ov = sharedValue(subjects, open)}
            <label class="chk" title="Open: looked, no wall"><input type="checkbox" checked={ov.value === true} indeterminate={ov.various} onchange={(e) => write(open, e.currentTarget.checked)} />open</label>
          {/if}
        {:else if p.control === 'angle'}
          <label class="num"><span>{p.label}</span><input type="text" inputmode="decimal" value={angleText(p)} placeholder={sv.various ? 'VARIOUS' : ''} aria-label={p.label} onchange={(e) => angle(p, e.currentTarget.value)} />°</label>
        {:else if p.control === 'text'}
          <label class="num"><span>{p.label}</span><input class="txt" type="text" maxlength="200" value={sv.various ? '' : String(sv.value ?? '')} placeholder={sv.various ? 'VARIOUS' : ''} aria-label={p.label} onchange={(e) => write(p, e.currentTarget.value)} /></label>
        {:else if p.control === 'select'}
          <label class="num"><span>{p.label}</span>
            <select aria-label={p.label} value={sv.various ? '' : String(sv.value ?? '')} onchange={(e) => write(p, e.currentTarget.value)}>
              {#if sv.various}<option value="" disabled>VARIOUS</option>{/if}
              {#each p.options?.() ?? [] as [v, label] (v)}<option value={v}>{label}</option>{/each}
            </select>
          </label>
        {:else if p.control === 'range'}
          <label class="num"><span>{p.label}</span>
            <input type="range" min={p.min ?? 0} max={p.max ?? 1} step={p.step ?? 0.05} value={sv.various ? (p.min ?? 0) : (sv.value as number)} onchange={(e) => write(p, +e.currentTarget.value)} />
            <span class="muted">{sv.various ? 'various' : p.format ? p.format(sv.value as number) : sv.value}</span>
          </label>
        {/if}
      </span>
    {/each}
  </div>
  {#if message}<span class="msg" role="alert">{message}</span>{/if}
{/if}

<style>
  .what { display: flex; flex-direction: column; justify-content: center; gap: 4px; height: 100%; font-size: 12px; white-space: nowrap; }
  .muted { color: var(--muted); }
  .grid { display: grid; grid-template-rows: repeat(2, auto); grid-template-columns: repeat(var(--cols), auto); grid-auto-flow: column; align-content: center; gap: 4px 12px; height: 100%; font-size: 12px; }
  .cell { display: inline-flex; align-items: center; gap: 6px; white-space: nowrap; }
  .chk { display: inline-flex; align-items: center; gap: 4px; }
  .num { display: inline-flex; align-items: center; gap: 6px; }
  .num input { width: 4.6em; padding: 3px 6px; text-align: right; border: 1px solid var(--line); border-radius: 6px; background: var(--panel); color: var(--text); font: inherit; }
  .num input.txt { width: 14em; text-align: left; }
  .num input[type='range'] { width: 110px; padding: 0; }
  select { font: inherit; padding: 2px 4px; border: 1px solid var(--line); border-radius: 6px; background: var(--panel); color: var(--text); }
  .msg { color: var(--danger); font-size: 11px; }
</style>
