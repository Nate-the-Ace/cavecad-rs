# Notebook

The Notebook lays one survey trip out like a field-book page, so you can type shots in and fix readings.

## When you reach for it

- You are copying a paper survey page into CaveCAD.
- You want to correct a tape, compass or clino reading.
- You want to check loop closures for a trip.
- You want to set a trip's name, date, team, instruments or declination.

![The Notebook panel](notebook.png)

## How to use it

1. Open the **Trip** list at the top and pick a trip. Click into the Notebook panel: its **Notebook** tab comes to the front of the ribbon. Click **New trip** in its **Trip** group (or the last choice in the trip list) to start a new page.
2. The trip on screen's **Name**, **Date**, **Instruments**, **Decl.** and **Team** are in the Notebook tab's settings groups. Type each person in **Team** and pick them from the list, or press Enter to add a new name.
3. Type the station where the shot starts in **From**. It is filled in for you after the first shot.
4. Type the station where it ends in **To**, then press Enter or click **Add shot**.
5. The new shot appears with the cursor in its tape cell. Type the tape, then the compass, then the clino. Tab moves to the next cell; it skips the station names and the notes (click one to edit it).
6. Press Enter after the last reading. The next shot starts, with **From** and **To** already filled in.
7. Under each station, type the passage dimensions in the L, R, U and D columns. These are left, right, up and down.
8. Use **Undo in the notebook** if you make a mistake.

![Entering a shot: the To station, Enter, then tape, compass and clino with Tab between them](notebook-add-shot.mp4)

### Trip settings and station prefix

Click the trip's name at the top of the Notebook to open the trip list. A click turns to that trip's page; its settings are in the Notebook tab. **Shift**-click picks a run of trips and **Ctrl**-click (⌘ on a Mac) adds or drops one, to change them together (a date, the declination, the team) in the ribbon.

A trip's settings: **Name**, **Date**, **Instruments**, **Decl.**, the **Team**, and for one trip its **Prefix** (short text: `B`, or `LS` for Lower Stream) and **Start station**. With prefix `B` the next station after the starting station is `B1`, then `B2`, and so on. Give each team its own prefix before it goes underground and two teams surveying from the same station never use the same names. The ribbon warns (but does not stop you) when another trip already uses the prefix, and offers the next free letter. **Info** shows the trip's unit, tape, where its declination came from, its place among the trips, its shots and length (totals when several are picked).

Click a name in the **Team** to pick that person: their **Role** on the trip (Instruments, Book, Sketch, Point, Photographer, or anything typed) shows in the ribbon. Photos taken on the trip are credited to its photographer. With several trips picked, someone on only some of them shows dashed with "2 of 3": **+** adds them to the rest, **×** takes them off all.

**New trip** opens the trip sheet: name, date, team, start and prefix in one place. **Delete** in the same **Trip** group deletes the trip on screen with everything it owns, after asking (one step of Undo). **Scans** in the tab's **Go to** group opens the [Scans](scans) panel. On the phone, tap the trip's name on the Survey screen, or Survey > More > **Edit trip**, for the same settings.

### Backsights

Tick **Backsights** in the Notebook tab's **Trip** group to show the backsight columns. A trip that already has backsights shows them anyway.

### Units

A trip keeps the unit its notes were written in. When that differs from the units you read in (set in the View tab), the totals line says so, for example "Written in feet", and the cells are shown converted. Compass cells are magnetic: they hold what was read, before declination.

### Declination

1. Type the trip's declination in **Decl.**, in degrees, east positive.
2. Every bearing in the trip turns by it. The compass cells keep what was read.
3. The ribbon says how many bearings turned. Picking several trips and typing one declination sets it on all of them, each turning by its own difference; **Undo** takes it all back.

### Splays and branches

- Click **Add splay** for a reading to a wall with no station at the far end.
- Type an existing station in **To** and the shot joins it, which makes a loop.
- Type a different station in **From** to start a branch.
- So a station that already exists joins it (a loop); a different **From** starts a branch.
- A hatched gap between rows is a chain breaking.

### Delete or find a shot

- Click the bin on a shot's row, titled **Delete this shot**, to remove it.
- Right-click a station or shot for more choices, such as **Next shot from** that station.
- Click a row to pick it on the [Map](map).

### Check loops

Loop closures appear as buttons at the foot. Click one to jump to its row. It says how far off the loop is in plan, as a length and a percentage.

## What can go wrong

| Message or symptom | What it means | Do this |
| --- | --- | --- |
| "Not a length." | The tape cell is not a number | Type a length, such as 12.4 |
| "A compass reading is 0 to 360." | The compass cell is out of range | Type a bearing from 0 to 360 |
| "A clino reading is -90 to 90." | The clino cell is out of range | Type a slope from -90 to 90 |
| "A dimension is a length, or P for open passage." | An L, R, U or D cell is not a length | Type a length, or P where the passage is open |
| "Declination is degrees, east positive." | The declination is not a number | Type degrees, such as 4.5 |
| "no date" beside the totals | The trip has no date | Type one in **Date** |
| "N to check" beside the totals | Some shots have a problem | Look for rows outlined in the warning colour |
| "Open a cave to see its notebook." | No cave is open | Open a cave |
| "This trip has no shots yet." | The trip is empty | Type **From** and **To**, then click **Add shot** |

## Related

- [Stations](stations)
- [Map](map)
- [Scans](scans)
- [Bringing survey data in](bringing-survey-data-in)
- [Cavers](cavers)
