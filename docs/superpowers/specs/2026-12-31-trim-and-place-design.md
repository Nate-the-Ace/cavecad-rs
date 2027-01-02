# Trim & Place: design

Mockup: `docs/prototypes/place-scans-mockup.html`. Two-person proof: `docs/prototypes/place-scans-two-people/`.
Builds on the scan match fix (pull request 93), which must be merged first.

## What it is

One function for trimming every scan in the cave and saying which stations are on it, apart from Scans and the Notebook.
Loop a sketch, say what it is, click its stations. It works before or after the survey is typed: a scan waits for its
stations and appears by itself. Desktop only; the phone shows the results and keeps its own interface.

## Decided (Nathan, 2026-12-31)

| Subject | Decision |
|---|---|
| Name | Trim & Place |
| Order of picks | Two stations, then the farthest, then fill in |
| Fit | Rubber sheet by default from the third station, with a new bend that does not fold |
| Suggestions | Predicted marks and the nearest name for Plan and Profile. None for Cross Sections: the name is asked every time |
| Complete | Active only when the sketch could be placed. Greys the finished area. Any later change needs Complete again |
| One station | Placed as Estimated when other sketches on the page give a size. A plan can be turned by hand until a second station fixes it |
| Placed points | Can be dragged; trim and bend follow live; one drag is one Undo; Esc puts it back |
| Two people | Both keep everything, live or offline, also on one sketch. An open sketch is not locked |
| Same drawing looped twice | Both stay, with a warning |
| Who placed it | On hover in the list |
| List order | Plans, profiles, sections, each in station order |
| Station names | One name is one station in the whole cave. This tool never asks which |
| One drawing | One view |
| Scans already rubber-sheeted | All switch to the new bend, and lines traced over them move with them, as one Undo |
| When the switch runs | By itself, once, on first open; it says what moved and offers Undo. Areas, symbols and words traced over a scan move too |

## Rules

**Enough to place.** Plan or Profile: two named stations, or one when the page gives a size. Cross Section: the station
spot, its name, and a wall; the wall is optional once another section on the page has one. Stations not surveyed yet count.

**Borrowed size.** A plan borrows size and turn from another plan. A profile borrows size from a profile, else a plan. A
section borrows only from a section. Only sketches placed on their own picks lend. The one with the most stations over the
longest distance counts most. If they differ by more than 20%, nothing is borrowed. The estimate is worked out each time and
never stored; only the turn made by hand is.

**The bend.** Moving least squares with a turn and a size (weight 1 / distance cubed, points only). It passes exactly
through every pick. In 1,200 simulated sketches the present thin-plate bend folded up to a third of the wall points on
nearly straight passages; this one folded 0 to 0.1%. That is a simulation, so step 2 of the plan tries it on real scans.

**Names.** A pick stores the station's id when the station exists, else the typed name. A waiting name is matched the way a
photo's is (`PhotoStationLabel`: case and outer spaces ignored). Renaming a station keeps its scans, because they hold its
id. Bring in renames the incoming cave's waiting names with its stations.

**Seeing each other.** The other person's pointer and the loop they are drawing show on the page, the sketch they have open
is outlined in their colour, and a face marks the page they are on. The Notebook says how many scans wait for the station
about to be typed.

## How it is stored

Every part two people could change at once is a record of its own.

A sketch is a `ScanTrim` entity with a random id. Its `ScanTrimPath` is the page, its `ScanTrimOutline` the loop, and its
`ScanTrimView` a marked view: `sketch|plan`, `sketch|profile`, `sketch|section`, or `sketch|` before it is said. Each other
part is a small `ScanTrim` record whose id comes from the sketch and the part:

| View | Outline holds |
|---|---|
| `pin\|<sketch>` | one station: `x,y,<where it was seen, or ->,<station id>` or `...,=<typed name>` |
| `sketchlook\|<sketch>` | how it is drawn |
| `wall\|<sketch>` | `x,y,left` (or right, up, down) |
| `sketchfit\|<sketch>` | `rubber`, `stretch` or `rigid` |
| `turn\|<sketch>` | radians, by hand |
| `done\|<sketch>` | `1` |
| `by\|<sketch>` | the maker's person id |

