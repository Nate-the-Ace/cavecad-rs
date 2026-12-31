<script lang="ts">
  // Previous shot on the phone (lib/shot-review.svelte.ts): the shot being looked at, its banner ("Shot 32 of 35",
  // Latest with the new shots' count), its reading outlined, From / To and a note, and the dock (Previous shot | Next
  // shot, or Latest shot on the newest). Nothing here removes a shot. A To station makes it a leg; no To (empty or `-`)
  // makes it a splay: that is the rule, so there is no Leg / Splay switch (Nathan, 2026-12-23).
  import { untrack } from 'svelte';
  import { ChevronLeft, ChevronRight, CornerDownLeft } from '@lucide/svelte';
  import { cave } from '../lib/cave.svelte';
  import { formatLength } from '../lib/units';
  import { angleText } from '../lib/notebook';
  import { review, tripShots, shotAt, previousShot, nextShot, latest, revise, setNote } from '../lib/shot-review.svelte';
  import { reviewBanner } from '../lib/shot-review';

  let { compact = false }: { compact?: boolean } = $props();

  const all = $derived.by(() => {
    void cave.version;
    return tripShots();
  });
  const shot = $derived.by(() => {
    void cave.version;
    return shotAt(review.shot);
  });
  const banner = $derived(reviewBanner(all, review.shot, review.had));
  const newest = $derived(all.length > 0 && all[all.length - 1] === review.shot);

  // the fields follow the shot shown; a typed value is written when the field is left
  let from = $state('');
  let to = $state('');
  let note = $state('');
  $effect(() => {
    const s = shot;
    untrack(() => {
      from = s?.from ?? '';
      to = s?.splay ? '' : (s?.to ?? '');
      note = s?.note ?? '';
    });
  });
  // a To station makes a leg; none (empty or `-`) makes a splay
  const leg = $derived(!!to.trim() && to.trim() !== '-');
  function names() {
    if (!shot) return;
    const t = leg ? to.trim() : '';
    if (from.trim() === shot.from && (leg ? t === shot.to && !shot.splay : shot.splay)) return;
    if (!revise(from, t)) {
      from = shot.from;
      to = shot.splay ? '' : shot.to;
    }
  }
  const enter = (e: KeyboardEvent) => e.key === 'Enter' && (e.currentTarget as HTMLInputElement).blur();
  const deg = (v: number | null | undefined) => (v == null ? '—' : `${angleText(+v.toFixed(1))}°`);
</script>

{#if shot}
  <div class="rv" class:compact>
    <div class="banner">
      <b>{banner.text}</b><span>{shot.splay ? `${shot.from} splay` : `${shot.from} → ${shot.to}`}</span>
      <button class="latest" onclick={latest}><CornerDownLeft size={16} /> Latest{banner.fresh ? ` · ${banner.fresh} new` : ''}</button>
    </div>
    <div class="reading">
      <div><b>{shot.distance == null ? '—' : formatLength(shot.distance, cave.units, 2)}</b><span>Tape</span></div>
      <div><b>{deg(shot.azimuth)}</b><span>Compass</span></div>
      <div><b>{deg(shot.inclination)}</b><span>Clino</span></div>
    </div>
    <div class="row">
      <label class="nm"><span>From</span><input value={from} oninput={(e) => (from = e.currentTarget.value)} onchange={names} onkeydown={enter} maxlength="40" autocapitalize="characters" autocomplete="off" spellcheck="false" /></label>
      <label class="nm"><span>To</span><input value={to} placeholder="splay" oninput={(e) => (to = e.currentTarget.value)} onchange={names} onkeydown={enter} maxlength="40" autocapitalize="characters" autocomplete="off" spellcheck="false" /></label>
      <span class="kind">{leg ? 'Leg' : 'Splay'}</span>
    </div>
    <div class="row">
      <input class="note" value={note} placeholder="Note" oninput={(e) => (note = e.currentTarget.value)} onchange={() => setNote(note)} onkeydown={enter} aria-label="Note" />
    </div>
    {#if review.error}<p class="warn">{review.error}</p>{/if}
    <div class="dock">
      <button onclick={previousShot} disabled={all[0] === review.shot}><ChevronLeft size={18} /> Previous shot</button>
      <button class="go" onclick={nextShot}>{newest ? 'Latest shot' : 'Next shot'}<ChevronRight size={18} /></button>
    </div>
  </div>
{/if}

<style>
  .rv { display: flex; flex-direction: column; gap: 6px; }
  .banner { display: flex; align-items: center; gap: 8px; padding: 6px 8px; border-radius: var(--p-radius); background: color-mix(in srgb, var(--accent) 14%, transparent); font-size: var(--p-font-small); }
  .banner span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--muted); }
  .latest { flex: none; min-height: 30px; padding: 0 8px; border: 1px solid var(--accent); border-radius: var(--p-radius); background: none; color: var(--accent); font: inherit; display: inline-flex; align-items: center; gap: 4px; cursor: pointer; }
  .reading { display: grid; grid-template-columns: repeat(3, 1fr); gap: var(--p-gap); }
  .reading div { display: flex; flex-direction: column; align-items: center; padding: 4px 0; border: 1px solid var(--accent); border-radius: var(--p-radius); background: var(--panel-2); }
  .reading b { font-size: 20px; }
  .reading span { font-size: var(--small, 11px); color: var(--muted); text-transform: uppercase; letter-spacing: 0.04em; }
  .row { display: flex; gap: var(--p-gap); align-items: center; }
  .nm { flex: 1; display: flex; align-items: center; gap: 4px; min-width: 0; }
  .nm span { font-size: var(--p-font-small); color: var(--muted); }
  input { font: inherit; font-size: 16px; min-height: var(--p-row); padding: 0 8px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); box-sizing: border-box; min-width: 0; flex: 1; }
  input:disabled { opacity: 0.45; }
  .kind { flex: none; min-width: 40px; font-size: var(--p-font-small); color: var(--accent); }
  .warn { margin: 0; color: var(--warn); font-size: var(--p-font-small); }
  .dock { display: flex; gap: var(--p-gap); }
  .dock button { flex: 1; min-height: var(--p-hit); display: inline-flex; align-items: center; justify-content: center; gap: 4px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); font: inherit; cursor: pointer; touch-action: manipulation; }
  .dock button:disabled { opacity: 0.45; }
  .dock .go { background: var(--accent); border-color: var(--accent); color: var(--on-accent, #fff); font-weight: 600; }
  .compact .reading b { font-size: 17px; }
</style>
