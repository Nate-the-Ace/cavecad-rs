<script lang="ts">
  // The iPad's properties window in the cave (Nathan, 2026-12-31; docs/prototypes/ipad-properties-mockup.html): what is
  // selected and the few settings changed often, the dots for all of them. It opens by itself with a selection, stays where
  // it was last put (dragged by its bar), and once folded stays folded. The settings are the property registry's
  // (CommonProps), as everywhere; it stands in the room between the header, the tools and the strip.
  import { Camera, ChevronDown, ChevronUp, Ellipsis, GripVertical, Mic, Trash2, Video, X } from '@lucide/svelte';
  import CameraButton from './CameraButton.svelte';
  import CommonProps from './CommonProps.svelte';
  import NoteButton from './NoteButton.svelte';
  import { cave, changed, selectIds, selectedIds, setPick } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { padCave } from '../lib/pad-cave.svelte';
  import { loadSubjects } from '../lib/property-defs';
  import { phone } from '../lib/phone.svelte';
  import { photos } from '../lib/photos.svelte';
  import { voice } from '../lib/voice.svelte';
  import { clock, heldAt } from '../lib/station-media';
  import PhotoSheet from './PhotoSheet.svelte';
  import { FEW, along, placeAt, readPlace } from '../lib/pad-props';

  /** `docked`: the phone's: a card across the bottom, never moved or folded, that also shows what a station holds. */
  let { docked = false }: { docked?: boolean } = $props();

  const KEY = 'cavecad.padprops';
  const kept = readPlace(localStorage.getItem(KEY));
  /** Where it stands as a share of the free room each way (0 left or top, 1 right or bottom), so a turned iPad keeps it in place. */
  let at = $state<[number, number]>(kept.at);
  // svelte-ignore state_referenced_locally
  let folded = $state(!docked && kept.folded);
  const scope = $derived(docked ? phone.sketch : padCave.view);
  const keep = () => localStorage.setItem(KEY, JSON.stringify({ at, folded }));

  const ids = $derived((void cave.also, selectedIds()));
  const of = (...kinds: string[]) => cave.picks.filter((p) => kinds.includes(p.kind)).map((p) => p.id);
  const subjects = $derived.by(() => {
    void cave.version;
    if (cave.tool) return []; // drawing: the room is the drawing's
    return loadSubjects({ stations: of('station'), shots: of('leg', 'splay'), drawn: ids, scans: of('scan'), photos: of('photo'), voiceNotes: of('voice') });
  });
  const one = $derived(subjects.length === 1 ? subjects[0] : null);
  const names = $derived.by(() => {
    const m = new Map<string, string>();
    for (const g of engine.drawToolGroups()) for (const t of g.tools) m.set(t.key, t.label);
    for (const s of engine.symbols()) m.set(s.key, s.name);
    return m;
  });
  const title = $derived.by(() => {
    if (!one) return `${subjects.length} selected`;
    if (one.type === 'station') return `Station ${(one.data as { label: string }).label}`;
    if (one.type === 'shot') {
      const d = one.data as { from: string; to: string; splay: boolean };
      return d.splay ? `Splay at ${d.from}` : `Leg ${d.from} to ${d.to}`;
    }
    if (one.type === 'drawn') return names.get((one.data as { kind: string }).kind) ?? 'Drawing';
    return one.type === 'photo' ? 'Photo' : one.type === 'voice' ? 'Voice note' : 'Scan';
  });
  const station = $derived(one?.type === 'station' ? { id: one.id, label: (one.data as { label: string }).label } : null);
  const holds = $derived(docked && station ? heldAt(station.id, photos.list, voice.list) : []);
  let looking = $state('');
  const drawn = $derived(subjects.length > 0 && subjects.every((s) => s.type === 'drawn'));

  // every setting, until something else is picked
  const key = $derived(subjects.map((s) => `${s.type}:${s.id}`).join('|'));
  let all = $state('');
  /** The phone's station card has the note alone: a lead's mark and the rest are for the iPad and the computer (Nathan, 2026-12-31). */
  const bare = $derived(docked && one?.type === 'station');
  const few = $derived(bare ? ['note'] : one && all !== key ? FEW[one.type] : undefined);

  function letGo() {
    setPick('', '');
    selectIds([]);
  }
  function remove() {
    const doomed = selectedIds();
    letGo();
    engine.editGroup(() => doomed.forEach((id) => engine.deleteLine(id)));
    changed();
  }

  let room = $state<[number, number]>([0, 0]);
  let size = $state<[number, number]>([304, 44]);
  let box = $state<HTMLElement>();
  // the keyboard covers the bottom of the room: the window stands above it while a note is typed
  let covered = $state(0);
  $effect(() => {
    const vv = visualViewport;
    const measure = () => (covered = vv && box ? Math.max(0, Math.round(box.getBoundingClientRect().bottom - vv.offsetTop - vv.height)) : 0);
    vv?.addEventListener('resize', measure);
    vv?.addEventListener('scroll', measure);
    return () => (vv?.removeEventListener('resize', measure), vv?.removeEventListener('scroll', measure));
  });
  const free = $derived<[number, number]>([room[0], room[1] - covered]);
  const pos = $derived(placeAt(at, free, size));

  let held: { id: number; x: number; y: number; from: [number, number] } | null = null;
  function grab(e: PointerEvent) {
    if (docked || held || (e.target as Element).closest('button')) return;
    held = { id: e.pointerId, x: e.clientX, y: e.clientY, from: pos };
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
  }
  function drag(e: PointerEvent) {
    if (held?.id === e.pointerId) at = along([held.from[0] + e.clientX - held.x, held.from[1] + e.clientY - held.y], free, size);
  }
  function drop(e: PointerEvent) {
    if (held?.id !== e.pointerId) return;
    held = null;
    keep();
  }
