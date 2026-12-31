<script lang="ts">
  // The bring-in window (desktop and web; spec 2026-12-11 "Bringing one cave into another", mockup
  // docs/prototypes/reconcile-caves-mockup.html): three steps, nothing changes until Bring in. 1 What comes in: both
  // caves' counts. 2 Tie stations: the plan of both, suggested ties (Tie) and made ties (×), the loops the ties close.
  // 3 Clashes: one card per kind (names, settings, label-only, patterns, cavers, files) with what will happen, the
  // prefix or "Keep both names", and a small plan with the new names. The state and the steps are bring-in.svelte.ts.
  import { ArrowRight, Check, X } from '@lucide/svelte';
  import { addTie, bringIn, closeBringIn, removeTie, runBringIn, setKeepBoth, setPrefix } from '../lib/bring-in.svelte';
  import { checkBringInPrefix } from '../lib/bring-in';
  import { cave } from '../lib/cave.svelte';
  import { formatLength } from '../lib/units';
  import { shelf } from '../lib/shelf.svelte';
  import { idbPages } from '../lib/local-pages-idb';
  import type { PageMeta } from '../lib/local-pages';
  import { packagePathOf, planFiles } from '../lib/handoff';
  import type { BringInClash, BringInTie } from '../lib/engine';
  import BringInPlan from './BringInPlan.svelte';

  const win = $derived(bringIn.win);
  const p = $derived(win?.preview ?? null);
  const STEPS = ['What comes in', 'Tie stations', 'Clashes'];

  /** Station id to its preview entry (both caves). */
  const byId = $derived(new Map((p?.positions ?? []).map((s) => [`${s.theirs ? 't' : 'y'}:${s.id}`, s] as const)));
  const nameOf = (id: string, theirs: boolean) => byId.get(`${theirs ? 't' : 'y'}:${id}`)?.label ?? '?';
  const len = (m: number) => formatLength(m, cave.units, m < 10 ? 1 : 0);
  const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

  // ---- step 1 ----
  const yoursRec = $derived(win ? shelf.records.find((r) => r.id === win.yours.id) : undefined);
  const sameCavers = $derived((p?.clashes ?? []).filter((c) => c.clash === 'same-caver').length);
  function ago(ms: number): string {
    const min = Math.round((Date.now() - ms) / 60000);
    return min < 1 ? 'just now' : min < 60 ? `${min} min ago` : new Date(ms).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
  }

  // ---- step 2 ----
  /** One of their stations picked on the plan, waiting for the station of yours it is. */
  let armed = $state('');
  const sameTie = (a: BringInTie, b: BringInTie) => a.theirs === b.theirs && a.yours === b.yours;
  const offered = $derived((p?.suggested ?? []).filter((s) => !win?.ties.some((t) => sameTie(t, s))));
  function pick(id: string, theirs: boolean) {
    if (theirs) armed = armed === id ? '' : id;
    else if (armed) {
      addTie({ theirs: armed, yours: id });
      armed = '';
    }
  }

  // ---- step 3 ----
  const of = <K extends BringInClash['clash']>(k: K) => (p?.clashes ?? []).filter((c): c is Extract<BringInClash, { clash: K }> => c.clash === k);
  const names = $derived(of('name-clash')[0] ?? null);
  /** The names last offered for the prefix: "Keep both names" leaves the preview with none, and the choice still names them. */
  let lastLabels = $state<string[]>([]);
  $effect(() => {
    if (names?.labels.length) lastLabels = names.labels;
  });
  const prefixCheck = $derived(win ? checkBringInPrefix(win.prefix) : null);
  const prefixShown = $derived(prefixCheck?.ok ? prefixCheck.prefix : (win?.prefix ?? '').toUpperCase());
  const renamed = (label: string, prefix: string) => label.replace(/^[A-Za-z]*/, prefix);
  /** Their stations' new names, for the small plan. */
  const renameMap = $derived.by(() => {
    const m = new Map<string, string>();
    if (!win || win.keepBoth || !prefixCheck?.ok || !names) return m;
    const set = new Set(names.labels);
    for (const s of p?.positions ?? []) if (s.theirs && set.has(s.label)) m.set(s.id, renamed(s.label, prefixCheck.prefix));
    return m;
  });
  const deviceInPattern = $derived(
    (win?.theirs.from ?? '')
      .replace(/[^\p{L}\p{N} _.-]/gu, '')
      .split(/\s+/)
      .filter(Boolean)
      .join(' '),
  );
  function settingName(key: string): string {
    const s = key.replace(/[_.-]+/g, ' ').replace(/([a-z])([A-Z])/g, '$1 $2').trim().toLowerCase();
    return s ? s[0].toUpperCase() + s.slice(1) : key;
  }
  const settingValue = (key: string, v: string) => (/scale/i.test(key) && /^\d+(\.\d+)?$/.test(v.trim()) ? `1:${v.trim()}` : v || '(not set)');
  const listAnd = (xs: string[]) => (xs.length <= 1 ? xs.join('') : `${xs.slice(0, -1).join(', ')} and ${xs[xs.length - 1]}`);
  const range = (xs: string[]) => (xs.length > 2 ? `${xs[0]} to ${xs[xs.length - 1]}` : listAnd(xs));
  /** Label-only attachments: where each one goes (their station name, and its new name when it is renamed). */
  const labelOnly = $derived.by(() => {
    const rows = of('label-only');
    const at = new Map<string, string>();
    let waiting = 0;
    for (const r of rows) {
      if (!r.station) {
        waiting++;
        continue;
      }
      const label = nameOf(r.station, true);
      at.set(label, renameMap.get(r.station) ?? label);
    }
    return { count: rows.length, at: [...at], waiting };
  });

  /** Package files of theirs that differ from yours at the same path (worked out as the sync file plan would). */
  let files = $state<{ path: string; to: string; scan: boolean }[]>([]);
  let filesFor = '';
  $effect(() => {
    const w = win;
    if (!w || filesFor === w.copyId) return;
    filesFor = w.copyId;
    files = [];
    void (async () => {
      const mine = await idbPages.list(w.yours.id).catch((): PageMeta[] => []);
      const theirs = await idbPages.list(w.copyId).catch((): PageMeta[] => []);
      const kept = mine.map((m) => ({ path: packagePathOf(m.path), size: m.size, sha: m.sha ?? `size:${m.size}` }));
      const have = new Map(kept.map((k) => [k.path, k] as const));
      const incoming = theirs.map((m) => {
        const path = packagePathOf(m.path);
        const y = have.get(path);
        // a hash not known on one side: the same size counts as the same file (this is only what the window shows)
        const sha = m.sha && y?.sha && !y.sha.startsWith('size:') ? m.sha : y && y.size === m.size ? y.sha : (m.sha ?? `?${path}`);
        return { path, size: m.size, sha256: sha };
      });
      const plan = planFiles(kept, incoming, null, w.theirs.from || 'another device');
      if (bringIn.win?.copyId !== w.copyId) return;
      files = [...plan.write.filter((s) => s.to !== s.from).map((s) => ({ path: s.from, to: s.to, scan: true })), ...plan.conflicting.map((path) => ({ path, to: '', scan: false }))];
    })();
  });
  const base = (path: string) => path.slice(path.lastIndexOf('/') + 1);
  const clashCount = $derived((names ? 1 : 0) + of('setting-differs').length + (of('label-only').length ? 1 : 0) + of('pattern-differs').length + (sameCavers ? 1 : 0) + files.length);

  // ---- moving between steps ----
  // two caves that share ids (both imported from files) cannot come together: the window says so and goes no further
  const canNext = $derived(!!p && !p.needs_new_ids && !(win?.step === 1 && p.needs_tie));
  const canBring = $derived(!!p && !win?.busy && !p.needs_new_ids && !p.needs_tie && (win?.keepBoth || !!prefixCheck?.ok));
  function go(step: 0 | 1 | 2) {
    if (!win) return;
    armed = '';
    win.step = step;
  }
  function cancel() {
    if (win?.busy) return;
    armed = '';
    filesFor = '';
    closeBringIn();
  }
  async function bring() {
    if (!canBring) return;
    await runBringIn();
    if (!bringIn.win) filesFor = '';
  }
  function keys(e: KeyboardEvent) {
    if (!win || e.key !== 'Escape') return;
    e.preventDefault();
    e.stopPropagation();
    if (armed) armed = '';
    else cancel();
  }
