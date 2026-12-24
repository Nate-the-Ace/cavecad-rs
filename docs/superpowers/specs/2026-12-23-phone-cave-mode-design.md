# Phone cave mode: design

Date: 2026-12-23. Status: decided with Nathan (option B of three, then twelve picks, then nine on roles and the
pre-trip). Mockups: `docs/prototypes/phone-in-cave-mockup.html` (the three options and what comes out),
`docs/prototypes/phone-in-cave-b-mockup.html` (option B, live, one phone) and
`docs/prototypes/phone-roles-pretrip-mockup.html` (two phones: pre-trip, roles, flags, out of range).

## Why

The phone carries the whole app behind one screen menu: Caves, Survey, Sketch (Map, Profile, Section), Notebook
(Shots, Stations, Photos, Videos, Notes, Cavers), six Settings sections, the user popup, the Survey More sheet, the
full draw-type dropdown, the symbol picker and the registry properties strip. Underground, with gloves and mud, a
person needs about a fifth of that. Nathan: trim the phone to what is needed in-cave during active survey, remove
everything else from that workflow.

## Decisions

1. **Option B**: one screen. The sketch fills the phone; the survey is a card along the bottom.
2. **Locked cave mode**: a door in (Start survey) and a door out (hold End trip). Outside cave mode the phone keeps
   today's screens (Caves, Notebook, Settings, the screen menu); inside, only the cave-mode screen exists.
3. **No laser control on the phone yet** (it is forthcoming): no Shoot / Take shot, no Laser on/off, no Feature shot,
   no "Fire on its own". Every shot is taken with the X1's own button.
4. **Undo shot is replaced by Previous shot**: it moves back through the shot sequence in order and removes nothing.
5. The card is **open** when a survey starts.
6. Drawing tools are **two dropdown buttons, Lines and Symbols**, plus the Eraser, in a bar along the **bottom of the
   map**, just above the card. Menus open upward.
7. The menus list **every Draw type and symbol**, with the ones picked at the entrance first.
8. A tool **stays armed** after a line or symbol until **Done** or another tool is picked. **Done** is a button at the
   top right of the map, shown only while a line type, a symbol or the Eraser is armed (Nathan, 2026-12-23: not a
   Put down row in the menus).
9. **Next station**: the person presses it by default; a setting at Start survey switches to moving on by itself when
   the leg arrives.
10. A new X1 shot **does not open** a closed card.
11. A shot arriving while a person looks back with Previous shot **does not move them**: they stay on the earlier shot
    and Latest shows a count of new shots.
12. On an earlier shot a person may change **From / To and a typed note**; a To station makes it a leg, no To (empty or `-`) a splay: that is the defining rule, so there is no Leg / Splay switch anywhere (Nathan, 2026-12-23). No deleting shots in the cave.
13. **Views: Plan, Profile and Section** (Section at the standing station).
14. **Sweeps the X1 runs on its own** show their progress on the card (shot count, Finish); nothing on the phone starts
    one or fires the X1.
15. **Several phones, one trip.** The phone with the X1 is the **primary**: it starts the trip, gives each phone its
    roles, and alone changes roles or ends the trip. The others contribute. The phones link to each other directly (no
    network), so shots, drawings, changes and media reach every phone.
16. **Roles are Plan, Profile and Section**: what that phone's person draws. A phone holds any, all or none; every phone
    can add photos, clips and voice notes. Duplicates are allowed (teaching in the cave) but called out.
17. **Pre-trip** can be planned at home (cave, trip, team); the primary phone starts from it at the entrance and may
    change any of it. **Start at** any station, marked leads first.
18. **Checks only warn**, never stop the survey (a missing role, a phone still copying, calibration age).
19. **Changes to shots from a drawing phone are flagged** with who made them; the primary phone can look at and revert
    each one, and so can the phone that made it.
