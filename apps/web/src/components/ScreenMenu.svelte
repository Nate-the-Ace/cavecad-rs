<script lang="ts">
  // The phone's one menu (spec 2026-12-14-phone-screen-menu): a blue pill at the top left names where you are
  // ("Sketch › Profile") and carries the instrument link dot; tapping it drops a menu from under the top bar, over the
  // screen, listing Caves, Survey, the Sketch views, the Notebook views and every Settings section. A tap outside or a
  // pick closes it, as do Escape and a press anywhere else (the cave name, the avatar). Rows come from lib/screen-menu.ts; counts are read when it opens, not on every change.
  import { BookOpen, ChartLine, Check, ChevronDown, Film, Folder, Images, List, Map as MapIcon, Mic, Settings as Gear, SquareSplitVertical, Table2, Target, Users } from '@lucide/svelte';
  import { menuRows, buttonText, goTo, type MenuIcon, type MenuInput } from '../lib/screen-menu';
  import { phone, showPhoneTab } from '../lib/phone.svelte';
  import { settingsSectionsFor } from '../lib/settings-sections';
  import { registerDefaultSettings } from '../lib/settings-default';
  import { cave } from '../lib/cave.svelte';
  import { tick } from 'svelte';
  import { survey } from '../lib/survey.svelte';
  import { engine } from '../lib/engine';
  import { isClipInfo, isStill } from '../lib/photo-files';

  /** `caveName` is '' when no cave is open (PhoneShell's own reading, which counts a forgotten cave as none). */
  let { gated, caveName, dirty }: { gated: boolean; caveName: string; dirty: boolean } = $props();

  const ICONS: Record<MenuIcon, typeof BookOpen> = { folder: Folder, target: Target, map: MapIcon, chart: ChartLine, square: SquareSplitVertical, list: List, table: Table2, images: Images, film: Film, mic: Mic, users: Users, gear: Gear };
  registerDefaultSettings(); // the sections are registered here too: the menu can open before Settings ever has
  const phoneSections = settingsSectionsFor('phone');
  const sections = phoneSections.map((s) => ({ id: s.id, label: s.label }));
  /** A Settings row's own icon (the section's), else the menu's icon for the row. */
  const iconOf = (id: string, icon: MenuIcon) => (id.startsWith('settings:') ? phoneSections.find((s) => `settings:${s.id}` === id)?.icon : undefined) ?? ICONS[icon];

  let open = $state(false);
  let counts = $state<MenuInput['counts']>({});
  let sectionStation = $state('');

  /** Reads the counts and the section station; done when the menu opens, so the screens pay nothing for it. */
  function readNow() {
    if (gated || !cave.hasCave) {
      counts = {};
      sectionStation = '';
      return;
    }
    const safe = <T,>(f: () => T): T | undefined => {
      try {
        return f();
      } catch {
        return undefined; // a count the engine cannot give is left blank
      }
    };
    counts = {
      shots: safe(() => (cave.trip ? engine.notebookPage(cave.trip)?.totals.shots : undefined)),
      stations: safe(() => engine.shelfSummary()?.stations),
      photos: safe(() => engine.photoList().filter(isStill).length),
      videos: safe(() => engine.photoList().filter(isClipInfo).length),
      notes: safe(() => engine.noteList().length),
      cavers: safe(() => engine.caverList().length),
    };
    sectionStation = (cave.station && safe(() => engine.scene(cave.adjusted).stations.find((s) => s.id === cave.station)?.label)) || '';
  }

  const input = $derived<MenuInput>({
    tab: phone.tab,
    sketch: phone.sketch,
    notebook: phone.notebook,
    settings: phone.settings,
    sections,
    gated,
    caveName,
    unsaved: !!caveName && dirty,
    linked: survey.status === 'connected',
    device: survey.device ?? '',
    sectionStation,
    counts,
  });
  const rows = $derived(menuRows(input));
  const label = $derived(buttonText(input));
  /** The button's icon: the current row's (a Settings section shows its own). */
  const LabelIcon = $derived(iconOf(rows.find((r) => r.current)?.id ?? '', label.icon));
  const linked = $derived(survey.status === 'connected');
  /** The rows in runs of one group (none for Caves and Survey), each run drawn as one labelled group. */
  const blocks = $derived(rows.reduce<{ group?: string; rows: typeof rows }[]>((acc, r) => {
    const last = acc[acc.length - 1];
    if (last && last.group === r.group) last.rows.push(r);
    else acc.push({ group: r.group, rows: [r] });
    return acc;
  }, []));

  let root = $state<HTMLElement | null>(null);
  let button = $state<HTMLButtonElement | null>(null);

  async function toggle() {
    if (open) return close();
    readNow();
    open = true;
    await tick();
    (root?.querySelector<HTMLButtonElement>('.menu button.cur') ?? root?.querySelector<HTMLButtonElement>('.menu button:not(:disabled)'))?.focus();
  }
  function close(refocus = true) {
    open = false;
    if (refocus) button?.focus();
  }
  function pick(id: string, locked: boolean) {
    if (locked) return;
    const to = goTo(id);
    if (to.section !== undefined) phone.settings = to.section;
    showPhoneTab(to.show);
    close(false);
  }
  // any press outside the menu and its button closes it (the cave name and the avatar too), and Escape does
  function outside(e: PointerEvent) {
    if (open && root && !root.contains(e.target as Node)) close(false);
  }
  function key(e: KeyboardEvent) {
    if (open && e.key === 'Escape') {
      e.preventDefault();
      close();
    }
  }