**Why not a new kind of record.** An app that has not been updated drops a whole batch of edits holding a kind or field name
it does not know, survey readings included. The proof showed it. These records use only names every version knows, so nobody
loses anything, and no separate safety release is needed first. A teammate on an older version does not see new placements
until they update. Making sync carry unknown names is still worth doing, as its own piece of work.

**Existing work.** Trims and matches made before this are listed as sketches too, and editing one goes on writing it the way it
is already kept. Two people on one old scan offline therefore keep both their edits, and a teammate on an older version still
sees them. Only what the old way cannot say (a waiting name, a turn, complete) is a record beside it. Changing what an old scan
is makes it a sketch of the new sort. (The first draft converted an old scan on its first change; two people doing that offline
would have put each other's picks back.)

One case is settled in favour of the pick: once somebody ties a waiting name to its station, a later move of the bare name from
a device that had not heard of it is dropped.

## Switching old scans to the new bend

It happens once per cave, when someone who may edit it first opens it in a version that has this. One step in the `scans`
history: a `ScanTrim` record with the view `bend|` marks the switch, and every traced line is written at its new place. It is
not a Setting, because restoring an earlier version leaves Settings alone and the lines would go back without the bend. Until the mark is there,
old scans draw with the old bend, so the scan and its lines never disagree. A message says how many scans and lines moved,
with Undo. The cave's earlier copy is kept on the shelf first.

CaveCAD does not record what a line was traced over, so it is worked out: a line, area, symbol or word counts when at least
80% of its points lie inside one rubber-sheeted scan in the same view. Each point moves by what the scan under it moved.
Anything less certain stays where it is and is named in the message. A scan with fewer than three stations does not change.

Two people switching at once write the same values, so nothing moves twice. One case is left: a traced line someone reshaped
while offline, before their device had the switch, arrives in its old place. It is found by its clock and moved then. A teammate on an older version sees the moved
lines over the old bend until they update.

## What leaves Scans

**Superseded (Nathan, 2026-12-31): one panel, called Scans.** On the desktop dock (desktop, web, iPad) this panel takes over
every job of the old Scans panel and its name; the old panel goes once every job below works. The phone has no Scans screen and gets none here.
Mockup: `docs/prototypes/one-scans-panel-mockup.html`. Plan: `docs/superpowers/plans/2026-12-31-one-scans-panel.md`.

- **List:** a page with stations is under its trip and nowhere else; a page without any stays in its folder tree. No switch between
  two lists. A page with stations from two trips is under the first of them only, in the cave's trip order (a tie-in station
  both trips surveyed does not decide it), with all its
  sketches (Nathan, 2026-12-31); searching for the other trip still finds it.
- **Page complete** turns to the next unfinished page.
- **No small Map in the panel** (`PlaceResult.svelte` goes). The open Map, Profile and Cross Section panels draw the sketch live
  while a dot is dragged, and the turn handle of a one-station plan moves there. Scans never opens them: where panels go is the
  person's own choice (Saved layouts). It therefore no longer opens inside the Map's cell but where Scans is today.
- **Check matches** goes (dots can always be dragged); **Keep matches** goes too: a sketch bends with the survey by itself and never asks. Search, folders, hide,
  delete, mark complete, Reveal, Reopen folder, Keep with cave and dropped files move in. One Undo for the whole panel.
- **Slim** (a narrow panel): the list folds into the page's name. **Touch:** hold for the menu, with Pick several in it.
- **Look:** the new visual language (`docs/prototypes/desktop-look/LOOK.md` on `claude/friendly-brahmagupta-adfe6e`): square corners,
  one-pixel lines, solid blue for on, nothing under 13 px, Compact by default. Use its tokens (`--row`, `--fs`, `--fs-num`), never
  sizes of this panel's own, and build on that branch's shell once it lands.

Before that is built:

Trim to outline and Align under map leave the Scans panel; the page opens in Trim & Place instead. Adding, finding, hiding
and folders stay.

## Not in this

The phone, two views from one outline, reading station names off the page automatically, and choosing between two stations
with one name.
