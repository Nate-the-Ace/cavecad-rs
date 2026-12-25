<script lang="ts">
  // One ribbon group of registry settings (lib/property-defs.ts) for any picked things, one or many in any mix (spec
  // 2026-12-13-ribbon-registry). Each setting shows the value they hold alike or VARIOUS, and a change is written to all
  // of them as one undo step. Laid out in two short rows to fit the fixed ribbon; switches with a `look` are buttons.
  // When ONE station with notes on several shots is picked, its Note is a which-shot list and that note.
  import { onDestroy, untrack, type Component } from 'svelte';
  import { ArrowDownToLine, FlipHorizontal2, Landmark, Lock, RotateCcw, TriangleAlert, VolumeX } from '@lucide/svelte';
  import LengthField from './LengthField.svelte';
  import { changed } from '../lib/cave.svelte';
  import { clearLive, setLive } from '../lib/line-style.svelte';
  import { engine } from '../lib/engine';
  import { letGo } from '../lib/live-style';
  import { applyAll, applyTick, disabledWhy, multiState, pressState, relative, sharedValue, shiftAll, type Prop, type Value } from '../lib/properties';
  import { deviceOffset, localInput, parseShift } from '../lib/media-time';
  import { clipTimeText, parseClipTime } from '../lib/media-span';
  import { sharedProps, type AnySubject } from '../lib/property-defs';
  import { stationNoteChoices } from '../lib/note-prop';
  import { numpad } from '../lib/numpad';
  import MediaPlayer from './MediaPlayer.svelte';
  import TeamField from './TeamField.svelte';
  import { media } from '../lib/media-play.svelte';

  let { part, subjects }: { part: string; subjects: AnySubject[]; kind?: string } = $props();

  const ICONS: Record<string, Component<any>> = { landmark: Landmark, flip: FlipHorizontal2, mute: VolumeX, lock: Lock };
  /** A button with an icon is drawn big (a ribbon tool button); letters are drawn small. */
  const big = (p: Prop) => !!p.face && p.face in ICONS && (p.look === 'button' || p.control === 'press');
  const letters = (p: Prop) => p.look === 'button' && !!p.face && !(p.face in ICONS);

  const list = $derived(sharedProps(subjects).filter((p) => p.group === part));
  const noteChoices = $derived(part === 'Note' ? stationNoteChoices(subjects) : []);
  /** The Clip group is compact (a narrow window): its Mute is a small icon button in the grid, not a tall ribbon tool. */
  const compact = $derived(part === 'Clip');
  type Cell = { p: Prop; open?: Prop } | { letters: Prop[] } | { icon: Prop };
  const cells = $derived.by<Cell[]>(() => {
    const out: Cell[] = [];
    for (const p of list.filter((q) => !q.more)) {
      if (p.control === 'team' || p.control === 'multi') continue;
      if (big(p)) {
        if (compact) out.push({ icon: p });
        continue;
      }
      if (p.id.endsWith('_open') && list.some((q) => q.id === p.id.slice(0, -5))) continue;
      if (noteChoices.length && p.id === 'note') continue;
      const last = out[out.length - 1];
      if (letters(p)) {
        // a run of buttons breaks into rows of four (a viewframe's Shows: 4 × 2)
        if (last && 'letters' in last && last.letters.length < 4) last.letters.push(p);
        else out.push({ letters: [p] });
        continue;
      }
      out.push({ p, open: list.find((q) => q.id === `${p.id}_open`) });
    }
    return out;
  });
  const bigs = $derived(compact ? [] : list.filter(big));
  /** Settings kept under All fields… (a title block's less used fields), drawn in a popup. */
  const moreList = $derived(list.filter((p) => p.more));
  let moreAt = $state<{ x: number; y: number } | null>(null);
  function openMore(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    moreAt = moreAt ? null : { x: Math.max(8, Math.min(r.left, window.innerWidth - 420)), y: r.bottom + 4 };
  }
  /** Why a setting is greyed now (every picked thing gives a reason), or null. */
  const why = (p: Prop): string | null => disabledWhy(subjects, p);
  /** A text field's words as shown: '' when the picked things differ. */
  const textOf = (p: Prop): string => {
    const sv = sharedValue(subjects, p);
    return sv.various ? '' : String(sv.value ?? '');
  };
  /** What an empty text field shows: VARIOUS, what it follows (a linked title field), or its name. */
  const hintOf = (p: Prop): string => (sharedValue(subjects, p).various ? 'VARIOUS' : p.placeholder?.(subjects) || p.label);
  /** A linked text field following something (drawn in the accent colour). */
  const follows = (p: Prop): boolean => !textOf(p) && !!p.placeholder?.(subjects) && !sharedValue(subjects, p).various;

  let message = $state('');
  /** What the last change did, in words ("Turned 46 bearings by +1.5°…"). */
  let said = $state('');
  let drag = $state<Record<string, number>>({});
  let noteAt = $state(0);
  /** Settings whose Type one… was pressed (their field is open). */
  let opened = $state<Record<string, boolean>>({});
  /** The picked things by identity (the array itself is rebuilt after every edit). */
  const pickKey = $derived(subjects.map((s) => `${s.type}:${s.id}`).join('|'));
  let prevIds: string[] = [];
  $effect(() => {
    void pickKey;
    untrack(() => {
      // a slider preview of the previous pick must not stay drawn
      if (Object.keys(drag).length) clearLive(prevIds);
      prevIds = subjects.map((s) => s.id);
      noteAt = 0;
      opened = {};
      drag = {};
      message = '';
      said = '';
      moreAt = null;
    });
  });
  onDestroy(() => {
    if (Object.keys(drag).length) clearLive(subjects.map((s) => s.id));
  });
  const noteNow = $derived(noteChoices[noteAt] ?? noteChoices[0]);
  /** The slider is let go: its value is saved, once, and the preview ends. */
  function release(p: Prop) {
    if (!(p.id in drag)) return;
    const sv = sharedValue(subjects, p);
    const r = letGo(drag, p.id, sv.various || typeof sv.value !== 'number' ? null : sv.value);
    drag = r.drag;
    clearLive(subjects.map((s) => s.id));
    if (r.save !== null) write(p, r.save);
  }
  /** While a slider is dragged: each picked line is drawn with the new value at once (nothing is saved yet). */
  function preview(p: Prop, v: number) {
    drag = { ...drag, [p.id]: v };
    if (!p.preview) return;
    for (const s of subjects) {
      const style = p.preview(s, v);
      if (style !== null) setLive(s.id, style);
    }
  }

  function report(r: string, words = '') {
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    said = r === 'ok' ? words : '';
    changed();
  }
  /** Writes `v` to every picked thing as one undo step; false when it was refused (the message says why). */
  function write(p: Prop, v: Value): boolean {
    const r = engine.editGroup(() => applyAll(subjects, p, v));
    report(r.result, r.said);
    return r.result === 'ok';
  }
  /** Ticks or unticks one option of a tick list on every picked thing, one undo step. */
  function tick(p: Prop, option: string, on: boolean) {
    const r = engine.editGroup(() => applyTick(subjects, p, option, on));
    report(r.result, r.said);
  }
  /** Team chips and tick lists are blocks of their own beside the two-row grid. */
  const blocks = $derived(list.filter((p) => p.control === 'team' || p.control === 'multi'));
  // length fields hold what is typed and are written when it differs from what the picked things hold
  // (filled before the first render: a length field handed `undefined` has nothing to show)
  const lensNow = (): Record<string, number | null> => Object.fromEntries(list.filter((p) => p.control === 'length').map((p) => [p.id, sharedValue(subjects, p).value as number | null]));
  let lens = $state<Record<string, number | null>>(untrack(lensNow));
  $effect(() => {
    const lengths = list.filter((p) => p.control === 'length');
    const subs = subjects;
    untrack(() => (lens = Object.fromEntries(lengths.map((p) => [p.id, sharedValue(subs, p).value as number | null]))));
  });
  function setLength(p: Prop, v: number | null) {
    lens[p.id] = v;
    const sv = sharedValue(subjects, p);
    // a field left empty: VARIOUS and most lengths stay as they are
    if (v === null && (!p.clears || sv.various)) return;
    if ((sv.various || sv.value !== v) && !write(p, v)) lens[p.id] = sv.value as number | null;
  }
  const angleText = (p: Prop): string => {
    const sv = sharedValue(subjects, p);
    return sv.various || sv.value === null ? '' : String(Math.round((sv.value as number) * 100) / 100);
  };
  function angle(p: Prop, input: HTMLInputElement) {
    const t = input.value.trim().replace('°', '');
    if (t === '') return write(p, null);
    const n = Number(t);
    if (Number.isFinite(n)) return write(p, n);
    message = 'Not a number of degrees';
    input.value = angleText(p);
  }
  /** Several picked: each is changed by the typed amount (minutes for a time, degrees for an angle), one undo step. */
  function shiftBy(p: Prop, input: HTMLInputElement) {
    const t = input.value.trim();
    if (!t) return;
    const d = p.control === 'datetime' ? parseShift(t) : Number(t.replace('°', '').replace('−', '-'));
    if (d === null || !Number.isFinite(d)) {
      message = p.control === 'datetime' ? 'Type a shift like +1 h 05 min' : 'Not a number of degrees';
      return;
    }
    input.value = '';
    report(engine.editGroup(() => shiftAll(subjects, p, d)));
  }
  /** A typed time in the clip (`m:ss.s`; empty: the clip's own end or the middle). */
  function clipTime(p: Prop, input: HTMLInputElement) {
    const t = input.value.trim();
    if (t === '') return write(p, null);
    const v = parseClipTime(t);
    if (v === null) {
      message = 'Type a time like 0:12.5';
      return;
    }
    write(p, v);
  }
  /** Shown as words and a Type one… button until pressed: one thing picked that has no reading. */
  const gated = (p: Prop): boolean => subjects.length === 1 && !!p.gate?.when(subjects[0]) && !opened[p.id];
  const hints = $derived(
    list.flatMap((p) => {
      const h = p.hint?.(subjects);
      return h ? [{ id: p.id, ...h }] : [];
    }),
  );
  function stationNote(text: string) {
    const c = noteNow;
    const t = text.trim();
    if (!c || t === c.text) return;
    report(engine.setStationNote(c.source, t));
  }
