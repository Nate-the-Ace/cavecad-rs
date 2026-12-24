<!--
  SPIKE (2026-12-23): the peer link test screen. Debug only, never shipped UI: built only with VITE_PEER_SPIKE=1
  (main.ts mounts this instead of the app). One throwaway test cave on this phone, kept in localStorage; Hub or Join
  over Bluetooth LE (tauri-plugin-peer-link); a dummy op (a notebook shot named after this phone) every N seconds; the
  log is for the field tests in apps/desktop/src-tauri/plugins/tauri-plugin-peer-link/README.md.
-->
<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { Radio, Search, Square, Plus, Play, Pause, Copy, Share2, RotateCcw, Trash2, Bluetooth, RefreshCw } from '@lucide/svelte';
  import { engine, loadEngine } from '../engine';
  import { peerLink } from '../desktop';
  import { PeerExchange, type LinkStats, type Meeting } from './exchange';

  const KEY = 'cavecad.peerSpike.v1';
  const MEETINGS = 'cavecad.peerSpike.meetings.v1';
  type Kept = { cave: string; ops: string; tag: string; n: number };
  /** Each meeting's catch-up (newest first) and when this phone last synced with each other phone (by tag). */
  let meetings = $state<Meeting[]>([]);
  let lastSync = $state<Record<string, number>>({});
  /** Low-power advertising and scanning while phones are apart (Android; iOS picks its own). */
  let saver = $state(false);
  /** Push ops as they are made (on hold: off by default; the instruments phone's Sync moves them). */
  let live = $state(false);
  let bulk = $state(200);
  /** When a client's scan found each hub (link id), for discovery-to-done. */
  const found = new Map<string, number>();
  function keepMeetings() {
    try {
      localStorage.setItem(MEETINGS, JSON.stringify({ meetings: meetings.slice(0, 50), lastSync }));
    } catch {
      /* storage unavailable: kept for this run only */
    }
  }
  function readMeetings() {
    try {
      const k = JSON.parse(localStorage.getItem(MEETINGS) ?? 'null') as { meetings: Meeting[]; lastSync: Record<string, number> } | null;
      if (k) ((meetings = k.meetings), (lastSync = k.lastSync));
    } catch {
      /* nothing kept */
    }
  }
  const ago = (t: number) => {
    const m = (now - t) / 60000;
    return m < 1 ? `${Math.round(m * 60)} s ago` : `${m.toFixed(m < 10 ? 1 : 0)} min ago`;
  };

  let linkState = $state('idle');
  let detail = $state('');
  let mode = $state<'off' | 'hub' | 'client'>('off');
  let links = $state<LinkStats[]>([]);
  let shots = $state(0);
  let mine = $state(0);
  let held = $state(0);
  let cave = $state('');
  let tag = $state('');
  let every = $state(10);
  let auto = $state(false);
  let error = $state('');
  let lines = $state<string[]>([]);
  /** Every linked phone holds exactly this phone's ops (the sync stop's tick), and since when. */
  let allSame = $state(false);
  let allSameNote = $state('');
  let now = $state(Date.now());
  let ex: PeerExchange | null = null;
  let n = 0;
  let pingN = 0;
  let timers: ReturnType<typeof setInterval>[] = [];
  let autoTimer: ReturnType<typeof setInterval> | null = null;
  let saveTimer: ReturnType<typeof setTimeout> | null = null;
  const t0 = Date.now();

  const stamp = (at = Date.now()) => new Date(at).toISOString().slice(11, 23);
  function log(s: string, at = Date.now()) {
    lines.push(`${stamp(at)} ${s}`);
    if (lines.length > 4000) lines.splice(0, lines.length - 4000);
  }

  function read(): Kept | null {
    try {
      const k = localStorage.getItem(KEY);
      return k ? (JSON.parse(k) as Kept) : null;
    } catch {
      return null;
    }
  }
  function keep() {
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      try {
        localStorage.setItem(KEY, JSON.stringify({ cave, ops: engine.syncSnapshot(), tag, n } satisfies Kept));
      } catch (e) {
        log(`could not keep the test cave: ${e}`);
      }
    }, 1500);
  }

  const trip = () => engine.notebookTrips()[0]?.id ?? '';
  function count() {
    const page = trip() ? engine.notebookPage(trip()) : null;
    shots = page?.totals.shots ?? 0;
    mine = new Set((page?.rows ?? []).filter((r) => r.station && r.label.startsWith(tag)).map((r) => r.station)).size;
    held = ex?.store.size ?? 0;
  }

  function freshCave() {
    engine.newCave('Peer link test', 'Link trip', 'm');
    cave = `T${Math.random().toString(36).slice(2, 8).toUpperCase()}`;
    n = 0;
    makeExchange();
    log(`new test cave ${cave}`);
    keep();
    count();
  }

  function makeExchange() {
    ex = new PeerExchange({
      engine: { outbox: engine.syncOutbox, apply: engine.syncApply, snapshot: engine.syncSnapshot, load: engine.syncLoad },
      cave,
      tag,
      onMeeting: (m) => {
        meetings = [m, ...meetings].slice(0, 50);
        lastSync = { ...lastSync, [m.peer]: m.at };
        keepMeetings();
      },
      send: (link, text) => {
        peerLink('send', { link, text }).catch((e) => log(`send failed: ${e}`));
      },
      onCave: (id) => {
        cave = id;
        keep();
      },
      changed: () => {
        keep();
        count();
      },
      log,
      live,
    });
  }

  /** The instruments phone's Sync: swap what each linked phone lacks, both ways. */
  function syncNow() {
    if (!ex || !ex.links.size) return log('sync: no phone linked');
    ex.syncNow();
  }

  $effect(() => {
    if (ex) ex.live = live;
  });

  /** One dummy op: a shot from this phone's last station to its next (`<tag>0` → `<tag>1` → ...). */
  function makeOp() {
    const t = trip();
    if (!t) return log('no trip in the test cave');
    const r = engine.notebookAddShot(t, `${tag}${n}`, `${tag}${n + 1}`, false);
    if (r.startsWith('error')) return log(`dummy op failed: ${r}`);
    n += 1;
    const took = ex?.flush() ?? 0;
    log(`made ${tag}${n} (${took} ops${live ? `, pushed to ${links.filter((l) => l.caughtUp).length} link(s)` : ', held for Sync'})`);
    keep();
    count();
  }

  /** Many dummy ops at once: the work of a phone apart for an hour, to time a catch-up. */
  function makeMany() {
    const t = trip();
    if (!t) return log('no trip in the test cave');
    const count0 = Math.max(1, Math.min(5000, bulk));
    const t0 = performance.now();
    for (let i = 0; i < count0; i++) {
      if (engine.notebookAddShot(t, `${tag}${n}`, `${tag}${n + 1}`, false).startsWith('error')) break;
      n += 1;
    }
    const took = ex?.flush() ?? 0;
    log(`made ${count0} shots in ${(performance.now() - t0).toFixed(0)} ms (${took} ops${live ? `, pushed to ${links.filter((l) => l.caughtUp).length} link(s)` : ', held for Sync'})`);
    keep();
    count();
  }

  function setAuto(on: boolean) {
    auto = on;
    if (autoTimer) clearInterval(autoTimer);
    autoTimer = on ? setInterval(makeOp, Math.max(1, every) * 1000) : null;
    log(on ? `dummy op every ${every} s` : 'dummy ops stopped');
  }

  async function start(as: 'hub' | 'client') {
    error = '';
    try {
      await peerLink('stop');
      for (const l of ex?.links.keys() ?? []) ex?.linkDown(l, 'restart');
      if (as === 'hub') await peerLink('startHub', { name: `CaveCAD ${tag}`, saver });
      else await peerLink('join', { saver });
      mode = as;
      log(`started as ${as}${saver ? ' (saver)' : ''}`);
    } catch (e) {
      error = String(e);
      log(`start ${as} failed: ${e}`);
    }
  }

  async function stop() {
    await peerLink('stop').catch((e) => log(`stop failed: ${e}`));
    for (const l of [...(ex?.links.keys() ?? [])]) ex?.linkDown(l, 'stopped here');
    mode = 'off';
    log('stopped');
  }

  async function poll() {
    let r: { state: string; events: Record<string, unknown>[] };
    try {
      r = (await peerLink('poll')) as typeof r;
    } catch (e) {
      error = String(e);
      return;
    }
    for (const e of r.events) {
      const at = Number(e.at) || Date.now();
      const link = String(e.link ?? '');
      switch (e.e) {
        case 'state':
          linkState = String(e.state);
          detail = String(e.detail ?? '');
          log(`state ${linkState} ${detail}`, at);
          break;
        case 'found':
          found.set(link, at);
          log(`found ${link} rssi ${e.rssi}`, at);
          break;
        case 'up':
          log(`native up ${link} as ${e.role} mtu ${e.mtu}`, at);
          ex?.linkUp(link, e.role === 'hub' ? 'hub' : 'client', found.get(link) ?? null);
          found.delete(link);
          break;
        case 'down':
          log(`native down ${link}: ${e.reason}`, at);
          ex?.linkDown(link, String(e.reason));
          break;
        case 'msg':
          ex?.receive(link, String(e.text));
          break;
        case 'rssi':
          ex?.setRssi(link, Number(e.rssi));
          break;
        case 'log':
          log(`native: ${e.text}`, at);
          break;
      }
    }
    linkState = r.state;
    links = ex ? [...ex.links.values()].map((l) => ({ ...l })) : [];
    const all = ex?.allSame() ?? false;
    if (all && !allSame && ex) {
      const first = Math.min(...[...ex.links.values()].map((l) => l.foundAt ?? l.upAt));
      allSameNote = `${ex.links.size} phone(s), ${((Date.now() - first) / 1000).toFixed(1)} s after the first link`;
      log(`every phone has everything: ${allSameNote}, ${ex.store.size} ops`);
    }
    allSame = all;
  }

  function tick() {
    now = Date.now();
    if (!ex || mode === 'off') return;
    pingN += 1;
    ex.ping(pingN);
    if (mode === 'client') peerLink('readRssi').catch(() => {});
    // the RSSI and the silence on each link, every 10 s, for the range walk
    if (pingN % 5 === 0)
      for (const l of ex.links.values()) log(`link ${l.id.slice(0, 8)} rssi ${l.rssi ?? '-'} peer ${l.peerRssi ?? '-'} silent ${((now - l.lastHeard) / 1000).toFixed(1)} s sent ${l.opsSent} got ${l.opsReceived}`);
    if (pingN % 150 === 0) battery();
  }

  async function battery() {
    const nav = navigator as unknown as { getBattery?: () => Promise<{ level: number; charging: boolean }> };
    if (!nav.getBattery) return log('battery: not readable here (note it by hand)');
    const b = await nav.getBattery();
    log(`battery ${(b.level * 100).toFixed(0)}%${b.charging ? ' charging' : ''}`);
  }

  // The X1 beside the peer link (field test 5): the instruments' own Bluetooth (btleplug, through the app's
  // navigator.bluetooth stand-in) connects to the X1's UART and counts what it sends while the peer link runs.
  const NUS = '6e400001-b5a3-f393-e0a9-e50e24dcca9e';
  const NUS_TX = '6e400003-b5a3-f393-e0a9-e50e24dcca9e';
  let x1 = $state('');
  let x1Frames = $state(0);
  type Ch = { startNotifications(): Promise<unknown>; addEventListener(t: string, l: () => void): void };
  type Dev = { name?: string; gatt?: { connect(): Promise<{ getPrimaryService(u: string): Promise<{ getCharacteristic(u: string): Promise<Ch> }> }> }; addEventListener(t: string, l: () => void): void };
  async function connectX1() {
    const bt = (navigator as unknown as { bluetooth?: { requestDevice(o: unknown): Promise<Dev> } }).bluetooth;
    if (!bt) return log('no instrument Bluetooth here');
    try {
      const d = await bt.requestDevice({ acceptAllDevices: true, optionalServices: [NUS] });
      d.addEventListener('gattserverdisconnected', () => {
        x1 = 'lost';
        log(`X1 ${d.name ?? ''} disconnected`);
      });
      const g = await d.gatt!.connect();
      const ch = await (await g.getPrimaryService(NUS)).getCharacteristic(NUS_TX);
      ch.addEventListener('characteristicvaluechanged', () => {
        x1Frames += 1;
        log(`X1 frame ${x1Frames}`);
      });
      await ch.startNotifications();
      x1 = d.name ?? 'connected';
      log(`X1 ${x1} connected beside the peer link`);
    } catch (e) {
      log(`X1: ${e}`);
    }
  }

  function logText() {
    return [`CaveCAD peer link log, phone ${tag}, cave ${cave}, started ${new Date(t0).toISOString()}`, `${navigator.userAgent}`, ...lines].join('\n');
  }
  async function copyLog() {
    try {
      await navigator.clipboard.writeText(logText());
      log('log copied');
    } catch (e) {
      log(`copy failed: ${e}`);
    }
  }
  async function shareLog() {
    const file = new File([logText()], `peerlink-${tag}-${new Date().toISOString().slice(0, 16).replace(/[:T]/g, '')}.txt`, { type: 'text/plain' });
    try {
      if (navigator.canShare?.({ files: [file] })) await navigator.share({ files: [file] });
      else await navigator.share({ text: logText() });
    } catch (e) {
      log(`share failed: ${e}; use Copy`);
    }
  }

  onMount(async () => {
    readMeetings();
    await loadEngine();
    const k = read();
    tag = k?.tag || String.fromCharCode(65 + Math.floor(Math.random() * 26)) + String.fromCharCode(65 + Math.floor(Math.random() * 26));
    if (k && !engine.syncLoad(k.ops).startsWith('error')) {
      cave = k.cave;
      n = k.n;
      makeExchange();
      log(`kept test cave ${cave} opened`);
      count();
    } else freshCave();
    log(`phone ${tag}`);
    void battery();
    timers.push(setInterval(poll, 200), setInterval(tick, 2000));
  });

  onDestroy(() => {
    for (const t of timers) clearInterval(t);
    if (autoTimer) clearInterval(autoTimer);
  });

  const age = (l: LinkStats) => ((now - l.lastHeard) / 1000).toFixed(1);
