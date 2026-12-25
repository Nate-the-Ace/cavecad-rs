<script lang="ts">
  // Settings > About (phone): which build this is and where it runs, and Send feedback…, which opens the avatar
  // menu's feedback form (the one form: kind, message, screenshot, log; lib/feedback.ts, never the cave).
  import { onMount } from 'svelte';
  import { MessageSquare } from '@lucide/svelte';
  import { engine, loadBuildInfo, loadEngine, type BuildInfo } from '../lib/engine';
  import { appVersion, isDesktop } from '../lib/desktop';
  import { openUserMenu } from '../lib/user-menu';
  import './settings.css';

  let info = $state<BuildInfo | null>(null);
  let release = $state<string | null>(null);
  let engineVersion = $state('…');
  onMount(() => {
    void loadBuildInfo().then((i) => (info = i));
    void appVersion().then((v) => (release = v));
    void loadEngine()
      .then(() => (engineVersion = engine.version()))
      .catch(() => (engineVersion = 'not loaded'));
  });

  const build = $derived(info ? `${info.git}${info.dirty ? '+' : ''}` : 'unknown');
  const built = $derived(info?.builtAt ? new Date(info.builtAt).toLocaleString() : 'unknown');
  const rows = $derived<[string, string][]>([
    ...(release ? [['Version', release] as [string, string]] : []),
    ['Build', build],
    ['Built', built],
    ['Engine', engineVersion],
    ['Platform', isDesktop() ? 'Desktop app' : 'Browser'],
  ]);
</script>

<div class="set">
  <dl>
    {#each rows as [k, v] (k)}<dt>{k}</dt><dd>{v}</dd>{/each}
  </dl>
  <button class="fb" onclick={() => openUserMenu('feedback')}><MessageSquare size={18} /> Send feedback…</button>
</div>

<style>
  dl { display: grid; grid-template-columns: auto 1fr; gap: 2px 12px; margin: 0; flex: none; font-size: var(--p-font); }
  dt { color: var(--muted); }
  dd { margin: 0; min-width: 0; overflow-wrap: anywhere; -webkit-user-select: text; user-select: text; font-variant-numeric: tabular-nums; }
  .set .fb { flex: none; min-height: var(--p-hit); justify-content: flex-start; padding: 0 12px; gap: 10px; }
</style>
