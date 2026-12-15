<script lang="ts">
  // The first page for a free visitor (after the privacy gate): what CaveCAD is, a name and colour, and two ways in.
  import { ArrowRight } from '@lucide/svelte';
  import { COLORS, me, rename, setColor } from '../lib/me.svelte';
  import { landing, finishLanding } from '../lib/landing.svelte';
  import { consent } from '../lib/consent.svelte';
  import { account, startSignIn } from '../lib/account.svelte';
  import { shelf } from '../lib/shelf.svelte';
  import { requestInviteUi } from '../lib/request-invite.svelte';
  import { isDesktop } from '../lib/desktop';
  import { apply, choose, load } from '../lib/theme';

  // a returning user's saved name (and colour) are filled in; a new visitor gets the device guess
  let name = $state(me.name);
  let color = $state(me.color);
  // Choosing a colour re-colours the whole site right here (the app's theme system, tinted from that colour), so a new
  // visitor can pick one they like. It is only a preview until Start: leaving another way puts the saved look back.
  const saved = load();
  let touched = false;
  function pickColor(c: string) {
    color = c;
    touched = true;
    apply({ ...saved, id: 'custom', custom: c });
  }

  const visible = $derived(landing.show && !consent.needed && account.phase === 'anonymous');

  function start() {
    rename(name.trim() || me.name);
    setColor(color);
    if (touched) choose({ ...saved, id: 'custom', custom: color }); // keep the look they picked (an untouched colour leaves an existing theme alone)
    finishLanding();
    shelf.open = true; // the tutorial begins at the cave shelf; App.svelte starts it (the one auto-start rule)
  }
  // the web goes to /signin; the desktop app opens its own browser sign-in (navigating its window to /signin would strand it)
  const signIn = () => void startSignIn();
  function requestInvite() {
    apply(saved); // a preview of a colour is not kept
    finishLanding();
    requestInviteUi.show('');
  }
</script>

{#if visible}
  <div class="landing" role="dialog" aria-modal="true" aria-label="Welcome to CaveCAD" tabindex="-1" onkeydown={(e) => e.stopPropagation()} onkeyup={(e) => e.stopPropagation()}>
    <div class="l">
      <div class="brand"><img src="/favicon.svg" alt="" width="40" height="40" />CaveCAD</div>
      <!-- the apps (desktop, iPad, iPhone) are not a browser: say what is true there -->
      <h1>Survey, sketch and map caves{isDesktop() ? ', online or off.' : ' in your browser.'}</h1>
      <ul>
        <li><span>1</span><div><b>Meet your cave shelf</b> and open a real sample cave.</div></li>
        <li><span>2</span><div><b>Draw the passage</b>: walls, symbols, and selecting many things at once.</div></li>
        <li><span>3</span><div><b>See it from the side</b> in the Profile, then start your own.</div></li>
      </ul>
    </div>
    <div class="r">
      <form class="card" onsubmit={(e) => { e.preventDefault(); start(); }}>
        <label class="lab" for="landing-name">Your name</label>
        <input id="landing-name" class="field" bind:value={name} maxlength="40" autocomplete="name" />
        <span class="lab">Colour</span>
        <div class="sw" role="radiogroup" aria-label="Colour">
          {#each COLORS as c}
            <button type="button" role="radio" aria-checked={c === color} aria-label={c} class:sel={c === color} style="background:{c}" onclick={() => pickColor(c)}></button>
          {/each}
        </div>
        <button class="btn primary" type="submit">Start the tutorial cave <ArrowRight size={16} /></button>
        <p class="fine">Free, no sign-up. Stays on this device.</p>
        <p class="alt">Have an account or invite for expanded features?
          <button type="button" class="link" onclick={signIn}>Sign in</button> · <button type="button" class="link" onclick={requestInvite}>Request invite</button></p>
      </form>
    </div>
  </div>
{/if}

<style>
  /* clear of a phone's notch or Dynamic Island and its home bar (env() is 0 on a desktop) */
  .landing { position: fixed; inset: 0; z-index: 250; display: grid; grid-template-columns: 1.15fr 1fr; background: var(--bg); color: var(--text); overflow: auto;
    padding: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left); }
  .l { padding: 36px 40px; display: flex; flex-direction: column; justify-content: center; gap: 16px; background: var(--panel); border-right: 1px solid var(--line); }
  .brand { display: flex; align-items: center; gap: 8px; font-weight: 700; font-size: 16px; color: var(--text-strong); }
  h1 { margin: 0; font-size: 34px; line-height: 1.1; color: var(--text-strong); letter-spacing: -0.02em; }
  ul { list-style: none; padding: 0; margin: 4px 0; display: grid; gap: 10px; }
  li { display: flex; gap: 10px; line-height: 1.4; }
  li b { color: var(--text-strong); }
  li span { flex: none; width: 22px; height: 22px; border-radius: 50%; background: var(--accent-bg); color: var(--accent); display: grid; place-items: center; font-size: 12px; font-weight: 700; }
  .r { display: grid; place-items: center; padding: 24px; }
  .card { width: min(360px, 100%); display: flex; flex-direction: column; gap: 4px; padding: 22px; background: var(--panel); border: 1px solid var(--line); border-radius: 12px; box-shadow: 0 8px 30px rgba(0, 0, 0, 0.12); }
  .lab { display: block; color: var(--muted); font-size: 12px; margin: 10px 0 4px; }
  .field { font: inherit; padding: 9px 10px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); }
  .sw { display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 16px; }
  .sw button { width: 28px; height: 28px; border-radius: 50%; border: 2px solid transparent; outline: 1px solid var(--line); cursor: pointer; padding: 0; }
  .sw button.sel { border-color: var(--panel); outline: 2px solid var(--accent); }
  .btn { padding: 11px 14px; border-radius: var(--radius); border: 1px solid var(--accent); background: var(--accent); color: #fff; font: inherit; font-weight: 600; cursor: pointer; }
  .fine { margin: 8px 0 0; text-align: center; color: var(--muted); font-size: 12px; }
  .alt { margin: 12px 0 0; text-align: center; color: var(--muted); font-size: 13px; line-height: 1.5; }
  .link { background: none; border: 0; padding: 0; font: inherit; font-weight: 600; color: var(--accent); cursor: pointer; }
  @media (max-width: 760px) {
    .landing { grid-template-columns: 1fr; grid-template-rows: auto 1fr; }
    .l { padding: 20px; gap: 10px; border-right: 0; border-bottom: 1px solid var(--line); }
    h1 { font-size: 24px; }
  }
</style>
