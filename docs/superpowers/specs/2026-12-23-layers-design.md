# Layers and the layer manager

Date: 2026-12-23. Branch `feat/layers`. Mockup: `docs/prototypes/layer-manager-mockup.html` (sections 1, 1c, 1d and the
Decided list). Modelled on the old QCAD CaveCAD Layer Manager (`cavecad-main/scripts/Widgets/LayerManager/`, spec
`cavecad-main/docs/superpowers/specs/2026-09-15-layer-manager-design.md`) and AutoCAD's Layer Properties Manager with
viewport overrides. Uses the active panel tab (`2026-12-23-panel-tabs-design.md`).

## Why

Nathan (2026-12-23): styling only By Kind is "a bit of a sunk cost"; he wants "a full on AutoCAD style layer manager like
we had in the QCAD based CaveCAD … With layer groups and everything", acting everywhere, with viewframe freeze/thaw
"copy[ing] that behavior for familiarity".

## Decisions (Nathan, 2026-12-23)

1. Layers act **everywhere**: Map, Profile, Cross Section, sheets.
2. **No current layer.** Every tool draws on its kind's default layer. A **Layer** property moves things to other layers.
3. **One default layer per kind** (about 50: the palette's kinds and symbol families).
4. **One layer covers a kind in every view** (no PROFILE- / SECTION- twins).
5. **A layer is listed only while something in the cave is on it.**
6. **Survey and media are layers too**: Control (survey legs, stations, splays, LRUD walls, labels, closures, ties) and
   Scans & media (scanned pages, photos, clips, voice notes, clip depth points).
7. **One Show switch** (no separate On and Freeze). In a viewframe: **VP Show**. No New VP Show.
8. **Plot never changes what shows**: a layer with Plot off shows on screen and in sheet previews, and is left out only
   when a sheet is printed or exported.
9. **Trips** are an automatic section, each trip expanding to the layers it has things on, with switches per trip and per
   trip-and-layer.
10. **Layers is a regular panel** with its own active-panel tab; the Home tab keeps a small Layers group as a shortcut.
11. **Layer looks in the working views are a switch** (device setting **Layer looks**, off by default): "I like to draw
    technically and then get creative on the sheet, but the option should be there". Sheets always use them.
12. **Show and Lock are part of the cave** (Nathan changed his mind, 2026-12-23: "the show/hide and lock are part of
    the cave, not a user's settings"): everyone editing a cave sees the same, as in AutoCAD and the old app. So are looks,
    Plot, groups, states, trips' switches and viewframe settings.
13. No layers on phones (the phone interface is set).
14. Hiding a layer hides drawings only; the 3D passage and void keep their shape — Nathan, 2026-12-23. ("Only hide
    drawings": what shapes the passage tube, the Smooth passage and the cave void, including walls drawn on cross
    sections, follows trips alone, never a layer or a trip on one layer.)
15. **"Every sheet"** — Nathan, 2026-12-23: "Hide in all viewframes except current" and "Remove viewport overrides ›
    everywhere" reach the viewframes on ALL stored sheets of the cave, as ONE undo step in `sheets`
    (`sheet_hide_except`, `sheet_remove_overrides` with no frame: `sheetset::hide_except` / `remove_overrides` over every
    sheet). "Here" is just the current viewframe.

Claude's calls (for review):
- C1. No adoption: no caves are in use yet (Nathan, 2026-12-23), so a device's old `hide.<type>` switches are not
  copied into caves; what shows is the cave's layers and trips only. (Superseded: a once-only adoption off the undo
  history, built in Task 11 and removed.)
- C2. Lock: shown at half strength, snappable, never picked or edited (AutoCAD's lock fading). Hidden: not built, not
  snapped to, not picked.
- C3. Applying a state sets Show / Lock / look / Plot from it, one step; it touches only what the state records. States
  are saved with the cave. Isolate is saved with the cave too (the old app kept it in the drawing): Unisolate puts back
  exactly what there was.
- C4. A layer of your own is made only from picked objects (**New layer from picked**: names it, copies the look of the
  first picked thing's layer, moves them, one step). Deleting your own layer moves its objects back to their kinds'
  default layers (one step). Default layers cannot be deleted or renamed away from their kind (their name can change).
- C5. On sheets a viewframe override sits between the layer and the object: object's own setting, else the viewframe's
  VP setting, else the layer's look. A layer hidden for the whole cave cannot be shown in one viewframe.
- C6. Group membership of default layers follows the kind catalogue (Plan › Passage, Floor, Water, Formations, Geology,
  Notes; Control; Scans & media; Symbols by family), one level of nesting, a layer may be in several groups; your changes
  to membership are kept, the rest follows the catalogue.
- C7. Every layer edit (Show, Lock, looks, Plot, names, groups, states, isolate, trips' switches, viewframe overrides)
  undoes in a new **layers** scope.
- C8. Near-black ink, with Layer looks on, is drawn in the theme's text colour on a dark view and near-white ink in the
  light theme (AutoCAD's colour 7).
- C9. Removing a layer's viewport overrides also removes that frame's trip-on-layer overrides for it (`<trip>|<layer>`);
  removing ALL overrides of a frame also clears its whole trip map (whole-trip overrides too). An override key must be an
  id (`<trip>|<layer>` for a trip on a layer), and a frame's `layers` / `trips` entry of a shape this version cannot read
  (a newer version's) is carried as written, never making the sheet unreadable (`sheetset::Lenient`). A whole
  `layers` / `trips` value that is not a map at all (or `null`) is carried too, never dropped (CLAUDE.md format rule):
  written back in place while this version sets nothing there; once an edit sets an override, it is written beside the
  overrides under the key `~carried` (not an id, never read as an override) and goes back in place when they are
  removed. No edit drops it, not even Remove all overrides.
- C10. Survey walls, the sheet passage floor and profile ceilings / floors have no id of their own, so a frame's trip
  overrides (a whole trip, or the trip on the Passage walls / Profile walls layer) and a print's trip Plot off reach them
  by building them again without those trips (`sheet_survey_without`, `sheet_passage_without`, `sheet_band_without`;
  the frame's `drop`, `sheet_noplot`'s `trips` / `profile_trips`). Profile legs carry their shots (`leg_shots`). On a
  sheet a closure or tie leg is judged and drawn by its role's layer (Closures, Ties) and its shot, as cave-scene does.
- C11. Freeze (the function and its alias) hides the layers of what is picked and Thaw all shows every layer and trip,
  each one step in `layers`; the old device-only Freeze view history is gone.
- C12. The survey timeline's held-back trips are view-only: a transient trip filter (`filter.hiddenTrips`, sent to the
  engine as `hidden_trips`), never stored, reaching the Map and the Profile; Show / Lock of trips in the cave are the
  Layers panel's.
- C13. Locked: never picked, selected, in Select similar, erased (the engine refuses) or carried on; a locked line still
  bounds a Trim.
- C14. A state travels as a `.cavelayers` file (States group: Export, Import; `cave_layers::export_state` /
  `import_state`): JSON with `format`, `version`, `name`, `layers` (records verbatim) and `names` (for people only);
  unknown top-level keys are carried; unusable `layers` entries are carried, an unreadable file is refused in words.
- C15. A shortcut's Layer option names a layer (by name, since shortcuts follow the account into every cave); a cave
  without it draws on the kind's default layer and says so beside the cursor.
- C16. Use for layer (`cave_layers::item_look_to_layer`) replaces Use for kind: the item's look goes onto its layer and
  its own parts are cleared, one step in `layers`; `cave_draw::item_look_to_kind` was removed (no legacy support).

## Storage location (checked against the Caves folder change, 2026-12-23)

The desktop app now keeps every cave in one Caves folder (`docs/superpowers/specs/2026-12-23-caves-folder-design.md`,
commit `d1fadb5b`, which this branch already sits on). Layers do not care where a cave's folder is: everything here lives
in the cave's op log, which travels inside the `.cavecad` file wherever the folder is moved or copied (the folder move
copies and checks each cave whole). Nothing is stored beside the cave file or in the Caves folder. The one device setting,
**Layer looks**, joins the dock settings' Display section (`lib/settings-default.ts`, next to the new Files section).
Old `hide.<type>` device switches are not adopted (C1).

## Data (op log; no file format change)

A new kind of authored object is an entity with a stable id and its settings are `set` ops (CLAUDE.md format rules).
New field names are appended to `crates/cave-doc/tests/field-names.lock`.

**Derived ids are only ever set.** An entity at an id made from a name (a default layer, a default group, a default
layer's membership of its catalogue group, a trip on a layer) is never created or removed: its fields are `Set` ops on
an entity that stays not live, read with `Document::any_entity` (listed with `Document::stored_ids_of`). The undo of a
first-ever Create is a Remove, so a Create would let one person's undo hide what others set at the same id since; with
sets alone an undo is a plain set back, and "absent" always means "follow the catalogue default". Layers, groups and
states of your own (random ids) keep Create / Remove.

| What | Stored as |
|---|---|
| Default layer of kind `k` | id `Id::from_name("layer|<k>")` (`cave_layers::default_layer_id`) (same on every device, like a caver's id from its name); its settings are `Set` on entity `Layer` at that id, never created or removed (see above) |
| Its look | the existing Map Style settings `style.<k>.*` (so presets and existing caves keep working; no migration) |
| A layer of your own | entity `Layer` (random id, `LayerOwn`) with `LayerName` and one field per look part, so two devices changing two parts at once keep both: `LayerColor`, `LayerWeight`, `LayerLinetype`, `LayerOpacity`, `LayerMask`, `LayerMaskScale`, `LayerFont`, `LayerItalic`, `LayerCase`, `LayerSpacing`, `LayerSize`, `LayerTaper` (text parts as Map Style writes them, number parts as numbers; empty / unset follows the plain look). `LayerLook` (one map of parts, superseded 2026-12-23) is never written; a part found only there is read |
| Name, Show, Lock, Plot, description (any layer) | `LayerName`, `LayerHidden`, `LayerLocked`, `LayerNoPlot` (flags, default shown / unlocked / plots), `LayerNote` |
| Trips' switches | `TripHidden`, `TripLocked`, `TripNoPlot` on the trip; trip-and-layer: entity `TripLayer` with id from (trip, layer), `TripLayerTrip`, `TripLayerLayer` and the same three flags, only ever set |
| Isolate | Setting `layers.isolate`: the isolated layer ids and what Show / Lock were before, so Unisolate restores exactly |
| Which layer a drawn thing is on | `FeatureLayer`, `SymbolLayer`, `TextLayer` (Ref; unset = its kind's default layer). Survey and media things are always on their fixed layer |
| Groups | own group: entity `LayerGroup` (random id, `GroupName`, `GroupParent`), Create / Remove. Default group: derived id, parent always the catalogue's; rename sets `GroupName` (its catalogue name back stores empty), delete sets `GroupGone`; a group whose parent is gone reads as top-level. Membership: entity `LayerGroupMember` at id from (group, layer) with `MemberGroup`, `MemberLayer`; a default layer is in its catalogue group unless that pair's `MemberOut` is set (set only); any other pair is filed while its entity is live (Create / Remove) and `MemberOut` is not set |
| States | entity `LayerState` (`StateName`, `StateRecords`: a map of layer id to `show;lock;plot;#rrggbb;linetype;weight;opacity`, fields left empty are not touched) |
| Viewframe overrides | the sheet JSON's viewframe gains `layers: { <layer id>: { show, color, weight, linetype, opacity } }` and `trips: { <trip or trip|layer>: false }` (unknown keys carried, as now). Old `hidden` families are read as VP Show off on the matching layers and rewritten as `layers` on the frame's next edit; section cells keep `lrud` / `mark` |

Listing (derived, never stored): a layer is listed when at least one live thing is on it; a trip's layers are those its
things are on; a group is listed when it has a listed layer.

## Engine

- `cave_draw::layers` (new module): effective layer of a thing; listed layers with counts; trip × layer use; layer, group,
  state and membership edits as one step each; New layer from picked; delete own layer; look resolution for a layer
  (own fields, else `style.<k>.*` through `cave_style`, else preset, else built-in).
- `cave_scene::ViewFilter` gains hidden / locked layers, trips and trip-and-layer pairs; every scene builder filters by
  effective layer instead of by palette type, and marks locked things so picking skips them. One thing, one layer: a
  splay is on its kind's layer only (`cave_layers::splay_kind`: Splays, Sweeps, Feature / Ridge / Generic splays);
  closure and tie legs, roles only the solved survey knows, are judged on the Closures / Ties layer and their trip.
  Derived drawings (LRUD, survey walls, labels, closure notes) are listed with `cave_layers::list_with(doc, derived)`,
  `derived` read from the scene's present types. The Profile panel follows layers (`profile_scene_filtered`).
- `cave_style` resolution: object override > viewframe override (sheets) > layer look. Map Style's per-kind setters stay
  as the storage of default layer looks.
- `cave-wasm` doors: `layers_list(filter)`, `layer_set(id, part, value)`, `layer_new_from(ids, name)`,
  `layer_delete(id)`, `layer_move(ids, layer)`, `layer_groups()`, group and state edits, `sheet_set_frame` accepts
  `layers` / `trips`. All edits one step in `layers` (moving objects: in the scope of the panel they were picked in).
- Tests: convergence of two people's layer, group, membership and state edits in any order; listing rules; effective
  layer; look resolution order; old `hidden` families read as VP Show; fuzz the new doors with junk ids (in
  `fuzz_doors.rs`).

## Web

- **Layers panel** (`panels/LayersPanel.svelte`, an entry in `PANELS`): filter box (substring; `*` / `?` anchored; commas
  for alternatives, as the old app), the table (Layer, Show, Lock, Plot, Colour, Linetype, Weight, Transparency; with a
  viewframe active: VP Show, VP Colour, VP Weight, VP Transparency, overridden cells tinted), groups with on / off /
  mixed roll-up, Ungrouped last, the automatic Trips section. Picking rows: click, Ctrl / Cmd adds; editing a row inside
  the selection edits all of it; a mixed set is decided once (any on → all off). Colour, linetype and weight open
  pickers on the cell. Right-click: Isolate / Unisolate, Add to group / Remove from group, Move picked objects here,
  Select objects on layer, Hide in all viewframes except current, Remove viewport overrides (here / everywhere), Rename,
  Delete. Double-click a layer with objects picked moves them to it.
- **Layers tab** (active panel tab): New, States, Isolate, Show (Show all, Hide all, Unlock all), Viewframe (only with a
  viewframe active), Filter (All, Viewport overrides, Hidden, Locked, Not plotted).
- **Home tab Layers group**: Layers (opens the panel), Layer of picked (moves the pick), Isolate, Unisolate, Hide (in an
  active viewframe: hides there only).
- **Property registry**: a `Layer` property for drawn things (bulk), and a `layer` subject (a row picked in the panel)
  carrying every look part, so the Picked tab edits a layer's mask, font, taper and the rest, and several layers at once.
  Shortcuts may preset Layer ("Line with Type = Wall, Layer = Upper walls").
- **Map Style**: the Sheet tab's Kind group goes (its job is the Layers table and the layer subject). Presets set default
  layer looks as today.
- **Working views**: `looks()` in `lib/ink.ts` takes the Layer looks switch: off, the theme look per kind as today; on,
  the resolved layer look with colour 7 handling. The Map's Show menu loses its per-kind and per-trip checkboxes and
  Show scans / photos / notes (now layers).
- CLAUDE.md: the Map Style rule "Never make a working view read the cave's style" becomes "only through the Layer looks
  switch"; a Layers section is added; docs/DESIGN.md standing considerations updated.

## Testing

- Rust as above; `cargo test`, clippy, wasm32 build, code index, `tools/fuzz.sh`.
- Web checks: listing / roll-up / mixed toggle logic, filter syntax, look resolution with colour 7, state apply, old
  `hidden` conversion (`tests/layers.check.ts`), `properties.check.ts` cases for Layer and the layer subject.
- By hand on Pitfall Cave and Plumbline Pit: hide, lock, plot, VP Show and VP overrides on two viewframes, trips and trip
  layers, isolate, states, New layer from picked, Layer looks on and off in Map / Profile / Section, PDF leaves Plot-off
  layers out.

## Build order

1. Active panel tabs (other spec). 2. Engine layers (data, listing, filter, looks) with tests. 3. Layers panel, tab and
Home group. 4. Viewframe overrides and the old `hidden` conversion. 5. Trips section. 6. Registry Layer property and
layer subject; Map Style Kind group removed. 7. Layer looks switch. 8. Docs and CLAUDE.md.
