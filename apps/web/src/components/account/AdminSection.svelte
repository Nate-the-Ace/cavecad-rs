<script lang="ts">
  // Admin: who may sign up, invites, and members. Only admins see it; the server enforces every rule again.
  import { onMount } from 'svelte';
  import { account, api } from '../../lib/account.svelte';
  import { AccountError, settledOr, type Invite, type InviteRequest, type Member, type Role } from '../../lib/account-api';
  import { isDesktop, openUrlNative } from '../../lib/desktop';
  import StorageSection from './StorageSection.svelte';

  /** The shared host's own pages, for the people who run this copy of CaveCAD. Each asks for its own sign-in. */
  const HOSTING = [
    { label: 'cPanel', url: 'https://apple-nyc1.cloudhosting.net:2083/' },
    { label: 'Pinwheel account', url: 'https://clients.pinwheelweb.dev/clientarea.php' },
    { label: 'Support tickets', url: 'https://clients.pinwheelweb.dev/supporttickets.php' },
  ];

  /** In the desktop and phone apps a plain link would open inside CaveCAD's own window: hand it to the system browser. */
  function openHosting(e: MouseEvent, url: string) {
    if (!isDesktop()) return;
    e.preventDefault();
    void openUrlNative(url);
  }

  let members = $state<Member[]>([]);
  let invites = $state<Invite[]>([]);
  let requests = $state<InviteRequest[]>([]);
  let email = $state('');
  let role = $state<Role>('member');
  let result = $state<{ email: string; link: string; emailed: boolean } | null>(null);
  let links = $state<Record<string, string>>({});
  let removing = $state<string | null>(null);
  let error = $state('');
  let copied = $state('');

  const WORDS: Record<string, string> = {
    'last-admin': 'CaveCAD needs at least one admin.',
    'already-member': "They're already a member.",
    self: "You can't change your own role or remove yourself.",
    'bad-email': "That doesn't look like an email address.",
    'not-admin': 'Only admins can do that.',
  };
  /** Runs an admin action; false (with the reason shown) when it failed. */
  async function run(f: () => Promise<void>): Promise<boolean> {
    error = '';
    try {
      await f();
      return true;
    } catch (e) {
      error = e instanceof AccountError ? WORDS[e.code] ?? "Couldn't do that. Try again." : "Couldn't reach CaveCAD. Check your connection.";
      return false;
    }
  }
  // Each list stands on its own: one that fails (a server without the invite-requests route, say) leaves the others.
  const refresh = () => run(async () => {
    const [m, i, r] = await Promise.allSettled([api.members(), api.invites(), api.inviteRequests()]);
    members = settledOr(m, members);
    invites = settledOr(i, invites);
    requests = settledOr(r, [] as InviteRequest[]);
    const failed = [m, i].find((x) => x.status === 'rejected');
    if (failed) throw (failed as PromiseRejectedResult).reason; // members or invites missing: say so (requests stay quiet)
  });
  onMount(refresh);

  const ago = (t: number | null) => {
    if (!t) return 'never';
    const d = Math.floor((Date.now() - t) / 86_400_000);
    return d === 0 ? 'today' : d === 1 ? 'yesterday' : d < 14 ? `${d} days ago` : `${Math.round(d / 7)} weeks ago`;
  };
  const left = (t: number) => `${Math.max(0, Math.ceil((t - Date.now()) / 86_400_000))} days`;
  const initials = (n: string) => n.split(/\s+/).filter(Boolean).map((w) => w[0]).slice(0, 2).join('').toUpperCase();
  async function copy(text: string) {
    await navigator.clipboard.writeText(text).catch(() => {});
    copied = text;
    setTimeout(() => copied === text && (copied = ''), 2500);
  }

  const send = () => run(async () => {
    const made = await api.invite(email.trim(), role);
    result = { email: made.invite.email, link: made.link, emailed: made.emailed };
    links[made.invite.id] = made.link;
    email = '';
    await refresh();
  });
  const resend = (id: string) => run(async () => { const made = await api.resend(id); links[made.invite.id] = made.link; await refresh(); });
  const approve = (id: string) => run(async () => {
    const made = await api.approveRequest(id);
    result = { email: made.invite.email, link: made.link, emailed: made.emailed };
    links[made.invite.id] = made.link;
    await refresh();
  });
  const dismiss = (id: string) => run(async () => { await api.dismissRequest(id); await refresh(); });
  const cancel = (id: string) => run(async () => { await api.cancel(id); await refresh(); });
  // A refused change leaves the dropdown showing what the server has, not what was picked.
  async function changeRole(id: string, sel: HTMLSelectElement) {
    if (await run(async () => { await api.setRole(id, sel.value as Role); await refresh(); })) return;
    try {
      members = await api.members();
    } catch {
      // still unreachable: the list stays as it was
    }
    sel.value = members.find((m) => m.id === id)?.role ?? sel.value;
  }
  const remove = (id: string) => run(async () => { await api.removeMember(id); removing = null; await refresh(); });
  async function setSignups(sel: HTMLSelectElement) {
    const v = sel.value as 'invite' | 'open';
    if (await run(async () => { await api.setSignups(v); account.signups = v; })) return;
    const r = await api.me();
    if (r.kind === 'member') account.signups = r.signups;
    try {
      members = await api.members();
    } catch {
      // still unreachable
    }
    sel.value = account.signups;
  }
