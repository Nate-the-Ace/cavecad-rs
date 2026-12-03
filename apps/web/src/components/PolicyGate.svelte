<script lang="ts">
  // The first thing a visitor sees: the privacy policy, full page. Agreeing is required to use CaveCAD; the Accept button
  // wakes up only once the whole text has been scrolled through (or fits without scrolling).
  import { POLICY, POLICY_DATE, POLICY_VERSION } from '../lib/policy';
  import { acceptPolicy, consent, declinePolicy, rereadPolicy } from '../lib/consent.svelte';

  let scroller = $state<HTMLDivElement>();
  let ratio = $state(0);
  const done = $derived(ratio >= 0.98);

  function measure() {
    const e = scroller;
    if (!e) return;
    const max = e.scrollHeight - e.clientHeight;
    ratio = max <= 4 ? 1 : e.scrollTop / max;
  }
  $effect(() => {
    if (!scroller) return;
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(scroller);
    return () => ro.disconnect();
  });
</script>

{#if consent.needed}
  <div class="gate" role="dialog" aria-modal="true" aria-label="Privacy policy" tabindex="-1" onkeydown={(e) => e.stopPropagation()} onkeyup={(e) => e.stopPropagation()}>
    {#if consent.declined}
      <div class="card">
        <img class="logo" src="/favicon.svg" alt="" width="44" height="44" />
        <h1>CaveCAD needs your agreement</h1>
        <p class="sub">We can't run CaveCAD without the privacy policy. You can read it again whenever you like.</p>
        <button class="btn primary" onclick={rereadPolicy}>Read the policy again</button>
      </div>
    {:else}
      <div class="brand"><img src="/favicon.svg" alt="" width="34" height="34" />CaveCAD</div>
      <h1>Before you start: our privacy policy</h1>
      <p class="sub">Please read to the end. You need to agree to use CaveCAD.</p>
      <div class="doc">
        <div class="prog" role="progressbar" aria-label="Reading progress" aria-valuenow={Math.round(ratio * 100)}><i style="width:{ratio * 100}%"></i></div>
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -- a scrollable region must be reachable by keyboard (Tab, then arrows/PageDown) -->
        <div class="txt" role="region" aria-label="Privacy policy text" bind:this={scroller} onscroll={measure} tabindex="0">
          <p class="meta">Version {POLICY_VERSION} · {POLICY_DATE}</p>
          {#each POLICY as s}
            {#if s.heading}<h2>{s.heading}</h2>{/if}
            {#if s.bullets?.length}<ul>{#each s.bullets as b}<li>{b}</li>{/each}</ul>{/if}
            {#each s.paragraphs ?? [] as p}<p>{p}</p>{/each}
          {/each}
        </div>
      </div>
      <div class="foot">
        <span class="hint">{done ? 'Thanks for reading.' : 'Scroll to the end to enable the agree button.'}</span>
        <button class="btn" onclick={declinePolicy}>Decline</button>
        <button class="btn primary" disabled={!done} onclick={acceptPolicy}>I agree and continue</button>
      </div>
    {/if}
  </div>
{/if}

<style>
  /* clear of a phone's notch or Dynamic Island and its home bar (env() is 0 on a desktop) */
  .gate { position: fixed; inset: 0; z-index: 300; display: flex; flex-direction: column; align-items: center; gap: 12px;
    padding: calc(env(safe-area-inset-top) + 16px) calc(env(safe-area-inset-right) + 16px) calc(env(safe-area-inset-bottom) + 12px) calc(env(safe-area-inset-left) + 16px); background: var(--bg); color: var(--text); overflow: auto; }
  .brand { display: flex; align-items: center; gap: 8px; font-weight: 700; font-size: 16px; color: var(--text-strong); }
  h1 { margin: 0; font-size: 22px; color: var(--text-strong); letter-spacing: -0.02em; text-align: center; }
  .sub { margin: 0; color: var(--muted); text-align: center; }
  .doc { flex: 1; min-height: 0; width: min(720px, 100%); display: flex; flex-direction: column; overflow: hidden; background: var(--panel); border: 1px solid var(--line); border-radius: 12px; }
  .prog { height: 3px; background: var(--panel-2); }
  .prog i { display: block; height: 100%; background: var(--accent); }
  .txt { flex: 1; overflow: auto; padding: 6px 24px 20px; line-height: 1.55; }
  .txt h2 { font-size: 15px; margin: 22px 0 6px; color: var(--text-strong); }
  .txt p, .txt li { margin: 6px 0; }
  .txt ul { padding-left: 20px; margin: 6px 0; }
  .meta { color: var(--muted); font-size: 12px; margin-top: 14px; }
  .foot { width: min(720px, 100%); display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  .hint { flex: 1; color: var(--muted); font-size: 12px; min-width: 160px; }
  /* a phone: the hint on its own line, then Decline and I agree side by side, I agree the wider */
  @media (max-width: 600px) {
    .hint { flex-basis: 100%; }
    .foot .btn { flex: 1; }
    .foot .btn.primary { flex: 2; }
  }
  .btn { padding: 10px 18px; border-radius: var(--radius); border: 1px solid var(--line); background: var(--panel-2); font-weight: 600; cursor: pointer; font: inherit; font-weight: 600; color: var(--text); }
  .btn.primary { background: var(--accent); border-color: var(--accent); color: #fff; }
  .btn:disabled { opacity: 0.45; cursor: not-allowed; }
  .card { margin: auto; max-width: 420px; display: grid; gap: 10px; justify-items: center; text-align: center; padding: 24px; background: var(--panel); border: 1px solid var(--line); border-radius: 12px; }
</style>
