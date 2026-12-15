# Interface clean-up (declutter): design

Date: 2026-12-14. Status: decided with Nathan (two review pages with feedback, plus picks). Mockups — the drawings are the
truth for layout: `docs/prototypes/declutter-mockup.html` (items 0–17) and `docs/prototypes/declutter-round2-mockup.html`
(the changed items 2, 5A, 7, 8, 14). Audit that found them: in this session, 17 findings ranked by field use.

## Standing rules this adds (CLAUDE.md gets them)

- **No helper text.** No always-visible instruction lines ("Click … for …", tips under lists, paragraphs under
  switches, empty-state essays). Where a control is not obvious, fix the control: a clearer name or icon; an empty state
  that is itself the action; a tooltip on the desktop (never the only way to learn something essential); the panel's ?
  Handbook link. Status that needs action ("2 to check", a warning) is not helper text and stays.
- **One icon style.** Flat line icons (lucide) only; no emoji or text glyphs as icons (▶ ⚠ ★ ✓ ▸ become lucide icons).
  Reactions people send each other (presence emoji) are messages, not icons, and stay.

## Decisions, item by item

0. Remove every helper line in the app (about 26 files) as above; replace glyph icons with lucide.
1. Survey (phone): under Take shot, one row: **Undo shot**, **Next station ›** (words kept), Photo and Note as icon
   buttons.
2. Survey (phone) top bar: the "No instrument" pill goes. Not connected: **Connect**. Connected: the **device's own
   button** (green dot + name + chevron) in Connect's place; it opens a small menu: **Connection settings**,
   **Disconnect**. The trip name takes the freed room on one line.
3. Survey (phone): the Airplane tip is one line ("Going underground? Airplane Mode saves battery.") with ×. "Don't show
   again" moves to Settings › Survey as a switch.
4. Notebook › Stations (phone): rows are read-only: label, depth, a status chip, "who · team note" as text. Tapping a row
   picks the station (its slide-up edits Status, Who, Team note).
5. Notebook › Shots (phone), option **5A**: rows stay editable for fast entry; each station is one block: **station
   label inline** with its shot's readings (`A1  Tape Az Inc`), and its walls on a second line right under it (`L R U D`,
   letters inside the boxes). The trash button goes; **swipe a shot left to reveal Delete** (Undo brings it back).
6. Settings › Connection (phone): **remove** Standard, Accuracy and Calibration (Nathan: "Remove them"); the developer
   tools (Show every Bluetooth device, the Log row, the UUID box, the frame log) fold into a collapsed **Diagnostics**.
   Guided calibration is then not reachable on the phone (the desktop keeps it). Standard and Accuracy keep their stored
   values.
7. Photo viewer (phone): footer **Edit · Share · ⋯** (⋯ holds Remove). "Move to station" goes (Edit has Station). **Trim
   and Poster frame move inside Edit** for a clip.
8. Settings › Sketch: the switches people change first (live shot strip, wall guides, …) in a **two-column grid** of
   tick boxes, then Symbols standard; **Grid and snap** and **Drawing feel** folded; Clear favorites last.
9. Settings › Cave: Export DXF and Export CSV become one **Export…** (a small sheet with the two).
10. Settings › About: build info and one **Send feedback…** that opens the avatar menu's full form; the second form goes.
11. Voice note sheet: Language and Transcribe again behind a folded **Transcript options**.
12. Notebook › Photos / Videos header (phone): one **+** button offering Take photo (or Record clip) and Choose from
    library, replacing the two add buttons.
13. Caves list: **Samples (N)** folded to one row once the shelf has a cave of its own; open when it has none.
14. Scans: **a page's trips are worked out from the stations its spots are matched to** (the trips that surveyed those
    stations; a tie-in station gives both). Never stored. The Scans bar loses the Trip menu and Link to trip; each page
    row shows its trips as chips, or "not placed". Notebook › Scans for a trip lists the pages matched to its stations.
    A page not placed belongs to no trip. **Old hand-made links are kept in the file but no longer used or shown**
    (format rule: never dropped). Adding scans from a trip's notebook page does **not** tie them to that trip. The help
    line goes; Place in / at / Sketch show only while Trim or Align is on; "Show under map" moves to the Map menu; Reopen
    joins the Add menu.
15. Notebook panel bar (desktop): Name, Date, Team, Instruments and Decl. fields go; a one-line summary ("11 May 2024 ·
    Decl. — · 3 cavers") opens the trip's settings in the ribbon when clicked. The empty-table paragraph goes.
16. View tab (desktop): Map style, Rock halo and Frozen merge into **Map display**; Keyboard joins **Layout**; **Panels**
    shows Map, Profile, Section and a dropdown for the rest; Lock view stays on the view cube only; Notes and leaders
    move to the Draw tab and the Annotation tab goes.
17. Device Capture panel (desktop): the Manual/Digital paragraph goes (button tooltips carry it); "Or hold DIST+M…"
    becomes a labelled select ("X1 scan mode checks as"); the gimbal paragraph goes (its ⓘ opens the Handbook page).

18. Cave Shelf window (desktop), option **B** (`docs/prototypes/declutter-round3-mockup.html`): Download a copy shown
    once; favourite is a star; Decl and Team columns only when some trip has a value; the bottom help line goes; New cave
    and Import keep words with icons. **The cave's title row holds everything about the cave**: the name, the star,
    Download a copy, New trip from <open end>, Start empty, Open (primary), and ⋯ (Back up all caves, Open this window
    at startup, Remove…). **No footer.** The warning line reads "Only in this browser · last saved <time>".

## Rules kept

Registry stays the only home of settings; per-panel undo; lengths through LengthField; ribbon height fixed; phone hit
targets ≥ 44 pt; nothing taken away except item 6's three controls (Nathan's call).

## Tests

- Item 14 in Rust: a page's trips from its matches (one station, a tie-in station in two trips, no matches → none, a
  match to a station later removed → ignored, old links ignored); convergence unaffected (nothing stored).
- `tests/` checks for any new engine-free helper (e.g. the shot-row swipe threshold, the trip summary line).
- `npx svelte-check`, `npm test`, `cargo test`, clippy, the wasm32 build, `python3 tools/make_code_index.py --check`.
- By hand in the simulator (phone) and the dev build (desktop): each item against its mockup card.
