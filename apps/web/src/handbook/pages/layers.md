# Layers

The Layers panel lists every layer in this cave: one for each kind of thing that is drawn or surveyed (Walls, Ledges, Survey legs, Stations, Scans…), and the layers you make yourself. What you draw in plan, in a profile and on cross sections is on separate layers: a wall drawn on the Map is on **Plan › Wall**, one drawn in the Profile on **Profile › Wall**, one drawn on a Cross Section on **Sections › Wall**, so each can be hidden, locked and styled on its own: a colour picked for Plan › Dripline leaves Profile › Dripline and Sections › Dripline as they were. The survey (legs, splays, stations, LRUD, walls from the survey) and the scans and media are one set shared by every view. Each layer can be shown or hidden, locked, left off the printed sheets, and given a colour, linetype, weight and transparency. Trips are listed too, so a whole trip, or one trip's things on one layer, can be hidden.

## When you reach for it

- Too much is on screen: hide the splays, the scans or a whole group while you draw.
- You want to trace over something without picking it by mistake: lock its layer.
- Some walls should look different on the sheet: put them on a layer of your own and give it its own look.
- One viewframe on a sheet should show less, or show a layer in another colour, than the rest.

![The Layers panel](layers.png)

## How to use it

1. Open **Layers** from the Home tab's Layers group (or the View tab). Click into the panel and its **Layers** tab comes to the front of the ribbon.
2. The **Plan**, **Profile** and **Sections** groups say the view, so a row inside them reads just "Wall"; everywhere else (Layer of picked, the Picked tab, menus, a trip's rows) it reads "Plan wall", "Profile wall" or "Section wall". A sheet's legend lists one line per layer, drawn in that layer's look; it reads "Wall" while everything it lists is from one view. A view you have drawn nothing in adds no rows.
3. Click **Show**, **Lock** or **Plot** on a row. Click a group's switch to change every layer in it; a group that is partly on shows its switch in amber, and one click turns it all off.
4. Click a row to pick it, Ctrl-click (Cmd-click on a Mac) to pick more. A switch, colour or weight changed on a picked row changes every picked row. A picked layer's other settings (mask, font, taper and the rest) are in the **Picked** tab, for several layers at once.
5. Click a colour, linetype, weight or transparency to choose another.
6. Right-click a row to isolate it, file it in a group, move picked objects onto it, select what is on it, rename it or delete it (only layers you made can be deleted; what is on them goes back to its kind's layer).
7. The rows work from the keyboard too: the arrow keys move between rows, Space or Enter picks one, Right and Left open and close a group, F2 renames, Delete removes a layer you made, and Shift+F10 opens the row's menu.
8. To make a layer of your own, pick drawn things (all from one view: the Map, the Profile or a Cross Section) and choose **New layer from picked** in the Layers tab. Type its name. The layer holds that view's drawings only.
9. To move drawn things onto another layer, pick them and choose it in **Layer of picked** on the Home tab, or in the **Layer** setting of the Picked tab, or double-click the layer in the panel. Only the layers of the view they were drawn in are offered. While things are picked the panel's foot says how many will move ("3 to move").
10. A shortcut can draw onto a layer: in View > Aliases, give a Line, Text, Note with leader, Area fill or Symbol shortcut a **Layer** (by name, short or full: "Upper walls", "Wall", "Profile wall"). It is looked for among the layers of the view you draw in. In a cave without that layer, it draws on the usual one.
11. Save the way the layers are set up as a **state** in the Layers tab's States group, and apply it again later. **Export** saves the chosen state as a `.cavelayers` file and **Import** reads one, so the same setup can be used in another cave.
12. **Freeze** hides the layers of what is picked; **Thaw all** in the Map tab's Look group shows every layer and trip again.
13. With a viewframe picked on a sheet, the table shows **VP Show**, **VP Colour**, **VP Weight** and **VP Transparency**: changes there apply in that viewframe only, and the changed cells are tinted. A plan viewframe's Shows buttons switch the Plan layers, a profile viewframe's the Profile layers. Right-click a row for **Hide in all viewframes except current** and **Remove viewport overrides** (in this viewframe, or in all viewframes on every sheet).
14. **Undo** in the Layers tab (or Ctrl/Cmd+Z in the panel) takes back any change made there, viewframe changes included. A change made in the Sheet panel (its Shows buttons) is undone in the Sheet panel.

Show, Lock and the looks are kept in the cave, so everyone who opens it sees the same. Sheets always draw each layer's look. The Map, Profile and Cross Section draw it only with **Layer looks** on (their tab's Look group, or Settings > Display); with it off they draw each kind in the app's own colours.

## What can go wrong

- **A layer is missing from the list**: a layer is listed only while something in the cave is on it. Draw something of that kind and it comes back, as it was.
- **I cannot pick a line**: its layer, or its trip, is locked (it shows at half strength). Unlock it in the panel, or use **Unlock all**.
- **A hidden layer still shows on a sheet**: check the viewframe's VP Show and the trip's switches; a layer hidden for the whole cave never shows in any viewframe.
- **Plot is off but the layer still shows**: Plot only leaves the layer off printed and exported sheets; use Show to hide it.
- **I hid Wall but a wall still shows**: walls drawn in the Profile or on Cross Sections are on their own layers (Profile › Wall, Sections › Wall). Hide those too, or pick the wall and see its layer in **Layer of picked**.
- **A profile line cannot go onto my layer**: a layer holds one view's drawings. Make a layer from the profile lines with **New layer from picked**.
- **A colour I set does not show on the Map**: turn on **Layer looks**; without it the working views keep the app's own colours.
- **Hiding a layer did not change the 3D passage**: hiding a layer hides drawings only. To leave a trip out of the passage, hide the trip.

## Related

- [Sheet](sheet)
- [Map](map)
- [Cavers](cavers)
