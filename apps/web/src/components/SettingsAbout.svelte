<script lang="ts">
  // Settings > About: which build this is, where it runs, and a way to send feedback (the same report the
  // desktop's user menu sends: a zip of what was written, the log and a few counts, never the cave).
  import { onMount } from 'svelte';
  import { engine, loadBuildInfo, loadEngine, type BuildInfo } from '../lib/engine';
  import { appVersion, isNative, platform } from '../lib/native';
  import { KIND_LABEL, buildReport, send, type FeedbackKind } from '../lib/feedback';
  import './settings.css';

  let info = $state<BuildInfo | null>(null);
  let engineVersion = $state('loading…');
  let persisted = $state('unknown');
  onMount(() => {
    void loadBuildInfo().then((i) => (info = i));
    void loadEngine().then(() => { try { engineVersion = engine.version(); } catch { engineVersion = 'not loaded'; } }).catch(() => (engineVersion = 'not loaded'));
    navigator.storage?.persisted?.().then((p) => (persisted = p ? 'kept (the system will not clear it)' : 'best effort (the system may clear it if space runs low)')).catch(() => {});
  });

  const build = $derived(info ? `${info.git}${info.dirty ? ' (modified)' : ''}${info.builtAt ? ' · ' + info.builtAt : ''}` : 'unknown');
  const where = $derived(platform() === 'ios' ? 'iPhone app' : platform() === 'android' ? 'Android app' : 'Browser');
  const rows = $derived<[string, string][]>([
    ['App version', appVersion() || 'not reported'],
    ['Build', build],
    ['Engine', engineVersion],
    ['Platform', where],
    ['Native bridge', isNative() ? 'present' : 'absent'],
    ['Storage', persisted],
  ]);

  let kind = $state<FeedbackKind>('idea');
  let message = $state('');
  let sending = $state(false);
  let result = $state('');
  async function submit() {
    if (!message.trim() || sending) return;
    sending = true;
    result = '';
    try {
      const r = await buildReport({ kind, message, includeLog: true, includeDetails: true, screenshot: null });
      const out = await send(r.name, r.zip);
      result = out.message;
      if (out.ok) message = '';
    } catch (e) {
      result = `Could not build the report: ${String(e)}`;
    } finally {
      sending = false;
    }
  }
</script>

<div class="set">
  <dl>
    {#each rows as [k, v]}<dt>{k}</dt><dd>{v}</dd>{/each}
  </dl>
  <h3>Feedback</h3>
  <div class="row">
    <select bind:value={kind} aria-label="What kind of feedback">
      {#each Object.entries(KIND_LABEL) as [id, label]}<option value={id}>{label}</option>{/each}
    </select>
    <button class="on" disabled={!message.trim() || sending} onclick={submit}>{sending ? 'Sending…' : 'Send feedback'}</button>
  </div>
  <textarea bind:value={message} rows="3" placeholder="What happened, or what would help?" aria-label="Your feedback"></textarea>
  <p class="note" role="status">{result || 'Sends the app log and a few counts, never the cave itself.'}</p>
</div>

<style>
  dl { display: grid; grid-template-columns: auto 1fr; gap: 4px 14px; margin: 0; font-size: 14px; flex: none; }
  dt { color: var(--muted); }
  dd { margin: 0; min-width: 0; overflow-wrap: anywhere; -webkit-user-select: text; user-select: text; }
  textarea { font: inherit; font-size: 16px; padding: 6px 10px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); resize: none; box-sizing: border-box; width: 100%; flex: 1 1 0; min-height: 64px; -webkit-user-select: text; user-select: text; }
</style>
