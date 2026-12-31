<script lang="ts">
  // User window > Options > Files (desktop computer only): the Caves folder that holds every cave
  // (lib/caves-folder.svelte.ts), Reveal in Finder or Explorer, and whether to ask where each new cave goes. Changing the
  // folder offers to move the caves in the old one, never forces it.
  import { FolderOpen, SquareArrowOutUpRight, TriangleAlert } from '@lucide/svelte';
  import { onMount } from 'svelte';
  import { cavesFolder, cavesIn, checkCavesFolder, makeAgain, moveCaves, pickFolder, proposedCavesFolder, setAskEachTime, setCavesFolder, syncCavesFolder } from '../lib/caves-folder.svelte';
  import { revealNative } from '../lib/desktop';

  let message = $state('');
  let busy = $state(false);
  /** The old folder and how many caves it holds, while the move is offered. */
  let offer = $state<{ from: string; count: number } | null>(null);

  onMount(() => void checkCavesFolder());

  const why = (e: unknown) => (e instanceof Error ? e.message : String(e));

  async function change() {
    message = '';
    const start = cavesFolder.path || (await proposedCavesFolder());
    const picked = await pickFolder(start).catch((e) => ((message = why(e)), null));
    if (!picked || picked === cavesFolder.path) return;
    const from = cavesFolder.path;
    const count = from ? await cavesIn(from) : 0;
    try {
      await setCavesFolder(picked);
    } catch (e) {
      message = `That folder could not be used: ${why(e)}`;
      return;
    }
    if (count > 0) offer = { from, count };
    else void syncCavesFolder();
  }

  async function move() {
    if (!offer) return;
    busy = true;
    try {
      const r = await moveCaves(offer.from);
      message = r.left.length ? `${r.moved} moved. Left where they were: ${r.left.map(([f, w]) => `${f} (${w})`).join('; ')}` : '';
    } catch (e) {
      message = `The caves could not be moved: ${why(e)}`;
    } finally {
      busy = false;
      offer = null;
      void syncCavesFolder();
    }
  }

  function leave() {
    offer = null;
    void syncCavesFolder();
  }

  async function again() {
    try {
      await makeAgain();
    } catch (e) {
      message = why(e);
    }
  }

  const reveal = () => void revealNative(cavesFolder.path, '').catch((e) => (message = why(e)));
</script>

<div class="dset">
  <div class="grp">Caves folder</div>
  <div class="row"><span class="path" class:bad={!cavesFolder.present} title={cavesFolder.path}><bdi>{cavesFolder.path || 'Not chosen yet'}</bdi></span></div>
  {#if cavesFolder.path && !cavesFolder.present}
    <div class="row warn"><TriangleAlert size={14} /><span class="grow">Not found</span><button class="btn" onclick={again}>Make it again</button><button class="btn" onclick={change}>Change…</button></div>
  {:else}
    <div class="row">
      <button class="btn" onclick={change}><FolderOpen size={14} />{cavesFolder.path ? 'Change…' : 'Choose…'}</button>
      {#if cavesFolder.path}<button class="btn" onclick={reveal}><SquareArrowOutUpRight size={14} />Reveal in Finder</button>{/if}
    </div>
  {/if}
  <label class="row check"><input type="checkbox" checked={cavesFolder.ask} onchange={(e) => setAskEachTime(e.currentTarget.checked)} /> Ask where each new cave goes</label>
  {#if message}<p class="err" role="alert">{message}</p>{/if}
</div>

{#if offer}
  <div class="veil" role="presentation">
    <div class="box dwin" role="dialog" aria-modal="true" aria-label="Move your caves?">
      <h2>Move your caves?</h2>
      <p>{offer.count} {offer.count === 1 ? 'cave is' : 'caves are'} in <code>{offer.from}</code>. The new Caves folder is <code>{cavesFolder.path}</code>.</p>
      <div class="actions">
        <button class="btn" onclick={leave} disabled={busy}>Leave them there</button>
        <button class="btn go" onclick={move} disabled={busy}>{busy ? 'Moving…' : `Move ${offer.count} ${offer.count === 1 ? 'cave' : 'caves'}`}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .dset { display: flex; flex-direction: column; gap: 6px; font-size: var(--fs, 13px); }
  .grp { font-size: var(--small, 11px); letter-spacing: 0.08em; color: var(--muted); text-transform: uppercase; }
  .row { display: flex; align-items: center; gap: 8px; min-height: 30px; min-width: 0; }
  .row.warn { color: var(--warn); }
  .grow { flex: 1; }
  .path { flex: 1; min-width: 0; font-family: var(--mono); font-size: var(--small, 12px); background: var(--panel-2); border: 1px solid var(--line); border-radius: var(--radius); padding: 5px 8px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; direction: rtl; text-align: left; -webkit-user-select: text; user-select: text; }
  .path bdi { direction: ltr; }
  .path.bad { border-color: var(--warn); color: var(--warn); }
  .check { gap: 8px; cursor: pointer; }
  .btn { display: inline-flex; align-items: center; gap: 6px; height: 28px; padding: 0 10px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); cursor: pointer; font: inherit; font-size: var(--small, 12px); white-space: nowrap; }
  .btn:hover { background: var(--accent-bg); }
  .btn.go { background: var(--accent); border-color: var(--accent); color: var(--on-accent, #fff); font-weight: 600; }
  .btn:disabled { opacity: 0.5; cursor: default; }
  .err { margin: 0; color: var(--danger); font-size: var(--small, 12px); }
  .veil { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.5); display: grid; place-items: center; z-index: 60; }
  .box { width: min(460px, 92vw); background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: var(--sq, 10px); padding: 18px 20px; display: flex; flex-direction: column; gap: 12px; }
  .box h2 { margin: 0; font-size: 17px; }
  .box p { margin: 0; font-size: var(--fs, 13px); overflow-wrap: anywhere; }
  .actions { display: flex; gap: 8px; justify-content: flex-end; }
  button:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
</style>
