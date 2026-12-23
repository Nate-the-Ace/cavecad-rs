# Active panel tabs (and the Sheets tab fix)

Date: 2026-12-23. Branch `feat/layers`. Mockup: `docs/prototypes/layer-manager-mockup.html`, sections 1b, 1c and 1d.
Built before the layer manager (`2026-12-23-layers-design.md`), which uses it for the Layers panel's tab.

## Why

Opening the ribbon's **Sheets** tab forces the Sheet panel open: its groups call `showPanel('sheet')` when they mount
(`apps/web/src/components/SheetGroup.svelte:14-18`). No other panel works like that. Nathan (2026-12-23): "it need to
behave more like the other panels and not have a dedicated tab that forces it open, this is jarring". Generalised at his
word: "this does open up an interface paradigm for a contextual tab for the 'active' panel … i like the idea".

## Decisions (Nathan, 2026-12-23)

1. **No permanent Sheets tab.** The Sheet panel is a regular panel; its settings are a contextual tab. Nothing opens the
   panel for you.
2. **Any panel may bring a contextual tab**, shown only while it is the **active panel** (the one last clicked into).
3. **Clicking into a panel brings its tab to the front**; leaving it goes back to the tab you were on.
4. **Panels with a tab:** Map, Profile, Cross Section, Notebook, Scans, Sheet, Layers. Contents as mockup 1d ("Looks right").
5. Panels keep only what you need with your hands in them (undo, what the panel shows, previous / next, fit, find).

Claude's calls (for review):
- C1. Contextual tabs sit right of the fixed tabs, in this order: the running **command**, the **pick**, the **active
  panel**. A command starting still comes to the front (as today); the panel tab stays listed behind it.
- C2. "Leaving" means another panel becomes active, or the panel closes. Clicking the ribbon itself never changes the
  active panel. When the panel tab is in front and you click a fixed tab, that tab stays in front until you switch to
  another panel (or a Go to / showPanel brings one forward). Clicking again into the panel you are already in does not
  bring its tab back (Nathan, 2026-12-23: "only on switching"), so opening the Draw tab and then drawing in the Map keeps
  the Draw tab up.
- C3. The active panel is shown by an accent line under its dockview tab (as in the mockup), so it is clear whose tab is up.
- C4. The View tab keeps only what is not about one panel: Units, Panels, Drawing scale, Layout, Saved layouts. Its
  Passage, 3D colour, Map display (Ink style, Depth shading, Rock halo, halo settings, Thaw all) and wall-guide switches
  move to the Map, Profile and Cross Section tabs. Home > Surface keeps Pick entrance (the Map tab has it too).
- C5. A panel in a floating window or maximised behaves the same. On the phone nothing changes (the phone has no ribbon).

**Scope note (2026-12-23):** the Map's per-kind and per-trip checkboxes (Survey, Types, Symbols, Trips) stay in the Map
menu until the layers plan removes them (they become layers), so they are not moved twice.

## What moves where (mockup 1d)

| Panel | Its tab's groups | The panel keeps |
|---|---|---|
| Map | Show (Adjusted, Walls, Plan sketches, Profile sketches 3D, Sections, Fill gaps, Measured tube, Wall guides), Passage (Void / Survey tube), 3D colour, Look (Ink style, Depth shading, Rock halo + settings, and Layer looks once layers land), Clips (Clip depth points), Surface (Photo, Contours, Terrain, Pick entrance; Locate entrance stays in the Map menu), View (Lock view, Projection, Cube size) | Undo, Snap, Fit, Home view, status line and its transient actions |
| Profile | Run (run list, Fit band), Show (Sections, Scans here, Wall guides) | Run list, Undo, Fit |
| Cross Section | Station (Previous, list, Next), Show (Scans here, Wall guides) | Previous / list / Next, Undo, Fit |
| Notebook | Trip (New trip, Delete trip, Backsights), Trip settings (Name, Date, Declination, Instruments: the registry's trip properties for the shown trip), Go to (Scans) | Undo, trip chips, the shot table, Add shot / Add splay, loop closures |
| Scans | Add (Add scans, Reopen folder), Tools (Trim to outline, Align under map), Place (Place in, Station, Sketch), List (Hide complete, Keep with cave), Matches (Check, Keep), Go to (Notebook) | Undo, Find a scan, page tree, folder line |
| Sheet | Style, Passage, Overlaps, Page, Ink, Title block, Show, Section grid (today's Sheets tab groups; the Kind group goes when layers land) | Sheet list, New sheet, Paper, Scale, Add viewframe, Print, Save PDF, Undo |
| Layers | New, States, Isolate, Show, Viewframe, Filter (layer manager spec) | Filter box, the table |

The Map's Show menu loses its per-kind and per-trip checkboxes only when layers land (they become layers); until then
they move to the Map tab's Show group as they are. Trim to outline and Align under map already run as tools: their bars
become those tools' command tab (the existing command-tab path, `optionsFor` in `lib/commands.ts`), with Done and Escape.

## Design

- `lib/workspace.svelte.ts`: `PanelDef` gains `tab?: Group[]` (the ribbon's own `Group` type: name, items, custom,
  props, keep). `panelState.active` (the active panel id) follows dockview's active-panel event and pointer-down inside a
  panel; closing it clears it.
- `components/Ribbon.svelte`: the contextual tab list becomes `[command?, pick?, panel?]`; the panel tab is named after
  the panel and draws `PANELS[active].tab`. Bring-to-front and go-back use the same `before` bookkeeping as the command
  tab. All tab content stays inside `--ribbon-body` (fixed ribbon height rule).
- Each panel's moved controls become ribbon groups in a small file per panel (`components/tabs/MapTab.svelte`, …) that
  read and write the same options and functions the panel used, so aliases and the function catalogue are unchanged.
- `SheetGroup.svelte` never calls `showPanel` on mount. The Sheets entry leaves the fixed tabs. Sheet actions that need
  the panel (Focus inside, New section grid) still open it, because the person asked for that panel.
- Tours and handbook pages that name the Sheets tab or moved buttons are updated (`data-tour` ids).

## Testing

- Web checks for the tab bookkeeping (pure logic: active panel → visible contextual tabs, front / go back, command and
  pick precedence) in `tests/panel-tabs.check.ts`.
- `svelte-check`, `npm test`.
- By hand in the browser: each panel's tab appears and comes to the front on click-in and leaves on click-out; opening
  the app never opens the Sheet panel by itself; the ribbon height never changes; a running tool and a pick still come
  first; aliases for moved functions still run.
