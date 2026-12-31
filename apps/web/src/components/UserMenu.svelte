<script lang="ts">
  // The user icon at the very top right: opens a window with your account, your name and a few options, and a
  // way to report a problem or send an idea with the log and a screenshot attached.
  import { onMount } from 'svelte';
  import { Camera, Trash2, Copy, Download, Send, ImagePlus } from '@lucide/svelte';
  import { me, rename } from '../lib/me.svelte';
  import { registerDefaultSettings } from '../lib/settings-default';
  import type { UserMenuTab } from '../lib/user-menu';
  import { settingsSectionsFor } from '../lib/settings-sections';
  import { snapshotPage } from '../lib/snapshot';
  import { KIND_LABEL, buildReport, download, logText, send, type FeedbackKind } from '../lib/feedback';
  import { can } from '../lib/can.svelte';
  import { account, saveProfile, startAccount } from '../lib/account.svelte';
  import { noNetwork } from '../lib/network';
  import AccountSection from './account/AccountSection.svelte';
  import AdminSection from './account/AdminSection.svelte';
  import BigSection from './account/BigSection.svelte';
  import Avatar from './Avatar.svelte';
  import EmoteBubble from './EmoteBubble.svelte';
  import { emoteUp, presence, setHand } from '../lib/presence.svelte';
  import { ROOM_RING, ROOM_TEXT, UPLOAD_RING, room, tryServerNow } from '../lib/room.svelte';
  import { pages } from '../lib/cave-pages.svelte';
  import { phone } from '../lib/phone.svelte';
  import { openQuickRef } from '../lib/quick-ref.svelte';
  import { BookOpenText } from '@lucide/svelte';

  // Options: the settings sections flagged for the dock (Display, Symbols), from the same registry as the phone's Settings tab
  registerDefaultSettings();
  const optionSections = settingsSectionsFor('dock');

  let open = $state(false);
  let tab = $state<UserMenuTab>('account');
  const isAdmin = $derived(can('admin'));
  // Drives is left out of this release: connecting cloud drives comes later (DrivesSection.svelte is kept for it).
  // (the phone keeps its options in the Settings tab: here it shows only you, your account, feedback and BIG)
  const SECTIONS = $derived(phone.on ? ([['account', 'Account'], ['feedback', 'Feedback'], ['big', 'BIG']] as const) : ([['account', 'Account'], ['options', 'Options'], ['feedback', 'Feedback'], ['big', 'BIG']] as const));
  let root: HTMLDivElement;

  // how the open cave is syncing: a ring round the icon, and the words beside your name in the window
  // (blue while something is being sent; offline or stopped still win, since what is sent then is not arriving)
  // members only: a free user is never shown sync state or a picture (no hint that a server or account exists)
  const member = $derived(can('server'));
  const sendingNow = $derived(member && room.uploading && room.status !== 'offline' && room.status !== 'error');
  // the phone, offline over 30 days (it must reach the server soon): a red ring
  const ring = $derived(!member ? null : phone.on && account.phase === 'offline-expired' ? { color: 'var(--danger)', pulse: false } : sendingNow ? UPLOAD_RING : room.status ? ROOM_RING[room.status] : null);

  // The phone offline (in a cave, say): one quiet line in the window, never a banner or a prompt. In Airplane Mode
  // nothing is tried until the network comes back; Try now asks the server at once, whatever the phone says.
  const offlinePhase = $derived(member && phone.on && (account.phase === 'offline' || account.phase === 'offline-expired'));
  let trying = $state(false);
  async function tryNow() {
    trying = true;
    try {
      await startAccount();
      tryServerNow();
    } finally {
      trying = false;
    }
  }
  const syncText = $derived(!member ? '' : sendingNow ? (pages.total ? `Uploading scans (${pages.sent} of ${pages.total})` : 'Uploading…') : room.status ? ROOM_TEXT[room.status] : '');

  // ---- feedback ----
  let kind = $state<FeedbackKind>('bug');
  let message = $state('');
  let includeLog = $state(true);
  let includeDetails = $state(true);
  let shot = $state<Blob | null>(null);
  let shotUrl = $state('');
  let note = $state('');
  let busy = $state(false);
  let hidden = $state(false); // the window steps aside while the screen is photographed

  function setShot(b: Blob | null) {
    if (shotUrl) URL.revokeObjectURL(shotUrl);
    shot = b;
    shotUrl = b ? URL.createObjectURL(b) : '';
  }
  async function capture() {
    note = '';
    hidden = true; // the window steps aside so it is not in the picture
    await new Promise((r) => setTimeout(r, 120));
    const b = await snapshotPage();
    hidden = false;
    if (b) setShot(b);
    else note = 'The screenshot did not work in this browser. Attach or paste an image instead.';
  }
  function attach(files: FileList | null | undefined) {
    const f = [...(files ?? [])].find((x) => x.type.startsWith('image/'));
    if (f) setShot(f);
  }
  function paste(e: ClipboardEvent) {
    if (tab === 'feedback') attach(e.clipboardData?.files);
  }
  const draft = () => ({ kind, message, includeLog, includeDetails, screenshot: shot });
  async function save() {
    busy = true;
    const r = await buildReport(draft());
    download(r.name, r.zip);
    note = `Saved ${r.name}`;
    busy = false;
  }
  async function copy() {
    const r = await buildReport({ ...draft(), screenshot: null });
    await navigator.clipboard.writeText(r.text + (includeLog ? `\n\n--- log ---\n${logText()}` : '')).catch(() => {});
    note = 'Copied the text (the screenshot is only in the saved report).';
  }
  async function sendIt() {
    busy = true;
    const r = await buildReport(draft());
    const out = await send(r.name, r.zip);
    note = out.message;
    if (out.ok) {
      message = '';
      setShot(null);
    }
    busy = false;
  }

  function outside(e: PointerEvent) {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }
  onMount(() => {
    const show = (e: Event) => { open = true; tab = (e as CustomEvent).detail ?? 'account'; };
    const hide = () => { open = false; };
    addEventListener('cavecad:open-user', show);
    addEventListener('cavecad:close-user', hide);
    return () => {
      removeEventListener('cavecad:open-user', show);
      removeEventListener('cavecad:close-user', hide);
      if (shotUrl) URL.revokeObjectURL(shotUrl);
    };
  });