</script>

<svelte:window onpointerdown={outside} onkeydown={key} />

<div class="root" bind:this={root}>
  <!-- the 44pt hit area; the blue pill is drawn inside it -->
  <button class="mbtn" bind:this={button} aria-haspopup="menu" aria-expanded={open} aria-label="{label.screen}{label.view ? `, ${label.view}` : ''}: go to another screen" onclick={toggle}>
    <span class="pill">
      <LabelIcon size={18} />
      <span class="t">{label.screen}{#if label.view}<span class="sep">{" › "}</span>{label.view}{/if}</span>
      <span class="link" class:on={linked} title={linked ? survey.device || 'Connected' : 'No instrument'}></span>
      <span class="chev" class:up={open}><ChevronDown size={18} /></span>
    </span>
  </button>

  {#if open}
    <div class="veil" role="presentation" onclick={() => close(false)}></div>
    <div class="menu" role="menu" aria-label="Screens">
      {#each blocks as b (b.group ?? b.rows[0].id)}
        <div role="group" aria-label={b.group ?? b.rows.map((r) => r.label).join(' and ')}>
          {#if b.group}<h5>{b.group}</h5>{/if}
          {#each b.rows as r (r.id)}
            {@const I = iconOf(r.id, r.icon)}
            <button role="menuitemradio" aria-checked={r.current} class:cur={r.current} class:sub={!!r.group} disabled={r.locked} onclick={() => pick(r.id, r.locked)}>
              <I size={18} />
              <span class="l">{r.label}</span>
              {#if r.detail !== undefined || r.dot}
                <span class="x">{r.detail ?? ''}{#if r.dot === 'unsaved'}<span class="unsaved"></span>{:else if r.dot}<span class="link" class:on={r.dot === 'link-on'}></span>{/if}</span>
              {/if}
              {#if r.current}<span class="ck"><Check size={16} /></span>{/if}
            </button>
          {/each}
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .root { flex: none; display: flex; }
  .mbtn { flex: none; display: inline-flex; align-items: center; min-height: var(--p-hit, 44px); padding: 0; border: 0; background: none; font: inherit; cursor: pointer; touch-action: manipulation; }
  .pill { display: inline-flex; align-items: center; gap: 6px; height: 34px; padding: 0 8px 0 11px; border-radius: var(--sq, 999px); background: var(--accent); color: #fff; font-weight: 600; white-space: nowrap; }
  .sep { opacity: 0.7; font-weight: 400; }
  .chev { display: inline-flex; transition: transform 0.15s; }
  .chev.up { transform: rotate(180deg); }
  .link { width: 8px; height: 8px; border-radius: 50%; border: 1.5px solid currentColor; opacity: 0.6; flex: none; box-sizing: border-box; }
  .link.on { background: var(--ok, #2fb36d); border-color: var(--ok, #2fb36d); opacity: 1; }
  .unsaved { width: 7px; height: 7px; border-radius: 50%; background: var(--warn); flex: none; }
  /* the menu drops from under the top bar (46px below the safe area, PhoneShell .top), full width, over the screen */
  .veil { position: fixed; inset: calc(46px + env(safe-area-inset-top)) 0 0 0; z-index: 60; background: rgb(0 0 0 / 0.45); }
  .menu { position: fixed; z-index: 61; top: calc(46px + env(safe-area-inset-top)); left: 0; right: 0; max-height: calc(100dvh - 46px - env(safe-area-inset-top) - 40px); overflow-y: auto; padding: 6px; background: var(--panel); border-bottom: 1px solid var(--line); border-radius: var(--sq, 0 0 16px 16px); box-shadow: 0 12px 30px rgb(0 0 0 / 0.45); animation: drop 0.16s ease-out; }
  @keyframes drop { from { transform: translateY(-12px); opacity: 0; } to { transform: none; opacity: 1; } }
  .menu h5 { margin: 8px 10px 2px; font-size: var(--small, 11px); font-weight: 500; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); }
  .menu button { width: 100%; min-height: var(--p-hit, 44px); padding: 0 10px; display: flex; align-items: center; gap: 10px; border: 0; border-radius: var(--sq, 8px); background: none; color: var(--text); font: inherit; text-align: left; cursor: pointer; touch-action: manipulation; }
  .menu button.sub { padding-left: 30px; }
  .menu button.cur { background: var(--accent-bg); }
  .menu button:disabled { opacity: 0.4; cursor: default; }
  .menu .l { flex: none; }
  .menu .l + .ck { margin-left: auto; }
  .menu .ck { margin-left: 6px; display: inline-flex; color: var(--accent); }
  .menu .x { margin-left: auto; min-width: 0; display: inline-flex; align-items: center; gap: 5px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; color: var(--muted); font-size: var(--small, 12px); }
</style>
