<script lang="ts">
  // The phone app's page: ONE registered screen, full-bleed, inside the safe area. The host app's tab bar picks
  // which (`app.showScreen`); the web tells the host which tabs exist (`screens.list`). No ribbon, no dockview.
  import { onMount } from 'svelte';
  import { capability, isNative } from '../lib/native';
  import { onShowScreen, screenList } from '../lib/screens';
  import { loadEngine } from '../lib/engine';
  import PhoneTabs from './PhoneTabs.svelte';
  import { bindShelf, rowsOf, samplesOf } from '../lib/native-shelf';
  import { shelf, loadShelf, forgetCave } from '../lib/shelf.svelte';
  import { openKept, openSample } from '../lib/caves';
  import { cave } from '../lib/cave.svelte';
  import { DEMOS } from '../lib/demos';
  import { startCave } from '../lib/files';
  import { currentGate, gateMessage } from '../lib/gates';

  const screens = screenList();
  let current = $state(screens[0]?.id ?? '');
  const Screen = $derived(screens.find((s) => s.id === current)?.component);
  let failed = $state('');
  const inApp = isNative();

  // The host's Caves tab: what the shelf keeps, plus the built-in samples; the host asks us to open, forget or start one.
  let creating = $state(false);
  let newName = $state('');
  let newUnit = $state<'ft' | 'm'>('ft');
  let newMessage = $state('');
  const bind = bindShelf({
    async open(id) {
      const problem = id.startsWith('sample:') ? await openSample(id.slice(7)) : await openKept(id);
      if (problem) failed = problem; // the host has already switched to the first screen
    },
    async forget(id) {
      const wasOpen = id !== '' && id === shelf.currentId;
      await forgetCave(id);
      if (wasOpen) { cave.hasCave = false; cave.name = ''; } // forgetting the open cave closes it: the gate locks again
    },
    create() { newName = ''; newMessage = ''; creating = true; },
  });
  const samples = samplesOf(DEMOS);
  const rows = $derived(rowsOf(shelf.records, cave.name ?? ''));
  $effect(() => bind.push(rows, samples));

  // The gate: until a cave is open nothing but the cave picker works. The host is told (`app.gate`) on every change
  // and once the host has said `app.info`; it locks its own tabs. When it opens, the first screen comes up.
  const gate = $derived(currentGate({ signedIn: true /* no sign-in yet */, caveOpen: cave.hasCave }));
  const locked = $derived(gate !== null);
  let wasLocked = true;
  function sendGate() { capability('app').send('gate', gateMessage(gate)); }
  $effect(() => {
    const now = locked;
    sendGate();
    if (wasLocked && !now && screens[0]) current = screens[0].id;
    wasLocked = now;
  });
  function cancelCreate() {
    creating = false;
    if (inApp && locked) capability('app').send('requestCaves', {}); // back to the host's Caves list
  }
  async function pick(id: string) {
    const problem = id.startsWith('sample:') ? await openSample(id.slice(7)) : await openKept(id);
    if (problem) failed = problem;
  }

  function start() {
    const r = startCave(newName, newUnit);
    if (r === null) return;
    if (!r.ok) { newMessage = r.message; return; }
    creating = false;
  }

  onMount(() => {
    const app = capability('app');
    const off = app.on((type, data) => {
      if (type === 'showScreen') { if (!locked) current = (data as { id: string }).id; }
      else if (type === 'info') sendGate();
    });
    // A screen asked to show another: switch, and tell the host so its tab row follows.
    const offShow = onShowScreen((id) => {
      if (!screens.some((x) => x.id === id) || id === current) return;
      current = id;
      app.send('screenChanged', { id });
    });
    capability('screens').send('list', screens.map((s) => ({ id: s.id, title: s.title, icon: s.icon })));
    if (!('structuredClone' in globalThis) || typeof WebAssembly !== 'object') {
      failed = "This device's browser engine is too old for CaveCAD. Update the system web view (Android System WebView, or iOS) and try again.";
      return () => { off(); offShow(); };
    }
    loadEngine().catch((e) => (failed = `Engine failed to load: ${String(e)}`));
    void loadShelf();
    return () => { off(); offShow(); bind.off(); };
  });
</script>

