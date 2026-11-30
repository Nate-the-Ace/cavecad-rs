# First-visit landing, privacy agreement and tutorial — design

Date: 2026-11-30. Status: approved in conversation, awaiting written-spec review.

## Goal

A first-time visitor to cavecad.com is up and working fast: agree to the privacy policy, pick a name,
land in a demo cave, and learn the build buttons through a click-to-advance tutorial.

## User decisions

- User creator = **both paths**: "Start now" (free, local profile) and "Sign in / request invite" (existing flow).
- First cave = **bundled demo cave** (`apps/web/src/lib/demos.ts`) with walkthrough popups anchored to the real buttons used to build caves. The user must click the highlighted button to advance.
- Agreement = **full-page privacy policy first**: scroll to the end, then Accept. Nothing else is reachable before accepting.

## Flow

1. No stored acceptance for the current policy version → **PolicyGate** (full page). Accept enables after scrolling to the end. Decline shows a "CaveCAD needs this to run" screen with a way back.
2. Accepted → **Landing card**: display name + colour (stored on this device), buttons **Start now** and **Sign in / request invite** (reuses `AccountGate` / `request-invite`).
3. Start now → open the demo cave and start the **tour**.
4. Returning visitor with current acceptance and a profile → straight to the app. A policy version bump re-asks at step 1.

## Existing users (decided 2026-11-30)

On deploy, every current user goes through the policy gate, the landing (free users; their saved name is pre-filled) and the tutorial exactly like a first visit. Each is gated by a stored version (`cavecad.policy`, `cavecad.landed`, `cavecad.tour`); current users have none of these keys, so all are asked once, and bumping a version constant asks everyone again. Signed-in members get the gate and the tutorial but no landing and are not signed out. Caves, names and settings are never deleted.

## Landing design: version B (split hero), chosen 2026-11-30

Mockup: `docs/superpowers/mockups/landing-versions.html` (tab B). Left: real CaveCAD logo (`apps/web/public/favicon.svg`), headline, three steps (named after the tutorial's real steps), small cave drawing to be replaced by a demo-cave screenshot. Right: name, colour, **Start the tutorial cave**, and the link "Have an account or invite for expanded features?". On phones the pitch stacks above the card.

## Units

- `lib/policy.ts` — policy text as data plus `POLICY_VERSION`. One source for the gate and `/privacy.html` (generated at build, so they cannot drift).
- `lib/consent.ts` (pure) — `readConsent`, `acceptPolicy(version, now)`, `needsConsent(stored, version)`; storage injected, so it is testable.
- `lib/tour.ts` (pure) — step list (`id`, `target` data-tour name, text), `nextStep`, skip, restart, progress persisted via injected storage.
- `components/PolicyGate.svelte`, `components/Landing.svelte`, `components/TourPopup.svelte` — UI only.
- `data-tour="..."` attributes added to the real toolbar buttons; a missing target skips that step instead of blocking.
- `App.svelte` mounts the gate and landing before the workspace.

## Tutorial decisions (2026-11-30, from the live prototype `docs/superpowers/mockups/tour-prototype.js`)

- **Scope: web app and desktop app (Tauri) only.** The phone app gets its own in-cave tutorial later, as a separate piece of work; nothing here is built for the phone layout, and the tour code must not depend on phone-only UI.

- Thirteen steps on the real UI. First the **cave shelf** (the Caves dialog that opens at startup), six steps: the shelf overall, search and list (your caves, then Samples), the details pane (stats, open ends, trips), New cave… and Import file…, what Open / New trip from… / Start empty do, then click **Open** on Pitfall Cave. Then the rest of the screen: Map, Notebook, Draw tab, Linework, Wall, draw on the Map, Profile. The shelf popup sits in the empty lower right of the details pane so it never covers a part being explained. Then an end card with one button, **Start my own cave** (puts the Wall tool down, goes to Home, presses New). No "Keep exploring" button.
- **Member wording.** An invited, signed-in member (`can('server')` / `can('rooms')`) sees member text on the shelf steps (synced to the server, caves from other devices and shared caves listed) plus two member-only steps: "Caves on the server" (after Find a cave) and "Work on a cave together" (Rooms, after Profile). A free user's tour never mentions members or the server, following the rule in `member-features.ts` (no teasers anywhere but the Request invite page).
- Popup footer: back chevron on the left (always drawn; dimmed and inert on step 1), an unlabelled progress bar (share of the steps this person will see), Skip tutorial, Next (read-only steps only). Skip is two-stage: it first asks "Skip the tutorial?" with Skip tutorial on the left and Keep going on the right, under where the Skip link was (Esc keeps going), so a stray click cannot end it. Back restores the UI a step needs (ribbon tab, dropdown open or shut).
- **Replay tutorial** is an entry in the user menu (`components/UserMenu.svelte`, under Feedback). It opens a fresh copy of the Pitfall Cave sample (the user's own cave stays untouched) and starts at step 1.
- On steps where the person works inside the target (drawing on the Map), the popup sits beside it over a neighbouring panel, never over the work area. Any popup can also be dragged by its title.
- If a step's target is not on screen the popup hides, so it never covers the button the user must press.

- **The tool ends when the click is lifted (tutorial only).** On the Wall step and the symbol step, a drag that starts in the Map and really changes the drawing ends the command and moves on (Wall: any drag of 12 px or more; symbol: 24 px or more, since the drag sets the size). Next and Esc remain as ways out.
- Symbols are three steps: the Symbols button, **the panel step (also finishes when the person clicks a symbol, so the tour follows what they do instead of waiting for Next)**, and Place and scale. A plain click that places a symbol at the default size shows a nudge ("Placed at the default size. Press, drag and let go...") and keeps the step open. Free users now see 18 steps, members 20.
- The multi-select step finishes only on **two or more stations and nothing else** (a station plus a drawn line share no settings, so the Selection tab would be empty). A mixed selection keeps the step open with the hint "Your selection mixes stations and drawn lines... Shift-click the line to take it out, or press Esc and start again."
- The symbol step is **Place and scale it**: it finishes only when the person presses on the Map, drags out a symbol (24 px or more) and the drawing actually changes. A plain click still places one (default size) but does not finish the step.

## Policy content (draft, lawyer to review before launch)

Current `public/privacy.html` says caves live on the server. That is wrong for free users. New text covers:
- Free use: caves, name and colour stay in the browser (IndexedDB / localStorage); nothing is sent to CaveCAD.
- Members: existing server rules (admins can read stored caves, entrance coordinates travel with caves, name/email/edit timing known, Google sign-in scope, deletion on request).
- Contact support@cavecad.com; operator Nathan Schonegg; version and date at the top.

## Tutorial steps

Final list chosen from the real toolbar when implementing (survey shot entry, sketch, scans, save/sync), shown to the user for sign-off before coding it.

## Errors and edge cases

- Storage blocked (private mode): show the gate every visit, still usable; say so on the landing card.
- Existing signed-in members: the gate applies too (acceptance also recorded server-side is a later step, not here).
- Phone layout (`phone.on`, `lib/phone.svelte.ts`): the tutorial does not run and the **Replay tutorial** entry is not shown. Landing and policy gate still apply; **Start the tutorial cave** opens the demo cave with no tour. Resizing a desktop window narrow mid-tour ends it quietly.

## Testing

- `consent.check.ts`, `tour.check.ts` with `node --experimental-strip-types`.
- `npx svelte-check` in `apps/web`; manual browser pass on desktop width; at phone width check the tour stays off and the landing still works.
- Run `python3 tools/make_code_index.py` after adding public items.
