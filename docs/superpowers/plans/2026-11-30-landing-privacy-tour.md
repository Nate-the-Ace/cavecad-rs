# First-visit Landing, Privacy Gate and Tutorial Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A first-time visitor must accept the privacy policy, lands on a split-hero page (version B) where they pick a name and colour, and is dropped into the cave shelf with a click-to-advance tutorial that covers the shelf, Map, Notebook, drawing, symbols, multi-select and Profile.

**Architecture:** Pure logic (policy text, consent, tour step list and navigation) lives in small dependency-free `lib/*.ts` files with `node --experimental-strip-types` checks. Thin Svelte 5 rune stores and three components (`PolicyGate`, `Landing`, `Tour`) sit on top and mount in `App.svelte`. The tour finds its targets through stable `data-tour` attributes added to existing components (never hashed Svelte class names) and through dockview's panel tabs.

**Tech Stack:** Svelte 5 runes + TypeScript (apps/web), Vite, `@lucide/svelte`, checks as `node --experimental-strip-types tests/*.check.ts`.

**User decisions (already made):**
- Landing = version B (split hero) with the real logo `apps/web/public/favicon.svg`; second path wording "Have an account or invite for expanded features?".
- Privacy policy = full-page gate first; Accept unlocks only after scrolling to the end; Decline shows a "needs your agreement" screen.
- Tutorial opens at the cave shelf, explains its parts, then the rest of the interface; the user clicks the highlighted button to advance; Next only on read-only steps.
- Popup footer: back chevron always shown (dimmed on step 1), unlabelled progress bar, Skip tutorial with a two-stage confirm (Keep going / Skip tutorial; Esc keeps going), popup draggable by its title.
- End card has one button, **Start my own cave** (no "Keep exploring"). **Replay tutorial** lives in the user menu.
- Invited members get member wording and two member-only steps; free users are never told about member features.
- Tutorial is web + desktop only; the phone layout gets its own in-cave tutorial later (tour does not run when `phone.on`).
- The popup must stay out of the way on interactive steps (beside the target, never over the work area).
- **The highlight is live and never blocks the app:** it follows layout changes (panels resized, dragged, maximised, window resized) and the user can keep resizing/using panels during the tour.
- Steps must also cover **symbols** and **multi-select**.
- **On deploy, every current user goes through the policy gate, the landing and the tutorial exactly like a first-time visitor.** Each of the three is gated by a stored version (`cavecad.policy`, `cavecad.landed`, `cavecad.tour`); no current user has those keys, so everyone is asked once. To force everyone again later, bump the version constant. Existing caves, names and settings are kept (nothing is deleted or signed out).

**Spec:** `docs/superpowers/specs/2026-11-30-landing-privacy-tour-design.md`. Prototype to port: `docs/superpowers/mockups/tour-prototype.js` (behaviour reference only; it uses text finders and hashed class names that this plan replaces with `data-tour`).

