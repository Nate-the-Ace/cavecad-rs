<script lang="ts">
  // The View tab's Panels group: Map, Profile and Section as buttons, then as many of the other panels as the ribbon has room
  // for (`spare`), and the rest in one dropdown. The ribbon measures the group at its narrowest: three buttons and More.
  import { Activity, BookOpenText, Check, ChevronDown, Compass, FileImage, Layers, Map as MapIcon, MessageCircle, NotebookPen, ScanLine, ScanSearch, Scissors, Shapes, SquareTerminal, SwatchBook, Triangle, Users } from '@lucide/svelte';
  import type { Component } from 'svelte';
  import { PANELS, panelState, togglePanel } from '../lib/workspace.svelte';
  import { showInstruments } from '../lib/features';
  import { can } from '../lib/can.svelte';
  import { extraThatFit } from '../lib/ribbon-fit';

  let { measure = false, spare = 0 }: { measure?: boolean; /** Pixels the ribbon has left beside every group at its narrowest. */ spare?: number } = $props();

  const MAIN: [string, Component<any>][] = [['map', MapIcon], ['profile', Activity], ['section', Scissors]];
  const ICONS: Record<string, Component<any>> = { notebook: NotebookPen, scans: ScanLine, place: ScanSearch, stations: Triangle, symbols: Shapes, layers: Layers, sheet: FileImage, patterns: SwatchBook, survey: Compass, rooms: Users, chat: MessageCircle, handbook: BookOpenText, console: SquareTerminal };
  // the most used first: the first ones get the buttons
  const others = $derived(['notebook', 'scans', 'place', 'stations', 'symbols', 'layers', 'sheet', 'patterns', ...(showInstruments ? ['survey'] : []), ...(can('rooms') ? ['rooms', 'chat'] : []), 'handbook', 'console'].filter((id) => PANELS[id]));
  const GAP = 4; // between buttons, as .tools
  let widths = $state<Record<string, number>>({});
  let moreW = $state(0);
  const fit = $derived(measure ? 0 : extraThatFit(others.map((id) => widths[id] ?? Infinity), GAP, moreW, spare));
  const buttons = $derived<[string, Component<any>][]>([...MAIN, ...others.slice(0, fit).map((id): [string, Component<any>] => [id, ICONS[id]])]);
  const rest = $derived(others.slice(fit));

  let menu = $state<{ x: number; y: number } | null>(null);
  function toggle(e: MouseEvent) {
    if (menu) {
      menu = null;
      return;
    }
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu = { x: Math.max(4, Math.min(r.left, window.innerWidth - 204)), y: r.bottom + 2 };
  }
  function outside(e: PointerEvent) {
    if (menu && !(e.target as Element).closest('.panelsmenu, .morepanels')) menu = null;
  }
</script>

<svelte:window onpointerdown={outside} onresize={() => (menu = null)} onkeydown={(e) => e.key === 'Escape' && menu && (menu = null)} />

<div class="tools" role="group" aria-label="Panels">
  {#each buttons as [id, Icon] (id)}
    <button class="tool" data-tour={`tool-${PANELS[id].title}`} class:pressed={!!panelState.open[id]} aria-pressed={!!panelState.open[id]} tabindex={measure ? -1 : 0} onclick={() => togglePanel(id)}>
      <Icon size={22} strokeWidth={1.6} />
      <span>{PANELS[id].title}</span>
    </button>
  {/each}
  {#if rest.length}
  <button class="tool morepanels" data-tour="tool-More panels" class:pressed={!!menu} aria-haspopup="menu" aria-expanded={!!menu} tabindex={measure ? -1 : 0} onclick={toggle}>
    <ChevronDown size={22} strokeWidth={1.6} />
    <span>More</span>
  </button>
  {/if}
  {#if menu && !measure && rest.length}
    <div class="panelsmenu" role="menu" style:left="{menu.x}px" style:top="{menu.y}px">
      {#each rest as id}
        <button role="menuitemcheckbox" aria-checked={!!panelState.open[id]} onclick={() => togglePanel(id)}>
          <span class="tick">{#if panelState.open[id]}<Check size={14} />{/if}</span>{PANELS[id].title}
        </button>
      {/each}
    </div>
  {/if}
  {#if !measure}
    <!-- the buttons that may be added, unseen, so we know how wide each is -->
    <div class="sizes" aria-hidden="true" inert>
      {#each others as id (id)}
        {@const Icon = ICONS[id]}
        <span class="tool" bind:offsetWidth={widths[id]}><Icon size={22} strokeWidth={1.6} /><span>{PANELS[id].title}</span></span>
      {/each}
      <span class="tool" bind:offsetWidth={moreW}><ChevronDown size={22} strokeWidth={1.6} /><span>More</span></span>
    </div>
  {/if}
</div>

<style>
  .tools { display: flex; align-items: center; gap: 4px; height: 100%; }
  .tool { display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 58px; box-sizing: border-box; height: calc(var(--ribbon-body) - 1px); justify-content: center; overflow: hidden; padding: 4px 8px; background: none; border: 0; border-radius: var(--radius); cursor: pointer; font-size: 12px; color: var(--text); }
  .sizes { position: absolute; left: 0; top: 0; display: flex; visibility: hidden; pointer-events: none; white-space: nowrap; }
  .tool:hover { background: var(--panel-2); }
  .tool.pressed { background: var(--accent-bg); }
  .panelsmenu { position: fixed; z-index: 101; width: 200px; box-sizing: border-box; padding: 4px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 6px 20px rgb(0 0 0 / 0.3); max-height: 70vh; overflow: auto; }
  .panelsmenu button { display: flex; align-items: center; gap: 6px; width: 100%; height: 28px; padding: 0 8px; background: none; border: 0; border-radius: var(--radius); color: var(--text); cursor: pointer; font: inherit; font-size: 13px; text-align: left; }
  .panelsmenu button:hover { background: var(--panel-2); }
  .tick { display: inline-grid; place-items: center; width: 14px; color: var(--accent); }
</style>
