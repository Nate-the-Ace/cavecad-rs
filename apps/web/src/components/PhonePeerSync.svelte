<script lang="ts">
  // Phone-to-phone sync (lib/peer-link.svelte.ts): a button in the phone's top bar, and its sheet. The instruments
  // phone opens the link and taps Sync; the other phones Join. Native phone app only.
  import { phone } from '../lib/phone.svelte';
  import { onDestroy } from 'svelte';
  import { ArrowLeftRight, Check, Plus, Radio, RefreshCw, Search, Square } from '@lucide/svelte';
  import { peer, startPeer, stopPeer, syncPeers, ago, giveTo, rolesChanged, tripHere } from '../lib/peer-link.svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { caveMode, setKept } from '../lib/cave-mode.svelte';
  import { engine } from '../lib/engine';
  import PhoneRole from './PhoneRole.svelte';

  let open = $state(false);
  let now = $state(Date.now());
  const clock = setInterval(() => (now = Date.now()), 15000);
  onDestroy(() => clearInterval(clock));

  const linked = $derived(peer.links.length);
  const status = $derived(
    peer.mode === 'off'
      ? 'Off'
      : linked
        ? `Linked to ${linked} phone${linked === 1 ? '' : 's'}`
        : peer.mode === 'hub'
          ? 'Waiting for phones'
          : peer.state === 'connecting'
            ? `Connecting to ${peer.detail || 'the instruments phone'}`
            : 'Looking for the instruments phone',
  );

  const here = phone.on ? 'This phone' : 'This iPad';
  const trip = $derived(tripHere());
  let adding = $state('');
  function addMember(e: Event) {
    e.preventDefault();
    const n = adding.trim();
    if (!n) return;
    const r = engine.tripAddMember(trip, n);
    if (r.startsWith('error')) return void (peer.error = r.replace(/^error: /, ''));
    adding = '';
    changed();
    rolesChanged();
  }
</script>