</script>

<div class="room" bind:this={box} bind:clientWidth={null, (w) => (room = [w ?? 0, room[1]])} bind:clientHeight={null, (h) => (room = [room[0], h ?? 0])}>
  {#if subjects.length}
    <div class="win" class:docked class:bare role="group" aria-label="Properties" style={docked ? `bottom: ${covered}px; max-height: ${free[1]}px` : `left: ${pos[0]}px; top: ${pos[1]}px; max-height: ${free[1]}px`} bind:offsetWidth={null, (w) => (size = [w ?? 0, size[1]])} bind:offsetHeight={null, (h) => (size = [size[0], h ?? 0])}>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="bar" onpointerdown={grab} onpointermove={drag} onpointerup={drop} onpointercancel={drop}>
        {#if !docked}<GripVertical size={20} />{/if}<b>{bare && one ? title.replace(/^Station /, '') : title}</b>
        {#if few && !bare && !folded}<button aria-label="All settings" title="All settings" onclick={() => (all = key)}><Ellipsis size={22} /></button>{/if}
        {#if !docked}<button aria-label={folded ? 'Unfold' : 'Fold'} aria-expanded={!folded} onclick={() => ((folded = !folded), keep())}>{#if folded}<ChevronDown size={22} />{:else}<ChevronUp size={22} />{/if}</button>{/if}
        <button aria-label="Let go" title="Let go" onclick={letGo}><X size={22} /></button>
      </div>
      {#if !folded}
        <div class="body">
          {#key key}<CommonProps {subjects} only={few} />{/key}
        </div>
        <div class="second">
        {#if holds.length}
          <div class="holds" role="group" aria-label="At this station">
            {#each holds as h (h.id)}
              <button onclick={() => (h.kind === 'note' ? (voice.sheet = { id: h.id, scope }) : (looking = h.id))} aria-label="{h.kind === 'photo' ? 'Photo' : h.kind === 'clip' ? 'Video' : 'Audio'}{h.seconds === null ? '' : ` ${clock(h.seconds)}`}{photos.depth[h.id] ? ', with depth' : ''}">
                {#if h.kind === 'note'}<Mic size={20} />{:else if h.kind === 'clip'}<Video size={20} />{:else if photos.urls[h.id]}<img src={photos.urls[h.id]} alt="" />{:else}<Camera size={20} />{/if}
                {#if h.seconds !== null}{clock(h.seconds)}{/if}{#if photos.depth[h.id]}<em>Depth</em>{/if}
              </button>
            {/each}
          </div>
        {/if}
        {#if station}
          <div class="acts take">
            <CameraButton {scope} mode="photo" strip {station} label="Photo" />
            <CameraButton {scope} mode="clip" strip {station} label={docked ? 'Video' : 'Clip'} />
            <NoteButton {scope} strip {station} label={docked ? 'Audio' : undefined} />
          </div>
        {:else if drawn}
          <div class="acts"><button class="del" onclick={remove}><Trash2 size={20} /> Delete</button></div>
        {/if}
        </div>
      {/if}
    </div>
  {/if}
</div>
{#if looking && photos.list.some((p) => p.id === looking)}<PhotoSheet id={looking} {scope} onclose={() => (looking = '')} />{/if}

<style>
  .room { position: absolute; inset: 0; pointer-events: none; }
  .win { --p-font-input: 17px; --p-hit: 44px; --radius: 0px; position: absolute; pointer-events: auto; width: 304px; max-width: 100%; box-sizing: border-box; display: flex; flex-direction: column; background: var(--panel); border: 1px solid var(--accent); box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45); }
  .win.docked { left: 0; right: 0; width: 100%; border-width: 2px 0 0; box-shadow: none; }
  .second { display: contents; }
  /* the phone's station card, two rows: name, note and close; then the camera, video and mic with what the station holds */
  .win.bare { flex-flow: row wrap; }
  .bare .bar { display: contents; }
  .bare .bar b { order: 1; flex: none; max-width: 40%; height: 44px; line-height: 44px; padding: 0 12px; }
  .bare .body { order: 2; flex: 1; width: 0; height: 44px; overflow: hidden; border: 0; }
  .bare .bar button { order: 3; height: 44px; }
  .bare .body :global(.line) { border: 0; }
  .bare .body :global(.line span) { display: none; }
  .bare .body :global(.line b:empty::before) { content: 'Note'; color: var(--muted); }
  .bare .second { order: 4; display: flex; flex: 0 0 100%; min-width: 0; border-top: 1px solid var(--line); }
  .bare .take { order: 1; flex: none; display: flex; border: 0; }
  .bare .take :global(:is(.cam, .note) > button) { width: 58px; border: 0; border-right: 1px solid var(--line); }
  .bare .take :global(:is(.cam, .note) > button > span) { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  .bare .holds { order: 2; flex: 1; min-width: 0; border: 0; }
  .docked .bar { height: 44px; padding-left: 10px; cursor: default; }
  .docked .bar button { width: 46px; }
  .docked .take :global(:is(.cam, .note) > button) { min-height: 44px; font-size: 17px; font-weight: 600; }
  .holds { flex: none; display: flex; gap: 0; overflow-x: auto; border-top: 1px solid var(--line); }
  .holds button { flex: none; min-width: 44px; height: 44px; padding: 0 10px; display: flex; align-items: center; justify-content: center; gap: 6px; border: 0; border-right: 1px solid var(--line); border-radius: 0; background: var(--panel-2); font-size: 16px; font-variant-numeric: tabular-nums; }
  .holds img { height: 44px; width: 44px; margin: 0 -10px; object-fit: cover; }
  .holds em { font-style: normal; color: var(--ok, #3fce7f); }
  .bar { flex: none; display: flex; align-items: stretch; height: 44px; touch-action: none; cursor: grab; }
  .bar > :global(svg) { flex: none; align-self: center; margin: 0 2px; color: var(--muted); }
  .bar b { flex: 1; min-width: 0; align-self: center; font-size: 19px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  button { font: inherit; color: inherit; touch-action: manipulation; }
  .bar button { flex: none; width: 44px; padding: 0; border: 0; border-left: 1px solid var(--line); border-radius: 0; background: none; display: grid; place-items: center; }
  .body { min-height: 0; overflow-y: auto; touch-action: pan-y; border-top: 1px solid var(--line); user-select: text; -webkit-user-select: text; }
  .acts { flex: none; display: flex; border-top: 1px solid var(--line); }
  .acts > :global(*) { flex: 1 1 0; min-width: 0; }
  .acts > button, .take :global(.cam > button), .take :global(.note > button) { width: 100%; min-height: 48px; border: 0; border-radius: 0; background: none; color: var(--text); font: inherit; font-size: 15px; display: inline-flex; align-items: center; justify-content: center; gap: 6px; }
  .take > :global(* + *) { border-left: 1px solid var(--line); }
  .take :global(.note > button.rec) { background: #d92d20; color: #fff; }
  .acts > .del { color: var(--danger); }
  /* each setting is a row: its name, then a box that fills the rest */
  .body :global(.common) { gap: 0; font-size: 17px; }
  .body :global(.grp), .body :global(.items), .body :global(.edges) { display: flex; flex-direction: column; align-items: stretch; gap: 0; padding: 0; margin: 0; border: 0; }
  .body :global(.irow) { grid-template-columns: 1fr !important; gap: 0; }
  .body :global(:is(.field, .txt, .num, .sel, .clr, .note, .cell, .chk, .rng, .press)) { display: flex; flex-direction: row; align-items: center; gap: 0; width: 100%; min-height: 44px; box-sizing: border-box; border: 0; border-bottom: 1px solid var(--line); font-size: 17px; color: var(--muted); }
  .body :global(.cell > *) { border-bottom: 0; }
  .body :global(.cell .chk) { width: auto; padding: 0 8px; }
  .body :global(.field label), .body :global(:is(.txt, .num, .sel, .clr, .note, .rng) > span) { flex: none; width: 104px; min-width: 0; padding-left: 8px; box-sizing: border-box; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .body :global(.field .box) { flex: 1; width: auto; }
  .body :global(:is(.field, .txt, .num, .sel, .note) :is(input:not([type='checkbox']), select, textarea)) { flex: 1 1 0; width: auto; min-width: 0; height: 43px; min-height: 0; padding: 0 8px; border: 0; border-left: 1px solid var(--line); border-radius: 0; background: var(--panel-2); color: var(--text); font: inherit; font-size: 17px; font-weight: 600; text-align: left; }
  .body :global(.note textarea:is(textarea, .x, #x)) { height: 64px; padding: 9px 8px; font-weight: 400; line-height: 1.35; }
  .body :global(.note:not(:has(> span)) textarea) { border-left: 0; }
  .body :global(.irow > *), .body :global(.dis > *) { min-width: 0; max-width: 100%; }
  .body :global(:is(.field, .num)) { padding-right: 8px; background: var(--panel-2); }
  .body :global(.field label), .body :global(.num > span) { align-self: stretch; display: flex; align-items: center; background: var(--panel); }
  .body :global(.chk), .body :global(.press) { gap: 8px; padding: 0 8px; color: var(--text); background: none; }
  .body :global(.chk input) { width: 22px; height: 22px; }
  .body :global(.num b), .body :global(.num i) { flex: 1; padding: 0 8px; }
  /* a slider: its name and value over a full-width track */
  .body :global(.rng) { flex: none; flex-wrap: wrap; padding: 6px 8px; }
  .body :global(.rng > span) { flex: 1 0 100%; width: 100%; padding: 0; display: flex; justify-content: space-between; }
  .body :global(.rng input) { flex: 1 1 calc(100% - 44px); min-width: 0; height: 34px; margin: 0; }
  .body :global(.undos) { padding: 0; }
  .docked .body :global(.undos) { display: none; } /* the phone's Undo is on top; a field is put right by typing it again */
  .body :global(.undos button) { min-width: 44px; min-height: 40px; border: 0; border-radius: 0; background: none; color: var(--text); }
  .body :global(.undos button:disabled) { opacity: 0.35; }
  .body :global(:is(.hint, .err, .why, .warnline)) { padding: 4px 8px; font-size: 15px; }
</style>
