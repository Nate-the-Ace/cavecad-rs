<script lang="ts">
  // The after-shot sheet's By: who took the photo, from the team of the trip it was taken on (its photographers first).
  // "Who took it?" when nobody is credited (no photographer, or several and none picked yet on this device). A pick
  // credits the photo (one undo step in `scope`) and is remembered on this device for that trip, so the trip's next
  // photos are credited the same way (lib/photo-credit.ts, crates/cave-team `capture_photographer`).
  import { cave, changed } from '../lib/cave.svelte';
  import { engine, type PhotoInfo, type Scope } from '../lib/engine';
  import { deviceStorage, remember } from '../lib/photo-credit';

  let { p, scope }: { p: PhotoInfo; scope: Scope } = $props();
  const team = $derived.by(() => {
    void cave.version;
    try {
      return p.trip ? engine.tripTeam(p.trip).filter((m) => !m.written) : [];
    } catch {
      return [];
    }
  });
  const choices = $derived([...team.filter((m) => m.role === 'photographer'), ...team.filter((m) => m.role !== 'photographer')]);
  let message = $state('');

  function pick(caver: string) {
    const r = engine.photoSetBy([p.id], caver, scope);
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    if (r !== 'ok') return;
    if (p.trip && caver) remember(deviceStorage(), p.trip, caver);
    changed();
  }
</script>

<label class="f">
  <span>By</span>
  <select value={p.by ?? ''} onchange={(e) => pick(e.currentTarget.value)} aria-label="Who took the photo">
    <option value="">{p.by ? 'Not known' : 'Who took it?'}</option>
    {#if p.by && !choices.some((m) => m.caver === p.by)}<option value={p.by}>{p.by_name}</option>{/if}
    {#each choices as m (m.caver)}<option value={m.caver}>{m.name}{m.role === 'photographer' ? ' (photographer)' : ''}</option>{/each}
  </select>
</label>
{#if message}<p class="msg" role="status">{message}</p>{/if}

<style>
  .f { display: flex; flex-direction: column; gap: 4px; font-size: var(--small, 12px); color: var(--muted); }
  .f select { min-height: 40px; font: inherit; font-size: 15px; color: var(--text); }
  .msg { margin: 0; font-size: var(--small, 12px); }
</style>