<button class="sync" class:on={peer.mode !== 'off'} class:linked={linked > 0} aria-label="Phone sync: {status}" title="Phone sync" onclick={() => (open = true)}>
  <ArrowLeftRight size={18} />{#if linked}<span class="n">{linked}</span>{/if}
</button>

{#if open}
  <div class="veil" role="presentation" onclick={() => (open = false)}></div>
  <div class="sheet" class:mid={!phone.on} role="dialog" aria-label="Phone sync">
    <header><b>Phone sync</b><button class="done" onclick={() => (open = false)}>Done</button></header>
    <div class="row">
      <button class:on={peer.mode === 'hub'} onclick={() => startPeer('hub')} disabled={!cave.hasCave}><Radio size={18} /> Instruments phone</button>
      <button class:on={peer.mode === 'client'} onclick={() => startPeer('client')} disabled={!cave.hasCave}><Search size={18} /> Join</button>
      {#if peer.mode !== 'off'}<button class="stop" onclick={stopPeer} aria-label="Stop"><Square size={18} /></button>{/if}
    </div>
    <p class="line">{status}</p>
    {#if peer.error}<p class="line warn">{peer.error}</p>{/if}
    {#if peer.mode === 'hub'}
      <button class="go" onclick={syncPeers} disabled={!linked || peer.syncing}><RefreshCw size={18} /> {peer.syncing ? 'Syncing' : 'Sync'}</button>
    {/if}
    {#if linked && peer.allSame}<p class="line ok"><Check size={16} /> Every phone up to date</p>{/if}
    <div class="list">
      {#if trip && peer.mode !== 'off'}
        <div class="entry"><b>{here}</b></div>
        <PhoneRole name={here} holder={caveMode.holder} {trip} onhold={(c) => setKept({ holder: c })} />
      {/if}
      {#each peer.links as l (l.id)}
        <div class="entry">
          <b>{l.name}</b>
          <span>{#if l.same}<Check size={14} />{/if} synced {ago(peer.lastSync[l.name] ?? l.syncedAt, now)}</span>
        </div>
        {#if trip && peer.mode === 'hub'}<PhoneRole name={l.name} holder={l.holder} {trip} disabled={!l.caughtUp} onhold={(c) => giveTo(l.id, c)} />{/if}
      {/each}
    </div>
    {#if trip && peer.mode === 'hub'}
      <form class="add" onsubmit={addMember}>
        <input bind:value={adding} placeholder="Add a caver" aria-label="Add a caver" autocapitalize="words" autocomplete="off" />
        <button type="submit" disabled={!adding.trim()} aria-label="Add"><Plus size={18} /></button>
      </form>
    {/if}
    {#if peer.last}<p class="line">{peer.last}</p>{/if}
  </div>
{/if}

<style>
  .sync { position: relative; flex: none; display: inline-flex; align-items: center; justify-content: center; width: var(--p-row, 40px); min-height: var(--p-row, 40px); padding: 0; border: 1px solid var(--line); border-radius: var(--p-radius, 8px); background: var(--panel-2); color: var(--muted); cursor: pointer; touch-action: manipulation; }
  .sync.on { color: var(--text); }
  .sync.linked { color: var(--accent); border-color: var(--accent); }
  .n { position: absolute; top: 1px; right: 3px; font-size: 10px; font-weight: 700; }
  .veil { position: fixed; inset: 0; z-index: 50; background: rgba(0, 0, 0, 0.4); }
  .sheet {
    position: fixed; left: 0; right: 0; bottom: 0; z-index: 51; max-height: 75vh; display: flex; flex-direction: column; gap: var(--p-gap);
    padding: var(--p-pad) var(--p-pad) calc(var(--p-pad) + env(safe-area-inset-bottom)); box-sizing: border-box;
    background: var(--panel); color: var(--text); border-top: 1px solid var(--line); border-radius: var(--p-radius) var(--p-radius) 0 0;
  }
  .sheet.mid { left: 50%; right: auto; top: 50%; bottom: auto; transform: translate(-50%, -50%); width: min(560px, calc(100% - 24px)); padding-bottom: var(--p-pad); border: 1px solid var(--line); border-radius: 0; } /* the iPad: in the middle */
  header { display: flex; align-items: center; justify-content: space-between; padding-left: 4px; flex: none; }
  .row { display: flex; gap: var(--p-gap); align-items: center; flex: none; }
  .row > * { flex: 1 1 0; min-width: 0; }
  .row > .stop { flex: 0 0 var(--p-row, 40px); }
  .sheet button { font: inherit; min-height: var(--p-row); padding: 0 8px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); box-sizing: border-box; display: inline-flex; align-items: center; justify-content: center; gap: 4px; cursor: pointer; touch-action: manipulation; white-space: nowrap; overflow: hidden; }
  .sheet button:disabled { opacity: 0.45; cursor: default; }
  .sheet button.on { border-color: var(--accent); color: var(--accent); }
  .done { flex: none; min-width: 72px; background: var(--accent) !important; border-color: var(--accent) !important; color: var(--on-accent, #fff) !important; font-weight: 600; }
  .go { flex: none; background: var(--accent) !important; border-color: var(--accent) !important; color: var(--on-accent, #fff) !important; font-weight: 600; }
  .line { margin: 0; font-size: var(--p-font-small); color: var(--muted); display: flex; align-items: center; gap: 4px; flex: none; }
  .line.warn { color: var(--warn); }
  .line.ok { color: var(--accent); }
  .list { overflow-y: auto; touch-action: pan-y; }
  .add { display: flex; flex: none; }
  .add input { flex: 1; min-width: 0; min-height: 44px; padding: 0 8px; border: 1px solid var(--line); border-right: 0; border-radius: 0; background: var(--panel-2); color: var(--text); font: inherit; font-size: 16px; box-sizing: border-box; }
  .entry { display: flex; justify-content: space-between; gap: 8px; padding: 8px 2px 4px; font-size: var(--p-font-small); }
  .entry span { color: var(--muted); display: inline-flex; align-items: center; gap: 4px; }
</style>
