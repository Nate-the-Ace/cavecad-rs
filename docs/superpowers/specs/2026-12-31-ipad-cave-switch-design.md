# iPad in-cave / out-of-cave switch: design

Date: 2026-12-31. Status: every question answered by Nathan but two on symbols (below). Not built.
Mockup: `docs/prototypes/ipad-cave-switch-mockup.html`. Starts from phone cave mode
(`2026-12-23-phone-cave-mode-design.md`), which holds wherever this says nothing else.

## Why

An iPad always gets the full dock. In the cave a person needs to take shots and sketch what they see; out of the cave
they need the regular interface.

## Decisions (Nathan, 2026-12-31)

1. **The switch** ("Out of cave | In cave") is at the top right, beside the avatar in the dock and in the same corner in
   the cave.
2. **Going out takes this device off the trip** (see 13). On its own, that is the end of the trip.
3. **Shots fired while out wait.** Nothing is written; an amber chip beside the switch counts them. Back in, the strip
   offers Add at the standing station, or discard (the stored-shots card).
4. **Going out is a tap, then a hold** (`HOLD_MS`). Going in is a tap, then the Get ready sheet.
5. **The tools sit under the free hand** in landscape, and **left-handed is the default**: tools on the right, the pen's
   side clear. Right-handed is the setting. In portrait they run along the bottom, above the strip.
6. **Pen or finger draws** once a tool is picked; Done puts the tool down. Two fingers move the map, and one does when no
   tool is picked. Palm rejection stays as in `lib/pen.ts`.
7. **One view at a time**: Plan, Profile or Section.
8. **The laser links to the iPad directly, or to a phone on the trip.** The iPad must work with the laser on its own.
9. **The transition is smooth**: the Map stays on screen and resizes while everything else slides. A requirement, not
   polish: it is what ties the two modes together.
