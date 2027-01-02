<script lang="ts">
  // The Handbook shown on top of everything, for a quick look without leaving what you are doing: the phone's way into
  // the Handbook (the user popup's Handbook button, opened at the contents) and the Cavway X1 quick reference. Full screen on a phone, a window on anything bigger. Links in the
  // page open the page they name here; All pages lists every page the reader may read (in-cave pages first) with a
  // search. The page text is escaped by renderMarkdown, so only the markup it writes reaches the screen.
  import { X, ChevronLeft, List } from '@lucide/svelte';
  import { shotUrl, visibleCatalog } from '../handbook/bundle';
  import { renderMarkdown } from '../handbook/markdown';
  import { account } from '../lib/account.svelte';
  import { capabilitiesFor } from '../lib/capabilities';
  import { inCaveFirst } from '../lib/handbook-order';

  let { page = '', list = false, onclose }: { page?: string; list?: boolean; onclose: () => void } = $props();
  const caps = $derived(capabilitiesFor(account.phase, account.member?.role));
  const catalog = $derived(visibleCatalog(caps));
  // the page shown, the ones before it (Back), and whether the contents are showing instead
  // svelte-ignore state_referenced_locally: where it was opened; links and the contents move on from there
  let current = $state(page);
  let back = $state<string[]>([]);
  // svelte-ignore state_referenced_locally
  let listing = $state(list || !page);
  let query = $state('');
  const p = $derived(catalog.byId(current));
  const html = $derived(
    p ? renderMarkdown(p.text, (kind, t) => (kind === 'link' ? (catalog.byId(t)?.text ? `#hb:${t}` : null) : shotUrl(t)), caps.has('server')) : '',
  );
  const groups = $derived(inCaveFirst(catalog.groups()));
  const found = $derived(catalog.search(query));

  // a page picked from the contents goes Back to the contents
  let fromList = $state(false);

  function go(id: string) {
    if (!catalog.byId(id)) return;
    if (listing) {
      fromList = true;
      back = [];
    } else if (current && id !== current) back = [...back, current];
    current = id;
    listing = false;
    query = '';
  }
  function goBack() {
    if (listing) return void (listing = false);
    const prev = back.at(-1);
    if (prev === undefined) return void (fromList && (listing = true));
    back = back.slice(0, -1);
    current = prev;
  }
  function onClick(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest('a[data-page]');
    if (!a) return;
    e.preventDefault();
    go(a.getAttribute('data-page') ?? '');
  }
</script>

<div class="veil" role="presentation" onclick={onclose}>
  <div class="box" role="dialog" aria-modal="true" aria-label={listing ? 'Handbook' : (p?.title ?? 'Quick reference')} tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === 'Escape' && onclose()}>
    <header>
      {#if (listing && current) || (!listing && (back.length || fromList))}<button class="icon" onclick={goBack} aria-label="Back" title="Back"><ChevronLeft size={20} /></button>{/if}
      <b>{listing ? 'Handbook' : (p?.title ?? 'Quick reference')}</b>
      {#if !listing}<button onclick={() => (listing = true)}><List size={18} /> All pages</button>{/if}
      <button onclick={onclose} aria-label="Close"><X size={20} /> Close</button>
    </header>
    {#if listing}
      <nav class="list">
        <input type="search" placeholder="Search the Handbook" bind:value={query} />
        <div class="items">
          {#if query.trim()}
            {#each found as f (f.id)}<button class="item" onclick={() => go(f.id)}>{f.title}</button>{:else}<p class="none">Nothing found.</p>{/each}
          {:else}
            {#each groups as g (g.name)}
              <h4>{g.name}</h4>
              {#each g.pages as it (it.id)}<button class="item" class:here={it.id === current} onclick={() => go(it.id)}>{it.title}</button>{/each}
            {/each}
          {/if}
        </div>
      </nav>
    {:else}
      <!-- eslint-disable-next-line svelte/no-at-html-tags: escaped by renderMarkdown -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="page" onclick={onClick}>{@html html}</div>
    {/if}
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.55); display: grid; place-items: center; z-index: 70; }
  .box { width: min(760px, 94vw); height: min(88vh, 900px); background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: var(--sq, 10px); display: flex; flex-direction: column; outline: none; overflow: hidden; }
  header { display: flex; align-items: center; gap: 8px; padding: 8px 12px; border-bottom: 1px solid var(--line); }
  header button { display: inline-flex; align-items: center; gap: 4px; font: inherit; min-height: 40px; padding: 4px 12px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); }
  header b { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  header button { flex: none; }
  header .icon { padding: 4px 6px; }
  .list { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 8px; padding: 10px 12px; }
  .list input { font: inherit; font-size: 15px; min-height: 40px; padding: 4px 10px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--field, var(--panel-2)); color: var(--text); }
  .items { flex: 1; min-height: 0; overflow: auto; }
  .items h4 { margin: 10px 2px 4px; font-size: var(--small, 11px); text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); }
  .item { display: block; width: 100%; text-align: left; font: inherit; font-size: 15px; min-height: 44px; padding: 6px 10px; border: 0; border-top: 1px solid var(--line); background: none; color: var(--text); }
  .item.here { background: var(--panel-2); }
  .none { color: var(--muted); }
  .page { flex: 1; overflow: auto; padding: 4px 16px 16px; font-size: 14px; line-height: 1.45; }
  .page :global(h1) { font-size: 18px; margin: 10px 0 6px; }
  .page :global(h2) { font-size: 15px; margin: 16px 0 6px; border-bottom: 1px solid var(--line); padding-bottom: 2px; }
  .page :global(h3) { font-size: 14px; margin: 12px 0 4px; }
  .page :global(p), .page :global(ul), .page :global(ol) { margin: 0 0 8px; }
  .page :global(ul), .page :global(ol) { padding-left: 1.3em; }
  .page :global(table) { border-collapse: collapse; margin: 0 0 8px; width: 100%; }
  .page :global(td), .page :global(th) { border: 1px solid var(--line); padding: 4px 8px; text-align: left; vertical-align: top; }
  .page :global(th) { background: var(--panel-2); }
  .page :global(code) { font-family: var(--mono, ui-monospace, monospace); }
  @media (max-width: 600px), (max-height: 500px) {
    .box { width: 100vw; height: 100dvh; border-radius: 0; border: 0; padding-top: env(safe-area-inset-top); padding-bottom: env(safe-area-inset-bottom); box-sizing: border-box; }
  }
</style>
