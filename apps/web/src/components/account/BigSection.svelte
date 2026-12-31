<script lang="ts">
  // User popup > BIG: the Bloomington Indiana Grotto, which supports CaveCAD's development. Everything it says is in
  // lib/big.ts. In the desktop and phone apps a plain link would open inside CaveCAD's own window, so the system
  // browser gets it (donations are then made outside the app, as the app stores require).
  import { BIG, shownLinks } from '../../lib/big';
  import { isDesktop, openUrlNative } from '../../lib/desktop';
  import { ExternalLink } from '@lucide/svelte';
  import logo from '../../assets/big-logo.png';

  const links = shownLinks(BIG.links);

  function openLink(e: MouseEvent, url: string) {
    if (!isDesktop()) return;
    e.preventDefault();
    void openUrlNative(url);
  }
</script>

<div class="big">
  <img class="logo" src={logo} alt="Bloomington Indiana Grotto logo" width="112" height="112" />
  <h2>{BIG.title}</h2>
  <p class="blurb">{BIG.blurb}</p>
  <div class="links">
    {#each links as l (l.url)}
      <a class="btn" class:primary={l.primary} href={l.url} target="_blank" rel="noopener noreferrer" onclick={(e) => openLink(e, l.url)}>
        <span>{l.label}</span><ExternalLink size={13} aria-hidden="true" />
      </a>
    {/each}
  </div>
</div>

<style>
  .big { display: flex; flex-direction: column; align-items: center; gap: 10px; padding: 18px 16px 16px; text-align: center; }
  .logo { width: 112px; height: 112px; border-radius: 50%; object-fit: cover; display: block; }
  h2 { margin: 2px 0 0; font-size: 16px; color: var(--text-strong); }
  .blurb { margin: 0; color: var(--muted); font-size: var(--small, 12px); max-width: 320px; }
  .links { display: flex; flex-direction: column; gap: 6px; width: 100%; max-width: 300px; margin-top: 4px; }
  .btn { display: flex; align-items: center; justify-content: space-between; gap: 6px; padding: 7px 10px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); font-size: var(--small, 12px); text-decoration: none; }
  .btn:hover { background: var(--accent-bg); }
  .btn.primary { background: var(--accent); color: #fff; border-color: var(--accent); font-weight: 600; }
</style>
