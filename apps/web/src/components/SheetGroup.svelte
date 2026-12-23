<script lang="ts">
  // The Sheet panel's groups: paper and scale and saving (inline in the panel's bar), the title block's words, which pieces to show (its tab).
  import { onMount } from 'svelte';
  import { Download, Printer, FileImage, Grid3x3 } from '@lucide/svelte';
  import { cave } from '../lib/cave.svelte';
  import { engine, loadEngine, type SheetOptions } from '../lib/engine';
  import { choosePaper, followUnits, orderedScales, sheet, setSheet, sheetShown } from '../lib/sheet.svelte';
  import { downloadSheet, printSheet, setShownPiece, storedHasPiece } from '../lib/sheet-export';
  import { showPanel } from '../lib/workspace.svelte';
  import { grid, newSectionGrid, openGrid } from '../lib/section-grid.svelte';

  /** `inline`: paper and save laid out in one row, for the Sheet panel's one-line bar. */
  let { part, inline = false }: { part: 'paper' | 'title' | 'pieces' | 'save' | 'sections'; inline?: boolean } = $props();
  let opts = $state<SheetOptions | null>(null);
  onMount(() => {
    loadEngine().then(() => (opts = engine.sheetOptions()));
  });
  // the scales of the units the cave is shown in (and the one in use, whatever its kind)
  const scales = $derived(opts ? orderedScales(opts.scales, cave.units, sheet.feetPerInch) : []);
  const tell = (m: string) => engine.log('info', 'sheet', m);
  // the paper follows the units until one is picked
  $effect(() => followUnits(cave.units));
  /** The Legend and Key boxes: the quick sheet's own settings, or whether the shown stored sheet has that piece. */
  const legendOn = $derived.by(() => {
    void cave.version;
    if (!sheetShown.id || !opts) return sheet.showLegend;
    return storedHasPiece(sheetShown.id, 'legend');
  });
  const keyOn = $derived.by(() => {
    void cave.version;
    if (!sheetShown.id || !opts) return sheet.key;
    return storedHasPiece(sheetShown.id, 'key');
  });
  /** Shows or hides the legend: on the quick sheet a setting; on a stored sheet its legend piece (one undo step in Sheets). */
  function setLegend(on: boolean) {
    if (!sheetShown.id) return setSheet({ showLegend: on });
    const r = setShownPiece('legend', on);
    if (r !== 'ok') tell(r);
  }
  /** Shows or hides the key to the passage fill: on the quick sheet a setting; on a stored sheet its key piece. */
  function setKey(on: boolean) {
    if (!sheetShown.id) return setSheet({ key: on });
    const r = setShownPiece('key', on);
    if (r !== 'ok') tell(r);
  }
  /** A grid of every sketched station at the best fit, on this tab's paper; the Sheet panel shows its first sheet and its tab opens. */
  function newGrid() {
    const paper = opts?.papers[sheet.paper]?.name ?? '';
    const g = newSectionGrid(paper, cave.units === 'metric');
    if (g.startsWith('error')) return tell(g);
    // the Sheet panel shows its first sheet; a grid with no sections yet has none, so only its tab opens (to Pick stations)
    if (engine.sheetsList().some((d) => d.auto?.group === g)) grid.show = g;
    openGrid(g);
    showPanel('sheet');
  }
</script>

