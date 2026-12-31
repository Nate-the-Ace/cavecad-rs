<script lang="ts">
  // The harness's desktop page (`?work`): the app's real ribbon and dock on a test cave, opened straight in the engine,
  // without the app's sign-in and policy screens. `?work=plumb` opens Plumbline Pit, `&panel=place` a panel. A drawn
  // field-book page can be made from the survey for Scans: `window.__page(name, view, stations)`; `&pages` starts
  // with a plan and a profile of the two longest runs.
  import { onMount, untrack } from 'svelte';
  import ContextMenu from '../src/components/ContextMenu.svelte';
  import ScanFolders from '../src/components/ScanFolders.svelte';
  import Ribbon from '../src/components/Ribbon.svelte';
  import { cave, changed, option } from '../src/lib/cave.svelte';
  import { DEMOS } from '../src/lib/demos';
  import { engine, loadEngine } from '../src/lib/engine';
  import { addFiles, startLocalScans } from '../src/lib/scans.svelte';
  import { initWorkspace, showPanel } from '../src/lib/workspace.svelte';

  const q = new URLSearchParams(location.search);
  let host = $state<HTMLDivElement>();
  let ready = $state(false);

  /** Draws a page the way a caver would (each leg a little off, the page turned) and adds it to Scans. Says where each station was drawn. */
  async function page(name: string, view: string, stations: string[], o = { w: 2000, h: 1400, turn: 0.2, wobble: 0.08 }) {
    const at = engine.sketchView(view, cave.adjusted).stations;
    const pts = stations.map((n) => at.find((s) => s.label === n)!).map((s) => [s.x, -s.y]);
    const [c, s] = [Math.cos(o.turn), Math.sin(o.turn)];
    const bent = pts.map(([x, y], i) => [x * c - y * s + (i ? Math.sin(i * 2.4) * o.wobble * 10 : 0), x * s + y * c + (i ? Math.cos(i * 1.9) * o.wobble * 10 : 0)]);
    const [x0, y0] = [Math.min(...bent.map((p) => p[0])), Math.min(...bent.map((p) => p[1]))];
    const span = Math.max((Math.max(...bent.map((p) => p[0])) - x0) / (o.w * 0.7), (Math.max(...bent.map((p) => p[1])) - y0) / (o.h * 0.6), 1e-6);
    const px = bent.map(([x, y]) => [(x - x0) / span + o.w * 0.15, (y - y0) / span + o.h * 0.2]);
    const canvas = Object.assign(document.createElement('canvas'), { width: o.w, height: o.h });
    const g = canvas.getContext('2d')!;
    g.fillStyle = '#efe9da';
    g.fillRect(0, 0, o.w, o.h);
    g.strokeStyle = '#bcd0d3';
    for (let i = 50; i < o.w; i += 50) g.strokeRect(i, -1, 0.1, o.h + 2);
    for (let i = 50; i < o.h; i += 50) g.strokeRect(-1, i, o.w + 2, 0.1);
    g.strokeStyle = g.fillStyle = '#35353c';
    g.lineWidth = 5;
    for (const side of [-1, 1]) {
      g.beginPath();
      px.forEach((p, i) => {
        const [a, b] = [px[Math.max(0, i - 1)], px[Math.min(px.length - 1, i + 1)]];
        const L = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
        g.lineTo(p[0] - ((b[1] - a[1]) / L) * 45 * side, p[1] + ((b[0] - a[0]) / L) * 45 * side);
      });
      g.stroke();
    }
    g.font = 'italic 34px serif';
    px.forEach((p, i) => (g.strokeRect(p[0] - 5, p[1] - 5, 10, 10), g.fillText(stations[i], p[0] + 14, p[1] - 12)));
    const blob = await new Promise<Blob>((r) => canvas.toBlob((b) => r(b!), 'image/png'));
    addFiles([new File([blob], name, { type: 'image/png' })]);
    return Object.fromEntries(px.map((p, i) => [stations[i], p.map(Math.round)]));
  }

  async function samples() {
    const runs = engine.profileRuns(cave.adjusted).sort((a, b) => b.stations - a.stations).slice(0, 2);
    for (const r of runs) {
      const names = engine.sketchView(`profile:${r.key}`, cave.adjusted).stations.map((s) => s.label).sort((a, b) => a.localeCompare(b, 'en', { numeric: true })).slice(0, 7);
      await page(`${r.key} plan.png`, 'map', names);
      await page(`${r.key} profile.png`, `profile:${r.key}`, names, { w: 2000, h: 1400, turn: 0, wobble: 0.05 });
    }
  }

  // the desktop's look, as App.svelte sets it
  $effect.pre(() => {
    const on = document.documentElement.classList;
    on.add('desk');
    on.toggle('roomy', option('roomy', false));
    on.toggle('nowords', !option('buttonWords', true));
  });

  // a page hidden or shown again by Undo is listed again, as in the app
  onMount(() => startLocalScans());
  onMount(async () => {
    await loadEngine();
    const want = q.get('work') || 'pitfall';
    const demo = DEMOS.find((d) => d.id.startsWith(want)) ?? DEMOS[0];
    engine.openDemo(demo.json);
    cave.name = demo.title;
    cave.hasCave = true;
    cave.trip = engine.notebookTrips().at(-1)?.id ?? '';
    cave.opened += 1;
    changed();
    ready = true;
    Object.assign(window, { __page: page, __engine: engine, __cave: cave, __changed: changed });
    if (q.has('pages')) await samples();
  });
  $effect(() => {
    if (!ready || !host) return;
    const el = host;
    return untrack(() => {
      const stop = initWorkspace(el);
      if (q.get('panel')) showPanel(q.get('panel')!);
      return stop;
    });
  });
</script>

{#if ready}<div class="app"><Ribbon /><div class="dock workspace" bind:this={host}></div></div><ContextMenu /><ScanFolders />{/if}

<style>
  .app { position: fixed; inset: 0; display: flex; flex-direction: column; }
  .dock { flex: 1; min-height: 0; }
</style>
