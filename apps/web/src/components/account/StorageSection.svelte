<script lang="ts">
  // Admin: what each person's work takes up on the server (a donut by person and a bar per person split into scans
  // and cave data; files of the retired CaveCAD Capture app still kept for old caves count as cave data), so a filling disk can be traced to who and which cave. The server works it out
  // (apps/server/src/storage.ts); this only draws it.
  import { onMount } from 'svelte';
  import { api } from '../../lib/account.svelte';
  import type { StorageReport } from '../../lib/account-api';

  let report = $state<StorageReport | null>(null);
  let error = $state('');
  let loading = $state(false);
  let open = $state<string | null>(null);

  const SYSTEM = '#b4b2a9';
  const KINDS = [
    { key: 'scans', label: 'Scans', colour: '#185fa5' },
    { key: 'caveData', label: 'Cave data and history', colour: '#85b7eb' },
  ] as const;

  /** A person's bytes of one kind (old Capture files, still kept, count as cave data). */
  const bytesOf = (p: { scans: number; captures: number; caveData: number }, key: 'scans' | 'caveData'): number => (key === 'caveData' ? p.caveData + p.captures : p.scans);

  /** A size people read: KB under a megabyte, MB under a gigabyte, then GB. */
  function size(n: number): string {
    if (n < 1024 * 1024) return `${Math.max(0, Math.round(n / 1024))} KB`;
    if (n < 1024 ** 3) return `${(n / 1024 ** 2).toFixed(1)} MB`;
    return `${(n / 1024 ** 3).toFixed(2)} GB`;
  }
  const pct = (n: number, of: number) => (of > 0 ? (100 * n) / of : 0);
  const pctText = (n: number, of: number) => { const p = pct(n, of); return p > 0 && p < 0.1 ? '<0.1%' : `${p.toFixed(1)}%`; };

  async function load() {
    loading = true;
    error = '';
    try {
      report = await api.storage();
    } catch {
      error = "Couldn't read the storage. Try again.";
    } finally {
      loading = false;
    }
  }
  onMount(load);

  /** Distinct slice colours: a person's own colour unless someone bigger already has it, then the next free one here. */
  const SPARE = ['#2a78d6', '#eb6834', '#1baf7a', '#eda100', '#e87ba4', '#008300', '#6250d6', '#e34948'];
  const colours = $derived.by(() => {
    const out = new Map<string, string>();
    const taken = new Set<string>([SYSTEM]);
    for (const p of report?.people ?? []) {
      const own = p.colour.toLowerCase();
      const c = !taken.has(own) ? own : SPARE.find((s) => !taken.has(s)) ?? own;
      taken.add(c);
      out.set(p.memberId, c);
    }
    return out;
  });

  const used = $derived(report ? report.people.reduce((s, p) => s + p.total, 0) + report.system : 0);
  const holders = $derived(report ? report.people.filter((p) => p.total > 0) : []);
  const empty = $derived(report ? report.people.length - holders.length : 0);
  /** The donut's slices: everyone holding something, then the unowned rest. */
  const slices = $derived.by(() => {
    const parts = holders.map((p) => ({ id: p.memberId, label: p.name, colour: colours.get(p.memberId) ?? p.colour, bytes: p.total }));
    if (report && report.system > 0) parts.push({ id: 'system', label: 'App and system', colour: SYSTEM, bytes: report.system });
    const C = 2 * Math.PI * 40;
    let at = 0;
    return parts.map((s) => {
      const len = (C * s.bytes) / (used || 1);
      const arc = { ...s, dash: `${Math.max(0, len - (parts.length > 1 ? 1.5 : 0))} ${C}`, offset: -at };
      at += len;
      return arc;
    });
  });
</script>

<div class="sec-head">
  <div class="grow"><div class="sec" title="What each person's caves take up on the server">Storage</div></div>
  <button class="btn" onclick={load} disabled={loading}>{loading ? 'Reading…' : 'Refresh'}</button>
</div>

