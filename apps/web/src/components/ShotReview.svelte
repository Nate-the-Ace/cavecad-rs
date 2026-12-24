<script lang="ts">
  // Previous shot on the phone (lib/shot-review.svelte.ts): the shot being looked at, its banner ("Shot 32 of 35",
  // Latest with the new shots' count), its reading outlined, From / To, Leg / Splay and a note, and the dock (Previous
  // shot | Next shot, or Latest shot on the newest). Nothing here removes a shot.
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
  let leg = $state(true);
  $effect(() => {
    const s = shot;
    untrack(() => {
      from = s?.from ?? '';
      to = s?.splay ? '' : (s?.to ?? '');
      note = s?.note ?? '';
      leg = !s?.splay;
    });
  });
  function names() {
    if (!shot) return;
    if (from.trim() === shot.from && (leg ? to.trim() === shot.to && !shot.splay : shot.splay)) return;
    if (leg && !to.trim()) return; // a leg waits for its To
    if (!revise(from, leg ? to : '')) {
      from = shot.from;
      to = shot.splay ? '' : shot.to;
    }
  }
  function kind(asLeg: boolean) {
    leg = asLeg;
    if (!asLeg) {
      to = '';
      names();
    } else if (to.trim()) names();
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
      <label class="nm"><span>To</span><input value={to} oninput={(e) => (to = e.currentTarget.value)} onchange={names} onkeydown={enter} disabled={!leg} maxlength="40" autocapitalize="characters" autocomplete="off" spellcheck="false" /></label>
    </div>
    <div class="row">
      <div class="seg" role="group" aria-label="Leg or splay">
        <button class:on={leg} aria-pressed={leg} onclick={() => kind(true)}>Leg</button>
        <button class:on={!leg} aria-pressed={!leg} onclick={() => kind(false)}>Splay</button>
      </div>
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
  .reading span { font-size: 11px; color: var(--muted); text-transform: uppercase; letter-spacing: 0.04em; }
  .row { display: flex; gap: var(--p-gap); align-items: center; }
  .nm { flex: 1; display: flex; align-items: center; gap: 4px; min-width: 0; }
  .nm span { font-size: var(--p-font-small); color: var(--muted); }
  input { font: inherit; font-size: 16px; min-height: var(--p-row); padding: 0 8px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); box-sizing: border-box; min-width: 0; flex: 1; }
  input:disabled { opacity: 0.45; }
  .seg { display: flex; flex: none; }
  .seg button { min-height: var(--p-row); padding: 0 12px; border: 1px solid var(--line); background: var(--panel-2); color: var(--text); font: inherit; cursor: pointer; }
  .seg button:first-child { border-radius: var(--p-radius) 0 0 var(--p-radius); }
  .seg button:last-child { border-radius: 0 var(--p-radius) var(--p-radius) 0; border-left: 0; }
  .seg button.on { border-color: var(--accent); color: var(--accent); background: var(--accent-bg, var(--panel-2)); }
  .warn { margin: 0; color: var(--warn); font-size: var(--p-font-small); }
  .dock { display: flex; gap: var(--p-gap); }
  .dock button { flex: 1; min-height: var(--p-hit); display: inline-flex; align-items: center; justify-content: center; gap: 4px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); font: inherit; cursor: pointer; touch-action: manipulation; }
  .dock button:disabled { opacity: 0.45; }
  .dock .go { background: var(--accent); border-color: var(--accent); color: var(--on-accent, #fff); font-weight: 600; }
  .compact .reading b { font-size: 17px; }
</style>