</script>

<div class="pane">
  <div class="row">
    <div class="grow"><div class="sec">Sign-ups</div><div class="hint">{account.signups === 'invite' ? 'Only people you invite can make an account.' : 'Anyone with a Google account can join.'}</div></div>
    <select value={account.signups} onchange={(e) => setSignups(e.currentTarget)} aria-label="Who can sign up">
      <option value="invite">Invite only</option>
      <option value="open">Open to anyone</option>
    </select>
  </div>

  <div class="sec">Invite someone</div>
  <div class="row">
    <input class="field grow" type="email" bind:value={email} placeholder="caver@example.com" aria-label="Their email" />
    <select bind:value={role} aria-label="Their role"><option value="member">Member</option><option value="admin">Admin</option></select>
    <button class="btn" onclick={send} disabled={!email.trim()}>Send invite</button>
  </div>
  <p class="hint">They get an email from CaveCAD with a link. It works once, for that email only, for 7 days.</p>
  {#if account.tailnet}<p class="hint">This private copy is on your Tailscale network: only people on it can open an invite link. Inviting others waits for the public address.</p>{/if}
  {#if result}
    <div class="note">
      {#if result.emailed}Invite emailed to {result.email}.{:else}The email didn't send. Copy the link and send it yourself.{/if}
      <div class="row"><input class="field grow" readonly value={result.link} aria-label="Invite link" /><button class="btn" onclick={() => copy(result!.link)}>{copied === result.link ? 'Copied' : 'Copy link'}</button></div>
    </div>
  {/if}

  {#if requests.length}
    <div class="sec">Invite requests</div>
    <ul class="list">
      {#each requests as r (r.id)}
        <li>
          <div class="grow">
            <div>{r.email}</div>
            {#if r.note}<div class="hint">{r.note}</div>{/if}
            <div class="hint">asked {ago(r.createdAt)}</div>
          </div>
          <button class="btn" onclick={() => approve(r.id)}>Approve</button>
          <button class="btn" onclick={() => dismiss(r.id)}>Dismiss</button>
        </li>
      {/each}
    </ul>
  {/if}

  {#if invites.length}
    <div class="sec">Waiting to join</div>
    <ul class="list">
      {#each invites as i (i.id)}
        <li>
          <div class="grow"><div>{i.email}</div><div class="hint">{i.role === 'admin' ? 'Admin' : 'Member'} · sent {ago(i.createdAt)} · expires in {left(i.expiresAt)}</div></div>
          {#if links[i.id]}<button class="btn" onclick={() => copy(links[i.id])}>{copied === links[i.id] ? 'Copied' : 'Copy link'}</button>{/if}
          <button class="btn" onclick={() => resend(i.id)}>Resend</button>
          <button class="btn" onclick={() => cancel(i.id)}>Cancel</button>
        </li>
      {/each}
    </ul>
  {/if}

  <div class="sec">Members ({members.length})</div>
  <ul class="list">
    {#each members as m (m.id)}
      <li>
        <span class="face" style="--c:{m.colour}">{initials(m.displayName)}</span>
        <div class="grow">
          <div>{m.displayName}{m.id === account.member?.id ? ' (you)' : ''}</div>
          <div class="hint">{m.role === 'admin' ? 'Admin' : 'Member'}{m.provider ? ` · ${m.provider === 'google' ? 'Google' : 'Microsoft'}` : ''} · last seen {ago(m.lastSeenAt)}{m.invitedByName ? ` · invited by ${m.invitedBy === account.member?.id ? 'you' : m.invitedByName}` : ''}</div>
        </div>
        {#if m.id !== account.member?.id}
          {#if removing === m.id}
            <span class="hint">Remove {m.displayName}?</span>
            <button class="btn" onclick={() => (removing = null)}>Keep</button>
            <button class="btn danger" onclick={() => remove(m.id)}>Remove</button>
          {:else}
            <select value={m.role} onchange={(e) => changeRole(m.id, e.currentTarget)} aria-label="Role of {m.displayName}"><option value="member">Member</option><option value="admin">Admin</option></select>
            <button class="btn" onclick={() => (removing = m.id)}>Remove</button>
          {/if}
        {/if}
      </li>
    {/each}
  </ul>
  <StorageSection />

  <div class="sec">Hosting</div>
  <p class="hint">CaveCAD runs on Pinwheel's shared hosting. Sign in there with your Pinwheel account.</p>
  <div class="row wrap">
    {#each HOSTING as h (h.url)}
      <a class="btn" href={h.url} target="_blank" rel="noopener noreferrer" onclick={(e) => openHosting(e, h.url)}>{h.label}</a>
    {/each}
  </div>

  {#if error}<p class="hint bad" role="alert">{error}</p>{/if}
</div>

<style>
  .pane { display: flex; flex-direction: column; gap: 10px; padding: 12px 14px 14px; }
  .row { display: flex; align-items: center; gap: 8px; }
  .grow { flex: 1; min-width: 0; }
  .sec { font-weight: 600; color: var(--text-strong); }
  .list { list-style: none; margin: 0; padding: 0; border: 1px solid var(--line); border-radius: var(--radius); }
  .list li { display: flex; align-items: center; gap: 8px; padding: 8px 10px; }
  .list li + li { border-top: 1px solid var(--line); }
  .face { width: 26px; height: 26px; flex-shrink: 0; border-radius: 50%; background: var(--c); color: #fff; display: grid; place-items: center; font-size: 11px; font-weight: 600; }
  .note { display: flex; flex-direction: column; gap: 6px; padding: 8px 10px; background: var(--accent-bg); border-radius: var(--radius); }
  .field, select { font: inherit; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); padding: 5px 8px; line-height: 1.3; }
  .btn { display: inline-flex; align-items: center; gap: 6px; padding: 5px 10px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); cursor: pointer; font: inherit; font-size: 12px; white-space: nowrap; }
  .btn:hover:not(:disabled) { background: var(--accent-bg); }
  .btn:disabled { opacity: 0.5; cursor: default; }
  .btn.danger { color: var(--danger); border-color: var(--danger); }
  .hint { margin: 0; color: var(--muted); font-size: 12px; }
  .bad { color: var(--danger); }
  .wrap { flex-wrap: wrap; }
  a.btn { text-decoration: none; }
</style>