20. **Sync whenever connected, at the entrance, and at planned sync stops** (Nathan, 2026-12-23): rock and distance
    will break any radio link for much of a trip. The whole trip is copied to every phone at the entrance. After that,
    phones sync by themselves whenever they are connected (live while in range, catching up when they meet), and the
    trip also plans **sync stops** so data is reliably spread: **every 30 minutes, with no setting** (Nathan,
    2026-12-23). When one is due, the primary phone's card says "Sync stop due · 30 min since A12" and every other
    phone's top line says "Sync stop due · find Nathan" (each by its own clock). **Sync stop** (also a sync button in
    the primary phone's top bar) lists every phone, in range or not, syncs each as it comes close, and ends with
    "Every phone up to date" (Danger marks included); Carry on leaves without waiting. Roles are separate enough that phones work apart without stepping on each other. Apart
    is normal and said quietly in grey ("Apart from Nathan · last synced 17:33 · syncs when you meet"); a meeting says
    what came across ("Synced with Ari · 3 drawings in · A14 section placed"). A Danger marked while apart is repeated
    in red to every phone when they meet.
20a. **The X1 phone hands out the survey; only sections work ahead** (Nathan, 2026-12-23). Only the X1 phone makes
    survey data (shots, stations) and it hands that data to every other phone; sketches from any phone attach to
    stations by **name**. The Plan phone is usually the X1 phone too, so Plan follows the survey as it is shot: at
    pre-trip the X1 holder gets Plan by default. Plan and Profile do not work ahead of the survey.
    **Sections are the one kind drawn far ahead**: the Section view's **At** chip opens a dropdown under it: the
    standing station (the default, follows the survey), the latest surveyed stations, and at the bottom a text box for a
    station not surveyed yet (type the name, Go or Enter). No bottom sheet. A section drawn ahead is
    kept by that station's name, the way a photo is kept by a typed label until its station exists
    (`crates/cave-photo`), and is placed and turned to face along the passage when a station of that name arrives (on
    the X1 phone at once; elsewhere at the next sync): "Drawing ahead at A14 · placed when the survey reaches A14". A
    name the survey never reaches keeps its section, listed for the desktop to place by hand.
21. **Joining** (code, nearby, QR) gets its own mockup before it is decided.
22. **Danger** (asked for by many project cavers): a symbol any phone can mark, pinned in red at the top of Symbols
    (and a Danger button on a phone with no drawing roles, marking at the standing station). Placing one asks what it
    is (Loose rock, Unstable floor, Bad air, Drop, Flooding, Other) and an optional note; it is kept with who marked it,
    the trip and the nearest station. It draws red with its hazard beside it, every phone on the trip gets a red alert
    ("Ari marked danger near A12: Drop"), tapping one shows its note, who and when, and the pre-trip Check lists every
    danger already in the cave. In the file it is a symbol entity like the others, with its hazard and note as registry
    properties (so it bulk-edits and shows on the desktop); on sheets it prints in Map Style like any symbol.
23. **Deleting drawn things on the phone** (must ship). Two ways, both one undo step in that view's history, put back
    by the drawing bar's Undo:
    - **Tap to pick, then Delete**: with no tool armed, tapping a drawn line, symbol (Danger included) or text on a
      phone that draws in that view picks it (it glows) and shows its name with **Delete**. Today the phone has no way
      to delete a picked drawn thing: `edit.delete` / `deleteSelection` (`lib/view-clip.svelte.ts`) is reached only by
      the desktop's right-click menu (`lib/context-items.ts`) and the Del key; `PhoneObjectSettings` / `PickActions`
      offer no Delete. Cave mode calls the same `deleteSelection`.
    - **Eraser**: beside Lines and Symbols; a tap or drag removes what it touches anywhere along a line, not only near
      its points (check `lib/eraser-drag.ts` against long straight stretches with few points).
    A Danger's own sheet has Delete too. Whether a Danger should instead be marked cleared is still open.

## What a person sees

### Pre-trip (the door in)

On the primary phone, five steps (`Get ready`): **Cave**, **Trip**, **Team**, **Phones**, **Check**. A trip planned at
home fills the first three ("planned" on the stepper) and opens at Phones.

- **Cave**: the caves on the phone, and ones only on the server (Get, while there is signal).
- **Trip**: new or carry on the last; name and date; **Start at**: marked leads first, then any station; **Prefix** for
  new stations and the **First new station**, worked out as one more than the highest number already used with that
  prefix (a dot after a prefix that ends in a digit: X1 gives X1.1), or typed (a name already in the survey is
  refused); declination worked out from the cave's place and the date.