{#if part === 'paper' && inline}
  <div class="inline">
    <select value={sheet.paper} onchange={(e) => choosePaper(Number(e.currentTarget.value))} aria-label="Paper" title="Paper">
      {#each opts?.papers ?? [] as p, i}<option value={i}>{p.name}</option>{/each}
    </select>
    <select value={sheet.turned} onchange={(e) => setSheet({ turned: Number(e.currentTarget.value) as 0 | 1 | 2 })} aria-label="Way up" title="Way up">
      <option value={2}>Best way up</option><option value={0}>Landscape</option><option value={1}>Portrait</option>
    </select>
    <select value={sheet.feetPerInch} onchange={(e) => setSheet({ feetPerInch: Number(e.currentTarget.value) })} aria-label="Scale" title="Scale">
      <option value={0}>Best fit</option>
      {#each scales as s}<option value={s.feet_per_inch}>{s.label}</option>{/each}
    </select>
  </div>
{:else if part === 'save' && inline}
  <div class="inline">
    <button class="icon" title="Save the sheet as a PNG picture" aria-label="PNG" onclick={() => tell(downloadSheet())}><FileImage size={15} strokeWidth={1.6} /></button>
    <button class="icon" title="Print the sheet (choose Save as PDF there for a PDF)" aria-label="Print" onclick={() => tell(printSheet())}><Printer size={15} strokeWidth={1.6} /></button>
  </div>
{:else if part === 'paper'}
  <div class="col">
    <label class="row"><span class="name">Paper</span>
      <select value={sheet.paper} onchange={(e) => choosePaper(Number(e.currentTarget.value))} aria-label="Paper">
        {#each opts?.papers ?? [] as p, i}<option value={i}>{p.name}</option>{/each}
      </select>
    </label>
    <div class="row">
      <select value={sheet.turned} onchange={(e) => setSheet({ turned: Number(e.currentTarget.value) as 0 | 1 | 2 })} aria-label="Way up">
        <option value={2}>Best way up</option><option value={0}>Landscape</option><option value={1}>Portrait</option>
      </select>
      <select value={sheet.feetPerInch} onchange={(e) => setSheet({ feetPerInch: Number(e.currentTarget.value) })} aria-label="Scale">
        <option value={0}>Scale: best fit</option>
        {#each scales as s}<option value={s.feet_per_inch}>{s.label}</option>{/each}
      </select>
    </div>
  </div>
{:else if part === 'title'}
  <div class="col wide">
    <label class="row"><span class="name">Name</span><input type="text" value={sheet.name} placeholder="The cave's name" maxlength="80" oninput={(e) => setSheet({ name: e.currentTarget.value })} aria-label="Cave name" /></label>
    <label class="row"><span class="name">Notes</span><input type="text" value={sheet.lines.join('; ')} placeholder="Location; surveyed by; date" maxlength="300" oninput={(e) => setSheet({ lines: e.currentTarget.value.split(';').map((x) => x.trim()) })} aria-label="Title block notes" /></label>
  </div>
{:else if part === 'pieces'}
  <div class="col">
    <div class="row">
      <label class="row"><input type="checkbox" checked={sheet.title} onchange={(e) => setSheet({ title: e.currentTarget.checked })} /> Title block</label>
      <label class="row"><input type="checkbox" checked={sheet.bar} onchange={(e) => setSheet({ bar: e.currentTarget.checked })} /> Scale bar</label>
    </div>
    <div class="row">
      <label class="row"><input type="checkbox" checked={sheet.north} onchange={(e) => setSheet({ north: e.currentTarget.checked })} /> North</label>
      <label class="row" title="A key to the passage fill: its colours over the cave's floor range"><input type="checkbox" checked={keyOn} onchange={(e) => setKey(e.currentTarget.checked)} /> Key</label>
      <label class="row" title="What the kinds of line, area and symbol on the sheet mean"><input type="checkbox" checked={legendOn} onchange={(e) => setLegend(e.currentTarget.checked)} /> Legend</label>
    </div>
  </div>
{:else if part === 'sections'}
  <div class="btns">
    <button class="tool" title="A sheet of cross sections in a grid, all at one scale: every station with a section sketch to start with" onclick={newGrid}><Grid3x3 size={22} strokeWidth={1.6} /><span>New section grid</span></button>
  </div>
{:else}
  <div class="btns">
    <button class="tool" onclick={() => tell(downloadSheet())}><FileImage size={22} strokeWidth={1.6} /><span>PNG</span></button>
    <button class="tool" onclick={() => tell(printSheet())}><Printer size={22} strokeWidth={1.6} /><span>Print</span></button>
  </div>
{/if}

<style>
  .col { display: flex; flex-direction: column; gap: 4px; justify-content: center; height: 100%; min-width: 230px; font-size: 12px; overflow: hidden; }
  .col.wide { min-width: 300px; }
  .row { display: flex; align-items: center; gap: 6px; height: 22px; color: var(--text); white-space: nowrap; }
  .name { min-width: 44px; }
  select, input[type='text'] { flex: 1; min-width: 0; height: 22px; box-sizing: border-box; padding: 0 6px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); font: inherit; }
  .btns { display: flex; gap: 4px; align-items: center; height: 100%; }
  .tool { display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 58px; box-sizing: border-box; height: calc(var(--ribbon-body) - 1px); justify-content: center; overflow: hidden; padding: 4px 8px; background: none; border: 0; border-radius: var(--radius); cursor: pointer; font-size: 12px; color: var(--text); }
  .tool:hover { background: var(--panel-2); }
  .inline { display: flex; gap: 4px; align-items: center; font-size: 12px; min-width: 0; }
  .inline select { flex: 0 1 auto; width: auto; min-width: 44px; max-width: 96px; }
  .icon { display: flex; align-items: center; justify-content: center; padding: 2px 5px; }
</style>