</script>

<svelte:window onkeydowncapture={keys} />
{#if win}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions: Escape closes it (keys) -->
  <div class="scrim" onclick={cancel}></div>
  <div class="win" role="dialog" aria-modal="true" aria-label="Bring a cave into {win.yours.name}">
    <div class="wt">
      <b>Bring a cave into {win.yours.name}</b>
      <div class="steps">
        {#each STEPS as n, i}<span class:on={i === win.step} class:done={i < win.step}>{i + 1} {n}</span>{/each}
      </div>
    </div>

    <div class="wb">
      {#if !p}
        <div class="pad"><p class="note">{win.problem || 'Working out what comes in…'}</p></div>
      {:else if win.step === 0}
        <div class="pad">
          <div class="two">
            <div class="cv t">
              <div class="h">Bring in</div>
              <div class="n">{win.theirs.name}</div>
              <ul>
                <li>{plural(p.counts.stations, 'station')}, {plural(p.counts.legs, 'leg')}, {plural(p.counts.splays, 'splay')}</li>
                <li>{plural(p.counts.trips, 'trip')}</li>
                <li>{plural(p.counts.cavers, 'caver')}{#if sameCavers}{' '}({sameCavers === p.counts.cavers ? (p.counts.cavers === 1 ? 'already in yours' : `${p.counts.cavers === 2 ? 'both' : 'all'} already in yours`) : `${sameCavers} already in yours`}){/if}</li>
                <li>{plural(p.counts.photos, 'photo')}, {plural(p.counts.clips, 'clip')}, {plural(p.counts.voice_notes, 'voice note')}</li>
                <li>{plural(p.counts.features, 'drawn line')}, {plural(p.counts.symbols, 'symbol')}</li>
              </ul>
            </div>
            <div class="arrow"><ArrowRight size={18} /></div>
            <div class="cv">
              <div class="h">Into</div>
              <div class="n">{win.yours.name}</div>
              <ul>
                {#if yoursRec?.summary}<li>{plural(yoursRec.summary.stations, 'station')}, {plural(yoursRec.summary.trips.length, 'trip')}</li>{/if}
                {#if yoursRec}<li>Opened here, saved {ago(yoursRec.updated)}</li>{/if}
              </ul>
            </div>
          </div>
          {#if p.needs_new_ids}<p class="err">{p.new_ids_note}</p>{/if}
        </div>
      {:else if win.step === 1}
        <div class="side">
          <div class="q" title="Click one of theirs, then the station of yours it is. Same names near the entrance are suggested">Which of their stations are yours?</div>
          {#each win.ties as t, i (`${t.theirs}|${t.yours}`)}
            <div class="tie set"><span class="tl">{nameOf(t.theirs, true)}</span> theirs = <span class="yl">{nameOf(t.yours, false)}</span> yours<span class="x">tied <Check size={12} /></span><button class="rm" title="Remove this tie" aria-label="Remove the tie of {nameOf(t.theirs, true)}" onclick={() => removeTie(i)}><X size={12} /></button></div>
          {/each}
          {#each offered as s (`${s.theirs}|${s.yours}`)}
            <div class="tie sugg"><span class="tl">{nameOf(s.theirs, true)}</span> theirs = <span class="yl">{nameOf(s.yours, false)}</span> yours<span class="x">suggested</span><button class="mini" onclick={() => addTie(s)}>Tie</button></div>
          {/each}
          {#if armed}<div class="tie sugg"><span class="tl">{nameOf(armed, true)}</span> theirs = <span class="x">yours?</span></div>{/if}
          {#each p.loops as l}
            {@const pct = l.length > 0 ? (100 * l.misfit) / l.length : 0}
            <div class="fit" class:bad={pct > 1}>Loop closes: {len(l.misfit)} apart over {len(l.length)} ({pct.toFixed(1)}%).{pct > 1 ? ' Check this tie: the two stations may not be the same place.' : ' Good.'}</div>
          {/each}
          {#if p.needs_tie}<p class="note">Not tied yet</p>{/if}
          {#if !p.positions.some((s) => s.theirs)}<p class="note">No survey in theirs: no tie needed</p>{/if}
        </div>
        <div class="planbox"><BringInPlan positions={p.positions} ties={win.ties} {armed} onpick={pick} /></div>
      {:else}
        <div class="clist">
          {#if names}
            {@const shown = names.labels.length ? names.labels : lastLabels}
            {@const all = [...shown, ...names.left]}
            <div class="clash need">
              <div class="ct">{all.length === 1 ? `1 of their station names is in your cave too: ${all[0]}` : `${all.length} of their station names are in your cave too: ${range(shown.length ? shown : names.left)}${shown.length && names.left.length ? `, ${listAnd(names.left)}` : ''}`}</div>
              {#if shown.length}
                <label class="opt">
                  <input type="radio" name="names" checked={!win.keepBoth} onchange={() => setKeepBoth(false)} />
                  Rename theirs with prefix
                  <input class="pref" value={win.prefix} size="3" maxlength="6" aria-label="Prefix" oninput={(e) => setPrefix(e.currentTarget.value)} onfocus={() => win.keepBoth && setKeepBoth(false)} />
                  {#if prefixCheck?.ok}→ {range(shown.map((l) => renamed(l, prefixShown)))}{/if}
                  {#if win.prefix.trim().toUpperCase() === p.next_prefix}<span class="cd">(next free trip prefix)</span>{/if}
                </label>
                {#if !win.keepBoth && prefixCheck && !prefixCheck.ok}<p class="err">{prefixCheck.why}</p>{/if}
                <label class="opt"><input type="radio" name="names" checked={win.keepBoth} onchange={() => setKeepBoth(true)} /> Keep both names (marked in the Stations table)</label>
              {/if}
              {#if names.left.length && !win.keepBoth}<div class="cd">{listAnd(names.left)} {names.left.length === 1 ? 'stays a shared name' : 'stay shared names'} (not letters then a number), marked in the Stations table.</div>{/if}
            </div>
          {/if}
          {#each of('setting-differs') as s}
            <div class="clash"><div class="ct">{settingName(s.key)}: yours {settingValue(s.key, s.yours)}, theirs {settingValue(s.key, s.theirs)}</div><div class="cd" title={/scale/i.test(s.key) ? 'It only changes how text and symbols print, never positions' : undefined}>Yours is kept.</div></div>
          {/each}
          {#if labelOnly.count}
            <div class="clash">
              <div class="ct">{labelOnly.count === 1 ? '1 photo, clip or voice note was' : `${labelOnly.count} photos, clips or voice notes were`} tied only by a typed name</div>
              <div class="cd">
                {#if labelOnly.at.length}They are tied to their station now ({listAnd(labelOnly.at.map(([a]) => a))}{#if labelOnly.at.some(([a, b]) => a !== b)}, which become {listAnd(labelOnly.at.map(([, b]) => b))}{/if}), so they stay where {win.theirs.from || 'the surveyor'} put them.{/if}
                {#if labelOnly.waiting}{' '}{labelOnly.waiting === 1 ? 'One names' : `${labelOnly.waiting} name`} a station theirs does not have yet: {labelOnly.waiting === 1 ? 'it keeps' : 'they keep'} waiting for it.{/if}
              </div>
            </div>
          {/if}
          {#each of('pattern-differs') as s}
            <div class="clash"><div class="ct">Pattern "{s.name}" looks different in theirs</div><div class="cd">Theirs comes in as "{deviceInPattern ? `${s.name} from ${deviceInPattern}` : s.name}".</div></div>
          {/each}
          {#if sameCavers}
            {@const who = of('same-caver').map((c) => c.name)}
            <div class="clash"><div class="ct">{listAnd(who)} {who.length === 1 ? 'is' : 'are'} in both caves</div><div class="cd">One caver each (same name).</div></div>
          {/if}
          {#each files as f}
            <div class="clash">
              <div class="ct">{f.scan ? `Scan page ${base(f.path)} differs` : `${base(f.path)} differs`}</div>
              <div class="cd">{f.scan ? `Theirs is kept beside yours as ${base(f.to)}.` : 'Yours is kept; theirs is named in the Details of the result.'}</div>
            </div>
          {/each}
          {#if !clashCount}<p class="note">The two caves do not disagree on anything.</p>{/if}
        </div>
        <div class="minimap"><BringInPlan positions={p.positions} ties={win.ties} rename={renameMap} /></div>
      {/if}
    </div>

    <div class="wf">
      <span class="left">
        <button class="btn" onclick={cancel} disabled={win.busy}>Cancel</button>
        {#if win.step > 0}<button class="btn" onclick={() => go((win.step - 1) as 0 | 1)} disabled={win.busy}>Back</button>{/if}
      </span>
      <span class="right">
        {#if p && win.problem && !(prefixCheck && !prefixCheck.ok && win.problem === prefixCheck.why)}<span class="err">{win.problem}</span>{/if}
        {#if win.step === 0}
          <button class="btn p" onclick={() => go(1)} disabled={!canNext}>Next: tie stations</button>
        {:else if win.step === 1}
          {#if p?.needs_tie}<span class="cd">Tie at least one station</span>{/if}
          <button class="btn p" onclick={() => go(2)} disabled={!canNext}>Next: clashes</button>
        {:else}
          <span class="cd">{plural(clashCount, 'clash', 'clashes')} shown</span>
          <button class="btn p" onclick={() => void bring()} disabled={!canBring}>{win.busy ? 'Bringing in…' : 'Bring in'}</button>
        {/if}
      </span>
    </div>
  </div>
{/if}

<style>
  .scrim { position: fixed; inset: 0; z-index: 180; background: rgb(15 20 30 / 0.28); }
  .win { --theirs: #d9480f; --theirs-bg: color-mix(in srgb, var(--theirs) 9%, var(--panel)); --theirs-line: color-mix(in srgb, var(--theirs) 35%, var(--line)); --ok: color-mix(in srgb, #16794a 75%, var(--text)); --ok-bg: color-mix(in srgb, #16794a 14%, var(--panel)); --ok-line: color-mix(in srgb, #16794a 40%, var(--line)); position: fixed; z-index: 181; left: 50%; top: 50%; transform: translate(-50%, -50%); width: min(960px, calc(100vw - 48px)); height: min(600px, calc(100vh - 48px)); background: var(--panel); color: var(--text); border-radius: var(--sq, 9px); box-shadow: 0 16px 40px rgb(0 0 0 / 0.3); display: flex; flex-direction: column; overflow: hidden; font-size: var(--fs, 13px); line-height: 1.45; }
  .wt { display: flex; align-items: stretch; justify-content: space-between; gap: 12px; flex: none; height: 38px; padding: 0 0 0 14px; border-bottom: 1px solid var(--line); background: var(--bg); }
  .wt b { align-self: center; font-size: 16px; color: var(--text-strong); }
  .steps { display: flex; }
  .steps span { display: inline-flex; align-items: center; padding: 0 14px; border-left: 1px solid var(--line); font-size: var(--fs); color: var(--muted); white-space: nowrap; }
  .steps span.on { background: var(--accent); color: var(--on-accent); font-weight: 600; }
  .steps span.done { background: var(--ok-bg); color: var(--ok); }
  .wb { flex: 1; display: flex; min-height: 0; }
  .pad { flex: 1; padding: 14px; overflow: auto; }
  .wf { display: flex; justify-content: space-between; align-items: stretch; gap: 10px; flex: none; min-height: 38px; padding: 0 0 0 14px; border-top: 1px solid var(--line); }
  .wf .left, .wf .right { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .btn { min-height: calc(var(--row) + 4px); padding: 0 16px; border: 1px solid var(--line); background: var(--panel); font-size: var(--fs); font-weight: 600; cursor: pointer; }
  .wf .right { align-items: stretch; gap: 0; }
  .wf .right > .btn { min-height: 38px; border-width: 0 0 0 1px; }
  .btn.p { background: var(--accent); border-color: var(--accent); color: var(--on-accent); font-weight: 600; }
  .btn:disabled { opacity: 0.5; cursor: default; }
  .two { display: flex; gap: 10px; align-items: stretch; }
  .cv { flex: 1; border: 1px solid var(--line); border-radius: var(--sq, 7px); padding: 8px 10px; }
  .cv.t { border-color: var(--theirs-line); background: var(--theirs-bg); }
  .cv .h { font-size: var(--small, 11px); text-transform: uppercase; letter-spacing: 0.05em; color: var(--muted); }
  .cv .n { font-weight: 600; color: var(--text-strong); margin-bottom: 4px; }
  .cv ul { margin: 0; padding-left: 16px; font-size: var(--small, 12px); }
  .arrow { display: grid; place-items: center; font-size: 20px; color: var(--muted); }
  .note { font-size: var(--small, 12px); color: var(--muted); margin: 10px 0 0; }
  .q { font-weight: 600; color: var(--text-strong); }
  .side { width: 300px; flex: none; border-right: 1px solid var(--line); padding: 12px; overflow: auto; }
  .planbox { flex: 1; position: relative; min-width: 0; }
  .minimap { width: 380px; flex: none; border-left: 1px solid var(--line); position: relative; }
  .tie { display: flex; align-items: center; gap: 6px; padding: 6px 8px; border: 1px solid var(--line); border-radius: var(--sq, 6px); margin-top: 6px; font-size: var(--small, 12px); }
  .tie .tl { color: var(--theirs); font-weight: 600; }
  .tie .yl { color: var(--accent); font-weight: 600; }
  .tie .x { margin-left: auto; color: var(--muted); font-size: var(--small, 11px); }
  .tie.sugg { border-style: dashed; background: var(--panel-2); }
  .tie.set { border-color: var(--ok-line); background: var(--ok-bg); }
  .rm { border: 0; background: none; color: var(--muted); cursor: pointer; font-size: 14px; line-height: 1; padding: 0 2px; }
  .rm:hover { color: var(--danger); }
  .mini { font-size: var(--small, 11px); padding: 1px 8px; border: 1px solid var(--accent); color: var(--accent); background: var(--panel); border-radius: var(--sq, 4px); cursor: pointer; }
  .fit.bad { background: color-mix(in srgb, var(--warn) 12%, var(--panel)); color: var(--warn); }
  .fit { margin-top: 10px; font-size: var(--small, 12px); padding: 6px 8px; border-radius: var(--sq, 6px); background: var(--ok-bg); color: var(--ok); }
  .clist { flex: 1; padding: 12px; overflow: auto; }
  .clash { border: 1px solid var(--line); border-radius: var(--sq, 7px); padding: 8px 10px; margin-bottom: 8px; font-size: var(--small, 12px); }
  .clash .ct { font-weight: 600; color: var(--text-strong); }
  .cd { color: var(--muted); font-size: var(--small, 11.5px); }
  .clash.need { border-color: color-mix(in srgb, var(--warn) 40%, var(--line)); background: color-mix(in srgb, var(--warn) 7%, var(--panel)); }
  .opt { display: flex; gap: 6px; align-items: center; margin-top: 4px; flex-wrap: wrap; }
  .pref { width: 4em; border: 1px solid var(--line); border-radius: var(--sq, 4px); padding: 0 6px; font: inherit; font-weight: 600; text-transform: uppercase; background: var(--field); color: var(--text-strong); }
  .err { color: var(--danger); font-size: var(--small, 12px); margin: 4px 0 0; }
  .wf .err { margin: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
