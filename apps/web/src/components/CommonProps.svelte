<script lang="ts">
  // The settings a whole selection shares, whatever it is made of (stations, legs, splays, drawn objects, in any mix): the
  // properties every selected object has (lib/property-defs.ts), each showing the value they share, or VARIOUS where they
  // differ. A change is written to every object that does not already have it, as undoable steps in the Stations history
  // (and the drawing's own). Nothing here is specific to a kind of object: a new property in the registry shows up here.
  import { onDestroy, untrack } from 'svelte';
  import { FlipHorizontal2, Landmark, Lock, RotateCcw, TriangleAlert, VolumeX } from '@lucide/svelte';
  import type { Component } from 'svelte';
  import LengthField from './LengthField.svelte';
  import NoteLine from './NoteLine.svelte';
  import { phone } from '../lib/phone.svelte';
  import PanelUndo from './PanelUndo.svelte';
  import TeamField from './TeamField.svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { engine, type Scope } from '../lib/engine';
  import { letGo } from '../lib/live-style';
  import { clearLive, setLive } from '../lib/line-style.svelte';
  import { applyAll, applyTick, byGroup, disabledWhy, multiState, pressState, relative, sharedValue, shiftAll, type Prop, type Value } from '../lib/properties';
  import { deviceOffset, localInput, parseShift } from '../lib/media-time';
  import { clipTimeText, parseClipTime } from '../lib/media-span';
  import { sharedProps, type AnySubject } from '../lib/property-defs';

  /** `group` limits what is drawn to one group (the phone's picked scan shows just its Note here). */
  /** `only` draws just these property ids, in this order, with no group headings; a run of number fields shares one row
   * (the phone's essentials of a picked station, leg or splay). `inside` puts a number field's short label inside its box. */
  /** `onwrite` hears of each change with the histories it went to (the phone keeps Undo within reach after Done). */
  let { subjects, group = '', only, inside = false, undo = true, onwrite }: { subjects: AnySubject[]; group?: string; only?: string[]; inside?: boolean; undo?: boolean; onwrite?: (scopes: { scope: Scope; label: string }[]) => void } = $props();

  /** Switches drawn as a button with an icon (the registry's `look: 'button'` with an icon `face`, e.g. Benchmark). */
  const ICONS: Record<string, Component<any>> = { landmark: Landmark, mute: VolumeX, lock: Lock };
  const shared = $derived(sharedProps(subjects));
  const groups = $derived(byGroup(shared).filter((g) => !group || g.group === group));
  /** The short label a number field shows inside its box (`inside`); anything else shows its own label. */
  const SHORT: Record<string, string> = { 'station.left': 'L', 'station.right': 'R', 'station.up': 'U', 'station.down': 'D', 'shot.distance': 'Tape', 'shot.azimuth': 'Az', 'shot.inclination': 'Inc' };
  const short = (p: Prop): string => SHORT[p.id] ?? p.label;
  const isNumber = (p: Prop): boolean => p.control === 'length' || p.control === 'angle';
  /** `only`'s properties (those the pick has), a run of number fields gathered into one row. */
  const picked = $derived.by<Prop[][]>(() => {
    if (!only) return [];
    const out: Prop[][] = [];
    for (const id of only) {
      const p = shared.find((x) => x.id === id);
      if (!p) continue;
      const last = out[out.length - 1];
      if (last && isNumber(p) && isNumber(last[0])) last.push(p);
      else out.push([p]);
    }
    return out;
  });
  let message = $state('');
  /** What the last change did, in words. */
  let said = $state('');
  /** A slider being dragged: shown at once, written when it is let go. */
  let drag = $state<Record<string, number>>({});
  /** While it is dragged each picked line is drawn with the new value at once (nothing is saved yet), as on the desktop ribbon. */
  function slide(p: Prop, v: number) {
    drag[p.id] = v;
    for (const s of subjects) {
      const style = p.preview?.(s, v) ?? null;
      if (style !== null) setLive(s.id, style);
    }
  }
  /** The slider is let go: its value is saved, once, and the preview ends. */
  function letSlide(p: Prop) {
    if (!(p.id in drag)) return;
    const sv = sharedValue(subjects, p);
    const r = letGo(drag, p.id, sv.various || typeof sv.value !== 'number' ? null : sv.value);
    drag = r.drag;
    clearLive(subjects.map((s) => s.id));
    if (r.save !== null) write(p, r.save);
  }
  onDestroy(() => {
    if (Object.keys(drag).length) clearLive(subjects.map((s) => s.id));
  });

  // length fields hold what is typed; everything else writes on change
  // (filled before the first render: a length field handed `undefined` has nothing to show)
  let lens = $state<Record<string, number | null>>(
    Object.fromEntries(shared.filter((p) => p.control === 'length').map((p) => [p.id, sharedValue(subjects, p).value as number | null])),
  );
  $effect(() => {
    const list = shared.filter((p) => p.control === 'length');
    const subs = subjects;
    untrack(() => {
      lens = Object.fromEntries(list.map((p) => [p.id, sharedValue(subs, p).value as number | null]));
    });
  });
  $effect(() => {
    const now = { ...lens };
    untrack(() => {
      for (const p of shared) {
        if (p.control !== 'length') continue;
        const v = now[p.id];
        if (v === undefined) continue;
        const sv = sharedValue(subjects, p);
        if (v === null && (!p.clears || sv.various)) continue;
        if (sv.various || sv.value !== v) write(p, v);
      }
    });
  });

  /** Writes `v` to every picked thing; false when it was refused (the message says why). */
  function write(p: Prop, v: Value): boolean {
    // one change to several things is one undo step (in each panel it touches)
    const r = engine.editGroup(() => applyAll(subjects, p, v));
    message = r.result === 'ok' ? '' : r.result.replace(/^error: /, '');
    said = r.result === 'ok' ? r.said : '';
    changed();
    onwrite?.(scopes);
    return r.result === 'ok';
  }
  /** Ticks or unticks one option of a tick list on every picked thing, one undo step. */
  function tick(p: Prop, option: string, on: boolean) {
    const r = engine.editGroup(() => applyTick(subjects, p, option, on));
    message = r.result === 'ok' ? '' : r.result.replace(/^error: /, '');
    said = r.result === 'ok' ? r.said : '';
    changed();
    onwrite?.(scopes);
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

  /** Settings whose Type one… was pressed, for the picked things now. */
  let opened = $state<Record<string, boolean>>({});
  const pickKey = $derived(subjects.map((s) => `${s.type}:${s.id}`).join('|'));
  $effect(() => {
    void pickKey;
    untrack(() => {
      opened = {};
      said = '';
    });
  });
  /** Several picked: each is changed by the typed amount, one undo step. */
  function shiftBy(p: Prop, text: string) {
    const t = text.trim();
    if (!t) return;
    const d = p.control === 'datetime' ? parseShift(t) : Number(t.replace('°', '').replace('−', '-'));
    if (d === null || !Number.isFinite(d)) {
      message = p.control === 'datetime' ? 'Type a shift like +1 h 05 min' : 'Not a number of degrees';
      return;
    }
    const r = engine.editGroup(() => shiftAll(subjects, p, d));
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    changed();
    onwrite?.(scopes);
  }
  function clipTime(p: Prop, text: string) {
    const t = text.trim();
    if (t === '') return write(p, null);
    const v = parseClipTime(t);
    if (v === null) message = 'Type a time like 0:12.5';
    else write(p, v);
  }
  const gated = (p: Prop): boolean => subjects.length === 1 && !!p.gate?.when(subjects[0]) && !opened[p.id];
  const hints = $derived(
    shared.flatMap((p) => {
      if (only && !only.includes(p.id)) return [];
      const h = p.hint?.(subjects);
      return h ? [{ id: p.id, ...h }] : [];
    }),
  );
  /** The Dimensions group shows each edge's distance with its open box beside it. */
  const edgeCells = (list: Prop[]): { len: Prop; open?: Prop }[] =>
    list.filter((p) => p.control === 'length').map((len) => ({ len, open: list.find((p) => p.id === `${len.id}_open`) }));
  /** The histories these edits go to: stations and shots in Stations, a drawn object in the view it was drawn in. */
  const scopes = $derived.by<{ scope: Scope; label: string }[]>(() => {
    const names: Record<string, string> = { stations: 'the survey', map: 'the map', profile: 'the profile', section: 'the cross section', scans: 'the scans', cavers: 'the Cavers list', photos: 'Photos', notes: 'Notes', notebook: 'the notebook', sheets: 'the sheets', settings: 'settings', layers: 'the layers' };
    const seen = new Set<string>();
    const own: Record<string, string> = { scan: 'scans', scanpage: 'scans', caver: 'cavers', photo: 'photos', voice: 'notes', measure: 'photos', trip: 'notebook', member: 'notebook', viewframe: 'sheets', sectiongrid: 'sheets', sheet: 'sheets', halo: 'settings', layer: 'layers' };
    for (const s of subjects) seen.add(s.type === 'drawn' ? (s.data as { view: string }).view : (own[s.type] ?? 'stations'));
    return [...seen].map((scope) => ({ scope: scope as Scope, label: `in ${names[scope] ?? scope}` }));
  });
  void cave;
</script>

{#snippet field(p: Prop)}
  {@const sv = sharedValue(subjects, p)}
  {@const off = disabledWhy(subjects, p)}
  <!-- greyed when every picked thing gives a reason; the reason is said in words (a phone has no hover) -->
  <fieldset class="dis" disabled={!!off} title={off ?? undefined}>
  {#if relative(subjects, p)}
    <label class="txt"><span>{p.several ?? p.label}</span><input type="text" placeholder={p.control === 'datetime' ? '+1 h 05 min' : '±°'} aria-label={p.several ?? p.label} onchange={(e) => shiftBy(p, e.currentTarget.value)} /></label>
  {:else if gated(p)}
    <span class="num"><span>{p.label}</span><i class="none">{p.gate?.text}</i><button type="button" class="small" onclick={() => (opened = { ...opened, [p.id]: true })}>{p.gate?.press}</button></span>
  {:else if p.control === 'info'}
    <span class="num"><span>{p.label}</span><b>{subjects.length > 1 && p.total ? p.total(subjects) : sv.various ? 'VARIOUS' : String(sv.value ?? '—')}</b></span>
  {:else if p.control === 'date'}
    <label class="txt"><span>{p.label}</span><input type="date" value={sv.various ? '' : String(sv.value ?? '')} aria-label={p.label} onchange={(e) => write(p, e.currentTarget.value)} />{#if sv.various}<i class="none">VARIOUS</i>{/if}</label>
  {:else if p.control === 'team'}
    <div class="txt"><span>{p.label}</span><TeamField trips={subjects.map((s) => s.id)} popup /></div>
  {:else if p.control === 'multi'}
    <div class="ticks" role="group" aria-label={p.label}>
      {#each p.options?.(subjects) ?? [] as [v, label] (v)}
        {@const st = multiState(subjects, p, v)}
        {@const part = st.on > 0 && st.on < st.of}
        <label class="chk" class:part><input type="checkbox" checked={st.on === st.of} indeterminate={part} onchange={(e) => tick(p, v, e.currentTarget.checked)} />{label}{#if part}<i class="none">&nbsp;{st.on} of {st.of}</i>{/if}</label>
      {/each}
    </div>
  {:else if p.control === 'datetime'}
    <label class="txt"><span>{p.label}</span><input type="datetime-local" value={sv.various ? '' : localInput(String(sv.value ?? ''), deviceOffset())} aria-label={p.label} onchange={(e) => write(p, e.currentTarget.value)} /></label>
  {:else if p.control === 'cliptime'}
    <label class="num"><span>{p.label}</span><input type="text" inputmode="decimal" value={sv.various || sv.value === null ? '' : clipTimeText(sv.value as number)} placeholder={sv.various ? 'VARIOUS' : 'm:ss.s'} aria-label={p.label} onchange={(e) => clipTime(p, e.currentTarget.value)} /></label>
  {:else if p.control === 'press'}
    <!-- a switch as a button: each press changes it for every selected object (all go the same way: VARIOUS ones all flip on) -->
    <button type="button" class="press" aria-pressed={sv.value === true} onclick={() => write(p, sv.various ? true : sv.value !== true)}><FlipHorizontal2 size={18} strokeWidth={1.6} />{p.label}</button>
  {:else if p.control === 'toggle' && p.look === 'button' && p.face && p.face in ICONS}
    {@const st = pressState(sv)}
    {@const Icon = ICONS[p.face]}
    <button type="button" class="press" aria-pressed={st === 'mixed' ? 'mixed' : st === 'on'} onclick={() => write(p, st !== 'on')}><Icon size={18} strokeWidth={1.6} />{p.label}</button>
  {:else if p.control === 'toggle'}
    <label class="chk"><input type="checkbox" checked={sv.value === true} indeterminate={sv.various} onchange={(e) => write(p, e.currentTarget.checked)} />{p.label}</label>
  {:else if p.control === 'note' && phone.on}
    <NoteLine label={p.label} value={sv.various ? '' : String(sv.value ?? '')} various={sv.various} onwrite={(t) => write(p, t)} />
  {:else if p.control === 'note'}
    <!-- a note can be long: a box that grows with its words, written when the caret leaves it (Done on the phone) -->
    <label class="note">{#if !only}<span>{p.label}</span>{/if}<textarea rows="2" value={sv.various ? '' : String(sv.value ?? '')} placeholder={sv.various ? 'VARIOUS' : p.label} aria-label={p.label}
      onfocus={(e) => e.currentTarget.scrollIntoView({ block: 'nearest' })}
      oninput={(e) => { e.currentTarget.style.height = 'auto'; e.currentTarget.style.height = `${e.currentTarget.scrollHeight}px`; }}
      onchange={(e) => write(p, e.currentTarget.value)}></textarea></label>
  {:else if p.control === 'text'}
    <label class="txt"><span>{p.label}</span><input type="text" maxlength="200" value={sv.various ? '' : String(sv.value ?? '')} placeholder={sv.various ? 'VARIOUS' : p.placeholder?.(subjects) || p.label} class:linked={!sv.various && !sv.value && !!p.placeholder?.(subjects)} aria-label={p.label} list={p.options ? `copts-${p.id}` : undefined}
      onchange={(e) => {
        const box = e.currentTarget;
        if (!write(p, box.value)) box.value = sv.various ? '' : String(sv.value ?? '');
      }} />{#if p.options}<datalist id={`copts-${p.id}`}>{#each p.options(subjects) as [v, l] (v)}<option value={l}></option>{/each}</datalist>{/if}</label>
  {:else if p.control === 'angle'}
    {#if inside}
      <label class="num in"><span class="box"><i>{short(p)}</i><input type="text" inputmode="decimal" value={angleText(p)} placeholder={sv.various ? 'VARIOUS' : ''} aria-label={p.label} onchange={(e) => angle(p, e.currentTarget.value)} /></span>°</label>
    {:else}
      <label class="num"><span>{p.label}</span><input type="text" inputmode="decimal" value={angleText(p)} placeholder={sv.various ? 'VARIOUS' : ''} aria-label={p.label} onchange={(e) => angle(p, e.currentTarget.value)} />°</label>
    {/if}
  {:else if p.control === 'select'}
    {@const opts = p.options?.(subjects) ?? []}
    <label class="sel"><span>{p.label}</span>
      <select aria-label={p.label} value={sv.various ? '' : String(sv.value ?? '')} onchange={(e) => write(p, e.currentTarget.value)}>
        {#if sv.various}<option value="" disabled selected>VARIOUS</option>{/if}
        {#each opts as [key, label] (key)}<option value={key}>{label}</option>{/each}
      </select>
    </label>
  {:else if p.control === 'range'}
    {@const byk = !(p.id in drag) && !sv.various && sv.value === ''}
    {@const shown = drag[p.id] ?? (sv.various || byk ? null : (sv.value as number))}
    <label class="rng"><span>{p.label} {#if byk}<b class="byk">By Kind</b>{:else}<b>{shown === null ? 'VARIOUS' : (p.format?.(shown) ?? String(shown))}</b>{/if}</span>
      <input type="range" min={p.min} max={p.max} step={p.step} value={shown ?? p.min} aria-label={p.label}
        oninput={(e) => slide(p, Number(e.currentTarget.value))} onchange={() => letSlide(p)} onpointerup={() => letSlide(p)} onkeyup={() => letSlide(p)} onblur={() => letSlide(p)} />
      {#if p.byKind}<button class="small ico" title="By Kind" aria-label={`${p.label}: By Kind`} disabled={byk} onclick={() => write(p, '')}><RotateCcw size={14} /></button>{/if}
    </label>
  {:else if p.control === 'color'}
    {@const hex = sv.various ? '' : String(sv.value ?? '')}
    <label class="clr"><span>{p.label}</span>
      <input type="color" aria-label={p.label} value={hex || '#e8e6e1'} onchange={(e) => write(p, e.currentTarget.value)} />
      {#if p.byKind}
        <input class="hex" type="text" maxlength="7" spellcheck="false" aria-label={`${p.label} code`} value={hex} placeholder={sv.various ? 'VARIOUS' : 'By Kind'}
          onchange={(e) => {
            const box = e.currentTarget;
            if (!write(p, box.value.trim())) box.value = hex;
          }} />
        <button class="small ico" title="By Kind" aria-label={`${p.label}: By Kind`} disabled={!sv.various && !hex} onclick={() => write(p, '')}><RotateCcw size={14} /></button>
      {:else}
        <button class="small" disabled={!sv.various && !sv.value} onclick={() => write(p, '')}>Auto</button>
      {/if}
    </label>
  {:else}
    <LengthField id={`common-${p.id}`} label={inside ? '' : p.label} prefix={inside ? short(p) : ''} name={p.label} min={p.min} placeholder={sv.various ? 'VARIOUS' : ''} bind:value={() => lens[p.id] ?? null, (v) => (lens[p.id] = v)} />
  {/if}
  {#if off}<small class="why">{off}</small>{/if}
  </fieldset>
  {#if p.warn}{@const w = p.warn(subjects)}{#if w}<div class="warnline"><TriangleAlert size={12} /> {w}</div>{/if}{/if}
{/snippet}

<div class="common">
  {#if !shared.length}
    <p class="none">These have no settings in common.</p>
  {:else}
    {#if only}
      {#each picked as run (run[0].id)}
        {#if run.length > 1 || isNumber(run[0])}
          <div class="irow" class:inside style:grid-template-columns={`repeat(${run.length}, minmax(0, 1fr))`}>{#each run as p (p.id)}{@render field(p)}{/each}</div>
        {:else}
          <div class="items">{@render field(run[0])}</div>
        {/if}
      {/each}
    {:else}
    {#each groups as g (g.group)}
      <section class="grp" aria-label={g.group}>
        {#if g.group === 'Dimensions'}
          <div class="edges">
            {#each edgeCells(g.props) as cell (cell.len.id)}
              <span class="cell">
                <LengthField id={`common-${cell.len.id}`} label={cell.len.label} min={cell.len.min} placeholder={sharedValue(subjects, cell.len).various ? 'VARIOUS' : ''} bind:value={() => lens[cell.len.id] ?? null, (v) => (lens[cell.len.id] = v)} />
                {#if cell.open}
                  {@const op = cell.open}
                  {@const sv = sharedValue(subjects, op)}
                  <label class="chk" title="Open: looked, no wall"><input type="checkbox" checked={sv.value === true} indeterminate={sv.various} onchange={(e) => write(op, e.currentTarget.checked)} />open</label>
                {/if}
              </span>
            {/each}
          </div>
        {:else}
          <div class="items">
            {#each g.props as p (p.id)}{@render field(p)}{/each}
          </div>
        {/if}
      </section>
    {/each}
    {/if}
    {#if undo}<div class="undos">{#each scopes as u (u.scope)}<span class="undo"><PanelUndo scope={u.scope} label={u.label} /></span>{/each}</div>{/if}
  {/if}
  {#each hints as h (h.id)}
    <div class="hint" role="status">{h.text}{#if h.fix}{@const fix = h.fix}<button type="button" class="small" onclick={() => { const r = engine.editGroup(() => fix.run()); message = r === 'ok' ? '' : r.replace(/^error: /, ''); changed(); }}>{fix.label}</button>{/if}</div>
  {/each}
  {#if message}<div class="err" role="alert">{message}</div>{/if}
  {#if said}<div class="hint" role="status">{said}</div>{/if}
</div>

<style>
  .common { display: flex; flex-direction: column; gap: 4px; width: 100%; font-size: var(--small, 12px); }
  .none { margin: 6px 0; color: var(--muted); }
  .edges { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 2px 10px; width: 100%; }
  .cell { display: flex; align-items: center; gap: 4px; white-space: nowrap; min-width: 0; }
  /* the distance field takes what is left, so the open box and its word always fit beside it */
  .cell :global(.field) { flex: 1 1 0; min-width: 0; }
  .cell :global(.field input) { flex: 1 1 0; width: auto; min-width: 2.6em; }
  .cell :global(.field label) { flex: none; }
  .cell .chk { flex: none; font-size: var(--small, 11px); gap: 3px; }
  .items { display: flex; flex-wrap: wrap; gap: 4px 14px; align-items: center; }
  .common :global(.field) { gap: 4px; }
  .common :global(.field label) { min-width: 30px; }
  .items :global(input[inputmode]) { width: 4.6em; }
  .common :global(input::placeholder) { color: var(--muted); font-size: var(--small, 10px); letter-spacing: -0.2px; }
  .common :global(.msg) { display: none; }
  .press { display: inline-flex; align-items: center; gap: 6px; min-height: var(--p-hit, 30px); padding: 0 12px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); font: inherit; cursor: pointer; touch-action: manipulation; }
  .press[aria-pressed='true'] { background: var(--accent-bg); border-color: var(--accent); color: var(--accent); }
  .chk { display: inline-flex; align-items: center; gap: 6px; color: var(--muted); }
  .txt { display: flex; align-items: center; gap: 8px; width: 100%; }
  .txt span, .num span { flex: none; min-width: 3.4em; color: var(--muted); }
  .txt input { flex: 1 1 0; min-width: 0; height: 28px; padding: 0 8px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); font: inherit; font-size: var(--p-font-input, 16px); }
  .note { display: flex; flex-direction: column; gap: 2px; width: 100%; color: var(--muted); }
  .note textarea { width: 100%; box-sizing: border-box; min-height: 52px; max-height: 40vh; resize: none; padding: 6px 8px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); font: inherit; font-size: var(--p-font-input, 16px); line-height: 1.3; }
  .num { display: inline-flex; align-items: center; gap: 4px; }
  .num input { width: 4.6em; height: 26px; padding: 0 6px; text-align: right; border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--panel-2); color: var(--text); font: inherit; }
  .sel, .rng, .clr { display: flex; align-items: center; gap: 8px; color: var(--muted); }
  .sel { width: 100%; }
  .sel select { flex: 1 1 0; min-width: 0; height: 28px; padding: 0 6px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); font: inherit; font-size: var(--p-font-input, 16px); }
  .rng { flex-direction: column; align-items: stretch; gap: 2px; flex: 1 1 140px; min-width: 120px; }
  .rng b { color: var(--text); font-weight: 600; }
  .rng input { margin: 0; accent-color: var(--accent); }
  .clr input[type='color'] { width: 34px; height: 26px; padding: 0; border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--panel-2); }
  .small { font: inherit; font-size: var(--small, 12px); padding: 3px 9px; border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--panel-2); color: var(--text); }
  .small:disabled { opacity: 0.5; }
  .small.ico { display: inline-grid; place-items: center; min-width: 32px; min-height: 32px; padding: 0; }
  .rng b.byk { color: var(--muted); font-weight: normal; font-style: italic; }
  .rng .small.ico { align-self: flex-end; }
  .clr input.hex { width: 8ch; font: inherit; }
  .undos { display: flex; flex-wrap: wrap; gap: 4px 12px; }
  .undo { display: inline-flex; gap: 2px; }
  .msg { color: var(--danger); font-size: var(--small, 11px); }
  .err { color: var(--danger); font-size: var(--small, 12px); }
  .none { color: var(--muted); font-style: normal; }
  .num b { color: var(--text); font-weight: 600; }
  .ticks { display: flex; flex-direction: column; gap: 4px; width: 100%; }
  .chk.part { outline: 1px dashed var(--accent); outline-offset: 2px; border-radius: var(--sq, 4px); }
  .warnline { flex-basis: 100%; color: var(--warn); font-size: var(--small, 12px); display: flex; align-items: center; gap: 4px; }
  .dis { display: contents; border: 0; margin: 0; padding: 0; min-width: 0; }
  fieldset.dis:disabled :is(input, select, button, label, textarea) { opacity: 0.5; }
  .why { flex-basis: 100%; color: var(--muted); font-size: var(--small, 11px); }
  input.linked::placeholder { color: var(--accent); }
  /* the essentials' numbers: one row, each box sharing the width */
  .irow { display: grid; gap: 6px; width: 100%; align-items: center; }
  .irow :global(.field) { min-width: 0; gap: 3px; }
  .irow :global(.field .box) { height: 30px; box-sizing: border-box; font-size: var(--p-font-input, 16px); }
  .irow .num.in { display: flex; min-width: 0; gap: 2px; color: var(--muted); }
  .num.in .box { display: flex; align-items: center; gap: 4px; flex: 1 1 0; min-width: 0; height: 30px; box-sizing: border-box; padding: 0 6px; border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--panel-2); font-size: var(--p-font-input, 16px); }
  .num.in .box i { flex: none; font-style: normal; color: var(--muted); }
  .num.in .box input { flex: 1 1 0; width: auto; min-width: 0; height: auto; padding: 0; border: 0; background: none; font-size: inherit; }
  .hint { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; color: var(--muted); font-size: var(--small, 12px); }
</style>
