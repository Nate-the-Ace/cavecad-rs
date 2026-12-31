<script lang="ts">
  // Cave mode's status lines under the top bar (spec decisions 19 and 20): only what needs a look, never explanations.
  // - On the X1 phone, a shot another phone changed: "Ari changed A3 → A4" with Look (Previous shot) and Revert.
  // - A sync stop due (every 30 minutes): on the X1 phone "Sync stop due · 30 min since A12" with Sync; on another phone
  //   "Sync stop due · find Nathan".
  // - Apart, quietly in grey: "Apart · last synced 17:33 · syncs when you meet".
  // - This phone's holder or what they draw was changed: "Ari · Profile", for a few seconds.
  // - A meeting: what came across ("Synced with Ari · 12 in, 3 out"), for a few seconds.
  import { onDestroy, untrack } from 'svelte';
  import { RefreshCw } from '@lucide/svelte';
  import { peer, syncPeers, available as peerAvailable } from '../lib/peer-link.svelte';
  import { survey } from '../lib/survey.svelte';
  import { cave } from '../lib/cave.svelte';
  import { caveMode, crew } from '../lib/cave-mode.svelte';
  import { clockText, DRAW_NAME, minutesSince } from '../lib/cave-mode';
  import { syncStop, loadSyncStop, fullSync, due } from '../lib/sync-stop.svelte';
  import { phone } from '../lib/phone.svelte';
  import { flags, lookAt, revert, keepChange, shotAt } from '../lib/shot-review.svelte';

  let now = $state(Date.now());
  const clock = setInterval(() => (now = Date.now()), 20000);
  onDestroy(() => clearInterval(clock));

  $effect(() => {
    const t = caveMode.trip;
    untrack(() => {
      if (t && syncStop.trip !== t) loadSyncStop(t);
    });
  });
  // every linked phone holds what this one holds: that is a full sync
  $effect(() => {
    const same = peer.allSame && peer.links.length > 0;
    untrack(() => {
      if (same) fullSync(survey.standing || survey.state.from);
    });
  });

  // the meeting line shows for a while after each sync
  let met = $state('');
  let metTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const last = peer.last;
    untrack(() => {
      if (!last) return;
      met = last.replace(/ · [\d.]+ s$/, '');
      clearTimeout(metTimer);
      metTimer = setTimeout(() => (met = ''), 8000);
    });
  });
  onDestroy(() => clearTimeout(metTimer));

  // what this phone does changed mid-trip (the X1 device can set it): said for a while
  let part = $state('');
  let partTimer: ReturnType<typeof setTimeout> | undefined;
  let was: string | null = null; // null until first read
  $effect(() => {
    void cave.version;
    const me = crew(caveMode.trip).find((m) => m.caver === caveMode.holder);
    const text = me ? `${me.name} · ${me.draws.length ? me.draws.map((d) => DRAW_NAME[d]).join(' · ') : 'Photos and notes'}` : '';
    untrack(() => {
      if (was !== null && text && text !== was) {
        part = text;
        clearTimeout(partTimer);
        partTimer = setTimeout(() => (part = ''), 8000);
      }
      was = text;
    });
  });
  onDestroy(() => clearTimeout(partTimer));

  const radio = peerAvailable();
  const linked = $derived(peer.links.length > 0);
  const hub = $derived(peer.links.find((l) => l.role === 'hub')?.name ?? peer.links[0]?.name ?? '');
  // devices near each other sync by themselves, so on a phone the line speaks up only for a team that has been apart
  const isDue = $derived(due(now) && (!phone.on || (void cave.version, crew(caveMode.trip).length > 1)));
  const what = (id: string) => {
    const s = shotAt(id);
    return s ? (s.splay ? `${s.from} splay` : `${s.from} → ${s.to}`) : 'a shot';
  };
</script>

<div class="status">
  {#if caveMode.primary}
    {#each flags.list as f (f.shot)}
      <div class="row flag">
        <span>{f.by} changed {what(f.shot)}</span>
        <button onclick={() => lookAt(f)}>Look</button>
        <button onclick={() => revert(f)}>Revert</button>
        <button onclick={() => keepChange(f)}>Keep</button>
      </div>
    {/each}
  {/if}
  {#if isDue}
    <div class="row due">
      {#if caveMode.primary}
        <span>Sync stop due · {minutesSince(syncStop.at, now)} min since {syncStop.station || 'the start'}</span>
        {#if radio && !phone.on}<button onclick={syncPeers} disabled={!linked || peer.syncing}><RefreshCw size={16} /> {peer.syncing ? 'Syncing' : 'Sync'}</button>{/if}
      {:else}
        <span>Sync stop due · find {hub || 'the X1 phone'}</span>
      {/if}
    </div>
  {/if}
  {#if part}<div class="row flag"><span>{part}</span></div>{/if}
  {#if phone.on}
    <!-- syncing is not news on a phone -->
  {:else if met}
    <div class="row quiet">{met}</div>
  {:else if radio && peer.mode !== 'off' && !linked}
    <div class="row quiet">Apart · last synced {clockText(syncStop.at)} · syncs when you meet</div>
  {/if}
</div>

<style>
  .status { display: flex; flex-direction: column; flex: none; }
  .row { display: flex; align-items: center; gap: 6px; min-height: 34px; padding: 2px 8px; font-size: var(--p-font-small); border-bottom: 1px solid var(--line); }
  .row span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .row button { flex: none; min-height: 30px; padding: 0 10px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); font: inherit; display: inline-flex; align-items: center; gap: 4px; cursor: pointer; touch-action: manipulation; }
  .row button:disabled { opacity: 0.45; }
  .flag { background: color-mix(in srgb, var(--accent) 12%, var(--panel)); }
  .due { background: color-mix(in srgb, var(--warn) 18%, var(--panel)); color: var(--text); font-weight: 600; }
  .quiet { color: var(--muted); background: var(--panel); }
</style>
