<script lang="ts">
  // The first group of a picked selection's tab (spec 2026-12-13-ribbon-registry): what is picked. One station: its
  // label, elevation, legs and kind of place; one leg or splay: where it runs and its trip; one drawn object: its kind;
  // several: how many of each. A plan position is never shown (elevation only).
  import { cave } from '../lib/cave.svelte';
  import { formatLength } from '../lib/units';
  import { copyOp } from '../lib/view-clip.svelte';
  import type { AnySubject, DrawnInfo } from '../lib/property-defs';
  import type { ShotDetail, StationDetail } from '../lib/engine';

  let { subjects, kindName }: { subjects: AnySubject[]; kindName: (kind: string) => string; part?: string } = $props();

  const KIND: Record<string, string> = { lead: 'Lead', openEnd: 'Open end', junction: 'Junction', control: 'Control', loop: 'Loop', noted: 'Noted', flagged: 'Flagged' };
  const one = $derived(subjects.length === 1 ? subjects[0] : null);
  const counts = $derived.by(() => {
    const n = { station: 0, shot: 0, drawn: 0, other: 0 };
    for (const s of subjects) n[s.type === 'station' || s.type === 'shot' || s.type === 'drawn' ? s.type : 'other'] += 1;
    return n;
  });
  const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? '' : 's'}`;
  const what = $derived([counts.station && plural(counts.station, 'station'), counts.shot && plural(counts.shot, 'shot'), counts.drawn && `${counts.drawn} drawn`, counts.other && `${counts.other} other`].filter(Boolean).join(' · '));
</script>

<div class="col info">
  {#if one?.type === 'station'}
    {@const d = one.data as StationDetail}
    <div class="row"><strong class="label">{d.label}</strong>{#if d.benchmark}<span class="tag">Benchmark</span>{/if}<span class="muted">{d.z === null ? '' : formatLength(d.z, cave.units) + ' elevation'}</span></div>
    <div class="row muted" title={d.flags.join('; ')}>{d.degree} {d.degree === 1 ? 'leg' : 'legs'} · {d.kinds.map((k) => KIND[k] ?? k).join(', ') || 'Plain station'}</div>
  {:else if one?.type === 'shot'}
    {@const d = one.data as ShotDetail}
    <div class="row"><strong class="label">{d.splay ? `${d.from} splay` : `${d.from} → ${d.to}`}</strong></div>
    <div class="row muted" title={d.problem}>{d.trip_name || `Trip ${d.trip + 1}`}{d.problem ? ` · ${d.problem}` : ''}</div>
  {:else if one?.type === 'drawn'}
    <div class="row"><strong class="label">{kindName((one.data as DrawnInfo).kind)}</strong></div>
    <div class="row muted">Drag a point to reshape it</div>
  {:else}
    <div class="row">{what}</div>
    <div class="row muted">Click adds · Shift-click removes · Esc clears</div>
  {/if}
  {#if copyOp.on}<div class="row tip" role="status">{copyOp.base ? 'Click to drop copies' : 'Pick a base point'}</div>{/if}
</div>

<style>
  .col { display: flex; flex-direction: column; gap: 4px; justify-content: center; height: 100%; font-size: 12px; min-width: 160px; overflow: hidden; }
  .row { display: flex; align-items: center; gap: 8px; height: 20px; white-space: nowrap; }
  .label { font-size: 15px; color: var(--text-strong); }
  .muted { color: var(--muted); }
  .tag { padding: 0 6px; border-radius: 9px; background: var(--accent-bg); color: var(--accent); }
  .tip { color: var(--accent); }
</style>