10. **The in-cave views show the grid** (`lib/sketch-grid.ts`, the person's own grid settings).
11. **Going back in starts a new trip by default, and any earlier trip can be picked instead**, whatever its date: some
    teams call a whole multi-day expedition one trip, others do not, so nothing may assume one trip a day. Get ready has
    New trip | Earlier trip; Earlier trip lists every trip in the cave, newest first.
12. **With the laser on a phone, the iPad still shows the shots as they sync**, so any device can check the data, but
    small, to give the room to the sketch: only the newest shot, floating over the sketch, and a tap opens the list. L R U
    D and Next station are the laser phone's; Photo / Clip / Note come from tapping a station, as on a phone without the X1.
13. **A trip carries on for each device until that device leaves, and leaving syncs it**, so its data reaches the others
    (Nathan: "the trip should carry on for each device until it leaves and then syncs to get the data disseminated"). This
    holds whichever device has the laser. No device ends the trip for another. Leaving is never held up by the sync: with
    nobody in range the chip beside the switch says "Not synced yet" and it syncs by itself at the next meeting or network.
14. **The small layouts are used full time** (B and D of `docs/prototypes/ipad-laser-layouts-mockup.html`). With the laser
    on the iPad there is one strip under the Map with every control: the reading, L R U D, Shots, Photo, Clip, Note,
    Previous and Next station (two rows in portrait); waiting shots take the place of L R U D. There is no full card.
15. **No empty padding: the space goes to the sketch, and words are as large as they can be** (Nathan: "minimize padding,
    prioritize text size to be as readable as possible"). Controls meet edge to edge with a line between them, never a gap.
    Header 44 px (it takes in the clock and battery, so the system status bar is hidden in the cave), strip 48 px a row,
    tools 68 by 52 px each; the readings are 25 px, L R U D 21 px, and no word is under 13 px. These sizes are the same on
    every iPad, so an 11 or 13 inch gives all of its extra room to the sketch. In landscape the tool column ends after its
    last tool and the Map runs on beneath it.

Kept from the phone: shots come from the X1's own button (no Shoot), Previous shot removes nothing, Danger, L R U D,
Photo / Clip / Note, Undo per view, and reopening in cave mode after a restart.

## Symbols (Nathan, 2026-12-31)

Mockup: `docs/prototypes/ipad-symbols-mockup.html`.

- **Pick, then place**, as on the desktop; no place-then-pick. The symbol stays picked: a tap puts it down facing north at
  the set size, a drag gives its way and size. The Symbols button wears the picked symbol.
- The categories are a **list, one per row**. Tapping one **slides it open** to show its symbols as a grid, and the one that
  was open slides shut: **only one is open at a time**. The list scrolls when it is taller than the screen.
- Order: **used last, then Faves**, then the categories. Danger stays pinned first.
- **Press and hold** a symbol for its menu, the iPad's right-click.
- Open: whether used last is a row that always shows (as drawn) or a section that closes; what is in the hold menu
  (drawn: Add to Faves; Place one, then back to the tool before; Size). The desktop has no right-click menu on symbols
  today, only the star.

## To settle before building

- **Try the strip on a real iPad with gloves**: its numbers and Next station are smaller than the full card's.
- **The bottom edge.** iPadOS keeps a swipe bar there: check it does not cover the strip or steal its taps.
- **This changes the phone.** Phone spec decision 15 has the X1's phone alone end the trip for everyone; decision 13 here
  replaces that, so End on a phone should also mean "this phone leaves, and syncs". Not changed in the phone's code yet.
- **If the device with the laser leaves first**, the others stay on the trip and can draw, but no new shots come until
  one of them links to the laser. The app needs a way to hand the laser over mid-trip.
- **One Map.** The phone shell and the dock each mount their own Map today, so swapping them would cut, not slide. The Map
  must stay alive across the switch. Try this first on a real iPad with a big cave: the mockup's Map is a flat drawing and
  proves nothing about resizing the 3D one.
- **Sync is not continuous today.** Nathan expects devices running the app to be syncing all the time; the built phone link
  syncs when the X1 phone's person asks, with a sync stop due every 30 minutes. A phone-held laser with the iPad
  sketching over fresh shots needs live sync while in range (decision 20 of the phone spec asks for it).
- View > Layout > In-Cave Survey (`surveyLayout`, test builds only) goes away on an iPad once the switch exists.
- The layout is chosen by screen size only (`lib/phone.svelte.ts`): the switch needs a way to know it is on an iPad.

## No 3D passage in the cave (Nathan, 2026-12-31)

The passage shell (the survey tube) and the cave void are never visible in the cave, and are not built there either: the
same rule as the phone's (`loadPassage` in `Viewport3D.svelte`). They come back when the iPad leaves the cave.

## Previous shot is in the strip (Nathan, 2026-12-31)

Previous turns the strip into the old shot; no panel opens over the Map. Amber marks it: its tape, compass and clino in the
strip, its From and To in the header (a name typed there changes the shot; no To makes it a splay), `Shot 12 of 14` in place
of the view's name (a tap goes back to the latest). L R U D, Photo, Clip and Note are for that shot's From station. Further back
than the newest shot, Next splits into two symbols (Nathan, 2026-12-31): `>` steps one shot forward and `>|`, at the far edge,
goes to the latest. On the newest shot both would do the same, so it is one button, Latest. Nothing here removes a shot, and shots arriving do not move it.
The phone keeps its card. The typed note on an old shot is not in the strip (the Notebook has it).

## Button text is an option (Nathan, 2026-12-31)

Settings > Display > Button text in the cave (device setting `inCaveText`, on by default). Off, the icons keep their size and
the bars close up around them; the room goes to the Map. Every button is 44px: the rail is 44 wide (68 with text), the strip
44 tall (48). What is information stays: the
station's name on Next, the picked line's name on Done, the readings. The header and the Out of cave | In cave switch keep
their words.

Held upright, the tools stay in the same dock down the right side, text or no text: moving them to the bottom broke the
workflow (Nathan, 2026-12-31). Only the strip changes: two rows, or one with button text off on an iPad 800 points wide or
more (11 and 13 inch); there the walls show no unit of their own, the tape beside them does.

A small compass stands beside Fit; its needle turns with the Map and a tap turns north up again, in place and at the same
size; once the view is square each tap turns it a quarter turn clockwise, all the way around (Nathan, 2026-12-31).

A tap away from things lets go of the selection on the iPhone and iPad, in the cave and out: there is no Escape there
(Nathan, 2026-12-31). A placed scan counts as empty space while anything else is selected. A mouse keeps the desktop's way.

The Bluetooth link is a round button between the switch and the user icon, not in the strip (Nathan, 2026-12-31): grey not
connected, blue connecting, green connected, amber lost, red failed, with an icon for each. A tap connects.

The user icon stays at the top right in the cave, and the switch stands to its left, never over it (Nathan, 2026-12-31).
Button text can be switched there, in Options > Display, without leaving the cave.

The cave is entered in the installed app only: the switch is not on the website (Nathan, 2026-12-31).

The switch is **held** (0.6 s, the side fills while held), both ways: a tap switches nothing (Nathan, 2026-12-31).

## After the first test in hand (Nathan, 2026-12-31)

- **Views**: Plan | Profile | Section in the header, one at a time. Profile and Section are the dock's own panels laid over
  the Map, with their own Undo and Redo through the tool dock. Beside Fit stands the run (Profile) or the At chip
  (Section, following the standing station, or a station ahead). Sliding in and out always shows the Map.
- **The pen never locks fingers out**: a contact's size says palm only for 1.5 s after the pen was last near, and a pen
  silent for 1 s is not down (its lift was lost).
- **A second finger is always a pinch**: it never picks up a cross section drawn on the Map.
- **A shot with no trip open is held**, never dropped, and is accepted once a trip is open. The in-cave screen picks up the
  cave's trip whether or not the Notebook was opened.
- **Done is the first cell of the tool dock**, always there and lit while a tool is on, so no tool moves; **Undo and Redo are
  in the top bar** (Nathan). The A / B slide test shows lying down only.

## Trip, roles and sync on the iPad (2026-12-31)

Get ready (the phone's, `PhoneGetReady.svelte`) opens in a box when the switch is held to go in: at Cave the first time, at
Check once this iPad was set up for a trip of the open cave. The footprints button in the header opens it again for the trip
and team, and the sync button beside it is the phone's own sheet. Status lines (sync stop due, apart, who changed a shot)
stand just above the strip. The iPad opens on the first view its holder draws; the other views stay open and drawable.
The X1's device says which trip it is on with each ping, and a device getting ready to join takes that trip (`joinTrip`);
one already on a trip is never moved. Sync is still asked for by hand (the X1's device taps Sync).

## L R U D is off in the cave unless asked for (Nathan, 2026-12-31)

The X1 shoots legs and splays, and the splays are the walls, so the L R U D fields only took room from the sketch. They are
off by default on the iPad and the phone; Settings has "L R U D in the cave" (`inCaveWalls`). They show by themselves while
the survey needs them: the Manual standard, or shots taken as walls (`showWalls`, `lib/survey.svelte.ts`). Without them the
strip is one row held upright too.

## Square corners, and tabs for the views (Nathan, 2026-12-31)

"The plan profile and section tabs just look like buttons, make them rectangular tabs that tie into the canvas below. Sharp
corners on these controls, make that a design rule from now on." The rule is in CLAUDE.md (Interface rules). The avatar and the
X1's connection button stay round.

## Windows, and the dock while in the cave (Nathan, 2026-12-31)

- In the cave the Map on screen is the dock's own, so **no panel may come to the front of the dock**: where they are tabs of
  one group that puts the Map away and the drawing goes blank. `showPanel` asks `showInCave` first. A tap on a station's
  camera or microphone mark opens its Photos, Videos or Notes in a window over the drawing.
- **Windows stand in the middle of the iPad's screen**: the one after a photo or clip, a voice note's, a station's photos,
  Sync, Get ready (`lib/centered.ts`). They stay above the on-screen keyboard. The phone keeps its sheets at the bottom.

## A phone with no cave open looks for a trip (Nathan, 2026-12-31)

- On the phone's Caves screen with no cave open the app listens for trips by itself (`NearbyTrips.svelte`, `lookForTrips`) and
  stops when a cave is opened or the app is put away. Each trip it hears is a row (cave, trip, who has the X1) with **Join**.
- Join opens the cave this phone has. When it has none, **the person at the X1 device is asked** and only their yes sends the
  cave file over Bluetooth (without scans); then Get ready opens at Phones and the sync brings the rest.
- Two copies are one cave when their file ids **or their account (room) ids** agree: a cave fetched from the account gets a file
  id of its own on every device, so the file id alone refused them.
- A device is heard only while its **Add phones** is open.

## Roles change during the trip (Nathan, 2026-12-31)

- The Phone sync window has a row per device (`PhoneRole.svelte`): who holds it, and Plan / Profile / Section. The X1 device
  sets every linked phone's and its own, and can add a caver; a phone sets only its own.
- What a caver draws is in the cave (`MemberDraws`); who holds a phone is that phone's own, so the hub sends it (`hold`) and
  the phone's pings say who holds it. The phone waits for the caver to arrive before it takes the hold.
- A role change at the X1 device runs a Sync by itself. The phone's views and tools follow at once, and a line says the new
  part for a few seconds. The iPad always has every view and tool, whatever its holder draws.
- Moving the X1 to another device is not part of this.

## Picking among stacked things by touch (Nathan, 2026-12-31)

- A tap on a station with a line through it picks the station (a line can be tapped anywhere along itself); the list offers
  the rest. By touch a choice **moves** the selection: the other stacked things are let go.
- The list stays open while its rows still exist (`alive`, `recheck` in `lib/cycle.svelte.ts`): shots, saves and syncs used to
  close it. A row is chosen as the finger lifts, not by the click an iPad may never send.
- A tap on a selected line's handle moves nothing and picks what is there; only a drag moves the point.
- In the cave the small cross sections beside stations take no taps on the iPad either.

## Properties window on the iPad (Nathan, 2026-12-31; `docs/prototypes/ipad-properties-mockup.html`)

- In the cave only (`PadProps.svelte`); outside, the ribbon does this. It opens by itself with a selection and is away while a
  drawing tool is armed.
- It stays where it was last put (dragged by its bar): its place is kept as a share of the free room, so a turned iPad keeps it.
  Once folded it stays folded. X lets go of the selection.
- It shows the few settings changed often (`FEW` in `lib/pad-props.ts`) and the dots show all; both are the property registry
  drawn by `CommonProps`. Shots can be corrected in it. A station has Photo, Clip and Note; drawn things have Delete.
- It carries its own Undo and Redo: station and shot edits go to the survey's history, which the header's Undo (the view's) does
  not reach.
