<script lang="ts">
  // What the Cave Shelf says about the open cave (its length, stations, depth, loops, volume, where it is kept, open ends
  // and trips), to read only: Get ready's first step. Live from the engine, so edits since the last save count.
  import { cave } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { shelf } from '../lib/shelf.svelte';
  import { voidState } from '../lib/void.svelte';
  import { formatLength, formatVolume } from '../lib/units';

  const s = $derived.by(() => {
    void cave.version;
    void cave.opened;
    return cave.hasCave ? engine.shelfSummary() : null;
  });
  const record = $derived(shelf.records.find((r) => r.id === shelf.currentId) ?? null);
  const length = (m: number) => formatLength(m, cave.units, 0);
  const when = (ms: number) => new Date(ms).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
  const facts = $derived(
    !s || s.empty
      ? []
      : [
          ['Surveyed', length(s.length_m)],
          ['Stations', String(s.stations)],
          ['Trips', String(s.trips.length)],
          ...(s.depth_m !== null && s.depth_m > 0 ? [['Depth', length(s.depth_m)]] : []),
          ['Worst loop', s.worst_percent === null ? 'No loops' : `${s.worst_percent.toFixed(1)}% off`],
          ...(voidState.whole?.finished ? [['Void', formatVolume(voidState.whole.void_m3, cave.units)]] : []),
        ],
  );
  const team = $derived(!!s?.trips.some((t) => t.team));
</script>

<h2>{cave.name || 'Untitled cave'}</h2>
{#if s}
  {#if s.empty}<p>Nothing surveyed yet</p>{:else}
    <dl>{#each facts as [k, v] (k)}<div><dt>{k}</dt><dd>{v}</dd></div>{/each}</dl>
  {/if}
  {#if record}<p>{record.home ? `In its folder, ${record.home.label}` : 'Kept on this device'} · last saved {when(record.updated)}</p>{/if}
  {#if s.ends.length}<p>Open ends <b>{s.ends.map((e) => e.station).join(', ')}</b></p>{/if}
  {#if s.trips.length}
    <div class="table">
      <table>
        <thead><tr><th>Trip</th><th>Date</th>{#if team}<th>Team</th>{/if}<th class="num">Shots</th><th>From</th><th>To</th></tr></thead>
        <tbody>
          {#each [...s.trips].reverse() as t (t.id)}
            <tr><td>{t.name || 'Untitled trip'}</td><td>{t.date || '—'}</td>{#if team}<td>{t.team}</td>{/if}<td class="num">{t.shots}</td><td>{t.start || '—'}</td><td>{t.end || '—'}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
{/if}

<style>
  h2 { margin: 0; font-size: 24px; line-height: 1.2; }
  p { margin: 0; font-size: var(--p-font-small); color: var(--muted); }
  p b { color: var(--text); }
  dl { flex: none; margin: 0; display: flex; flex-wrap: wrap; gap: 1px; background: var(--line); border: 1px solid var(--line); }
  dl > div { flex: 1 1 30%; box-sizing: border-box; padding: 4px 8px; background: var(--panel); }
  dt { font-size: var(--p-font-small); color: var(--muted); }
  dd { margin: 0; font-size: 20px; font-weight: 700; font-variant-numeric: tabular-nums; }
  .table { flex: none; overflow-x: auto; }
  table { width: 100%; border-collapse: collapse; font-size: var(--p-font); }
  th { font-size: var(--p-font-small); font-weight: 400; color: var(--muted); }
  th, td { padding: 6px 8px 6px 0; border-bottom: 1px solid var(--line); text-align: left; }
  .num { text-align: right; padding-right: 14px; font-variant-numeric: tabular-nums; }
</style>