**Deviations from the spec (decided while planning):**
- Tour progress is not persisted (YAGNI); the tour only starts from the landing page or Replay.
- **Replay tutorial** opens the cave shelf and starts at step 1 (it does not pre-open a sample copy; picking Pitfall Cave in the shelf does that, and the first edit makes the user's own copy).
- The landing is shown only to free visitors (`account.phase === 'anonymous'`) who have not seen the current landing version, **whether or not they already have a saved name** (a returning user's saved name is pre-filled). Signed-in members never see the landing (they are already signed in) but do get the policy gate and the tutorial. Nobody is signed out.
- The tutorial starts by itself, once, for anyone who has not seen the current tour version and is past the gates (free visitor after the landing, or a signed-in member): one rule in `App.svelte`, not a call from the landing.

---

## File structure

Create (`apps/web/src/lib`):
- `policy.ts` — policy text as data, `POLICY_VERSION`, `POLICY_DATE`. No imports.
- `policy-html.ts` — `renderPolicyHtml(version, date, sections)` pure; builds `public/privacy.html`.
- `consent.ts` — pure: parse/need/serialize stored acceptance. No imports.
- `consent.svelte.ts` — rune store `consent`, `acceptPolicy()`, `declinePolicy()`, `rereadPolicy()`.
- `landing.svelte.ts` — rune store `landing`, `finishLanding()`.
- `tour.ts` — pure: step data, visibility, navigation, progress. No imports.
- `tour-ui.ts` — DOM helpers: `find(target)`, `click`, `runSetup`, `complete`, `wallVisible`.
- `tour.svelte.ts` — rune store `tour` and actions.

Create (`apps/web/src/components`): `PolicyGate.svelte`, `Landing.svelte`, `Tour.svelte`.
Create: `apps/web/scripts/make-privacy.ts`; tests `apps/web/tests/policy.check.ts`, `consent.check.ts`, `tour.check.ts`.
Modify: `lib/me.svelte.ts` (colour is chosen and remembered), `App.svelte` (mount), `components/UserMenu.svelte` (Replay), `components/Ribbon.svelte`, `components/DrawTools.svelte`, `components/CaveShelf.svelte` (`data-tour` markers), `public/privacy.html` (generated), `package.json` (scripts), the spec (two lines).

---

### Task 1: Policy source and generated privacy page

**Goal:** One source for the policy text, rendered both in the gate and in `public/privacy.html`, with a check that they cannot drift.

**Files:**
- Create: `apps/web/src/lib/policy.ts`, `apps/web/src/lib/policy-html.ts`, `apps/web/scripts/make-privacy.ts`, `apps/web/tests/policy.check.ts`
- Modify: `apps/web/package.json`, `apps/web/public/privacy.html` (regenerated)

**Acceptance Criteria:**
- [ ] `POLICY_VERSION` is a non-empty string; every section has a heading except the intro.
- [ ] The free-use section says nothing is sent to CaveCAD; the member section says admins can read stored caves.
- [ ] `renderPolicyHtml(...)` output equals the file `public/privacy.html` byte for byte.
- [ ] HTML-special characters in text are escaped.

**Verify:** `cd apps/web && npm run test:policy` → `policy: all passed`

**Steps:**

- [ ] **Step 1: Write the failing test** — create `apps/web/tests/policy.check.ts`:

```ts
// The privacy policy text (lib/policy.ts) and the page that serves it (public/privacy.html) must agree.
// Run: npm run test:policy   (regenerate the page with: npm run gen:privacy)
import { readFileSync } from 'node:fs';
import { POLICY, POLICY_DATE, POLICY_VERSION } from '../src/lib/policy.ts';
import { renderPolicyHtml } from '../src/lib/policy-html.ts';

let failures = 0;
function check(what: string, ok: boolean) {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}

const all = JSON.stringify(POLICY).toLowerCase();
check('has a version', POLICY_VERSION.length > 0);
check('has a date', POLICY_DATE.length > 0);
check('every section after the intro has a heading', POLICY.slice(1).every((s) => s.heading.length > 0));
check('free use: nothing is sent to CaveCAD', all.includes('nothing is sent to cavecad'));
check('members: admins can read stored caves', all.includes('admins can technically read everything'));
check('has a way to leave', POLICY.some((s) => s.heading === 'Leaving'));
check('has a changes section', POLICY.some((s) => s.heading === 'Changes'));

const html = renderPolicyHtml(POLICY_VERSION, POLICY_DATE, POLICY);
check('page names the version', html.includes(`Version ${POLICY_VERSION}`));
check('escapes markup', renderPolicyHtml('1', 'd', [{ heading: 'a<b', paragraphs: ['x & y'] }]).includes('a&lt;b') && renderPolicyHtml('1', 'd', [{ heading: 'h', paragraphs: ['x & y'] }]).includes('x &amp; y'));
const file = readFileSync(new URL('../public/privacy.html', import.meta.url), 'utf8');
check('public/privacy.html is up to date (run: npm run gen:privacy)', file === html);

console.log(failures ? `${failures} failed` : 'policy: all passed');
process.exit(failures ? 1 : 0);
```

- [ ] **Step 2: Run it, expect failure**

Run: `cd apps/web && node --experimental-strip-types tests/policy.check.ts`
Expected: FAIL / ERR_MODULE_NOT_FOUND for `../src/lib/policy.ts`.

- [ ] **Step 3: Write the policy** — create `apps/web/src/lib/policy.ts`:

```ts
// The privacy policy people agree to before using CaveCAD. One source: the gate (PolicyGate.svelte) shows it and
// `npm run gen:privacy` writes it to public/privacy.html (checked by tests/policy.check.ts).
// Change the text => bump POLICY_VERSION so everyone is asked to agree again.

export const POLICY_VERSION = '1';
export const POLICY_DATE = '30 November 2026';

export interface PolicySection {
  /** Empty for the opening paragraph. */
  heading: string;
  paragraphs?: string[];
  bullets?: string[];
}

export const POLICY: PolicySection[] = [
  { heading: '', paragraphs: ["CaveCAD is a cave survey mapping app at cavecad.com, run by Nathan Schonegg. Contact: support@cavecad.com."] },
  {
    heading: 'If you use CaveCAD without an account',
    paragraphs: ['Your caves, your name and your colour stay in this browser on this device. Nothing is sent to CaveCAD. Clearing your browser data deletes them, so export a cave to keep a copy.'],
  },
  {
    heading: 'If you have an account (invited members)',
    paragraphs: ["Your caves are stored on CaveCAD's server and synced to your devices, so you can keep working offline. Only people you give a seat in a cave's room can open it. The server's admins can technically read everything stored on it, including each cave's surveys, sketches, scans and its entrance coordinates."],
  },
  {
    heading: 'What the server knows about members',
    bullets: [
      'Your name and email, from the Google account you sign in with, or the email you enter to get a sign-in code.',
      'The name and colour you choose to show others.',
      'Your caves, including entrance coordinates, and the history of edits made to them.',
      'Who invited you, your role, when you joined and when you were last seen.',
    ],
    paragraphs: ['It is used only to let you sign in and to run CaveCAD. It is not sold, shared or used for advertising.'],
  },
  {
    heading: 'Signing in with Google',
    paragraphs: ['CaveCAD asks Google only for your name and email address. It does not see your Google password, and it does not read your Gmail, Drive or anything else in your Google account through this sign-in.'],
  },
  {
    heading: 'Leaving',
    paragraphs: ['Write to support@cavecad.com to have your account and everything the server knows about you removed. Caves on your own devices and drives are not affected.'],
  },
  { heading: 'Changes', paragraphs: ['If this policy changes in a way that matters, you will be asked to agree again before you continue.'] },
];
```

- [ ] **Step 4: Write the page renderer** — create `apps/web/src/lib/policy-html.ts`:

```ts
// Builds public/privacy.html from the policy text. Pure (no imports) so a plain-node check can run it.

interface Section {
  heading: string;
  paragraphs?: string[];
  bullets?: string[];
}

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/** The whole privacy page as HTML. */
export function renderPolicyHtml(version: string, date: string, sections: Section[]): string {
  const body = sections
    .map((s) => {
      const head = s.heading ? `  <h2>${esc(s.heading)}</h2>\n` : '';
      const bullets = s.bullets?.length ? `  <ul>\n${s.bullets.map((b) => `    <li>${esc(b)}</li>\n`).join('')}  </ul>\n` : '';
      const paras = (s.paragraphs ?? []).map((p) => `  <p>${esc(p)}</p>\n`).join('');
      return head + bullets + paras;
    })
    .join('');
  return `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>CaveCAD privacy</title>
  <style>
    :root { color-scheme: light dark; }
    body { font: 16px/1.5 system-ui, sans-serif; max-width: 40rem; margin: 3rem auto; padding: 0 16px; }
    h1 { font-size: 1.6rem; }
    h2 { font-size: 1.15rem; margin-top: 2rem; }
    .meta { color: #667085; font-size: 0.85rem; }
  </style>
</head>
<body>
  <h1>CaveCAD privacy</h1>
  <p class="meta">Version ${esc(version)} · ${esc(date)}</p>
${body}</body>
</html>
`;
}
```

- [ ] **Step 5: Write the generator** — create `apps/web/scripts/make-privacy.ts`:

```ts
// Writes public/privacy.html from lib/policy.ts. Run: npm run gen:privacy
import { writeFileSync } from 'node:fs';
import { POLICY, POLICY_DATE, POLICY_VERSION } from '../src/lib/policy.ts';
import { renderPolicyHtml } from '../src/lib/policy-html.ts';

writeFileSync(new URL('../public/privacy.html', import.meta.url), renderPolicyHtml(POLICY_VERSION, POLICY_DATE, POLICY));
console.log(`wrote public/privacy.html (version ${POLICY_VERSION})`);
```

- [ ] **Step 6: Add the scripts** — in `apps/web/package.json` add after the `"test:gates"` line:

```json
    "test:policy": "node --experimental-strip-types tests/policy.check.ts",
    "gen:privacy": "node --experimental-strip-types scripts/make-privacy.ts",
```

and append ` && npm run test:policy` to the end of the `"test"` script string (before its closing quote).

- [ ] **Step 7: Generate the page and run the check**

Run: `cd apps/web && npm run gen:privacy && npm run test:policy`
Expected: `wrote public/privacy.html (version 1)` then `policy: all passed`.

- [ ] **Step 8: Commit**

```bash
git add apps/web/src/lib/policy.ts apps/web/src/lib/policy-html.ts apps/web/scripts/make-privacy.ts apps/web/tests/policy.check.ts apps/web/package.json apps/web/public/privacy.html
git commit -m "feat(web): privacy policy as one source, generated page, drift check

Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

---

### Task 2: Consent logic, store and the policy gate

**Goal:** Nothing in the app is usable until the visitor has accepted the current policy version.

**Files:**
- Create: `apps/web/src/lib/consent.ts`, `apps/web/src/lib/consent.svelte.ts`, `apps/web/src/components/PolicyGate.svelte`, `apps/web/tests/consent.check.ts`
- Modify: `apps/web/package.json`

**Acceptance Criteria:**
- [ ] `needsConsent` is true for no value, bad JSON, a different version; false for the current version.
- [ ] `serializeConsent` round-trips through `parseConsent`.
- [ ] The gate covers the whole page; Accept is disabled until the text is scrolled to the end (or fits without scrolling); Decline shows the "needs your agreement" screen with a way back.
- [ ] If storage is blocked, accepting still lets the visit continue (asked again next visit).

**Verify:** `cd apps/web && npm run test:consent` → `consent: all passed`; gate checked in the browser in Task 9.

**Steps:**

- [ ] **Step 1: Write the failing test** — create `apps/web/tests/consent.check.ts`:

```ts
// Stored acceptance of the privacy policy (lib/consent.ts). Run: npm run test:consent
import { needsConsent, parseConsent, serializeConsent, versionSeen } from '../src/lib/consent.ts';

let failures = 0;
function check(what: string, ok: boolean) {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}

check('nothing stored: needs consent', needsConsent(null, '1'));
check('empty string: needs consent', needsConsent('', '1'));
check('bad JSON: needs consent', needsConsent('{nope', '1'));
check('wrong shape: needs consent', needsConsent('{"a":1}', '1'));
check('older version: needs consent again', needsConsent(serializeConsent('1', '2026-11-30T00:00:00Z'), '2'));
check('current version: no consent needed', !needsConsent(serializeConsent('2', '2026-11-30T00:00:00Z'), '2'));
const c = parseConsent(serializeConsent('3', '2026-11-30T10:00:00Z'));
check('round trip', c?.version === '3' && c?.at === '2026-11-30T10:00:00Z');
check('parse of null is null', parseConsent(null) === null);

// Every current user must be asked again after the deploy: none of them has these keys yet.
check('never seen: not seen', !versionSeen(null, '1'));
check('seen the current version', versionSeen('1', '1'));
check('seen an older version: asked again', !versionSeen('1', '2'));
check('a stored empty string is not seen', !versionSeen('', '1'));

console.log(failures ? `${failures} failed` : 'consent: all passed');
process.exit(failures ? 1 : 0);
```

- [ ] **Step 2: Run it, expect failure** — `cd apps/web && node --experimental-strip-types tests/consent.check.ts` → module not found.

- [ ] **Step 3: Write the logic** — create `apps/web/src/lib/consent.ts`:

```ts
// What the browser remembers about the privacy policy: which version was accepted, and when. Pure (no imports).

/** The localStorage key holding the accepted policy. */
export const CONSENT_KEY = 'cavecad.policy';

export interface Consent {
  version: string;
  at: string;
}

/** The stored acceptance, or null when there is none or it is not readable. */
export function parseConsent(raw: string | null): Consent | null {
  if (!raw) return null;
  try {
    const v = JSON.parse(raw);
    return v && typeof v.version === 'string' && typeof v.at === 'string' ? { version: v.version, at: v.at } : null;
  } catch {
    return null;
  }
}

/** True when this visitor has not accepted the current version (so the gate shows). */
export function needsConsent(raw: string | null, currentVersion: string): boolean {
  return parseConsent(raw)?.version !== currentVersion;
}

/** What to store when the visitor accepts. */
export function serializeConsent(version: string, at: string): string {
  return JSON.stringify({ version, at });
}

/** True when a stored plain version string (the landing's, the tutorial's) is the current one. Bump the constant to ask everyone again. */
export function versionSeen(raw: string | null, current: string): boolean {
  return raw === current;
}
```

- [ ] **Step 4: Run, expect pass** — `node --experimental-strip-types tests/consent.check.ts` → `consent: all passed`.

- [ ] **Step 5: Write the store** — create `apps/web/src/lib/consent.svelte.ts`:

```ts
// Has this visitor accepted the current privacy policy? The gate (PolicyGate.svelte) reads this.
import { CONSENT_KEY, needsConsent, serializeConsent } from './consent';
import { POLICY_VERSION } from './policy';

const read = (): string | null => {
  try {
    return localStorage.getItem(CONSENT_KEY);
  } catch {
    return null;
  }
};

export const consent = $state({
  /** True until the current version is accepted: the gate covers the page. */
  needed: needsConsent(read(), POLICY_VERSION),
  /** True after Decline: the "needs your agreement" screen shows. */
  declined: false,
  /** False when the browser would not keep the acceptance (private mode): the visit goes on, the question comes back next time. */
  stored: true,
});

/** The visitor agreed. */
export function acceptPolicy() {
  try {
    localStorage.setItem(CONSENT_KEY, serializeConsent(POLICY_VERSION, new Date().toISOString()));
  } catch {
    consent.stored = false;
  }
  consent.needed = false;
  consent.declined = false;
}

/** The visitor declined. */
export const declinePolicy = () => (consent.declined = true);

/** Back from the declined screen to the policy. */
export const rereadPolicy = () => (consent.declined = false);
```

- [ ] **Step 6: Write the gate** — create `apps/web/src/components/PolicyGate.svelte`:

```svelte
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
  <div class="gate" role="dialog" aria-modal="true" aria-label="Privacy policy" onkeydown={(e) => e.stopPropagation()} onkeyup={(e) => e.stopPropagation()}>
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
        <div class="txt" bind:this={scroller} onscroll={measure} tabindex="0">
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
  .gate { position: fixed; inset: 0; z-index: 300; display: flex; flex-direction: column; align-items: center; gap: 12px; padding: 20px 16px; background: var(--bg); color: var(--text); overflow: auto; }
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
  .btn { padding: 10px 18px; border-radius: var(--radius); border: 1px solid var(--line); background: var(--panel-2); font-weight: 600; cursor: pointer; font: inherit; font-weight: 600; color: var(--text); }
  .btn.primary { background: var(--accent); border-color: var(--accent); color: #fff; }
  .btn:disabled { opacity: 0.45; cursor: not-allowed; }
  .card { margin: auto; max-width: 420px; display: grid; gap: 10px; justify-items: center; text-align: center; padding: 24px; background: var(--panel); border: 1px solid var(--line); border-radius: 12px; }
</style>
```

- [ ] **Step 7: Add the script** — in `apps/web/package.json` add `"test:consent": "node --experimental-strip-types tests/consent.check.ts",` after `"test:policy"`, and append ` && npm run test:consent` to the `"test"` string.

- [ ] **Step 8: Commit**

```bash
git add apps/web/src/lib/consent.ts apps/web/src/lib/consent.svelte.ts apps/web/src/components/PolicyGate.svelte apps/web/tests/consent.check.ts apps/web/package.json
git commit -m "feat(web): privacy policy gate with scroll-to-accept

Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

---

### Task 3: Landing page (version B)

**Goal:** After accepting, a free visitor sees the split-hero landing, picks a name and colour, and either starts the tutorial or takes the sign-in / request-invite path.

**Files:**
- Create: `apps/web/src/lib/landing.svelte.ts`, `apps/web/src/components/Landing.svelte`
- Modify: `apps/web/src/lib/me.svelte.ts`

**Acceptance Criteria:**
- [ ] The landing shows only when: policy accepted, `account.phase === 'anonymous'`, and the current `LANDING_VERSION` has not been finished in this browser. **A saved name does not skip it** (existing users see it too, with their name pre-filled).
- [ ] Start now saves the name and the chosen colour (both remembered), finishes the landing and opens the cave shelf; the tutorial then starts through the single auto-start rule (Task 8), not from here.
- [ ] "Sign in" goes to `/signin`; "Request invite" opens the request-invite dialog.
- [ ] Layout is two columns on desktop, stacked on phone width; uses `/favicon.svg`.

**Verify:** `cd apps/web && npx svelte-check` → 0 errors in new files; visual check in Task 9.

**Steps:**

- [ ] **Step 1: Remember a chosen colour** — in `apps/web/src/lib/me.svelte.ts`, add after the `NAME_KEY` line:

```ts
const COLOR_KEY = 'cavecad.color';
const savedColor = (): string | null => {
  try {
    const c = localStorage.getItem(COLOR_KEY);
    return c && COLORS.includes(c) ? c : null;
  } catch {
    return null;
  }
};
```

and change the `color:` part of the `me` initialiser from `COLORS[[...myId]...]` to `savedColor() ?? COLORS[[...myId].reduce((n, c) => n + c.charCodeAt(0), 0) % COLORS.length]`. Then append at the end of the file:

```ts
/** Sets the colour this device shows to others (remembered in this browser). */
export function setColor(color: string) {
  if (!COLORS.includes(color)) return;
  me.color = color;
  try {
    localStorage.setItem(COLOR_KEY, color);
  } catch {
    /* not remembered */
  }
}
```

- [ ] **Step 2: Write the landing store** — create `apps/web/src/lib/landing.svelte.ts`:

```ts
// Has this browser been through the current landing page? Everyone is asked once, including people who used CaveCAD before
// this existed (they have no `cavecad.landed` key). Bump LANDING_VERSION to ask everyone again.
import { versionSeen } from './consent';

export const LANDING_VERSION = '1';
const KEY = 'cavecad.landed';
const read = (): string | null => {
  try {
    return localStorage.getItem(KEY);
  } catch {
    return null;
  }
};

export const landing = $state({ show: !versionSeen(read(), LANDING_VERSION) });

/** The visitor chose a path: this landing does not come back. */
export function finishLanding() {
  try {
    localStorage.setItem(KEY, LANDING_VERSION);
  } catch {
    /* shown again next visit */
  }
  landing.show = false;
}
```

- [ ] **Step 3: Write the landing** — create `apps/web/src/components/Landing.svelte`:

```svelte
<script lang="ts">
  // The first page for a free visitor (after the privacy gate): what CaveCAD is, a name and colour, and two ways in.
  import { COLORS, me, rename, setColor } from '../lib/me.svelte';
  import { landing, finishLanding } from '../lib/landing.svelte';
  import { consent } from '../lib/consent.svelte';
  import { account } from '../lib/account.svelte';
  import { shelf } from '../lib/shelf.svelte';
  import { requestInviteUi } from '../lib/request-invite.svelte';

  // a returning user's saved name (and colour) are filled in; a new visitor gets the device guess
  let name = $state(me.name);
  let color = $state(me.color);

  const visible = $derived(landing.show && !consent.needed && account.phase === 'anonymous');

  function start() {
    rename(name.trim() || me.name);
    setColor(color);
    finishLanding();
    shelf.open = true; // the tutorial begins at the cave shelf; App.svelte starts it (the one auto-start rule)
  }
  const signIn = () => {
    location.href = '/signin';
  };
  function requestInvite() {
    finishLanding();
    requestInviteUi.show('');
  }
</script>

{#if visible}
  <div class="landing" role="dialog" aria-modal="true" aria-label="Welcome to CaveCAD" onkeydown={(e) => e.stopPropagation()} onkeyup={(e) => e.stopPropagation()}>
    <div class="l">
      <div class="brand"><img src="/favicon.svg" alt="" width="40" height="40" />CaveCAD</div>
      <h1>Survey, sketch and map caves in your browser.</h1>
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
            <button type="button" role="radio" aria-checked={c === color} aria-label={c} class:sel={c === color} style="background:{c}" onclick={() => (color = c)}></button>
          {/each}
        </div>
        <button class="btn primary" type="submit">Start the tutorial cave →</button>
        <p class="fine">Free, no sign-up. Stays on this device.</p>
        <p class="alt">Have an account or invite for expanded features?
          <button type="button" class="link" onclick={signIn}>Sign in</button> · <button type="button" class="link" onclick={requestInvite}>Request invite</button></p>
      </form>
    </div>
  </div>
{/if}

<style>
  .landing { position: fixed; inset: 0; z-index: 250; display: grid; grid-template-columns: 1.15fr 1fr; background: var(--bg); color: var(--text); overflow: auto; }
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
```

- [ ] **Step 4: Type-check** — `cd apps/web && npx svelte-check` → 0 errors.

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/lib/me.svelte.ts apps/web/src/lib/landing.svelte.ts apps/web/src/components/Landing.svelte
git commit -m "feat(web): split-hero landing page with name, colour and two paths

Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

---

### Task 4: Tutorial steps and navigation (pure)

**Goal:** The whole step list, with free and member wording, and the navigation rules, as pure tested data.

**Files:**
- Create: `apps/web/src/lib/tour.ts`, `apps/web/tests/tour.check.ts`
- Modify: `apps/web/package.json`

**Acceptance Criteria:**
- [ ] A free visitor sees exactly 19 steps; a member sees 21 (two member-only steps).
- [ ] The step order is: shelf (6 steps) → Map → Notebook → Draw tab → Linework → Wall → draw → **Symbols (4 steps)** → Profile → **multi-select (2 steps)** → [member: Rooms].
- [ ] No free-visible step text mentions the server, rooms, invites or members.
- [ ] `stepAfter` returns the next index (skipping skippable steps) or `null` after the last; `stepBefore` never goes below 0.
- [ ] `progressPct` is the share of visible steps reached, 0–100.

**Verify:** `cd apps/web && npm run test:tour` → `tour: all passed`

**Steps:**

- [ ] **Step 1: Write the failing test** — create `apps/web/tests/tour.check.ts`:

```ts
// The tutorial's steps and navigation (lib/tour.ts). Run: npm run test:tour
import { STEPS, progressPct, stepAfter, stepBefore, textOf, visibleSteps } from '../src/lib/tour.ts';

let failures = 0;
function check(what: string, ok: boolean) {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}

const free = visibleSteps(false);
const member = visibleSteps(true);
check('free sees 19 steps', free.length === 19);
check('member sees 21 steps', member.length === 21);
check('member-only steps are not in the free list', free.every((s) => !s.member));
check('ids are unique', new Set(STEPS.map((s) => s.id)).size === STEPS.length);
check('starts at the shelf', free[0].id === 'shelf');
const ids = free.map((s) => s.id);
check('shelf steps come before the Map', ids.indexOf('open') < ids.indexOf('welcome'));
check('symbols are covered (4 steps)', ids.filter((i) => i.startsWith('symbols-')).length === 4);
check('multi-select is covered (2 steps)', ['select', 'selection-tab'].every((i) => ids.includes(i)));
check('symbols come after drawing and before Profile', ids.indexOf('draw') < ids.indexOf('symbols-button') && ids.indexOf('symbols-place') < ids.indexOf('profile'));
check('multi-select comes after Profile', ids.indexOf('profile') < ids.indexOf('select'));
check('Rooms is the last member step', member[member.length - 1].id === 'rooms');

// A free visitor is never told about member features.
const banned = /server|rooms?\b|invite|member|account|sync/i;
check('free text never mentions members or the server', free.every((s) => !banned.test(textOf(s, false)) && !banned.test(s.title)));
check('member text differs on the shelf', textOf(STEPS[0], true) !== textOf(STEPS[0], false));

// every step names a target
check('every step has a target', STEPS.every((s) => s.target.length > 0));
// a step is either read-only (Next), a click, or completes itself, never nothing
check('every step can be left', STEPS.every((s) => s.next || s.click || s.completeWhen));

// navigation
check('after step 0 comes 1', stepAfter(free, 0, () => false) === 1);
check('after the last step: null', stepAfter(free, free.length - 1, () => false) === null);
check('skip rule is honoured', stepAfter(free, 0, (s) => s.id === free[1].id) === 2);
check('skipping the last step ends', stepAfter(free, free.length - 2, (s) => s.id === free[free.length - 1].id) === null);
check('back from 3 is 2', stepBefore(free, 3, () => false) === 2);
check('back from 0 stays 0', stepBefore(free, 0, () => false) === 0);
check('back skips skipped steps', stepBefore(free, 3, (s) => s.id === free[2].id) === 1);
check('back never skips below 0', stepBefore(free, 1, (s) => s.id === free[0].id) === 0);

// progress
check('first step is above 0', progressPct(20, 0) === 5);
check('last step is 100', progressPct(20, 19) === 100);
check('empty list is 0', progressPct(0, 0) === 0);

console.log(failures ? `${failures} failed` : 'tour: all passed');
process.exit(failures ? 1 : 0);
```

- [ ] **Step 2: Run, expect failure** — `cd apps/web && node --experimental-strip-types tests/tour.check.ts` → module not found.

- [ ] **Step 3: Write the steps and navigation** — create `apps/web/src/lib/tour.ts`:

```ts
// The first-run tutorial: its steps (what to point at, what to say) and how to move between them. Pure, no imports.
// The screen side is components/Tour.svelte; finding things on screen is lib/tour-ui.ts.
//
// A step's `target` is either `panel:<dock tab title>` (a dock panel, e.g. `panel:Map`) or a `data-tour` name put on
// an element in the app (e.g. `tab-Draw`, `tool-Wall`, `shelf-detail`).

/** Where the popup sits relative to its target (the popup must never cover what the person has to use). */
export type Place = 'below' | 'above' | 'side' | 'inside' | 'center' | 'corner' | 'shelf';

/** Things the tour does to the app so a step's target is on screen (when going back, or if the person wandered off). */
export type SetupName = 'openShelf' | 'drawTab' | 'homeTab' | 'openLinework' | 'endCommand';

/** Conditions that end a step by themselves, watched while it shows. */
export type CompleteName = 'multiSelected' | 'symbolArmed';

export interface TourStep {
  id: string;
  title: string;
  /** One text for everyone, or wording for free visitors and for invited members. */
  text: string | { free: string; member: string };
  target: string;
  /** A read-only step: the Next button moves on. */
  next?: boolean;
  /** The person must click the target; the click moves on. */
  click?: boolean;
  /** Moves on by itself when this becomes true (a Next button is also shown, in case). */
  completeWhen?: CompleteName;
  /** Pressing Esc (putting the tool down) moves on. */
  escAdvances?: boolean;
  /** A short instruction shown in a blue strip, e.g. "Click Draw". */
  hint?: string;
  place?: Place;
  /** Shown to invited members only. */
  member?: boolean;
  setup?: SetupName;
  /** Left out when this is already true (the Linework menu is open all the time on a wide ribbon). */
  skipWhen?: 'wallVisible';
}

export const STEPS: TourStep[] = [
  // ---- the cave shelf ----
  {
    id: 'shelf', title: 'This is your cave shelf', target: 'shelf', next: true, place: 'shelf', setup: 'openShelf',
    text: {
      free: 'Every cave you work on is kept here, in this browser. It opens at startup so you can pick up where you left off. Let us look at its parts.',
      member: 'Every cave you work on is kept here, and synced to the CaveCAD server so it also opens on your other devices. It opens at startup so you can pick up where you left off. Let us look at its parts.',
    },
  },
  {
    id: 'find', title: 'Find a cave', target: 'shelf-rail', next: true, place: 'shelf', setup: 'openShelf',
    text: {
      free: 'Search at the top, then pick from the list. Your own caves come first, then the Samples. A Sample is a practice cave: your first change makes your own copy.',
      member: 'Search at the top, then pick from the list. Your own caves come first, then the Samples. A Sample is a practice cave: your first change makes your own copy. Caves from your other devices, and caves other people shared with you, are listed here too.',
    },
  },
  {
    id: 'server', title: 'Caves on the server', target: 'shelf-list', next: true, place: 'shelf', setup: 'openShelf', member: true,
    text: 'A cave listed under "On your other devices" is on the CaveCAD server but not on this computer yet. Opening it fetches it and keeps a copy here. A cave shared with you shows the owner\'s name, and "watching" if you can look but not edit. One that says "still coming over" opens by itself when the device that has it comes online.',
  },
  {
    id: 'about', title: 'About the cave you picked', target: 'shelf-detail', next: true, place: 'shelf', setup: 'openShelf',
    text: 'How much is surveyed, how many stations and trips, and how well the loops close. Open ends are where surveying can continue. Each row is one trip: a survey session with its shots.',
  },
  {
    id: 'start', title: 'Start something new', target: 'shelf-new', next: true, place: 'shelf', setup: 'openShelf',
    text: 'New cave… begins a blank cave. Import file… brings one in from a file.',
  },
  {
    id: 'buttons', title: 'What the buttons do', target: 'shelf-foot', next: true, place: 'shelf', setup: 'openShelf',
    text: 'Open opens the cave. New trip from… opens it and starts a fresh survey trip at an open end. Start empty (Close, if a cave is already open) puts the shelf away without opening a cave.',
  },
  {
    id: 'open', title: 'Open Pitfall Cave', target: 'shelf-open', click: true, hint: 'Click Open', place: 'shelf', setup: 'openShelf',
    text: 'Open the sample to see the rest of the screen.',
  },
  // ---- around the screen ----
  {
    id: 'welcome', title: 'Welcome to Pitfall Cave', target: 'panel:Map', next: true, place: 'center',
    text: 'A real sample cave, 71 stations. This is the Map: the cave seen from above. In a few clicks you will see where surveying and drawing happen.',
  },
  {
    id: 'notebook', title: 'Survey shots live in the Notebook', target: 'panel:Notebook', next: true, place: 'above',
    text: 'Each shot is a measured line: from station, to station, distance, compass, tilt. Type a new one at the bottom and a new leg appears on the Map.',
  },
  // ---- drawing ----
  {
    id: 'drawtab', title: 'Now, drawing', target: 'tab-Draw', click: true, hint: 'Click Draw', place: 'below',
    text: 'Survey lines are the skeleton. Walls and features are drawn on top. Open the Draw tab.',
  },
  {
    id: 'linework', title: 'Open the Linework tools', target: 'group-Linework', click: true, hint: 'Click Linework', place: 'side', setup: 'drawTab', skipWhen: 'wallVisible',
    text: 'Walls, ledges, pits and more are grouped here.',
  },
  {
    id: 'wall', title: 'Pick Wall', target: 'tool-Wall', click: true, hint: 'Click Wall', place: 'side', setup: 'openLinework',
    text: 'Wall draws the edge of the passage.',
  },
  {
    id: 'draw', title: 'Draw along the passage', target: 'panel:Map', next: true, escAdvances: true, hint: 'Click on the Map to place points', place: 'corner',
    text: 'Click points along the edge of the passage on the Map. Press Esc (or pick the tool again) to put it down. Your first change makes your own copy of this sample.',
  },
  // ---- symbols ----
  {
    id: 'symbols-button', title: 'Symbols', target: 'tool-Symbols', click: true, hint: 'Click Symbols', place: 'below', setup: 'drawTab',
    text: 'Symbols are ready-made pictures for drips, pits, formations and other passage features. Open the Symbols panel.',
  },
  {
    id: 'symbols-panel', title: 'The Symbols panel', target: 'panel:Symbols', next: true, place: 'above',
    text: 'Choose US (NSS) or International (UIS) with the two buttons at the top, then scroll the groups or type a name in Search symbols. Hover a symbol to see its full name.',
  },
  {
    id: 'symbols-pick', title: 'Arm a symbol', target: 'panel:Symbols', completeWhen: 'symbolArmed', next: true, hint: 'Click a symbol', place: 'above',
    text: 'Click any symbol. It stays highlighted while it is armed.',
  },
  {
    id: 'symbols-place', title: 'Place it on the Map', target: 'panel:Map', next: true, escAdvances: true, hint: 'Click on the Map', place: 'corner',
    text: 'Click where it goes on the Map. To aim and size it, click, drag, then let go. Press Esc when you are done placing symbols.',
  },
  // ---- another view ----
  {
    id: 'profile', title: 'The same cave, from the side', target: 'panel:Profile', next: true, place: 'inside',
    text: 'The Profile shows depth along the passage. Anything you draw lives in the view you drew it in.',
  },
  // ---- multi-select ----
  {
    id: 'select', title: 'Select several things', target: 'panel:Map', completeWhen: 'multiSelected', next: true, hint: 'Click two or more stations on the Map', place: 'corner', setup: 'endCommand',
    text: 'Click a survey station on the Map to select it, then click more to add them to the selection. Shift-click a selected one to take it out. Esc clears the selection. Ctrl/Cmd+A selects everything in the view you used last.',
  },
  {
    id: 'selection-tab', title: 'Change them all at once', target: 'tab-context', next: true, place: 'below',
    text: 'This tab holds the settings your selection shares. Change one and it applies to every selected item. A setting that differs between them reads VARIOUS. Press Esc to clear the selection.',
  },
  // ---- members ----
  {
    id: 'rooms', title: 'Work on a cave together', target: 'tool-Rooms', next: true, place: 'below', setup: 'homeTab', member: true,
    text: "A cave's room is how you share it: only people you give a seat in it can open the cave, and you can edit it together at the same time. Open Rooms from the Home tab to manage who is in.",
  },
];

/** The steps this person sees: member-only steps are left out for everyone else. */
export function visibleSteps(member: boolean, all: TourStep[] = STEPS): TourStep[] {
  return all.filter((s) => !s.member || member);
}

/** A step's text in the wording for this person. */
export function textOf(step: TourStep, member: boolean): string {
  return typeof step.text === 'string' ? step.text : member ? step.text.member : step.text.free;
}

/** The index of the next step to show after `from`, skipping those `skip` says to leave out, or null after the last. */
export function stepAfter(steps: TourStep[], from: number, skip: (s: TourStep) => boolean): number | null {
  for (let i = from + 1; i < steps.length; i++) if (!skip(steps[i])) return i;
  return null;
}

/** The index of the step before `from` that is not skipped; stays at 0 (the first step is never skipped). */
export function stepBefore(steps: TourStep[], from: number, skip: (s: TourStep) => boolean): number {
  for (let i = from - 1; i > 0; i--) if (!skip(steps[i])) return i;
  return 0;
}

/** How far through the tour step `index` is, as a whole percent. */
export function progressPct(count: number, index: number): number {
  return count <= 0 ? 0 : Math.round(((index + 1) / count) * 100);
}
```

- [ ] **Step 4: Run, expect pass** — `node --experimental-strip-types tests/tour.check.ts` → `tour: all passed`. If the "never mentions members or the server" check fails, reword the offending free step; do not weaken the check.

- [ ] **Step 5: Add the script** — in `apps/web/package.json` add `"test:tour": "node --experimental-strip-types tests/tour.check.ts",` after `"test:consent"`, and append ` && npm run test:tour` to the `"test"` string.

- [ ] **Step 6: Commit**

```bash
git add apps/web/src/lib/tour.ts apps/web/tests/tour.check.ts apps/web/package.json
git commit -m "feat(web): tutorial step list and navigation, incl. symbols and multi-select

Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

---

### Task 5: Stable `data-tour` markers on the real UI

**Goal:** The tour finds buttons by `data-tour` attributes, never by hashed Svelte class names or button text.

**Files:**
- Modify: `apps/web/src/components/Ribbon.svelte`, `apps/web/src/components/DrawTools.svelte`, `apps/web/src/components/CaveShelf.svelte`

**Acceptance Criteria:**
- [ ] Ribbon tab buttons carry `data-tour="tab-<Name>"`; the contextual tab carries `data-tour="tab-context"`.
- [ ] Every ribbon tool carries `data-tour="tool-<label>"`; a collapsed ribbon group's button carries `data-tour="group-<name>"`; Draw tools (Wall, Ledge…) carry `data-tour="tool-<label>"`.
- [ ] The shelf carries `shelf`, `shelf-rail`, `shelf-list`, `shelf-new`, `shelf-detail`, `shelf-foot`, `shelf-open`.
- [ ] No visual or behaviour change.

**Verify:** `cd apps/web && npx svelte-check` → no new errors; after Task 9, `document.querySelectorAll('[data-tour]').length` in the running app is > 20.

**Steps:**

- [ ] **Step 1: Ribbon tabs and tools** — in `apps/web/src/components/Ribbon.svelte` make these exact edits:

1. `<button class:on={t === active} onclick={() => (active = t)}>{t}</button>` → `<button class:on={t === active} data-tour={`tab-${t}`} onclick={() => (active = t)}>{t}</button>`
2. `<button class="ctx" class:on={active === CONTEXT} onclick={() => (active = CONTEXT)}>{contextName}</button>` → add `data-tour="tab-context"` after `class="ctx"`.
3. `<button class="tool" class:pressed={item.pressed?.()} disabled={item.disabled?.()} title={item.title} onclick={item.run}>` → add `data-tour={`tool-${item.label}`}` after `class="tool"`.
4. `<button class="tool" class:pressed={item.pressed?.()} disabled={item.disabled?.()} title={item.title} role="menuitem" onclick={() => { item.run(); openAt = null; }}>` → add `data-tour={`tool-${item.label}`}` after `class="tool"`.
5. `<button class="tool" class:pressed={openAt?.i === i} aria-haspopup="true"` → `<button class="tool" data-tour={`group-${g.name}`} class:pressed={openAt?.i === i} aria-haspopup="true"`.

- [ ] **Step 2: Draw tools** — in `apps/web/src/components/DrawTools.svelte`, change `<button class="tool" class:pressed={cave.tool === t.key} aria-pressed` to `<button class="tool" data-tour={`tool-${t.label}`} class:pressed={cave.tool === t.key} aria-pressed`.

- [ ] **Step 3: Cave shelf** — in `apps/web/src/components/CaveShelf.svelte` make these edits:

1. `<div class="box" role="dialog" aria-modal="true" aria-label="Caves"` → `<div class="box" data-tour="shelf" role="dialog" aria-modal="true" aria-label="Caves"`
2. `<div class="rail">` → `<div class="rail" data-tour="shelf-rail">`
3. `<div class="list" role="listbox" aria-label="Caves">` → `<div class="list" data-tour="shelf-list" role="listbox" aria-label="Caves">`
4. the rail's button row: the `<div class="row">` line immediately before `<button onclick={() => { shelf.open = false; cave.newDialog = true; }}>New cave…</button>` → `<div class="row" data-tour="shelf-new">`
5. `<div class="detail">` → `<div class="detail" data-tour="shelf-detail">`
6. `<div class="foot">` → `<div class="foot" data-tour="shelf-foot">`
7. `<button class="go" onclick={open}` → `<button class="go" data-tour="shelf-open" onclick={open}`

(`Edit` each with enough surrounding text to be unique; item 4 needs the two-line old string.)

- [ ] **Step 4: Check and commit**

Run: `cd apps/web && npx svelte-check`
Expected: no new errors in these three files.

```bash
git add apps/web/src/components/Ribbon.svelte apps/web/src/components/DrawTools.svelte apps/web/src/components/CaveShelf.svelte
git commit -m "chore(web): data-tour markers for the tutorial

Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

---

### Task 6: Tour runtime: DOM helpers, store, and overlay

**Goal:** The live overlay: a highlight that tracks its target every frame, a popup that stays out of the way, and a tour that never blocks the app.

**Files:**
- Create: `apps/web/src/lib/tour-ui.ts`, `apps/web/src/lib/tour.svelte.ts`, `apps/web/src/components/Tour.svelte`

**Acceptance Criteria:**
- [ ] **Live highlight:** the highlight rectangle is recomputed every animation frame from the target's current position, so resizing a dock splitter, dragging, maximising or resizing the window moves it with the target.
- [ ] **Never blocks:** the highlight layer has `pointer-events: none`; only the popup (and the end card) take pointer events. The user can resize and use panels at any time during the tour.
- [ ] A click on a `click` step's target advances after 120 ms; during that gap the overlay does not re-run setups (the shelf must not reopen after Open).
- [ ] `completeWhen` steps advance by themselves; `next` steps show Next; Esc advances `escAdvances` steps.
- [ ] Back chevron always shown (disabled on step 1); unlabelled progress bar; Skip is two-stage; popup drags by its title.
- [ ] Target missing → popup and highlight hide, and the step's setup is retried at most once a second.
- [ ] The tour ends quietly if the layout turns into the phone layout, **without** being marked seen (the phone's own tutorial comes later).
- [ ] Finishing or skipping stores `cavecad.tour = TOUR_VERSION`; until then the tour counts as unseen and starts by itself (Task 8).
- [ ] End card: single button **Start my own cave**.

**Verify:** `cd apps/web && npx svelte-check` → 0 errors; behaviour verified in Task 9.

**Steps:**

- [ ] **Step 1: DOM helpers** — create `apps/web/src/lib/tour-ui.ts`:

```ts
// How the tour finds and drives the real screen. Targets are `data-tour` names (see lib/tour.ts) or `panel:<title>`.
import type { CompleteName, SetupName } from './tour';

/** True for an element that is drawn on screen (position:fixed elements have no offsetParent, so ask for its boxes). */
export const shown = (e: Element | null): e is HTMLElement => !!e && (e as HTMLElement).getClientRects().length > 0;

/** The element a step points at, or null when it is not on screen right now. */
export function find(target: string): HTMLElement | null {
  if (target.startsWith('panel:')) {
    const title = target.slice('panel:'.length);
    const tab = [...document.querySelectorAll('.dv-tab')].find((t) => t.textContent?.trim() === title);
    const group = tab?.closest('.dv-groupview') as HTMLElement | null;
    return shown(group) ? group : null;
  }
  return [...document.querySelectorAll<HTMLElement>(`[data-tour="${target}"]`)].find(shown) ?? null;
}

/** Presses the element a step points at (a no-op when it is not there). */
export const click = (target: string) => find(target)?.click();

/** True when the Wall tool is already out on the ribbon (a wide ribbon shows the Linework tools without a menu). */
export const wallVisible = () => !!find('tool-Wall');

/** Puts the screen in the state a step needs. */
export function runSetup(name: SetupName) {
  switch (name) {
    case 'openShelf':
      if (!find('shelf')) click('tool-Caves');
      break;
    case 'drawTab':
      click('tab-Draw');
      break;
    case 'homeTab':
      click('tab-Home');
      break;
    case 'endCommand':
      click('tool-Done'); // a running command (the Wall tool) has a Done button; it shows its own ribbon tab and hides the others
      break;
    case 'openLinework':
      click('tab-Draw');
      setTimeout(() => {
        if (!wallVisible()) click('group-Linework');
      }, 120);
      break;
  }
}

/** Whether a self-completing step's condition holds right now. */
export function complete(name: CompleteName): boolean {
  const ctx = find('tab-context')?.textContent?.trim() ?? '';
  if (name === 'multiSelected') return /^Selection \(\d+\)/.test(ctx); // the ribbon's contextual tab for several picks
  if (name === 'symbolArmed') return ctx !== '' && !/^Selection/.test(ctx); // an armed symbol shows its own tab
  return false;
}
```

- [ ] **Step 2: The store** — create `apps/web/src/lib/tour.svelte.ts`:

```ts
// The running tutorial: which step, whether the skip question is up, whether the end card shows. Components/Tour.svelte draws it.
import { can } from './can.svelte';
import { versionSeen } from './consent';
import { phone } from './phone.svelte';
import { stepAfter, stepBefore, visibleSteps, type TourStep } from './tour';
import { click, runSetup, wallVisible } from './tour-ui';

/** Bump to show the tutorial to everyone again (it starts by itself once per browser per version, including for people who used CaveCAD before it existed). */
export const TOUR_VERSION = '1';
const SEEN_KEY = 'cavecad.tour';
const readSeen = (): string | null => {
  try {
    return localStorage.getItem(SEEN_KEY);
  } catch {
    return null;
  }
};

export const tour = $state({
  /** False until this browser has been through (or skipped) the current tutorial: App.svelte starts it by itself. */
  seen: versionSeen(readSeen(), TOUR_VERSION),
  active: false,
  steps: [] as TourStep[],
  i: 0,
  /** "Skip the tutorial?" is showing. */
  confirming: false,
  /** The last step is done: the end card shows. */
  ended: false,
  /** A click on the highlighted button is being handled by the app; the overlay waits before moving on. */
  advancing: false,
  /** Where the person dragged each step's popup to (by step id). */
  moved: {} as Record<string, { x: number; y: number }>,
});

const skip = (s: TourStep) => s.skipWhen === 'wallVisible' && wallVisible();
const arrive = () => {
  const s = tour.steps[tour.i];
  if (s?.setup) runSetup(s.setup);
};

/** Starts the tutorial at step 1 (not on the phone layout, which gets its own). */
export function startTour() {
  if (phone.on) return;
  tour.steps = visibleSteps(can('server'));
  tour.i = 0;
  tour.confirming = false;
  tour.ended = false;
  tour.advancing = false;
  tour.moved = {};
  tour.active = true;
  arrive();
}

/** Moves to the next step, or to the end card after the last. */
export function nextStep() {
  const n = stepAfter(tour.steps, tour.i, skip);
  if (n === null) {
    tour.ended = true;
    return;
  }
  tour.i = n;
  arrive();
}

/** Moves back one step, putting the screen back as that step needs it. */
export function backStep() {
  tour.i = stepBefore(tour.steps, tour.i, skip);
  arrive();
}

export const askSkip = () => (tour.confirming = true);
export const keepGoing = () => (tour.confirming = false);

/** Stops the tutorial without counting it as seen (the layout became the phone's, which has its own tutorial later). */
export function stopTour() {
  tour.active = false;
  tour.confirming = false;
  tour.ended = false;
}

/** The person finished or skipped the tutorial: it is remembered, so it does not start by itself again. */
export function skipNow() {
  stopTour();
  tour.seen = true;
  try {
    localStorage.setItem(SEEN_KEY, TOUR_VERSION);
  } catch {
    /* it starts again next visit */
  }
}

/** The end card's button: put any tool down, go to Home, press New. */
export function startOwnCave() {
  skipNow();
  runSetup('endCommand');
  setTimeout(() => {
    runSetup('homeTab');
    setTimeout(() => click('tool-New'), 150);
  }, 150);
}
```

- [ ] **Step 3: The overlay** — create `apps/web/src/components/Tour.svelte`:

```svelte
<script lang="ts">
  // The tutorial overlay: a highlight round the thing a step is about, and a popup. It never gets in the way:
  // the highlight layer ignores the pointer (panels stay resizable and usable), and the highlight is re-measured
  // every animation frame, so it follows its target when panels are resized, dragged or maximised.
  import { ChevronLeft } from '@lucide/svelte';
  import { can } from '../lib/can.svelte';
  import { phone } from '../lib/phone.svelte';
  import { askSkip, backStep, keepGoing, nextStep, skipNow, startOwnCave, stopTour, tour } from '../lib/tour.svelte';
  import { progressPct, textOf } from '../lib/tour';
  import { complete, find, runSetup } from '../lib/tour-ui';

  const PW = 310;
  const step = $derived(tour.active ? tour.steps[tour.i] : undefined);
  const member = $derived(can('server'));
  const pct = $derived(progressPct(tour.steps.length, tour.i));

  let hole = $state<{ x: number; y: number; w: number; h: number } | null>(null);
  let pos = $state({ x: 0, y: 0 });
  let pop = $state<HTMLDivElement>();
  let triedAt = 0;

  const same = (a: typeof hole, b: NonNullable<typeof hole>) => !!a && a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h;

  function place() {
    const s = step;
    if (!s || tour.ended || tour.advancing) return;
    const el = find(s.target);
    if (!el) {
      // Not on screen (the ribbon is on another tab, a panel is closed): hide, and try to bring the screen to the state this step needs.
      hole = null;
      if (s.setup && Date.now() - triedAt > 1000) {
        triedAt = Date.now();
        runSetup(s.setup);
      }
      return;
    }
    const r = el.getBoundingClientRect();
    const pad = 4;
    const next = { x: r.left - pad, y: r.top - pad, w: r.width + pad * 2, h: r.height + pad * 2 };
    if (!same(hole, next)) hole = next;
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
      x = r.left;
      y = r.bottom + 14;
      if (y + ph > vh - 8) y = r.top - ph - 14;
    }
    pos = { x: Math.max(8, Math.min(x, vw - PW - 8)), y: Math.max(8, Math.min(y, vh - ph - 8)) };
  }

  // Re-measure every frame while the tour runs (cheap: one rect and a compare), and watch for self-completing steps.
  $effect(() => {
    if (!tour.active) return;
    let raf = 0;
    const loop = () => {
      place();
      const s = step;
      if (s?.completeWhen && !tour.advancing && !tour.ended && !tour.confirming && complete(s.completeWhen)) advanceAfterClick();
      raf = requestAnimationFrame(loop);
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
      const el = find(s.target);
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
    <div class="hole" class:pulse={step?.click} style="left:{hole.x}px;top:{hole.y}px;width:{hole.w}px;height:{hole.h}px" aria-hidden="true"></div>
  {/if}

  {#if step && hole && !tour.ended}
    <div class="pop" bind:this={pop} role="dialog" aria-label="Tutorial" style="left:{pos.x}px;top:{pos.y}px;width:{PW}px">
      {#if tour.confirming}
        <h3>Skip the tutorial?</h3>
        <p>You can replay it any time from your user menu.</p>
        <div class="cfb">
          <button class="primary" onclick={keepGoing}>Keep going</button>
          <button onclick={skipNow}>Skip tutorial</button>
        </div>
      {:else}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <h3 onpointerdown={drag} title="Drag to move">{step.title}</h3>
        <p>{textOf(step, member)}</p>
        {#if step.hint}<div class="hint">{step.hint}</div>{/if}
        <div class="pf">
          <button class="bk" aria-label="Back" title="Back" disabled={tour.i === 0} onclick={backStep}><ChevronLeft size={16} /></button>
          <div class="bar" role="progressbar" aria-label="Tutorial progress" aria-valuenow={pct}><i style="width:{pct}%"></i></div>
          <button class="tx" onclick={askSkip}>Skip tutorial</button>
          {#if step.next}<button class="nx" onclick={nextStep}>Next</button>{/if}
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
      </div>
    </div>
  {/if}
{/if}

<style>
  .hole { position: fixed; z-index: 9998; border-radius: 8px; pointer-events: none; box-shadow: 0 0 0 9999px rgba(6, 9, 15, 0.62), 0 0 0 3px var(--accent); }
  .hole.pulse { animation: pulse 1.4s infinite; }
  @keyframes pulse { 50% { box-shadow: 0 0 0 9999px rgba(6, 9, 15, 0.62), 0 0 0 6px var(--accent-bg), 0 0 0 8px var(--accent); } }
  .pop { position: fixed; z-index: 9999; background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: 12px; padding: 14px 16px; box-shadow: 0 14px 44px rgba(0, 0, 0, 0.45); font-size: 14px; }
  h3 { margin: 0 0 4px; font-size: 15px; color: var(--text-strong); }
  .pop h3 { cursor: grab; }
  p { margin: 0; line-height: 1.45; }
  .hint { margin-top: 8px; padding: 6px 9px; background: var(--accent-bg); color: var(--accent); border-radius: 6px; font-weight: 600; font-size: 12px; }
  .pf { display: flex; align-items: center; gap: 8px; margin-top: 12px; }
  .bar { flex: 1; height: 5px; border-radius: 99px; background: var(--line); overflow: hidden; }
  .bar i { display: block; height: 100%; border-radius: 99px; background: var(--accent); transition: width 0.25s; }
  button { font: inherit; cursor: pointer; }
  .bk { display: grid; place-items: center; width: 28px; height: 28px; padding: 0; border-radius: 50%; border: 1px solid var(--line); background: var(--panel-2); color: inherit; }
  .bk:hover:not(:disabled) { background: var(--accent-bg); color: var(--accent); }
  .bk:disabled { opacity: 0.35; cursor: default; }
  .tx { background: none; border: 0; color: var(--muted); font-size: 12px; text-decoration: underline; padding: 4px; white-space: nowrap; }
  .nx, .cfb .primary, .go { background: var(--accent); border: 0; color: #fff; border-radius: 8px; padding: 6px 12px; font-weight: 600; }
  .cfb { display: flex; gap: 8px; margin-top: 12px; justify-content: flex-end; }
  .cfb button { border-radius: 8px; padding: 6px 12px; border: 1px solid var(--line); background: var(--panel-2); color: inherit; }
  .cfb .primary { background: var(--accent); border-color: var(--accent); color: #fff; font-weight: 600; }
  .end { position: fixed; inset: 0; z-index: 9999; display: grid; place-items: center; background: rgba(6, 9, 15, 0.6); }
  .end .c { background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: 12px; padding: 24px; width: 350px; text-align: center; display: grid; gap: 10px; justify-items: center; }
  .end .go { padding: 10px 14px; width: 100%; }
  .end p { opacity: 0.75; }
</style>
```

- [ ] **Step 4: Type-check** — `cd apps/web && npx svelte-check` → 0 errors (this also clears the `startTour` error from Task 3).

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/lib/tour-ui.ts apps/web/src/lib/tour.svelte.ts apps/web/src/components/Tour.svelte
git commit -m "feat(web): live, non-blocking tutorial overlay

Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

---

### Task 7: Replay tutorial in the user menu

**Goal:** A **Replay tutorial** entry in the user menu restarts the tour from the shelf (desktop and web only).

**Files:**
- Modify: `apps/web/src/components/UserMenu.svelte`

**Acceptance Criteria:**
- [ ] The entry shows under Feedback in the menu's tab column; hidden on the phone layout.
- [ ] Clicking it closes the menu, opens the cave shelf, and starts the tour at step 1.

**Verify:** `cd apps/web && npx svelte-check` → 0 errors; clicked in the browser in Task 9.

**Steps:**

- [ ] **Step 1: Imports** — in the `<script>` of `UserMenu.svelte` add:

```ts
  import { shelf } from '../lib/shelf.svelte';
  import { phone } from '../lib/phone.svelte';
  import { startTour } from '../lib/tour.svelte';
```

and after `let root: HTMLDivElement;` add:

```ts
  /** Replay tutorial: close the menu, show the cave shelf, begin at step 1. */
  function replayTutorial() {
    open = false;
    shelf.open = true;
    startTour();
  }
```

- [ ] **Step 2: The entry** — in the template, directly after the `{#each SECTIONS as [id, label]} ... {/each}` block inside `<div class="tabs" ...>`, add:

```svelte
        {#if !phone.on}
          <button role="tab" aria-selected="false" onclick={replayTutorial}>Replay tutorial</button>
        {/if}
```

- [ ] **Step 3: Check and commit**

Run: `cd apps/web && npx svelte-check` → 0 errors.

```bash
git add apps/web/src/components/UserMenu.svelte
git commit -m "feat(web): Replay tutorial in the user menu

Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

---

### Task 8: Mount everything in the app

**Goal:** The gate, landing and tour are live in `App.svelte` in the right order.

**Files:**
- Modify: `apps/web/src/App.svelte`

**Acceptance Criteria:**
- [ ] A first visit shows the policy gate; after Accept, the landing; after Start now, the shelf with the tour at step 1.
- [ ] **A user who already used CaveCAD before this release (saved name, saved caves, maybe signed in) gets the same flow on first load: policy gate, then (if free) the landing with their name pre-filled, then the tutorial. A signed-in member gets the policy gate and the tutorial (no landing, no sign-out). Their caves and settings are untouched.**
- [ ] The tutorial starts by itself exactly once per browser per `TOUR_VERSION`, only when: policy accepted, the engine is ready, not on the phone layout, no request-invite / moved-page / what's-new overlay is up, and the person is either a signed-in member (`ready`) or a free visitor who has finished the landing.
- [ ] A visitor who has accepted the policy, finished the landing and finished or skipped the tour (all three current versions) goes straight to the app on later visits.
- [ ] Stacking order: policy gate (300) above landing (250) above the account gate (100); the tour (9998–9999) sits above all of them except it only runs after the landing.

**Verify:** `cd apps/web && npx svelte-check` → 0 errors; Task 9 walks the flow.

**Steps:**

- [ ] **Step 1: Imports** — in `App.svelte`'s `<script>`, next to the `AccountGate` / `RequestInvite` imports add:

```ts
  import PolicyGate from './components/PolicyGate.svelte';
  import Landing from './components/Landing.svelte';
  import Tour from './components/Tour.svelte';
  import { consent } from './lib/consent.svelte';
  import { landing } from './lib/landing.svelte';
  import { startTour, tour } from './lib/tour.svelte';
  import { requestInviteUi } from './lib/request-invite.svelte';
```

and, in the same `<script>`, after the `whatsNew` effect add:

```ts
  // The tutorial starts by itself, once, for anyone who has not seen this version of it: a free visitor once the landing is
  // done, or a signed-in member (members never see the landing). Everyone who used CaveCAD before this release is in that
  // group on their first load after the update. Skipping or finishing it stores TOUR_VERSION (lib/tour.svelte.ts).
  $effect(() => {
    const clear = !consent.needed && !tour.active && !tour.seen && !phone.on && engineReady && !requestInviteUi.open && !moved && !whatsNew;
    const past = account.phase === 'ready' || (account.phase === 'anonymous' && !landing.show);
    if (clear && past)
      untrack(() => {
        shelf.open = true; // the tutorial begins at the cave shelf
        startTour();
      });
  });
```


- [ ] **Step 2: Mount** — replace

```svelte
<AccountGate />
<RequestInvite />
```

with

```svelte
<AccountGate />
<RequestInvite />
<Landing />
<PolicyGate />
<Tour />
```

(`Landing` hides itself while the policy is unaccepted; `PolicyGate` has the highest z-index.)

- [ ] **Step 3: Full checks**

Run: `cd apps/web && npx svelte-check && npm run test:policy && npm run test:consent && npm run test:tour`
Expected: 0 errors; `policy: all passed`, `consent: all passed`, `tour: all passed`.

- [ ] **Step 4: Commit**

```bash
git add apps/web/src/App.svelte
git commit -m "feat(web): mount privacy gate, landing and tutorial

Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

---

### Task 9: Verify in the real app (browser, desktop and phone width)

**Goal:** Prove the whole first-visit flow works in the running app, including the behaviours the user called out.

**Files:** none changed unless a check fails.

**Acceptance Criteria:**
- [ ] Fresh browser data: the policy gate shows; Accept is disabled until scrolled to the end; Decline shows the declined screen and Read again returns.
- [ ] After Accept: the landing (version B) shows with the real logo; Start now opens the shelf and tour step 1.
- [ ] The tour runs end to end: shelf (6) → Open → Map → Notebook → Draw → Linework → Wall → draw → **Symbols (button, panel, arm, place)** → Profile → **select several (click two stations → advances) → Selection tab** → end card; **Start my own cave** opens the New cave dialog.
- [ ] **While the tour is on a step, drag a dock splitter / resize a panel: the highlight follows the target live and the resize works.**
- [ ] Back works (restores tabs/menus); Skip asks first; Esc keeps going; Replay tutorial restarts at step 1.
- [ ] At phone width (375×812): the policy gate and landing work; no tour starts; no Replay entry.
- [ ] **Existing-user simulation:** with the old state only (`localStorage.setItem('cavecad.name', 'Old Caver')` and a saved cave, none of `cavecad.policy` / `cavecad.landed` / `cavecad.tour`), reload: the policy gate shows, then the landing with "Old Caver" pre-filled, then the tutorial. The saved cave is still in the shelf afterwards.
- [ ] Reload after accepting, finishing the landing and finishing/skipping the tour: no gate, no landing, no tour.
- [ ] Skipping the tour stores `cavecad.tour`; Replay tutorial still works afterwards.
- [ ] Bumping `POLICY_VERSION` to `'2'` shows the gate again (revert after the check).

**Verify:** all of the above observed, plus `cd apps/web && npm test` passes.

**Steps:**

- [ ] **Step 1: Start the app** — `cd apps/web && npm run dev` (background); open `http://localhost:5173` in the Browser pane.
- [ ] **Step 2: Fresh state** — in the page console run `localStorage.clear(); indexedDB.databases().then(d => d.forEach(x => indexedDB.deleteDatabase(x.name)))`, then reload.
- [ ] **Step 3: Walk the checklist above**, taking a screenshot at: the gate, the landing, shelf step 1, the Symbols panel step, the multi-select step after selecting, the end card.
- [ ] **Step 4: Live-highlight check** — on the "Notebook" step, drag the splitter above the bottom strip and confirm the highlight tracks it; on the "Welcome / Map" step, resize the window.
- [ ] **Step 5: Phone width** — resize to the mobile preset, clear storage, reload; confirm gate + landing work and Start now opens the Caves tab with no tour. Reset the viewport to desktop.
- [ ] **Step 6: Full test run** — `cd apps/web && npm test` → all pass. Fix any failure before continuing.
- [ ] **Step 7: Spec corrections** — in the spec, change the Replay sentence to "opens the cave shelf and starts at step 1", and update the step count line to "Nineteen steps (twenty-one for members)" with the symbols and multi-select steps listed. Commit:

```bash
git add docs/superpowers/specs/2026-11-30-landing-privacy-tour-design.md
git commit -m "docs: tutorial spec matches the built steps

Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

---

### Task 10: Push (deploy is a separate decision)

**Goal:** The branch is on GitHub for review. Deploy only on the user's say-so after they have seen the real build and had the privacy text reviewed.

**Steps:**

- [ ] **Step 1: Final checks** — `cd apps/web && npx svelte-check && npm test` → pass.
- [ ] **Step 2: Push** — `git push origin feat/landing-privacy-tour`.
- [ ] **Step 3: Report** — tell the user what was built, what was verified in the browser, and that the privacy policy text is a draft that should be reviewed by a lawyer before launch. Do not deploy.

---

## Self-review notes

- **Spec coverage:** policy gate (T1–2), landing B (T3), tutorial steps incl. shelf, symbols, multi-select, member wording (T4), markers (T5), overlay incl. back chevron, progress bar, two-stage skip, draggable, popup placement, one-button end card, phone off (T6), Replay (T7), mounting (T8), verification incl. live-highlight and non-blocking (T9).
- **Type consistency:** `SetupName`, `CompleteName`, `Place`, `TourStep` are defined in `tour.ts` (T4) and used unchanged in `tour-ui.ts`/`tour.svelte.ts`/`Tour.svelte`; `startTour`, `nextStep`, `backStep`, `askSkip`, `keepGoing`, `skipNow`, `startOwnCave`, `tour` are defined in T6 and used in T3/T7; `COLORS`, `me`, `rename`, `setColor` from `me.svelte.ts` (T3).
- **Native task tools** (`TaskCreate`/`TaskList`) are disabled in this session, so no `.tasks.json` was written; the task sections above are the source of truth.