</script>

<main class="spike">
  <header>
    <strong>Peer link test</strong>
    <span class="dim">phone {tag} · cave {cave}</span>
  </header>

  <section class="row">
    <button class:on={mode === 'hub'} onclick={() => start('hub')}><Radio size={16} /> Hub</button>
    <button class:on={mode === 'client'} onclick={() => start('client')}><Search size={16} /> Join</button>
    <button onclick={stop}><Square size={16} /> Stop</button>
    <button disabled={mode !== 'hub' || !links.length} onclick={syncNow}><RefreshCw size={16} /> Sync</button>
    <label><input type="checkbox" bind:checked={saver} /> saver</label>
    <label><input type="checkbox" bind:checked={live} /> live</label>
  </section>

  <section class="status">
    <div>Link: <b>{linkState}</b> {detail}</div>
    {#if error}<div class="err">{error}</div>{/if}
    <div>Shots {shots} · my stations {mine} · ops held {held}</div>
    {#if allSame}<div class="ok">Every phone has everything · {allSameNote}</div>{/if}
  </section>

  <table>
    <thead><tr><th>Peer</th><th>Role</th><th>RSSI</th><th>Peer RSSI</th><th>Sent</th><th>Got</th><th>Silent</th><th>Same</th></tr></thead>
    <tbody>
      {#each links as l (l.id)}
        <tr>
          <td>{l.peerTag || l.id.slice(0, 8)}{l.caughtUp ? '' : ' …'}</td>
          <td>{l.role}</td>
          <td>{l.rssi ?? '-'}</td>
          <td>{l.peerRssi ?? '-'}</td>
          <td>{l.opsSent}</td>
          <td>{l.opsReceived}</td>
          <td>{age(l)} s</td>
          <td>{l.same ? 'yes' : 'no'}</td>
        </tr>
      {:else}
        <tr><td colspan="8" class="dim">no link</td></tr>
      {/each}
    </tbody>
  </table>

  <section class="row">
    <button onclick={makeOp}><Plus size={16} /> Op</button>
    <label>every <input type="number" min="1" max="600" bind:value={every} /> s</label>
    <button class:on={auto} onclick={() => setAuto(!auto)}>{#if auto}<Pause size={16} /> Stop ops{:else}<Play size={16} /> Auto ops{/if}</button>
    <button onclick={makeMany}><Plus size={16} /> Many</button>
    <input type="number" min="1" max="5000" bind:value={bulk} />
  </section>

  <section class="meet">
    {#each Object.entries(lastSync) as [peer, at] (peer)}
      <div>Last synced with {peer} {ago(at)}</div>
    {/each}
    {#each meetings.slice(0, 6) as m (m.at + m.link)}
      <div class="dim">{new Date(m.at).toLocaleTimeString()} {m.peer}: in {m.opsIn} ops / {(m.bytesIn / 1024).toFixed(1)} kB, out {m.opsOut} / {(m.bytesOut / 1024).toFixed(1)} kB, {m.seconds.toFixed(1)} s{m.fromFound === null ? '' : ` (${m.fromFound.toFixed(1)} s from found)`}</div>
    {/each}
  </section>

  <section class="row">
    <button onclick={copyLog}><Copy size={16} /> Copy log</button>
    <button onclick={shareLog}><Share2 size={16} /> Share log</button>
    <button onclick={() => (lines = [])}><Trash2 size={16} /> Clear</button>
    <button onclick={freshCave}><RotateCcw size={16} /> New cave</button>
    <button onclick={connectX1}><Bluetooth size={16} /> X1</button>
    {#if x1}<span class="dim">X1 {x1} · {x1Frames} frames</span>{/if}
  </section>

  <pre class="log">{lines.slice(-200).join('\n')}</pre>
</main>

<style>
  .spike {
    position: fixed;
    inset: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: calc(env(safe-area-inset-top) + 8px) 10px calc(env(safe-area-inset-bottom) + 8px);
    font: 14px/1.35 system-ui, sans-serif;
    background: var(--bg, #111);
    color: var(--fg, #eee);
    overflow: hidden;
  }
  header {
    display: flex;
    gap: 8px;
    align-items: baseline;
    flex-wrap: wrap;
  }
  .dim {
    opacity: 0.6;
  }
  .row {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    align-items: center;
  }
  button {
    display: inline-flex;
    gap: 4px;
    align-items: center;
    padding: 8px 10px;
    border-radius: 6px;
    border: 1px solid #555;
    background: #222;
    color: inherit;
    font: inherit;
  }
  button.on {
    background: #2a5d9f;
    border-color: #4b8be0;
  }
  input {
    width: 4em;
    font: inherit;
  }
  .meet {
    font-size: 12px;
    max-height: 9em;
    overflow: auto;
  }
  .ok {
    color: #7d7;
    font-weight: 600;
  }
  .err {
    color: #f77;
  }
  table {
    border-collapse: collapse;
    font-size: 13px;
  }
  th,
  td {
    text-align: left;
    padding: 2px 6px;
    border-bottom: 1px solid #333;
  }
  .log {
    flex: 1;
    min-height: 0;
    overflow: auto;
    margin: 0;
    font: 11px/1.3 ui-monospace, monospace;
    white-space: pre-wrap;
    background: #000;
    padding: 6px;
    border-radius: 4px;
  }
</style>
