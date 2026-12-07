<script lang="ts">
  // Account: who you are signed in as, the name, colour and picture others see in live sessions, and Sign out.
  import { account, saveProfile, signOut, startSignIn } from '../../lib/account.svelte';
  import { COLORS } from '../../lib/me.svelte';
  import { flush } from '../../lib/shelf.svelte';
  import { requestInviteUi } from '../../lib/request-invite.svelte';
  import DownloadsPanel from './DownloadsPanel.svelte';
  import Avatar from '../Avatar.svelte';
  import { avatarFromFile } from '../../lib/avatar';
  import { isDesktop } from '../../lib/desktop';
  import { isTestBuild, setUpdateChannel, updateChannel } from '../../lib/desktop-update.svelte';

  const m = $derived(account.member);
  const by = $derived(m?.provider === 'google' ? 'Google' : m?.provider === 'email' ? 'an emailed code' : m?.provider === 'microsoft' ? 'Microsoft' : '');
  let error = $state('');
  let showDownloads = $state(false);
  let channel = $state(updateChannel());
  /** A picture picked: made small here, then kept on the server. */
  async function pickPicture(files: FileList | null) {
    const f = files?.[0];
    if (!f) return;
    error = '';
    let url: string;
    try {
      url = await avatarFromFile(f);
    } catch {
      error = "That picture couldn't be read. Try a JPEG or PNG.";
      return;
    }
    await save({ avatar: url });
  }
  async function save(p: { displayName?: string; colour?: string; avatar?: string | null }) {
    error = '';
    try {
      await saveProfile(p);
    } catch {
      error = "Couldn't save that. Check your connection and try again.";
    }
  }
</script>

{#if account.phase === 'anonymous'}
  <div class="pane">
    {#if account.expired}<p class="hint" role="status">Your sign-in expired. Sign in again. Your caves on this device are kept.</p>{/if}
    {#if !account.expired}<p class="hint">Have an account or an invite? Sign in to open your caves on any of your devices.</p>{/if}
    <div class="row">
      <button class="btn primary" onclick={startSignIn}>Sign in</button>
      <button class="btn" onclick={() => requestInviteUi.show()}>Request invite</button>
    </div>
    <!-- the desktop app is for everyone, signed in or not (in the app itself there is nothing to get) -->
    {#if !isDesktop() && !account.tailnet}
      <div class="row"><span class="lab">Desktop app</span><button class="btn" onclick={() => (showDownloads = true)}>Get the desktop app</button></div>
    {/if}
  </div>
  {#if showDownloads}<DownloadsPanel onclose={() => (showDownloads = false)} />{/if}
{:else if m}
  <div class="pane">
    <div class="row">
      <span class="lab">Signed in</span>
      <span class="val">{by ? `with ${by} · ` : ''}{m.email}</span>
      {#if account.tailnet}<span class="hint" title="This private copy knows you by your Tailscale account">through Tailscale</span>
      {:else}<button class="btn" onclick={() => flush().catch(() => {}).then(signOut)}>Sign out</button>{/if}
    </div>
    <label class="row"><span class="lab">Display name</span>
      <input class="field" value={m.displayName} maxlength="40" onchange={(e) => save({ displayName: e.currentTarget.value })} />
    </label>
    <div class="row"><span class="lab">Colour</span>
      <div class="swatches" role="radiogroup" aria-label="Your colour">
        {#each COLORS as c}
          <button role="radio" aria-checked={m.colour === c} aria-label={c} class="sw" class:on={m.colour === c} style="--c:{c}" onclick={() => save({ colour: c })}></button>
        {/each}
      </div>
    </div>
    <div class="row"><span class="lab">Picture</span>
      <Avatar name={m.displayName} color={m.colour} avatar={m.avatar} size={30} />
      <label class="btn">{m.avatar ? 'Change…' : 'Choose a picture…'}<input type="file" accept="image/*" hidden onchange={(e) => { void pickPicture(e.currentTarget.files); e.currentTarget.value = ''; }} /></label>
      {#if m.avatar}<button class="btn" onclick={() => save({ avatar: null })}>Remove</button>{/if}
    </div>
    <div class="row"><span class="lab">Role</span><span class="val">{m.role === 'admin' ? 'Admin' : 'Member'}</span></div>
    {#if !isDesktop() && !account.tailnet}
      <div class="row"><span class="lab">Desktop app</span><button class="btn" onclick={() => (showDownloads = true)}>Get the desktop app</button></div>
    {/if}
    {#if isDesktop() && (m.role === 'admin' || isTestBuild)}
      <label class="row" title="Test builds carry work in progress (like the Cavway X1 link) before everyone gets it. Admins only.">
        <span class="lab">Updates</span>
        <select class="field" bind:value={channel} disabled={m.role !== 'admin'} onchange={() => setUpdateChannel(channel)}>
          <option value="stable">Regular releases</option>
          <option value="dev">Test builds</option>
        </select>
        {#if isTestBuild}<span class="hint">This copy is a test build</span>{/if}
      </label>
    {/if}
    {#if account.phase === 'offline' || account.phase === 'offline-expired'}<p class="hint">Offline: changes here wait until you're back online.</p>{/if}
    {#if error}<p class="hint bad">{error}</p>{/if}
  </div>
  {#if showDownloads}<DownloadsPanel onclose={() => (showDownloads = false)} />{/if}
{/if}

<style>
  .pane { display: flex; flex-direction: column; gap: 10px; padding: 12px 14px 14px; }
  .row { display: flex; align-items: center; gap: 8px; }
  .lab { min-width: 92px; color: var(--muted); }
  .val { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .field { flex: 1; min-width: 0; font: inherit; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); padding: 5px 8px; }
  .swatches { display: flex; gap: 6px; flex-wrap: wrap; }
  .sw { width: 20px; height: 20px; border-radius: 50%; background: var(--c); border: 0; cursor: pointer; }
  .sw.on { outline: 2px solid var(--text-strong); outline-offset: 2px; }
  .btn { display: inline-flex; align-items: center; gap: 6px; padding: 5px 10px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); cursor: pointer; font: inherit; font-size: 12px; }
  .btn:hover { background: var(--accent-bg); }
  .btn.primary { background: var(--accent); border-color: var(--accent); color: #fff; font-weight: 600; }
  .btn.primary:hover { background: var(--accent); filter: brightness(1.08); }
  .hint { margin: 0; color: var(--muted); font-size: 12px; }
  .bad { color: var(--danger); }
</style>