<div class="phone" class:inapp={inApp}>
  {#if !isNative() && !locked}<PhoneTabs {screens} {current} onPick={(id) => (current = id)} />{/if}
  <div class="screen">
    {#if locked}
      <div class="gate" data-gate={gate?.reason}>
        <h1>Pick a cave</h1>
        {#if failed}<p class="err" role="alert">{failed}</p>{/if}
        {#if inApp}
          <p>Open a cave to start. Choose one in Caves, or start a new cave.</p>
          <button class="big go" onclick={() => capability('app').send('requestCaves', {})}>Open Caves</button>
          <button class="big" onclick={() => { newName = ''; newMessage = ''; creating = true; }}>New cave</button>
        {:else}
          <p>Open a cave to start. Choose one below, or start a new cave.</p>
          <button class="big go" onclick={() => { newName = ''; newMessage = ''; creating = true; }}>New cave</button>
          <div class="list">
            {#if rows.length}<h3>Kept</h3>{/if}
            {#each rows as r (r.id)}
              <button class="item" onclick={() => pick(r.id)}><b>{r.name}</b><small>{r.subtitle}</small></button>
            {/each}
            <h3>Samples</h3>
            {#each samples as r (r.id)}
              <button class="item" onclick={() => pick(r.id)}><b>{r.name}</b><small>{r.subtitle}</small></button>
            {/each}
          </div>
        {/if}
      </div>
    {:else if failed}<p class="err">{failed}</p>
    {:else if Screen}<Screen />{/if}
  </div>
  {#if creating}
    <div class="veil" role="presentation">
      <div class="box" role="dialog" aria-modal="true" aria-label="New cave">
        <h2>New cave</h2>
        <input bind:value={newName} placeholder="Cave name" maxlength="80" />
        <div class="units">
          <label><input type="radio" bind:group={newUnit} value="ft" /> Feet</label>
          <label><input type="radio" bind:group={newUnit} value="m" /> Metres</label>
        </div>
        {#if newMessage}<p class="err" role="alert">{newMessage}</p>{/if}
        <div class="row">
          <button onclick={cancelCreate}>Cancel</button>
          <button class="go" onclick={start}>Start the cave</button>
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .phone { position: fixed; inset: 0; padding: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left); background: var(--bg); overflow: hidden; display: flex; flex-direction: column; touch-action: none; -webkit-user-select: none; user-select: none; -webkit-touch-callout: none; }
  .phone.inapp { padding-top: 0; } /* the app's own tab row already sits below the status bar */
  .veil { position: absolute; inset: 0; background: rgba(0, 0, 0, 0.5); display: grid; place-items: center; z-index: 50; }
  .box { width: min(360px, 90vw); background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: 12px; padding: 18px; display: flex; flex-direction: column; gap: 14px; -webkit-user-select: text; user-select: text; }
  .box h2 { margin: 0; font-size: 20px; }
  .box input:not([type='radio']) { font: inherit; font-size: 18px; min-height: 48px; padding: 8px 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel-2); color: var(--text); }
  .units { display: flex; gap: 24px; font-size: 17px; }
  .units label { display: flex; align-items: center; gap: 8px; min-height: 44px; }
  .row { display: flex; justify-content: flex-end; gap: 10px; }
  .row button { font: inherit; font-size: 17px; min-height: 48px; padding: 0 18px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel-2); color: var(--text); }
  .row button.go { background: var(--accent); border-color: var(--accent); color: #fff; }
  .screen { flex: 1; min-height: 0; position: relative; }
  .gate { position: absolute; inset: 0; overflow-y: auto; touch-action: pan-y; padding: 24px 20px; display: flex; flex-direction: column; gap: 12px; color: var(--text); }
  .gate h1 { margin: 0; font-size: 28px; }
  .gate p { margin: 0 0 8px; font-size: 17px; color: var(--muted, var(--text)); }
  .gate h3 { margin: 12px 0 0; font-size: 13px; text-transform: uppercase; opacity: 0.7; }
  .gate .list { display: flex; flex-direction: column; gap: 8px; }
  .big, .item { font: inherit; font-size: 18px; min-height: 56px; border: 1px solid var(--line); border-radius: 12px; background: var(--panel-2); color: var(--text); padding: 0 16px; }
  .big.go { background: var(--accent); border-color: var(--accent); color: #fff; }
  .item { display: flex; flex-direction: column; align-items: flex-start; justify-content: center; padding: 8px 16px; text-align: left; }
  .item small { opacity: 0.7; }
  .err { color: var(--danger); margin: 16px; }
</style>