- **Team**: the cavers going (the trip's team, `cave-team`), each with roles Plan / Profile / Section.
- **Phones**: add phones (method to be decided); each receives a copy of the cave so it works with no signal, is held
  by a caver (guessed from who is signed in on it) and draws that caver's roles unless changed here.
- **Check**: X1 and battery, calibration age, every phone copied and charged, every role on some phone, duplicates;
  then **Next station** (Press / When the leg arrives) and **Lines and symbols first**. Nothing here stops Start.

A joining phone shows: looking for surveys → copying the cave (progress) → who holds it, what it draws, the trip →
into cave mode when the primary phone starts (or as soon as its copy finishes, if it joins late).

### Cave mode (option B)

**Top bar**: the standing station and the next ("A12 → A13", tap to rename either), the X1 pill (green dot; amber
"Reconnect" when the link drops, tap to reconnect), and **End**. No screen menu, no cave name, no avatar.

**The map** fills the space between the top bar and the card:

- Top left: **Plan | Profile | Section** switch and **Fit**. Section is drawn at the standing station.
- Bottom bar: **Undo / Redo** (the view's own history, never shots), then **Lines ▾**, **Symbols ▾**, **Eraser**.
  - A dropdown's button shows "Lines" / "Symbols" until one is armed, then the armed item's icon and name, highlighted.
  - Its menu: the entrance picks, then the rest of the list (Danger pinned first in Symbols).
    Each line type shows a short sample of how it draws; the armed item is ticked. Choosing closes the menu.
  - Touching the map while a menu is open only closes the menu.
- With no tool armed: drag pans, pinch zooms, a tap on a station opens **Photo / Clip / Note** for that station.
- Shots draw as they arrive (legs gold, splays thin). The standing station is ringed green; the shot being looked at
  with Previous shot is lit blue.

**The card** (open at the start; tap or drag its handle to close to one line, and back):

- Open, live: **Tape / Compass / Clino** of the latest shot (they flash when a shot lands), **At → Next** names,
  **L R U D** for the standing station (filled by splays near a side, or typed through `LengthField`),
  **Photo / Clip / Note** at the standing station (with counts), and the dock: **Previous shot** | **Next station A13**.
  Next station glows once the leg has arrived; with "Move on when the leg arrives" the phone moves on by itself and the
  button stays for the rare manual step.
- Closed: one line, **Previous shot** arrow, the latest reading and what it was ("A12 splay"), and open.
- A sweep the X1 is running: a row with its kind, station and shot count, and **Finish**. No other sweep controls.
- A dropped link: an amber row ("X1 link lost. Shots wait on the X1 until it is back."), and Reconnect on the pill.
- Held readings (Write at once off) and the stored-shots card stay as today.
- A voice note or clip being recorded: the red recording bar under the top bar, with Stop.

**Previous shot**:

- Steps back one shot at a time through the whole trip, in order. Nothing is removed, ever.
- The card shows a banner, **Shot 32 of 35 · A12 splay**, and **Latest**. The reading boxes are outlined in blue.
- **From** and **To** can be renamed (tap), **Leg / Splay** switched, and a **Note** typed. A changed shot reads
  "revised" in the banner. LRUD and Photo / Clip / Note are hidden while looking back.
- The dock becomes **Previous shot** | **Next shot**; on the newest it reads **Latest shot** and returns to live, as
  does Latest in the banner.
- A shot arriving meanwhile does not move the person: Latest reads **Latest · 1 new** (the count grows).
- Closed card: back and forward arrows either side of the reading, and "shot 32/35".

### End trip (the door out)

End opens a sheet: the trip's shots, stations and media, the sync state ("queued for when there is signal"),
**Hold to end trip** (about 1.2 s; a bump never ends it) and **Back to survey**. Ending saves, leaves cave mode and
returns to the ordinary phone screens. If the app closes or the battery dies in cave mode, it reopens in cave mode at
the same station.

### Roles underground

- **The primary phone** always has the survey card (it holds the X1). With no roles its card stays open and its map
  shows the survey only; with roles it draws in those views and the card can close.
- **Another phone** has no card. Its roles are words in the top bar ("Profile · Section") and they are the view
  switch: tapping one shows that view (one role: just its name). There is no separate view bar on the map; the map
  keeps only Fit and, in Section, the At chip. The drawing bar draws in the view showing. The primary
  phone shows the same words only when it holds more than one view. Photo / Clip / Note come from tapping a station (the one way; no separate camera button). A new leg shows as a short note. Tapping a shot opens it (Previous shot as a sheet): it can be
  renamed, switched, given a note.
- **A phone with no roles** has big Photo / Clip / Note buttons for the standing station instead of a drawing bar.
- **The top bar** of the primary phone shows the phones on the trip (tap: each phone's roles, remove a phone); the
  others show their roles and the link to the primary phone.
- **Flags**: a change from another phone shows on the primary phone's card ("Ari changed A3 → A4", Look, Revert) and
  in the shot's banner ("changed by Ari", Revert).
- **Out of range**: "Out of range of Nathan's phone · work is kept and catches up by itself" (and the reverse on the
  primary phone); on return each phone says what came across ("Caught up · 2 shots, 1 drawing").

## What comes out of cave mode

| Today on the phone | In cave mode |
| --- | --- |
| Screen menu, cave name, user popup, Handbook | Gone (outside cave mode only) |
| Caves screen | Start survey and after End trip |
| Notebook: Stations, Photos, Videos, Notes, Cavers | Gone (outside cave mode) |
| Notebook: Shots | Previous shot / Next shot through the whole trip |
| Settings: all six sections | Gone; Connection, Survey and Sketch choices move to Start survey |
| Draw dropdown and Symbols button (PhoneToolStrip), favourite chips (PhoneChips), symbol picker (PhoneSymbols) | Lines and Symbols dropdowns |
| Tool options strip (PhoneOptions) | Gone; each tool uses its defaults |
| Properties strip on a pick (PhoneObjectSettings) | Station tap gives Photo / Clip / Note only |
| More sheet: trip, New / Edit trip | Start survey |
| More sheet and Survey: Laser on / off, Feature shot, Sweep start, Fire on its own, Shoot | Hidden until laser control ships |
| More sheet: Previous station | Tap an earlier station, or rename At |
| Device menu (Connection settings, Disconnect) | The X1 pill: Reconnect only |
| Undo shot | Previous shot |

## Where it goes in the code

- **What each caver draws is in the cave** (built 2026-12-23): the trip member's `MemberDraws` field (`plan,profile,section`,
  `cave_team::set_draws`, door `trip_set_draws`, convergence tests in `crates/cave-team/tests`), beside their free-text
  `MemberRole`. So the Team step's choices reach every phone with the ordinary op sync, and a phone's roles are its
  holder's draws. Who holds a phone, whether it has the X1 and the view showing are kept on the device
  (`lib/cave-mode.svelte.ts`); the pure rules (first new station, Check warnings, holder guess, Start at order) are
  `lib/cave-mode.ts` with `tests/cave-mode.check.ts`. Screens: `components/PhoneGetReady.svelte` (Get ready),
  `components/PhoneCaveMode.svelte` (cave mode). `npm run harness` then `/?phone` opens the real phone shell on Pitfall
  Cave without sign-in or consent, for tapping through at phone size.
- **Built 2026-12-23 (second pass)**:
  - No laser control anywhere on the phone (not only in cave mode): the Survey screen, its More sheet and the live
    strip lost Take shot, the laser, feature shot, sweep start and firing. Undo shot is Previous shot everywhere.
  - Previous shot: `lib/shot-review.ts` (stepping, pure, `tests/shot-review.check.ts`), `lib/shot-review.svelte.ts`,
    `components/ShotReview.svelte`; From / To and Leg / Splay through `cave_notebook::revise_shot` (door
    `notebook_revise_shot`, one step in `notebook`, tests in `crates/cave-notebook/tests/notebook.rs`), the note through
    the notebook's note. The first Previous shot shows the newest shot (so the last one can be put right).
  - The card: `components/PhoneSurveyCard.svelte` (reading that flashes, At / Next, LRUD, Photo / Clip / Note, held and
    stored shots, sweep progress with Finish, the lost-link row, closed one line, Previous shot inside it).
  - The drawing bar: `components/PhoneDrawBar.svelte` (undo, Lines, Symbols, Eraser; this phone's recent picks lead
    each menu, `firstPicks`; Danger pinned first); Done is in `PhoneSketch` (cave mode's `caveBar`).
  - Picks: `components/PhoneCavePick.svelte` (a drawn thing: name and Delete; a station: Photo / Clip / Note; Danger
    sheet and alerts). On the map in cave mode the cross sections beside stations are not dragged
    (`CaveView.dragSections`), else they cover most stations at phone zoom and a tap never reaches the station.
  - Danger: `lib/danger.svelte.ts`. Its hazard is the symbol's text (drawn beside it), its note the symbol's note; red
    in the working views and the DXF by `cave_style::symbol_ink_of` (the symbol stays in its Hazards family, so the
    layers catalogue is unchanged); on sheets it follows Map Style. A phone with no roles marks one at the standing
    station.
  - Sections ahead: the At chip (`components/PhoneSectionAt.svelte`) sets the Section view's station to `ahead:<name>`;
    a sketch drawn there keeps the name in `FeatureStationLabel` (`cave_draw::section_sketch_ahead`), and every read of a
    sketch's station goes through `cave_draw::sketch_station` (its station, else the station of that name once one
    exists), so it lands by itself when the survey arrives. Tests in `crates/cave-scene/src/section.rs`.
  - Flags and sync stops: `noteIncoming` (the phone link calls it before applying another phone's ops) flags the shots
    whose ends, kind or note change; `components/PhoneTripStatus.svelte` shows them with Look / Revert / Keep, the sync
    stop due every 30 minutes (`lib/sync-stop.svelte.ts`), Apart and the meeting line. Sync itself stays manual from the
    X1 phone (the spike's decision, 2026-12-23).
  - Typed shots (Nathan, 2026-12-23, after trying a Type sheet: "that Type button needs to go"): the card's Tape,
    Compass and Clino are fields that each X1 shot fills and that can be typed over (a manual instrument's reading). Once
    typed they outline blue and a row says what Add will write ("A14 → A15", or "Splay at A14" when Next is empty or
    `-`) with Add and a cross that puts the last shot's reading back. Add goes through `Session::typed_shot` (door
    `survey_typed_shot`: one step, the names move on after a leg; tests in `crates/cave-session/tests/session.rs`).
    L R U D are the card's fields as before. Backsights are not on the card (the door still takes them).
  - Any data in any order (Nathan, 2026-12-23): the reading fields hold only what was measured at the At station (a
    shot fills them, moving to another station clears them), and **Next station** is active only with a reading in the
    fields and a Next name (typed, it writes the leg; no more skipping stations by tapping). L R U D are never greyed:
    they belong to the At station, written at once when it can hold walls, else kept on the device by name
    (`lib/pending-walls.svelte.ts`, amber while waiting) and written when a station of that name arrives (survey or sync).
  - The closed card is one slim row (Previous shot, the reading or At → Next, open), with no second home-bar gap.
  - Not yet: the Next station "Press" rule (the session still moves on when the leg arrives), the Profile turning with
    the phone (questions open), line samples in the Lines menu, a Danger cleared rather than deleted.
- `lib/phone.svelte.ts`: a cave-mode flag and the Start survey choices (this phone's roles, next-station rule, first lines and
  symbols), kept on the device so a restart reopens in cave mode. `PhoneShell` draws the cave-mode screen while it is on
  and today's shell otherwise; gates still come first.
- A new cave-mode screen component (map, drawing bar, card) built from the pieces that exist: the Map, Profile and
  Section panels as `PhoneSketch` mounts them, the Survey panel's phone parts (reading, names, LRUD, held and stored
  cards) and `LiveStrip`'s link dot. `PhoneToolStrip`, `PhoneChips`, `PhoneSymbols`, `PhoneOptions`,
  `PhoneSurveyMore` and the Survey dock's Shoot / Undo shot are not used in cave mode.
- Lines and Symbols come from the engine's lists (`engine.drawToolGroups()`, `engine.symbols()`), the entrance picks
  first; the Eraser is the existing `eraser` tool. Arming is `armTool` as today. The menus never toggle a tool off;
  Done (top right of the map) does.
- Previous shot reads the trip's shots from the notebook in order. Renaming From / To and Leg / Splay must go through
  the notebook's own doors, one step in `notebook`; the note is the shot's registry Note (`lib/shot-props.ts`).
  **Open**: the registry's shot Kind is read-only today, so Leg / Splay needs a door in Rust (`cave-notebook`) with a
  convergence test before it can be offered.
- Sweep progress reads the survey session's sweep state (`survey.sweep`, `waitingForDevice`); Finish is
  `live.finishSweep`. Nothing calls `live.pressShot`, `live.laser`, `live.shootFeature`, `live.toggleFiring` or
  `live.startSweep` on the phone while laser control is hidden.
- Next station's automatic rule lives in the survey session (Rust, `cave-session`), not the screen, with a test.

## Not in this change

- The desktop and iPad dock, ribbon and panels are unchanged.
- Remote laser control (Shoot, laser, feature shots, starting sweeps). When it ships, Shoot goes back on the card dock.
- **The phone-to-phone link** (researched 2026-12-23; nothing built yet). Nathan: no internet needed, invisible to
  the cavers, a mild warning when a phone drops out, silent catch-up when back in range. Today's live sync is the
  server's rooms (`lib/room.svelte.ts`), which need internet. The phone app is one Tauri build for iOS and Android
  (`apps/desktop/src-tauri/gen/apple`, `gen/android`), so the link must work iPhone to Android.
  - **What matters most** (changed 2026-12-23, see decision 20): a quick, reliable catch-up when phones meet after
    30 to 90 minutes apart (hundreds of ops), found and finished within seconds of meeting, and the entrance copy of
    the whole cave. Keeping a link alive the whole trip, and relaying through a middle phone, matter much less.
  - **Ops ride Bluetooth LE**, the only radio that links iPhone and Android today without a pairing screen. One phone
    is the hub (a GATT server, an L2CAP channel when it opens, plain GATT writes and notifies when not); the others
    connect to it. Ops are small and few (a shot, a line, a flag), far under BLE's tens of kB/s.
  - **The X1 library cannot do it**: `btleplug` (`apps/desktop/src-tauri/src/ble.rs`, `ble_android.rs`) is central
    only, so a phone can connect out but not be connected to. Needed: a small Tauri plugin of our own (Swift
    `CBPeripheralManager`, Kotlin `BluetoothGattServer`). `tauri-plugin-blew` does both roles but is experimental and
    AGPL-3.0, so not used without a licence decision.
  - **The sync reuses the rooms' engine hooks** (`outbox()`, `apply(ops)`, `snapshot()` in `room-client.ts`) with a
    new local exchange: on connect or reconnect each side sends the op hashes it holds and receives the ones it lacks.
    Ops are content-hashed and merge in any order (convergence tests already hold), so catching up is silent.
  - **Relay**: a phone passes on ops it has not seen before (hashes stop loops), so a middle phone carries the link
    round a bend. Radio round rock bends is poor; expect line of sight down a passage, little after a bend or two.
  - **Any phone can be the hub**; if it drops, another takes over. A backgrounded iPhone advertises where Android
    cannot see it, so an Android or on-screen phone is preferred as hub and open links are kept alive (the iOS
    `bluetooth-central` and `bluetooth-peripheral` background modes).
  - **Photos and clips wait** for the surface or home (a 50 MB clip would take 15 to 40 minutes over BLE). Optional
    later: an Android local hotspot that an iPhone joins on its own (`NEHotspotConfiguration`), its name sent over BLE.
  - **Not usable now**: Wi-Fi Aware (iOS 26 has it worldwide, but iPhone to Android pairing is not proven), Google
    Nearby on iOS (Wi-Fi network only), Apple Multipeer (iOS only), Wi-Fi Direct (Android only), Ditto and Bridgefy
    (commercial, their own data store, BLE underneath anyway).
  - **To test on real phones, in a cave, before promising it**: range straight, round one and two bends, phone in a
    pocket; the X1 and a peer link on one phone together; a locked iPhone as hub and as client for 30+ minutes;
    iPhone and Android L2CAP on the team's phones; how fast a drop is noticed (for the warning); battery over 6 hours.

## Checks

- No helper or explainer text on any cave-mode or pre-trip screen (the interface rule): status, warnings and data
  labels only.

- On a phone in cave mode, every drawn kind (line, area, symbol, Danger, text) can be picked by tapping and deleted with
  no keyboard, and Undo brings it back; the Eraser removes a line touched mid-stretch.

- Previous shot never changes the shot count; stepping back and forward visits every shot once, in order.
- A revised shot keeps its reading; only names, kind and note change, and each is one undo step in `notebook`.
- Laser-control functions are not reachable from the phone (a check over the cave-mode components).
- Next station rule (both settings) tested in `cave-session`.
- Plumbline Pit and Pitfall Cave both checked in Plan, Profile and Section on the phone.