</script>

<div class="reg" class:compact>
  {#if part === 'Clip' && subjects.length === 1}
    {@const one = subjects[0]}
    {#if one.type === 'photo'}<MediaPlayer subject={one} handles ribbon />{/if}
  {/if}
  {#if noteChoices.length || cells.length}
    <div class="grid" style="--cols:{Math.max(1, Math.ceil((cells.length + (noteChoices.length ? 2 : 0)) / 2))}">
      {#if noteChoices.length}
        <span class="cell">
          <select bind:value={noteAt} aria-label="Which note" title="The notes written at this station, one for each shot that arrives">
            {#each noteChoices as n, i (n.source)}<option value={i}>{n.on}{n.text ? '' : ' (empty)'}</option>{/each}
          </select>
        </span>
        <span class="cell"><input class="txt" type="text" maxlength="200" value={noteNow?.text ?? ''} placeholder="Note" aria-label="Note" onchange={(e) => stationNote(e.currentTarget.value)} onkeydown={(e) => e.key === 'Enter' && stationNote(e.currentTarget.value)} /></span>
      {/if}
      {#each cells as cell ('letters' in cell ? 'L:' + cell.letters[0].id : 'icon' in cell ? 'I:' + cell.icon.id : cell.p.id)}
        <span class="cell">
          {#if 'letters' in cell}
            <span class="seg" role="group" aria-label={cell.letters.map((l) => l.label).join(', ')}>
              {#each cell.letters as p (p.id)}
                {@const st = pressState(sharedValue(subjects, p))}
                <button class:pressed={st === 'on'} class:mixed={st === 'mixed'} disabled={!!why(p)} aria-label={p.label} aria-pressed={st === 'mixed' ? 'mixed' : st === 'on'} title={why(p) ?? (st === 'mixed' ? `${p.label}: various` : p.label)} onclick={() => write(p, st !== 'on')}>{p.face}</button>
              {/each}
            </span>
          {:else if 'icon' in cell}
            {@const p = cell.icon}
            {@const st = pressState(sharedValue(subjects, p))}
            {@const Icon = ICONS[p.face!]}
            <button class="small ico" class:mixed={st === 'mixed'} disabled={!!why(p)} aria-label={p.label} aria-pressed={st === 'mixed' ? 'mixed' : st === 'on'} title={why(p) ?? (st === 'mixed' ? `${p.label}: various` : p.label)} onclick={() => write(p, p.control === 'press' && st === 'mixed' ? true : st !== 'on')}><Icon size={14} strokeWidth={1.8} /></button>
          {:else}
            {@const p = cell.p}
            {@const sv = sharedValue(subjects, p)}
            {@const off = why(p)}
            <!-- a fieldset greys every control inside it at once; `display: contents` keeps the layout -->
            <fieldset class="dis" disabled={!!off} title={off ?? undefined}>
            {#if relative(subjects, p)}
              <label class="num"><span>{p.several ?? p.label}</span><input type="text" placeholder={p.control === 'datetime' ? '+1 h 05 min' : '±°'} aria-label={p.several ?? p.label} onchange={(e) => shiftBy(p, e.currentTarget)} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} /></label>
            {:else if gated(p)}
              <span class="num"><span>{p.label}</span><i class="none">{p.gate?.text}</i><button class="small" onclick={() => (opened = { ...opened, [p.id]: true })}>{p.gate?.press}</button></span>
            {:else if p.control === 'info'}
              <span class="num"><span>{p.label}</span><b>{subjects.length > 1 && p.total ? p.total(subjects) : sv.various ? 'VARIOUS' : String(sv.value ?? '—')}</b></span>
            {:else if p.control === 'date'}
              <label class="num"><span>{p.label}</span><input class="date" type="date" value={sv.various ? '' : String(sv.value ?? '')} title={sv.various ? 'VARIOUS: the picked things differ' : p.label} aria-label={p.label} onchange={(e) => write(p, e.currentTarget.value)} />{#if sv.various}<i class="none">VARIOUS</i>{/if}</label>
            {:else if p.control === 'datetime'}
              <label class="num"><span>{p.label}</span><input class="when" type="datetime-local" value={sv.various ? '' : localInput(String(sv.value ?? ''), deviceOffset())} aria-label={p.label} onchange={(e) => write(p, e.currentTarget.value)} /></label>
            {:else if p.control === 'cliptime'}
              <label class="num"><span>{p.label}</span><input type="text" inputmode="decimal" value={sv.various || sv.value === null ? '' : clipTimeText(sv.value as number)} placeholder={sv.various ? 'VARIOUS' : 'm:ss.s'} aria-label={p.label} onchange={(e) => clipTime(p, e.currentTarget)} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} /></label>
              {#if subjects.length === 1}<button class="small ico" disabled={media.clip !== subjects[0].id} title="Set from the playhead" aria-label={`${p.label} from the playhead`} onclick={() => write(p, media.t)}><ArrowDownToLine size={14} strokeWidth={1.8} /></button>{/if}
            {:else if p.control === 'toggle'}
              <label class="chk"><input type="checkbox" checked={sv.value === true} indeterminate={sv.various} onchange={(e) => write(p, e.currentTarget.checked)} />{p.label}</label>
            {:else if p.control === 'length'}
              <LengthField id={`reg-${p.id}`} label={p.label} min={p.min} placeholder={sv.various ? 'VARIOUS' : ''} bind:value={() => lens[p.id] ?? null, (v) => setLength(p, v)} />
              {#if cell.open}
                {@const op = cell.open}
                {@const ov = sharedValue(subjects, op)}
                <label class="chk" title="Open: looked, no wall"><input type="checkbox" checked={ov.value === true} indeterminate={ov.various} onchange={(e) => write(op, e.currentTarget.checked)} />open</label>
              {/if}
            {:else if p.control === 'angle'}
              <label class="num"><span>{p.label}</span><input type="text" inputmode="decimal" value={angleText(p)} placeholder={sv.various ? 'VARIOUS' : ''} aria-label={p.label} use:numpad={{ signed: true }} onchange={(e) => angle(p, e.currentTarget)} />°</label>
            {:else if p.control === 'text' || p.control === 'note'}
              <label class="num"><span>{p.label}</span><input class="txt" type="text" maxlength="200" value={textOf(p)} placeholder={hintOf(p)} class:linked={follows(p)} aria-label={p.label} list={p.options ? `opts-${p.id}` : undefined}
                onchange={(e) => {
                  const box = e.currentTarget;
                  // refused (a name another station has): the field goes back to what is stored
                  if (!write(p, box.value)) box.value = textOf(p);
                }}
                onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />{#if p.options}<datalist id={`opts-${p.id}`}>{#each p.options(subjects) as [v, l] (v)}<option value={l}></option>{/each}</datalist>{/if}</label>
            {:else if p.control === 'select' && p.look === 'segmented'}
              {@const opts = p.options?.(subjects) ?? []}
              <!-- words when there are up to three choices (All stretches: Straight / Curved; a grid's Which), or when letters
                   would not tell them apart (Rigid / Rubber); more (Align) a letter each -->
              {@const words = opts.length <= 3 || new Set(opts.map(([, l]) => l[0])).size < opts.length}
              {#if words}<span class="lb">{p.label}</span>{/if}
              <!-- VARIOUS: no choice is pressed, the row has a dashed outline (a half-filled button would read as half on) -->
              <span class="seg" class:mixed={sv.various} role="group" aria-label={p.label}>
                {#each opts as [v, label] (v)}
                  {@const on = !sv.various && sv.value === v}
                  <button class:pressed={on} aria-label={label} aria-pressed={on} title={sv.various ? `${p.label}: various` : label} onclick={() => write(p, v)}>{words ? label : label[0]}</button>
                {/each}
              </span>
              {#if sv.various}<i class="none">VARIOUS</i>{/if}
            {:else if p.control === 'select'}
              <label class="num"><span>{p.label}</span>
                <select aria-label={p.label} value={sv.various ? '' : String(sv.value ?? '')} onchange={(e) => write(p, e.currentTarget.value)}>
                  {#if sv.various}<option value="" disabled>VARIOUS</option>{/if}
                  {#each p.options?.(subjects) ?? [] as [v, label] (v)}<option value={v}>{label}</option>{/each}
                </select>
              </label>
            {:else if p.control === 'range'}
              {@const byk = !(p.id in drag) && !sv.various && sv.value === ''}
              {@const shown = drag[p.id] ?? (sv.various || byk ? null : (sv.value as number))}
              <label class="num"><span>{p.label} {#if byk}<b class="byk">By Kind</b>{:else}<b>{shown === null ? 'VARIOUS' : (p.format?.(shown) ?? String(shown))}</b>{/if}</span>
                <input type="range" min={p.min ?? 0} max={p.max ?? 1} step={p.step ?? 0.05} value={shown ?? p.min ?? 0} aria-label={p.label}
                  oninput={(e) => preview(p, +e.currentTarget.value)}
                  onpointerup={() => release(p)}
                  onkeyup={() => release(p)}
                  onblur={() => release(p)}
                  onchange={() => release(p)} />
                {#if p.byKind}<button class="small ico" title="By Kind" aria-label={`${p.label}: By Kind`} disabled={byk} onclick={() => write(p, '')}><RotateCcw size={13} /></button>{/if}
              </label>
            {:else if p.control === 'color'}
              {@const hex = sv.various ? '' : String(sv.value ?? '')}
              <label class="num"><span>{p.label}</span>
                <input type="color" aria-label={p.label} value={hex || '#e8e6e1'} onchange={(e) => write(p, e.currentTarget.value)} />
                {#if p.byKind}
                  <input class="hex" type="text" maxlength="7" spellcheck="false" aria-label={`${p.label} code`} value={hex} placeholder={sv.various ? 'VARIOUS' : 'By Kind'}
                    onchange={(e) => {
                      const box = e.currentTarget;
                      if (!write(p, box.value.trim())) box.value = hex;
                    }} />
                  <button class="small ico" title="By Kind" aria-label={`${p.label}: By Kind`} disabled={!sv.various && !hex} onclick={() => write(p, '')}><RotateCcw size={13} /></button>
                {:else}
                  <button class="small" disabled={!sv.various && !sv.value} onclick={() => write(p, '')}>Auto</button>
                {/if}
              </label>
            {:else if p.control === 'press'}
              {@const ps = pressState(sv)}
              <button class="small" class:mixed={ps === 'mixed'} aria-pressed={ps === 'mixed' ? 'mixed' : ps === 'on'} onclick={() => write(p, sv.various ? true : sv.value !== true)}>{p.label}</button>
            {/if}
            </fieldset>
          {/if}
          {#if 'p' in cell && cell.p.warn}{@const w = cell.p.warn(subjects)}{#if w}<span class="warn" title={w} role="img" aria-label={w}><TriangleAlert size={13} /></span>{/if}{/if}
        </span>
      {/each}
    </div>
    {#if moreList.length}<button class="small morebtn" aria-expanded={!!moreAt} onclick={openMore}>All fields…</button>{/if}
  {/if}
  {#each bigs as p (p.id)}
    {@const st = pressState(sharedValue(subjects, p))}
    {@const Icon = ICONS[p.face!]}
    <button class="tool" class:pressed={st === 'on'} class:mixed={st === 'mixed'} disabled={!!why(p)} aria-pressed={st === 'mixed' ? 'mixed' : st === 'on'} title={why(p) ?? (st === 'mixed' ? `${p.label}: various` : p.label)} onclick={() => write(p, p.control === 'press' && st === 'mixed' ? true : st !== 'on')}><Icon size={22} strokeWidth={1.6} /><span>{p.label}</span></button>
  {/each}
  {#each blocks as p (p.id)}
    {#if p.control === 'team'}
      <div class="block"><TeamField trips={subjects.map((s) => s.id)} compact /></div>
    {:else}
      <div class="block multi" role="group" aria-label={p.label}>
        <span class="lb">{p.label}</span>
        <div class="ticks">
          {#each p.options?.(subjects) ?? [] as [v, label] (v)}
            {@const st = multiState(subjects, p, v)}
            {@const part = st.on > 0 && st.on < st.of}
            <label class="chk" class:part title={part ? `${label}: ${st.on} of ${st.of}` : label}><input type="checkbox" checked={st.on === st.of} indeterminate={part} onchange={(e) => tick(p, v, e.currentTarget.checked)} />{label}{#if part}<i class="none">&nbsp;{st.on} of {st.of}</i>{/if}</label>
          {/each}
        </div>
      </div>
    {/if}
  {/each}
  {#each hints as h (h.id)}
    <span class="hint" role="status">{h.text}{#if h.fix}{@const fix = h.fix}<button class="small" onclick={() => report(engine.editGroup(() => fix.run()))}>{fix.label}</button>{/if}</span>
  {/each}
  {#if moreAt}
    <!-- fixed, so the ribbon's clipping never cuts it; it closes on Escape, a click outside, or Close -->
    <div class="more" role="dialog" aria-label={`${part}: all fields`} style:left="{moreAt.x}px" style:top="{moreAt.y}px">
      {#each moreList as p (p.id)}
        {@const off = why(p)}
        <fieldset class="dis" disabled={!!off} title={off ?? undefined}>
          {#if p.control === 'length'}
            <LengthField id={`more-${p.id}`} label={p.label} min={p.min} placeholder={sharedValue(subjects, p).various ? 'VARIOUS' : ''} bind:value={() => lens[p.id] ?? null, (v) => setLength(p, v)} />
          {:else}
          <label class="num"><span>{p.label}</span><input class="txt" type="text" maxlength="200" value={textOf(p)} placeholder={hintOf(p)} class:linked={follows(p)} aria-label={p.label}
            onchange={(e) => {
              const box = e.currentTarget;
              if (!write(p, box.value)) box.value = textOf(p);
            }}
            onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} /></label>
          {/if}
        </fieldset>
      {/each}
      <button class="small" onclick={() => (moreAt = null)}>Close</button>
    </div>
  {/if}
  {#if message}<span class="msg" role="alert">{message}</span>{/if}
  {#if said}<span class="said" role="status">{said}</span>{/if}
</div>
<svelte:window onpointerdown={(e) => moreAt && !(e.target as Element | null)?.closest?.('.more, .morebtn') && (moreAt = null)} onkeydown={(e) => moreAt && e.key === 'Escape' && (moreAt = null)} />

<style>
  .reg { display: flex; align-items: center; gap: 8px; height: 100%; font-size: 12px; }
  .grid { display: grid; grid-template-rows: repeat(2, auto); grid-template-columns: repeat(var(--cols), auto); grid-auto-flow: column; align-content: center; gap: 4px 12px; height: 100%; }
  .cell { display: inline-flex; align-items: center; gap: 6px; white-space: nowrap; }
  .chk { display: inline-flex; align-items: center; gap: 4px; }
  .num { display: inline-flex; align-items: center; gap: 6px; }
  .num b { color: var(--text); font-weight: 600; }
  .num input { width: 4.6em; padding: 3px 6px; text-align: right; border: 1px solid var(--line); border-radius: 6px; background: var(--panel); color: var(--text); font: inherit; }
  input.txt { width: 16em; text-align: left; padding: 3px 6px; border: 1px solid var(--line); border-radius: 6px; background: var(--panel); color: var(--text); font: inherit; }
  .num input[type='range'] { width: 110px; padding: 0; }
  .num input[type='color'] { width: 34px; height: 22px; padding: 0; }
  select { font: inherit; padding: 2px 4px; border: 1px solid var(--line); border-radius: 6px; background: var(--panel); color: var(--text); max-width: 16em; }
  .seg { display: inline-flex; border: 1px solid var(--line); border-radius: 6px; overflow: hidden; }
  .seg button { min-width: 24px; height: 22px; padding: 0 6px; border: 0; border-right: 1px solid var(--line); background: var(--panel); color: var(--text); font: inherit; font-weight: 600; cursor: pointer; }
  .seg button:last-child { border-right: 0; }
  .seg button.pressed { background: var(--accent-bg); color: var(--accent); }
  .seg button.mixed { background: linear-gradient(135deg, var(--accent-bg) 50%, var(--panel) 50%); }
  .seg.mixed { outline: 1px dashed var(--accent); }
  .small { font: inherit; font-size: 12px; padding: 2px 8px; border: 1px solid var(--line); border-radius: 6px; background: var(--panel-2); color: var(--text); cursor: pointer; }
  .small[aria-pressed='true'] { background: var(--accent-bg); border-color: var(--accent); color: var(--accent); }
  .small.mixed { outline: 1px dashed var(--accent); }
  .small:disabled { opacity: 0.5; }
  .num b.byk { color: var(--muted); font-weight: normal; font-style: italic; }
  .num input.hex { width: 7ch; font: inherit; font-size: 12px; }
  .small.ico { display: inline-grid; place-items: center; width: 22px; height: 22px; padding: 0; flex: none; }
  .small.ico[aria-pressed='true'] { background: var(--accent-bg); border-color: var(--accent); color: var(--accent); }
  .compact { gap: 6px; }
  .compact .grid { gap: 4px 8px; }
  .compact .cell, .compact .num { gap: 4px; }
  .compact .num input { width: 4.2em; padding: 2px 4px; }
  .tool { display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 58px; box-sizing: border-box; height: calc(var(--ribbon-body) - 1px); justify-content: center; overflow: hidden; padding: 4px 8px; background: none; border: 0; border-radius: var(--radius); cursor: pointer; font-size: 12px; color: var(--text); }
  .tool:hover { background: var(--panel-2); }
  .tool.pressed { background: var(--accent-bg); outline: 1px solid var(--accent); }
  .tool.mixed { outline: 1px dashed var(--accent); }
  .msg { color: var(--danger); font-size: 11px; }
  .num input.when { width: 13em; text-align: left; }
  .none { color: var(--muted); font-style: normal; }
  .lb { color: var(--muted); }
  .block { display: flex; align-items: center; height: 100%; }
  .multi { gap: 6px; }
  .ticks { display: grid; grid-template-rows: repeat(2, auto); grid-auto-flow: column; gap: 2px 10px; }
  .chk.part { outline: 1px dashed var(--accent); outline-offset: 1px; border-radius: 4px; }
  .warn { color: var(--warn); cursor: help; display: inline-flex; align-items: center; }
  .said { color: var(--muted); font-size: 11px; max-width: 200px; white-space: normal; }
  .num input.date { width: 9.5em; text-align: left; }
  .dis { display: contents; border: 0; margin: 0; padding: 0; min-width: 0; }
  fieldset.dis:disabled :is(input, select, button, label, span) { opacity: 0.5; cursor: not-allowed; }
  button:disabled { opacity: 0.45; cursor: not-allowed; }
  input.linked::placeholder { color: var(--accent); }
  .more { position: fixed; z-index: 60; display: grid; grid-template-columns: repeat(2, auto); gap: 6px 14px; align-items: center; padding: 10px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 6px 24px rgba(0, 0, 0, 0.35); font-size: 12px; }
  .hint { display: inline-flex; flex-direction: column; align-items: flex-start; gap: 2px; max-width: 170px; color: var(--muted); font-size: 11px; white-space: normal; }
</style>
