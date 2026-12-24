# Map

The Map shows the whole cave from above or any other side, with its passage walls, and is where you draw plan sketches.

## When you reach for it

- You want to see the cave as a whole and check the survey looks right.
- You want to sketch walls, symbols and notes on the plan.
- You want to pick a station or a shot and see its details.
- You want to hide trips or kinds of drawing to see one thing clearly.

![The Map panel](map.png)

## How to use it

1. Turn the view by dragging, or use the cube in the top right corner. Pan and zoom to look closer.
2. Open the menu under the cube and click **Home view** to go back to the starting angle, or **Fit to cave** to frame everything.
3. Click into the Map panel: its **Map** tab comes to the front of the ribbon. Tick **Walls**, **Passage** and the rest in its **Show** group, and **Plan sketches**, **Profile sketches**, **Sections** and **Scans** in its **Sketches** group, as you like.
4. Tick **Adjusted** in the Map tab's **Show** group to see the survey with loop errors spread out, instead of as measured.
5. Click a station to pick it. The [Cross Section](section) panel opens at that station (if it was closed, as a tab beside the Profile, so the Map keeps its size).
6. Click a leg or a splay to pick it and see its details.
7. To draw, choose a drawing tool first. Then click the TOP face of the cube and draw on the map.

![Drawing on the Map: pick a line type on the Draw tab, then draw the wall through the ends of the LRUD dimensions](map-draw-wall.mp4)

The Map tab also holds **Passage** (**Void**, or the plain **Survey tube**) and **3D colour** (**Surface**, **Source**, **Trip** or **Depth**) for the 3D view, the **Look** group (**Ink style**, **Depth shading**, **Rock halo**, **Halo settings**, **Thaw all**), **Clips** and, for a cave with surface data, **Surface**. Its **Edit** group holds the Map's own **Undo** and **Redo** (Ctrl/Cmd+Z in the Map does the same), and its **Tools** group **Locate entrance** and **Snap**. The **Look** group's **Layer looks** draws every line in its layer's look, as on sheets. The Map panel's tab is titled with the open cave's name. On the phone these are in the Map menu (the button with the cave's name).

### Hide a trip or a kind of drawing

1. Open the [Layers](layers) panel (Home tab > Layers group > **Layers**).
2. Click **Show** on a layer, a group or a trip to hide it. It is hidden in every view and on sheets, for everyone who opens the cave.
3. Click **Thaw all** in the Map tab's **Look** group when you want it all back.

On the phone, open the Map menu (the button with the cave's name), untick a name under **Survey**, **Types**, **Symbols** or **Trips**, and click **Show everything** to bring it all back.

### Keep the view from turning

1. Click into the Map panel. The **View** group of its Map tab has three: **Free**, **Pinned** and **Locked** (on a phone, at the top of the cube's menu).
2. **Pinned** keeps the Map a flat plan seen from above: pan, zoom and turn it with two fingers, but it never tips into 3D. A pin shows on the cube's menu button.
3. **Locked** only pans and zooms: nothing turns. A padlock shows on the cube's menu button.
4. **Free** turns every way again. **Projection** and **Cube size** are in the same group.

### Several things under one click

When more than one thing sits under the pointer, a list offers them all. The top one is already picked.

### Colour by height

Click into the Map panel and press **Depth** in its Map tab's **3D colour** group to colour the passage from shallow to deep.

### Point-snapping

Click **Snap** in the Map tab's **Tools** group (or press F3) to snap your drawing to the ends, middles and crossings of what is already drawn.

A line you finish back where you started closes into a loop by itself, with or without Snap. You don't need **Close curve** for that.

### Change a picked shot or drawing

1. Click a leg or a splay. In its tab, **Trip** moves it to another trip: its length and direction stay, so the cave does not move.
2. Tick **Left out of length** to keep it out of the cave's length, or **No bearing recorded** for a pitch measured without a compass. Turning that on is refused for a sloping shot that has no bearing at all, since the map would have to guess one.
3. **Class** is the mark the instrument gave a shot (Feature, Ridge, Generic, Backsight); for a splay it decides which splay layer draws it. **Info** shows whether it is a leg or a splay, the declination its bearing used, and which sweep a splay belongs to.
4. Click a symbol and choose another in **Symbol**: it keeps its place, size, turn and label.
5. Click a line or an area and press **Straight** or **Curved** under **All stretches** to make every stretch straight or curved at once. A line with some of each reads VARIOUS.
6. Pick drawings and shots together to give them all one **Trip**.
7. A Map line that starts where two passages overlap shows **Other level** in **Actions**: press it to move the line to the other passage, and again to move it back.

## What can go wrong

| Message or symptom | What it means | Do this |
| --- | --- | --- |
| A "Top view to draw" button | You chose a drawing tool, but the view is turned | Click the button (or the TOP face of the cube), then draw |
| "A fill needs a loop: draw all the way around the area." | A filled area was drawn without closing it | Draw all the way round and finish where you started |
| "N hidden drawing" button in the toolbar | Some drawings hang on shots that were deleted | Put the shot back, or click the button to delete them |
| A line jumps from one passage to another on a different level | It hangs on stations of both levels | Select it and press **Station swap** in the line tab: it goes back to the level it starts on |
| "Other level" button | A line starts where two passages overlap | Click it to move the line to the other level |
| "Drag a bigger circle: at least …" | The circle round the entrance was too small | Drag a larger circle round the entrance |
| Nothing shows, or something is missing | Layers or trips are hidden | Click **Thaw all** in the Map tab's Look group, or open the [Layers](layers) panel (on the phone, open the Map menu, then click **Show everything**) |

## Related

- [Erasing](erasing)
- [Layers](layers)
- [Profile](profile)
- [Cross Section](section)
- [Stations](stations)
- [Symbols](symbols)
- [Bringing survey data in](bringing-survey-data-in)
