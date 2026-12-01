<script lang="ts">
  // Room chat: notes left in one of the open cave's rooms for the others on the project. Pick the room, read what
  // was left, and leave a note (Enter sends, Shift+Enter starts a new line). A note that is one emoji also pops up
  // over your face for whoever has the cave open. Notes stay with the room until their writer or an owner takes them away.
  import { untrack } from 'svelte';
  import { Hand, Smile, Trash2 } from '@lucide/svelte';
  import Avatar from '../components/Avatar.svelte';
  import { account } from '../lib/account.svelte';
  import { cave } from '../lib/cave.svelte';
  import { caveRooms, readRooms } from '../lib/cave-rooms.svelte';
  import { engine, loadEngine } from '../lib/engine';
  import { EMOTES, isOneEmoji, presence, setHand } from '../lib/presence.svelte';
  import { room } from '../lib/room.svelte';
  import { markRead, notes, readNotes, removeNote, sendNote, useCave } from '../lib/room-notes.svelte';

  const signedIn = $derived((account.phase === 'ready' || account.phase === 'offline') && !!account.member);
  let caveId = $state('');
  $effect(() => {
    void cave.opened;
    void cave.hasCave;
    void room.status;
    void account.member?.id;
    void loadEngine().then(() => (caveId = cave.hasCave && signedIn ? engine.roomId() : ''));
  });
  $effect(() => {
    const id = caveId;
    useCave(id);
    void readRooms(id);
  });

  let picked = $state('');
  const rooms = $derived(caveRooms.rooms);
  const current = $derived(rooms.find((r) => r.id === picked) ?? rooms.find((r) => r.kind === 'shared') ?? rooms[0] ?? null);
  const owner = $derived(caveRooms.you === 'owner');
  // read the room when it is picked, and again whenever the server says it has a newer note than the list shows
  $effect(() => {
    const id = current?.id ?? '';
    const last = presence.notesLast[id] ?? 0;
    untrack(() => {
      if (!id) return;
      const shown = notes.roomId === id ? (notes.list.at(-1)?.id ?? 0) : -1;
      if (shown < last || notes.roomId !== id) void readNotes(id);
    });
  });
  // what is on screen is read
  $effect(() => {
    const top = notes.list.at(-1)?.id ?? 0;
    if (top && current?.id === notes.roomId) untrack(() => markRead(notes.roomId, top));
  });

  let list = $state<HTMLDivElement>();
  $effect(() => {
    void notes.list.length;
    const el = list;
    if (el) requestAnimationFrame(() => (el.scrollTop = el.scrollHeight));
  });

  let text = $state('');
  let picking = $state(false);
  async function send(t = text) {
    if (await sendNote(t)) {
      if (t === text) text = '';
      picking = false;
    }
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      void send();
    }
  }
  const myId = $derived(account.member?.id ?? '');
  const when = (t: number) => {
    const d = new Date(t);
    const today = new Date().toDateString() === d.toDateString();
    return today ? d.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }) : d.toLocaleDateString([], { month: 'short', day: 'numeric' }) + ' ' + d.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
  };
  const unread = (id: string) => (presence.notesLast[id] ?? 0) > (notes.read[id] ?? 0);
</script>

