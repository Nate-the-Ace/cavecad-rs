<script lang="ts">
  // The tutorial overlay: a highlight round the thing a step is about, and a popup. It never gets in the way:
  // the highlight layer ignores the pointer (panels stay resizable and usable), and the highlight is re-measured
  // every animation frame, so it follows its target when panels are resized, dragged or maximised.
  import { ChevronLeft } from '@lucide/svelte';
  import { can } from '../lib/can.svelte';
  import { phone } from '../lib/phone.svelte';
  import { askSkip, backFromEnd, backStep, isLastStep, keepGoing, nextStep, redoTour, skipNow, startOwnCave, stopTour, tour } from '../lib/tour.svelte';
  import { placeClear, progressPct, textOf } from '../lib/tour';
  import { cave } from '../lib/cave.svelte';
  import { complete, ensurePanel, ensureTabShowing, find, runSetup } from '../lib/tour-ui';
  import { repair } from '../lib/repair.svelte';

  const PW = 310;
  const step = $derived(tour.active ? tour.steps[tour.i] : undefined);
  const member = $derived(can('server'));
  const pct = $derived(progressPct(tour.steps.length, tour.i));

  let hole = $state<{ x: number; y: number; w: number; h: number } | null>(null);
  /** False while a step's target is not on screen: the highlight stays mounted (faded out) so it can glide to the next target instead of popping in. */
  let holeVisible = $state(false);
  /** A second ring, for a step's `also` target once it is on screen (the contextual tab that appears when something is selected). */
  let ring = $state<{ x: number; y: number; w: number; h: number } | null>(null);
  /** True for a moment after a step change: the highlight and popup glide to their new place. Never while following a target (it would lag behind a panel being resized). */
  let gliding = $state(false);
  let glideTimer: ReturnType<typeof setTimeout> | undefined;
  let lastStep = '';
  $effect(() => {
    const id = step?.id ?? '';
    if (id && id !== lastStep && lastStep !== '') {
      gliding = true;
      clearTimeout(glideTimer);
      glideTimer = setTimeout(() => (gliding = false), 520);
    }
    lastStep = id;
  });
  let pos = $state({ x: 0, y: 0 });
  let pop = $state<HTMLDivElement>();
  let triedAt = 0;
  /** Whether the step showing is the last this person will see: its Next button says Finish. Re-read every frame because it depends on what is on screen (the Selection tab step is skipped when nothing is selected). */
  let last = $state(false);
  /** The target is not on screen and nothing can bring it back: the popup floats in the middle so the person is never stranded. */
  let floating = $state(false);

  const same = (a: typeof hole, b: NonNullable<typeof hole>) => !!a && a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h;

  function place() {
    const s = step;
    if (!s || tour.ended || tour.advancing) return;
    // a dock panel may be a hidden tab in its group (or closed): bring it forward before pointing at it
    if (s.target.startsWith('panel:')) ensurePanel(s.target.slice('panel:'.length));
    if (s.activate) ensureTabShowing(s.target); // a ribbon tab the step is about: make sure its contents are showing
    const el = find(s.target);
    if (!el) {
      // Not on screen (the ribbon is on another tab, a panel is closed): hide, and try to bring the screen to the state this step needs.
      holeVisible = false;
      ring = null;
      if (s.setup) {
        floating = false;
        // (not while the Repair window is up: it has taken the screen, and a step that wants the Caves window open
        // would put that window back behind it. The step's setup runs again when Repair is closed.)
        if (!repair.open && Date.now() - triedAt > 1000) {
          triedAt = Date.now();
          runSetup(s.setup);
        }
      } else {
        floating = true;
        pos = { x: Math.max(8, innerWidth / 2 - PW / 2), y: Math.max(8, innerHeight / 3) };
      }
      return;
    }
    floating = false;
    const tr = el.getBoundingClientRect();
    let r = tr;
    // a step may light more than its target (the ribbon's body next to its tab): one box round them all
    for (const u of s.union ?? []) {
      const e2 = find(u);
      if (!e2) continue;
      const b = e2.getBoundingClientRect();
      const left = Math.min(r.left, b.left), top = Math.min(r.top, b.top);
      r = new DOMRect(left, top, Math.max(r.right, b.right) - left, Math.max(r.bottom, b.bottom) - top);
    }
    const pad = 4;
    const next = { x: r.left - pad, y: r.top - pad, w: r.width + pad * 2, h: r.height + pad * 2 };
    if (!same(hole, next)) hole = next;
    holeVisible = true;
    const also = s.also ? find(s.also) : null;
    if (also) {
      const a = also.getBoundingClientRect();
      const nr = { x: a.left - 5, y: a.top - 5, w: a.width + 10, h: a.height + 10 };
      if (!ring || ring.x !== nr.x || ring.y !== nr.y || ring.w !== nr.w || ring.h !== nr.h) ring = nr;
    } else ring = null;
    const ph = pop?.offsetHeight ?? 170;
    const vw = innerWidth;
    const vh = innerHeight;
    const moved = tour.moved[s.id];
    let x: number;
    let y: number;
    if (moved) {
      ({ x, y } = moved);
    } else if (s.place === 'shelf' && find('shelf')) {
      const b = find('shelf')!.getBoundingClientRect(); // the empty lower right of the shelf, above its button row
      x = b.right - PW - 24;
      y = b.bottom - ph - 78;
    } else if (s.place === 'corner') {
      // the person works inside the target: beside it over a neighbour, else its bottom-right corner
      if (r.right + 14 + PW + 8 <= vw) {
        x = r.right + 14;
        y = r.top + 56;
      } else if (r.left - 14 - PW >= 8) {
        x = r.left - 14 - PW;
        y = r.top + 56;
      } else {
        x = r.right - PW - 16;
        y = r.bottom - ph - 16;
      }
    } else if (s.place === 'center') {
      x = r.left + r.width / 2 - PW / 2;
      y = r.top + r.height / 2 - ph / 2;
    } else if (s.place === 'above') {
      x = r.left + r.width / 2 - PW / 2;
      y = r.top - ph - 14;
    } else if (s.place === 'inside') {
      x = r.left + 24;
      y = r.top + 70;
    } else if (s.place === 'side') {
      x = r.right + 18;
      y = r.top;
    } else {
      x = tr.left; // under the target itself (the popup sits below the whole lit box, but near the tab)
      y = r.bottom + 14;
      if (y + ph > vh - 8) y = r.top - ph - 14;
    }
    // never over what is lit (the person has to see and use it): a step's own spot if it is clear, else the side with the most room.
    // The shelf steps sit on the shelf by design, and a popup the person dragged stays where they put it.
    const lit = { left: next.x, top: next.y, right: next.x + next.w, bottom: next.y + next.h };
    pos = moved || s.place === 'shelf' ? { x: Math.max(8, Math.min(x, vw - PW - 8)), y: Math.max(8, Math.min(y, vh - ph - 8)) } : placeClear({ x, y }, lit, PW, ph, vw, vh);
  }

  // Re-measure every frame while the tour runs (cheap: one rect and a compare), and watch for self-completing steps.
  $effect(() => {
    if (!tour.active) return;
    let raf = 0;
    let lastError = '';
    const loop = () => {
      // the next frame is asked for first: one frame that throws (a panel half torn down, a hot reload mid-edit) must never stop the
      // tour following its targets, or the highlight and popup freeze where they were
      raf = requestAnimationFrame(loop);
      try {
        place();
        last = isLastStep();
        const s = step;
        if (s?.completeWhen && !tour.advancing && !tour.ended && !tour.confirming && complete(s.completeWhen)) advanceAfterClick();
      } catch (e) {
        const msg = String(e);
        if (msg !== lastError) console.error('tour: a frame failed', e); // once per distinct error, not 60 times a second
        lastError = msg;
      }
    };
    raf = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(raf);
  });

  // The app handles the click first; then the next step shows. During the gap the overlay must not "repair" the screen
  // (the target is gone because the click worked, e.g. Open closes the shelf).
  function advanceAfterClick() {
    tour.advancing = true;
    setTimeout(() => {
      tour.advancing = false;
      nextStep();
    }, 120);
  }

  $effect(() => {
    if (!tour.active) return;
    const onClick = (e: MouseEvent) => {
      const s = step;
      if (!s?.click || tour.ended || tour.advancing) return;
      const el = find(s.clickTarget ?? s.target);
      if (el && el.contains(e.target as Node)) advanceAfterClick();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      if (tour.confirming) {
        e.stopPropagation();
        keepGoing();
      } else if (step?.escAdvances && !tour.ended) setTimeout(() => nextStep(), 100);
    };
    document.addEventListener('click', onClick, true);
    addEventListener('keydown', onKey, true);
    return () => {
      document.removeEventListener('click', onClick, true);
      removeEventListener('keydown', onKey, true);
    };
  });

  // The drawing steps finish when the click is lifted: a drag that starts in the Map and then really changes the drawing (a drag with
  // no tool armed only pans the view). The tool then puts itself down and the tour moves on. "Place and scale" wants a drag of at
  // least 24 px (the drag sets the symbol's size and direction); the Wall stroke only needs a short one.
  const STROKE: Record<string, number> = { mapStroke: 12, symbolDragged: 24 };
  $effect(() => {
    if (!tour.active) return;
    let start: { x: number; y: number; v: number } | null = null;
    const watching = () => (step?.completeWhen ? STROKE[step.completeWhen] : undefined);
    const down = (e: PointerEvent) => {
      if (watching() === undefined || e.button !== 0) return;
      const map = find('panel:Map');
      start = map && map.contains(e.target as Node) ? { x: e.clientX, y: e.clientY, v: cave.version } : null;
    };
    const up = (e: PointerEvent) => {
      const s = start;
      start = null;
      const min = watching();
      if (!s || min === undefined || tour.advancing) return;
      if (Math.hypot(e.clientX - s.x, e.clientY - s.y) < min) {
        // a plain click placed a symbol at its default size: say how to set the size (the step stays open, the tool stays armed)
        if (step?.completeWhen === 'symbolDragged') setTimeout(() => { if (cave.version !== s.v && step?.completeWhen === 'symbolDragged') tour.nudge = 'Placed at the default size. Press, drag and let go to set its size and direction.'; }, 250);
        return;
      }
      const id = step?.id;
      setTimeout(() => {
        if (cave.version === s.v || step?.id !== id || tour.advancing) return;
        runSetup('endCommand'); // the click is lifted: the command ends
        advanceAfterClick();
      }, 250);
    };
    document.addEventListener('pointerdown', down, true);
    document.addEventListener('pointerup', up, true);
    return () => {
      document.removeEventListener('pointerdown', down, true);
      document.removeEventListener('pointerup', up, true);
    };
  });

  // the phone layout has its own tutorial (later): end this one quietly if the layout turns into it
  $effect(() => {
    if (phone.on && tour.active) stopTour();
  });

  function drag(e: PointerEvent) {
    const s = step;
    if (!s || !pop) return;
    const r0 = pop.getBoundingClientRect();
    const dx = e.clientX - r0.left;
    const dy = e.clientY - r0.top;
    const move = (m: PointerEvent) => (tour.moved[s.id] = { x: m.clientX - dx, y: m.clientY - dy });
    const up = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
    e.preventDefault();
  }