</script>

<svelte:window onpointerdown={outside} onkeydown={(e) => e.key === 'Escape' && open && (open = false)} onpaste={paste} />

<div class="user" bind:this={root} class:away={hidden}>
  <button class="icon" aria-haspopup="dialog" aria-expanded={open} title={`${me.name}${syncText ? ` · ${syncText}` : ''}: options and feedback`} onclick={() => (open = !open)}>
    <Avatar name={me.name} color={me.color} avatar={member ? me.avatar : null} ring={ring?.color} pulse={ring?.pulse} />
    {#if !presence.myHand && presence.mine.emote && emoteUp(presence.mine.at)}{#key presence.mine.at}<EmoteBubble emote={presence.mine.emote} />{/key}{/if}
  </button>
  {#if presence.myHand}<EmoteBubble emote="✋" pulse label="Your hand is up: click to lower it" onlower={() => setHand(false)} />{/if}

  {#if open}
    <div class="win" class:phone={phone.on} role="dialog" aria-label="You, options and feedback">
      <div class="head">
        <Avatar name={me.name} color={me.color} avatar={member ? me.avatar : null} size={40} ring={ring?.color} pulse={ring?.pulse} />
        <div class="who">
          <input class="name" value={me.name} aria-label="Your name" maxlength="40" onchange={(e) => { rename(e.currentTarget.value); if (account.member && account.phase !== 'anonymous') void saveProfile({ displayName: e.currentTarget.value }).catch(() => {}); }} />
        </div>
        {#if syncText && !offlinePhase}<span class="sync" role="status" style="--ring:{ring?.color}" title={room.reason || undefined}><i></i>{syncText}</span>{/if}
      </div>
      {#if offlinePhase}
        <div class="offline" role="status">
          <span>{noNetwork() ? 'No network (Airplane Mode?): your work stays on this phone and syncs when you are back in signal.' : account.phase === 'offline-expired' ? 'Offline over 30 days: connect once to keep editing.' : 'Offline: working on what is on this phone.'}</span>
          <button class="btn small" disabled={trying} onclick={tryNow}>{trying ? 'Trying…' : 'Try now'}</button>
        </div>
      {/if}
      <div class="body">
      <div class="tabs" role="tablist" aria-orientation="vertical">
        {#each SECTIONS as [id, label]}
          <button role="tab" aria-selected={tab === id} class:on={tab === id} onclick={() => (tab = id)}>{label}</button>
        {/each}
        {#if phone.on}
          <hr />
          <button class="hb" onclick={() => { open = false; openQuickRef(); }}><BookOpenText size={16} /> Handbook</button>
        {/if}
        {#if isAdmin}
          <hr />
          <button role="tab" aria-selected={tab === 'admin'} class:on={tab === 'admin'} onclick={() => (tab = 'admin')}>Admin</button>
        {/if}
      </div>
      <div class="content">
      {#if tab === 'account'}
        <AccountSection />
      {:else if tab === 'admin' && isAdmin}
        <AdminSection />
      {:else if tab === 'big'}
        <BigSection />
      {:else if tab === 'options'}
        <div class="pane opts">
          {#each optionSections as s (s.id)}
            <section class="optsec" aria-labelledby="opt-{s.id}">
              <h3 id="opt-{s.id}">{#if s.icon}<s.icon size={13} strokeWidth={2} />{/if}{s.label}</h3>
              <s.component />
            </section>
          {/each}
        </div>
      {:else}
        <div class="pane">
          <div class="row">
            <select bind:value={kind} aria-label="What kind of feedback">
              {#each Object.entries(KIND_LABEL) as [k, label]}<option value={k}>{label}</option>{/each}
            </select>
          </div>
          <textarea bind:value={message} rows="4" maxlength="5000" aria-label="Your message" placeholder={kind === 'bug' ? 'What happened, and what did you expect?' : kind === 'idea' ? 'What would make this better?' : 'What would you like to know?'}></textarea>
          <label class="check"><input type="checkbox" bind:checked={includeLog} /> Include the log (what the app has been doing; no positions)</label>
          <label class="check"><input type="checkbox" bind:checked={includeDetails} /> Include app details (browser, screen size, counts; not your cave)</label>
          <div class="shot">
            {#if shotUrl}
              <img src={shotUrl} alt="The screenshot that will be sent" />
              <button class="btn small" onclick={() => setShot(null)}><Trash2 size={14} /> Remove</button>
            {:else}
              <button class="btn" onclick={capture}><Camera size={15} /> Take a screenshot</button>
              <label class="btn"><ImagePlus size={15} /> Attach an image<input type="file" accept="image/*" hidden onchange={(e) => attach(e.currentTarget.files)} /></label>
              <span class="hint">or paste one</span>
            {/if}
          </div>
          <div class="row actions">
            <button class="btn primary" disabled={busy || (!message.trim() && !shot)} onclick={sendIt}><Send size={15} /> Send</button>
            <button class="btn" disabled={busy} onclick={save}><Download size={15} /> Save report</button>
            <button class="btn" disabled={busy} onclick={copy}><Copy size={15} /> Copy text</button>
          </div>
          {#if note}<div class="status" role="status">{note}</div>{/if}
        </div>
      {/if}
      </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .user { margin-left: auto; align-self: center; position: relative; padding-right: 2px; }
  .user.away { visibility: hidden; }
  .icon { position: relative; display: grid; place-items: center; width: 34px; height: 34px; padding: 0; border-radius: 50%; border: 0; background: none; cursor: pointer; }
  .icon:hover, .icon[aria-expanded='true'] { background: var(--accent-bg); }
  .sync { display: inline-flex; align-items: center; gap: 6px; max-width: 45%; font-size: var(--small, 12px); color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sync i { width: 8px; height: 8px; border-radius: 50%; background: var(--ring); flex: none; }
  .win { position: fixed; top: 44px; right: 8px; z-index: 60; width: 520px; max-width: calc(100vw - 16px); max-height: calc(100vh - 56px); overflow: auto; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 8px 28px rgb(0 0 0 / 0.35); color: var(--text); font-size: var(--fs, 13px); }
  .head { display: flex; align-items: center; gap: 12px; padding: 14px 14px 10px; }
  /* the phone: a sheet under the tab row, the full width, never past the home bar (only its contents scroll) */
  .win.phone { top: calc(env(safe-area-inset-top) + 50px); left: 8px; right: 8px; width: auto; max-width: none; max-height: calc(100% - env(safe-area-inset-top) - env(safe-area-inset-bottom) - 66px); }
  .offline { display: flex; align-items: center; gap: 10px; margin: 0 14px 10px; padding: 8px 10px; border-radius: var(--radius); background: var(--panel-2); font-size: var(--small, 12px); color: var(--muted); }
  .offline span { flex: 1; }
  .who { display: flex; flex-direction: column; gap: 2px; min-width: 0; flex: 1; }
  .name { font: inherit; font-size: 15px; font-weight: 600; color: var(--text-strong); background: none; border: 1px solid transparent; border-radius: var(--sq, 6px); padding: 2px 6px; margin-left: -6px; }
  .name:hover, .name:focus { border-color: var(--line); background: var(--panel-2); outline: none; }
  .body { display: grid; grid-template-columns: 120px minmax(0, 1fr); border-top: 1px solid var(--line); }
  .tabs { display: flex; flex-direction: column; gap: 2px; padding: 8px 6px; border-right: 1px solid var(--line); }
  .tabs hr { border: 0; border-top: 1px solid var(--line); margin: 6px 0; width: 100%; }
  .tabs button { background: none; border: 0; padding: 6px 10px; color: var(--muted); cursor: pointer; border-radius: var(--radius); text-align: left; font: inherit; }
  .tabs button.on { color: var(--text-strong); background: var(--accent-bg); }
  .tabs .hb { display: inline-flex; align-items: center; gap: 5px; color: var(--text); }
  .content { min-width: 0; }
  @media (max-width: 560px) {
    .body { grid-template-columns: minmax(0, 1fr); }
    .tabs { flex-direction: row; flex-wrap: wrap; border-right: 0; border-bottom: 1px solid var(--line); }
    .tabs hr { display: none; }
  }
  .pane { display: flex; flex-direction: column; gap: 10px; padding: 12px 14px 14px; }
  .row { display: flex; align-items: center; gap: 8px; }
  .hint { margin: 0; color: var(--muted); font-size: var(--small, 12px); }
  .status { font-size: var(--small, 12px); color: var(--muted); }
  .check { display: flex; align-items: flex-start; gap: 8px; font-size: var(--small, 12px); }
  select, textarea { font: inherit; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); padding: 5px 8px; box-sizing: border-box; }
  textarea { width: 100%; resize: vertical; }
  .btn { display: inline-flex; align-items: center; gap: 6px; padding: 5px 10px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); cursor: pointer; font: inherit; font-size: var(--small, 12px); }
  .btn:hover:not(:disabled) { background: var(--accent-bg); }
  .btn:disabled { opacity: 0.5; cursor: default; }
  .btn.primary { background: var(--accent); color: #fff; border-color: var(--accent); }
  .btn.small { padding: 3px 8px; }
  .shot { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .shot img { max-width: 100%; max-height: 130px; border: 1px solid var(--line); border-radius: var(--sq, 6px); }
  .actions { flex-wrap: wrap; }
  .opts { gap: 12px; }
  .optsec h3 { display: flex; align-items: center; gap: 6px; margin: 0 0 4px; font-size: var(--small, 11px); font-weight: 600; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); }
</style>