<div class="panel" role="region" aria-label="Room chat">
  {#if !signedIn}
    <p class="muted pad">Sign in to leave notes for the others on a cave.</p>
  {:else if !caveId}
    <p class="muted pad">Open a cave that is on the CaveCAD server to see the notes left in its rooms.</p>
  {:else if !rooms.length}
    <p class="muted pad">{caveRooms.problem || 'Reading the rooms…'}</p>
  {:else}
    <div class="top">
      <label>Room
        <select value={current?.id ?? ''} onchange={(e) => (picked = e.currentTarget.value)} aria-label="Room">
          {#each rooms as r (r.id)}<option value={r.id}>{r.name}{unread(r.id) && r.id !== current?.id ? ' •' : ''}</option>{/each}
        </select>
      </label>
      <span class="muted who">{current?.kind === 'private' ? 'Owners only' : `${current?.guests.length ?? 0} on this room, and the owners`}</span>
    </div>
    <div class="list" bind:this={list} role="log" aria-label="Notes in {current?.name}">
      {#each notes.list as n (n.id)}
        <div class="note" class:mine={n.memberId === myId}>
          <Avatar name={n.name} color={n.colour} avatar={notes.faces[n.memberId]} size={24} />
          <div class="body">
            <div class="meta"><b>{n.name}</b> <span class="muted">{when(n.at)}</span>
              {#if n.memberId === myId || owner}<button class="del" title="Take this note away" aria-label="Take this note away" onclick={() => void removeNote(n.id)}><Trash2 size={12} /></button>{/if}
            </div>
            <div class="text" class:big={isOneEmoji(n.text)}>{n.text}</div>
          </div>
        </div>
      {:else}
        <p class="muted">No notes in this room yet. Leave one for the others: what you surveyed, what still needs doing.</p>
      {/each}
    </div>
    {#if notes.problem}<p class="bad" role="alert">{notes.problem}</p>{/if}
    <div class="compose">
      <div class="emo">
        <button class="icon" aria-haspopup="menu" aria-expanded={picking} title="Send an emoji (it pops up over your face for whoever has the cave open)" onclick={() => (picking = !picking)}><Smile size={16} /></button>
        {#if picking}
          <div class="pick" role="menu" aria-label="Emoji">
            {#each EMOTES as e (e)}<button role="menuitem" onclick={() => void send(e)}>{e}</button>{/each}
          </div>
        {/if}
      </div>
      <!-- a raised hand stays up (pulsing over your face for whoever has the cave open) until you or an owner lower it -->
      <button class="icon" class:raised={!!presence.myHand} aria-pressed={!!presence.myHand} title={presence.myHand ? 'Lower your hand' : 'Raise your hand: it stays up for everyone in the cave until you lower it (an owner can lower it too)'} onclick={() => setHand(!presence.myHand)}><Hand size={16} /></button>
      <textarea bind:value={text} rows="2" maxlength="2000" placeholder="Leave a note for the others in {current?.name}…" aria-label="Note" onkeydown={key} disabled={notes.sending}></textarea>
      <button class="send" onclick={() => void send()} disabled={!text.trim() || notes.sending}>Send</button>
    </div>
  {/if}
</div>

<style>
  .panel { display: flex; flex-direction: column; gap: 6px; height: 100%; padding: 8px; box-sizing: border-box; font-size: 13px; color: var(--text); }
  .pad { padding: 8px; }
  .muted { color: var(--muted); }
  .bad { margin: 0; color: var(--danger); font-size: 12px; }
  .top { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .top label { display: flex; align-items: center; gap: 6px; }
  .who { font-size: 12px; }
  select, textarea { font: inherit; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); padding: 4px 6px; }
  .list { flex: 1; min-height: 60px; overflow: auto; display: flex; flex-direction: column; gap: 8px; padding: 6px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); }
  .note { display: flex; gap: 8px; align-items: flex-start; }
  .body { min-width: 0; flex: 1; }
  .meta { display: flex; align-items: center; gap: 6px; font-size: 12px; }
  .del { margin-left: auto; display: grid; place-items: center; padding: 2px; border: 0; background: none; color: var(--muted); cursor: pointer; opacity: 0; }
  .note:hover .del, .del:focus { opacity: 1; }
  .text { white-space: pre-wrap; overflow-wrap: anywhere; line-height: 1.35; }
  .text.big { font-size: 26px; line-height: 1.1; }
  .compose { display: flex; gap: 6px; align-items: flex-end; }
  .compose textarea { flex: 1; resize: vertical; min-height: 34px; }
  .icon { display: grid; place-items: center; width: 30px; height: 30px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--muted); cursor: pointer; }
  .icon:hover, .icon[aria-expanded='true'] { color: var(--text); background: var(--accent-bg); }
  .icon.raised { color: #fff; background: var(--accent); border-color: var(--accent); }
  .send { height: 30px; padding: 0 12px; border: 1px solid var(--accent); border-radius: var(--radius); background: var(--accent); color: #fff; font: inherit; cursor: pointer; }
  .send:disabled { opacity: 0.5; cursor: default; }
  .emo { position: relative; }
  .pick { position: absolute; bottom: calc(100% + 6px); left: 0; z-index: 20; display: grid; grid-template-columns: repeat(5, 32px); gap: 2px; padding: 6px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 8px 24px rgb(0 0 0 / 0.35); }
  .pick button { width: 32px; height: 32px; font-size: 18px; border: 0; border-radius: 6px; background: none; cursor: pointer; }
  .pick button:hover { background: var(--accent-bg); }
</style>