</script>

{#if tour.active}
  <!-- the highlight: ignores the pointer, so the app underneath stays fully usable -->
  {#if hole && !tour.ended}
    <div class="hole" class:pulse={step?.click || step?.pulse} class:gone={!holeVisible} class:glide={gliding} style="left:{hole.x}px;top:{hole.y}px;width:{hole.w}px;height:{hole.h}px" aria-hidden="true"></div>
  {/if}

  {#if ring && !tour.ended}
    <div class="ring" style="left:{ring.x}px;top:{ring.y}px;width:{ring.w}px;height:{ring.h}px" aria-hidden="true"></div>
  {/if}

  {#if step && (holeVisible || floating) && !tour.ended}
    <div class="pop" class:glide={gliding} bind:this={pop} role="dialog" aria-label="Tutorial" style="left:{pos.x}px;top:{pos.y}px;width:{PW}px">
      {#if tour.confirming}
        <h3>Skip the tutorial?</h3>
        <p>You can replay it any time from your user menu.</p>
        <div class="cfb">
          <!-- Skip sits on the left and Keep going on the right (where Next is), so a second click aimed at the old Skip link cannot end the tour by accident -->
          <button onclick={skipNow}>Skip tutorial</button>
          <button class="primary" onclick={keepGoing}>Keep going</button>
        </div>
      {:else}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <h3 onpointerdown={drag} title="Drag to move">{step.title}</h3>
        <p>{textOf(step, member)}</p>
        {#if tour.nudge || step.hint}<div class="hint">{tour.nudge || step.hint}</div>{/if}
        <div class="pf">
          <button class="bk" aria-label="Back" title="Back" disabled={tour.i === 0} onclick={backStep}><ChevronLeft size={16} /></button>
          <div class="bar" role="progressbar" aria-label="Tutorial progress" aria-valuenow={pct}><i style="width:{pct}%"></i></div>
          <button class="tx" onclick={askSkip}>Skip tutorial</button>
          {#if step.next}<button class="nx" onclick={nextStep}>{last ? 'Finish' : 'Next'}</button>{/if}
        </div>
      {/if}
    </div>
  {/if}

  {#if tour.ended}
    <div class="end" role="dialog" aria-label="Tutorial finished">
      <div class="c">
        <img src="/favicon.svg" alt="" width="48" height="48" />
        <h3>You know the basics</h3>
        <p>Time to start your own cave. You can replay this tutorial any time from your user menu.</p>
        <button class="go" onclick={startOwnCave}>Start my own cave</button>
        <div class="sec">
          <button onclick={backFromEnd}>Back</button>
          <button onclick={redoTour}>Redo tutorial</button>
        </div>
      </div>
    </div>
  {/if}
{/if}

<style>
  .hole { position: fixed; z-index: 9998; border-radius: var(--sq, 8px); pointer-events: none; box-shadow: 0 0 0 9999px rgba(6, 9, 15, 0.62), 0 0 0 3px var(--accent); }
  .hole.pulse { animation: pulse 1.4s infinite; }
  .hole.gone { opacity: 0; }
  /* a second, lighter ring (no dimming) that pulses round something that has just appeared */
  .ring { position: fixed; z-index: 9998; border-radius: var(--sq, 8px); pointer-events: none; border: 2px solid var(--accent); animation: ringpulse 1.1s ease-in-out infinite; }
  @keyframes ringpulse { 0%, 100% { box-shadow: 0 0 0 0 var(--accent); opacity: 1; } 50% { box-shadow: 0 0 0 8px transparent; opacity: 0.55; } }
  @media (prefers-reduced-motion: reduce) { .ring { animation: none; } }
  /* the glide to the next target: only for a moment after a step change (see `gliding`) */
  .hole.glide { transition: left 0.45s cubic-bezier(0.4, 0, 0.2, 1), top 0.45s cubic-bezier(0.4, 0, 0.2, 1), width 0.45s cubic-bezier(0.4, 0, 0.2, 1), height 0.45s cubic-bezier(0.4, 0, 0.2, 1), opacity 0.2s; }
  .pop.glide { transition: left 0.45s cubic-bezier(0.4, 0, 0.2, 1), top 0.45s cubic-bezier(0.4, 0, 0.2, 1); }
  @media (prefers-reduced-motion: reduce) { .hole.glide, .pop.glide { transition: none; } }
  @keyframes pulse { 50% { box-shadow: 0 0 0 9999px rgba(6, 9, 15, 0.62), 0 0 0 6px var(--accent-bg), 0 0 0 8px var(--accent); } }
  .pop { position: fixed; z-index: 9999; background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: var(--sq, 12px); padding: 14px 16px; box-shadow: 0 14px 44px rgba(0, 0, 0, 0.45); font-size: 14px; }
  h3 { margin: 0 0 4px; font-size: 15px; color: var(--text-strong); }
  .pop h3 { cursor: grab; }
  p { margin: 0; line-height: 1.45; }
  .hint { margin-top: 8px; padding: 6px 9px; background: var(--accent-bg); color: var(--accent); border-radius: var(--sq, 6px); font-weight: 600; font-size: var(--small, 12px); }
  .pf { display: flex; align-items: center; gap: 8px; margin-top: 12px; }
  .bar { flex: 1; height: 5px; border-radius: var(--sq, 99px); background: var(--line); overflow: hidden; }
  .bar i { display: block; height: 100%; border-radius: var(--sq, 99px); background: var(--accent); transition: width 0.25s; }
  button { font: inherit; cursor: pointer; }
  .bk { display: grid; place-items: center; width: 28px; height: 28px; padding: 0; border-radius: 50%; border: 1px solid var(--line); background: var(--panel-2); color: inherit; }
  .bk:hover:not(:disabled) { background: var(--accent-bg); color: var(--accent); }
  .bk:disabled { opacity: 0.35; cursor: default; }
  .tx { background: none; border: 0; color: var(--muted); font-size: var(--small, 12px); text-decoration: underline; padding: 4px; white-space: nowrap; }
  .nx, .cfb .primary, .go { background: var(--accent); border: 0; color: #fff; border-radius: var(--sq, 8px); padding: 6px 12px; font-weight: 600; }
  .cfb { display: flex; gap: 8px; margin-top: 12px; justify-content: flex-end; }
  .cfb button { border-radius: var(--sq, 8px); padding: 6px 12px; border: 1px solid var(--line); background: var(--panel-2); color: inherit; }
  .cfb .primary { background: var(--accent); border-color: var(--accent); color: #fff; font-weight: 600; }
  .end { position: fixed; inset: 0; z-index: 9999; display: grid; place-items: center; background: rgba(6, 9, 15, 0.6); }
  .end .c { background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: var(--sq, 12px); padding: 24px; width: 350px; text-align: center; display: grid; gap: 10px; justify-items: center; }
  .end .go { padding: 10px 14px; width: 100%; }
  .end .sec { display: flex; gap: 8px; width: 100%; }
  .end .sec button { flex: 1; padding: 8px 12px; border-radius: var(--sq, 8px); border: 1px solid var(--line); background: var(--panel-2); color: inherit; font: inherit; cursor: pointer; }
  .end .sec button:hover { background: var(--accent-bg); color: var(--accent); }
  .end p { opacity: 0.75; }
</style>
