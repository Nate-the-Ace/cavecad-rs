# Walls from station clips

A station clip taken on a phone with depth is the cave's LiDAR: the phone measured how far away the walls were while it filmed, and CaveCAD turns that into points in 3D round the station. When you ask, CaveCAD cuts those points into wall guides on the Map, in the Profile and in the Cross Section, so you can draw the walls where they really are, or make wall lines from them in one go.

## When you reach for it

- You filmed a clip at a station and want the walls drawn where the phone saw them, not guessed from LRUD.
- A room or a junction is hard to sketch by eye and the clip caught its shape.
- You want floor and ceiling in the Profile, or the passage outline in the Cross Section, from the same clip.

## The clip's points

A clip with depth shows as points at its station: in 3D on the Map, and as dots in the Profile and Cross Section. Where the phone saw a station card the clip sits exactly, drawn full strength. Where no card was in view the clip is **placed by compass** and its points are paler: right in direction, less sure in position. A clip where the phone measured **no direction** places nothing and shows no points. On the desktop, **Clip depth points** in the **Clips** group of the Map tab (click into the Map panel) shows or hides them; on the phone it is Map menu > Survey > **Clip depth points**.

## The procedure

![Walls from clips at A4: right-click the clip's points, the guides in the Map, Profile and Cross Section, Make wall lines, Done](walls-from-clips.mp4)

1. On the Map, right-click a clip's points or its station and choose **Walls from clips at A4…** (the station's name). Nothing happens without asking: the guides are never made by themselves.
2. The ribbon shows the **Walls from clips at A4** tab. Every clip with depth at that station is cut together, card-placed and compass-placed alike. Dashed guides show:
   - on the **Map**, the walls either side of the passage at the cut height (a pitch can give a ring);
   - in the **Profile**, the floor and ceiling along the passage through the station;
   - in the **Cross Section**, the outline of the passage at the station.
3. Set the cut on the tab:
   - **Views**: **Plan**, **Profile** and **Section** turn each view's guides on or off.
   - **Height above station**: where the plan cut is taken (1 m by default).
   - **Slice**: how thick the cut is (0.3 m by default): the points within half of it above and below the height, and either side of the section plane.
   - Both are typed in your units, like every length.
4. Draw along the guides with any line tool: with **Snap to guides** on, the points you pick snap to them.
5. Or press **Make wall lines**: the guides become wall lines you can edit, wall lines on the Map and sketch lines in the Profile and Cross Section. The line under the button says how many were made. It is one step in each panel's own **Undo**.
6. Press **Done** (or Escape). The tab closes; the station's guides stay drawn, and keep snapping, while **Clip depth points** is on.

The guides are worked out from the clips each time and never saved in the cave: change the height or the slice and they move. Only the wall lines you make or draw are kept.

## On the phone

The phone has no ribbon. In the sketchpad, Settings > Sketch > **Wall guides from clips** shows the plan guides of the station you stand at and snaps to them, with the same height and slice. **Make wall lines** is on the desktop and the web app only.

## What can go wrong

- **No "Walls from clips" in the menu**: no clip with depth is tied to that station, or the clip's phone measured no direction, so it places nothing.
- **Guides only on one side**: the clip did not see the other wall at that height. Try another height, a thicker slice, or another clip at the station.
- **Guides a little off**: the clip was placed by compass (its points are paler). Draw along them by eye, or film a clip with a station card in view.

## Related

- [Photos](photos): taking and checking station clips
- [Map](map)
- [Profile](profile)
- [Cross Section](section)