{#if error}<p class="hint bad" role="alert">{error}</p>{/if}
{#if report}
  {#if report.limit}
    <div class="meter-row"><span><b>{size(used)}</b> of {size(report.limit)} plan</span><span class="hint">{pctText(used, report.limit)} used</span></div>
    <div class="meter" role="meter" aria-valuemin="0" aria-valuemax={report.limit} aria-valuenow={used} aria-label="Server storage used">
      <div style="width: {Math.min(100, pct(used, report.limit))}%"></div>
    </div>
  {/if}

  <div class="donut-row">
    <svg viewBox="0 0 100 100" class="donut" role="img" aria-label="Storage by person: {slices.map((s) => `${s.label} ${size(s.bytes)}`).join(', ')}">
      <circle cx="50" cy="50" r="40" class="track" />
      {#each slices as s (s.id)}
        <circle cx="50" cy="50" r="40" stroke={s.colour} stroke-dasharray={s.dash} stroke-dashoffset={s.offset} transform="rotate(-90 50 50)"><title>{s.label}: {size(s.bytes)}</title></circle>
      {/each}
      <text x="50" y="49" class="big">{size(used)}</text>
      <text x="50" y="60" class="small">{report.people.length} {report.people.length === 1 ? 'person' : 'people'}</text>
    </svg>
    <ul class="legend">
      {#each slices as s (s.id)}
        <li><span class="sw" style="background: {s.colour}"></span><span class="grow">{s.label}</span><span class="num">{size(s.bytes)} · {pctText(s.bytes, used)}</span></li>
      {/each}
      {#if empty}<li class="muted"><span class="sw none"></span><span class="grow">{empty} {empty === 1 ? 'person' : 'people'} with nothing stored</span></li>{/if}
    </ul>
  </div>

  <div class="kinds">
    {#each KINDS as k (k.key)}<span><span class="sw" style="background: {k.colour}"></span>{k.label}</span>{/each}
  </div>
  <ul class="list">
    {#each holders as p (p.memberId)}
      <li>
        <button class="person" aria-expanded={open === p.memberId} onclick={() => (open = open === p.memberId ? null : p.memberId)}>
          <span class="who">
            <span><span class="sw" style="background: {colours.get(p.memberId) ?? p.colour}"></span> {p.name}</span>
            <span class="hint">{p.caves.length} {p.caves.length === 1 ? 'cave' : 'caves'}{p.scanCount ? ` · ${p.scanCount} scans` : ''}{p.edits ? ` · ${p.edits} edits` : ''}</span>
          </span>
          <span class="bar" title="{size(p.scans)} scans, {size(bytesOf(p, 'caveData'))} cave data">
            {#each KINDS as k (k.key)}
              {#if bytesOf(p, k.key) > 0}<span style="width: {Math.max(0.6, pct(bytesOf(p, k.key), report.people[0]?.total || 1))}%; background: {k.colour}"></span>{/if}
            {/each}
          </span>
          <span class="num">{size(p.total)}</span>
        </button>
        {#if open === p.memberId}
          <ul class="caves">
            {#each p.caves as c (c.caveId)}
              <li><span class="grow">{c.name ?? 'Locked cave'}</span><span class="num">{size(c.bytes)}</span></li>
            {/each}
          </ul>
        {/if}
      </li>
    {/each}
    {#if report.system > 0}
      <li class="sys">
        <span class="who" title="Web app, database overhead, backups"><span>App and system</span></span>
        <span class="bar"><span style="width: {Math.max(0.6, pct(report.system, report.people[0]?.total || report.system))}%; background: {SYSTEM}"></span></span>
        <span class="num">{size(report.system)}</span>
      </li>
    {/if}
  </ul>
{:else if loading}
  <p class="hint">Reading the server's storage…</p>
{/if}

<style>
  .sec-head { display: flex; align-items: center; gap: 8px; }
  .grow { flex: 1; min-width: 0; }
  .sec { font-weight: 600; color: var(--text-strong); }
  .hint { margin: 0; color: var(--muted); font-size: var(--small, 12px); }
  .bad { color: var(--danger); }
  .btn { display: inline-flex; align-items: center; padding: 5px 10px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); cursor: pointer; font: inherit; font-size: var(--small, 12px); white-space: nowrap; }
  .btn:disabled { opacity: 0.5; cursor: default; }
  .meter-row { display: flex; justify-content: space-between; font-size: var(--fs, 13px); }
  .meter { height: 8px; border-radius: var(--sq, 4px); background: var(--panel-2); overflow: hidden; border: 1px solid var(--line); }
  .meter div { height: 100%; background: #378add; }
  .donut-row { display: flex; align-items: center; gap: 16px; flex-wrap: wrap; }
  .donut { width: 150px; height: 150px; flex-shrink: 0; }
  .donut circle { fill: none; stroke-width: 14; }
  .donut .track { stroke: var(--panel-2); }
  .donut .big { text-anchor: middle; font-size: var(--small, 10px); font-weight: 600; fill: var(--text-strong); }
  .donut .small { text-anchor: middle; font-size: 6.5px; fill: var(--muted); }
  .legend { list-style: none; margin: 0; padding: 0; flex: 1; min-width: 200px; display: flex; flex-direction: column; gap: 6px; font-size: var(--fs, 13px); }
  .legend li { display: flex; align-items: center; gap: 8px; }
  .legend .muted { color: var(--muted); }
  .sw { width: 10px; height: 10px; border-radius: var(--sq, 2px); display: inline-block; flex-shrink: 0; }
  .sw.none { border: 1px dashed var(--line); }
  .num { font-variant-numeric: tabular-nums; color: var(--muted); font-size: var(--small, 12px); white-space: nowrap; }
  .kinds { display: flex; gap: 12px; flex-wrap: wrap; font-size: var(--small, 12px); color: var(--muted); }
  .kinds > span { display: inline-flex; align-items: center; gap: 4px; }
  .list { list-style: none; margin: 0; padding: 0; border: 1px solid var(--line); border-radius: var(--radius); }
  .list > li + li { border-top: 1px solid var(--line); }
  .person, .sys { display: grid; grid-template-columns: minmax(0, 1.2fr) minmax(0, 2fr) auto; gap: 10px; align-items: center; width: 100%; padding: 8px 10px; background: none; border: 0; color: var(--text); font: inherit; font-size: var(--fs, 13px); text-align: left; }
  .person { cursor: pointer; }
  .person:hover { background: var(--accent-bg); }
  .sys { color: var(--muted); }
  .who { display: flex; flex-direction: column; min-width: 0; }
  .who > span:first-child { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .who .hint { line-height: 1.3; }
  .bar { display: flex; gap: 2px; height: 10px; border-radius: var(--sq, 3px); overflow: hidden; background: var(--panel-2); }
  .bar > span { height: 100%; }
  .caves { list-style: none; margin: 0; padding: 4px 10px 8px 20px; display: flex; flex-direction: column; gap: 3px; font-size: var(--small, 12px); }
  .caves li { display: flex; gap: 8px; }
</style>
