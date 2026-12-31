<script lang="ts">
  // Request an invite: the one place that says what an invited account unlocks.
  import { api } from '../../lib/account.svelte';
  import { MEMBER_FEATURES } from '../../lib/member-features';
  import { requestInviteUi } from '../../lib/request-invite.svelte';

  let email = $state('');
  let note = $state('');
  let busy = $state(false);
  let sent = $state(false);
  let error = $state('');

  $effect(() => {
    if (requestInviteUi.open) {
      email = requestInviteUi.email;
      note = '';
      sent = false;
      error = '';
    }
  });

  async function submit() {
    busy = true;
    error = '';
    try {
      await api.requestInvite(email.trim(), note.trim());
      sent = true;
    } catch (e) {
      error = (e as { code?: string; message?: string }).code === 'bad-email' || (e as Error).message === 'bad-email' ? 'That email address looks wrong.' : "Couldn't send that. Check your connection and try again.";
    } finally {
      busy = false;
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && requestInviteUi.open && requestInviteUi.hide()} />

{#if requestInviteUi.open}
  <!-- data-account-gate: keys reach the dialog even while the not-invited page holds the rest of the app (App.svelte) -->
  <div class="back" role="presentation" data-account-gate onkeydown={(e) => e.key === 'Escape' && (e.stopPropagation(), requestInviteUi.hide())} onpointerdown={(e) => e.target === e.currentTarget && requestInviteUi.hide()}>
    <div class="card dwin" role="dialog" aria-modal="true" aria-label="Request an invite">
      <h2>Request an invite</h2>
      <p>An invited account can:</p>
      <ul>
        {#each MEMBER_FEATURES as f}<li><strong>{f.title}.</strong> {f.text}</li>{/each}
      </ul>
      {#if sent}
        <p role="status">Thanks. If we can add you, we'll email you.</p>
        <div class="row"><button class="btn" onclick={() => requestInviteUi.hide()}>Close</button></div>
      {:else}
        <label class="lab" for="ri-email">Your email</label>
        <!-- svelte-ignore a11y_autofocus -->
        <input id="ri-email" class="field" type="email" autofocus bind:value={email} maxlength="254" autocomplete="email" />
        <label class="lab" for="ri-note">Anything we should know? (optional)</label>
        <textarea id="ri-note" class="field" rows="3" bind:value={note} maxlength="500"></textarea>
        {#if error}<p class="bad" role="alert">{error}</p>{/if}
        <div class="row">
          <button class="btn primary" disabled={busy || !email.trim()} onclick={submit}>Send request</button>
          <button class="btn" onclick={() => requestInviteUi.hide()}>Cancel</button>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .back { position: fixed; inset: 0; z-index: 110; display: grid; place-items: center; padding: 16px; background: rgb(0 0 0 / 0.4); }
  .card { width: min(460px, 100%); display: flex; flex-direction: column; gap: 10px; padding: 20px 22px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--sq, 12px); color: var(--text); }
  h2 { margin: 0; font-size: 18px; color: var(--text-strong); }
  p { margin: 0; line-height: 1.5; }
  ul { margin: 0; padding-left: 20px; display: flex; flex-direction: column; gap: 6px; }
  .lab { color: var(--muted); font-size: var(--small, 12px); }
  .field { font: inherit; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); padding: 6px 8px; }
  .row { display: flex; gap: 8px; flex-wrap: wrap; }
  .btn { padding: 6px 12px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); cursor: pointer; font: inherit; }
  .btn.primary { background: var(--accent); color: #fff; border-color: var(--accent); }
  .btn:disabled { opacity: 0.5; }
  .bad { color: var(--danger); font-size: var(--small, 12px); }
</style>
