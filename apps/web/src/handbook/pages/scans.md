# Scans

The Scans panel holds your scanned notebook pages and sketches, and lets you line them up under the map. A page goes with the trips of the stations you match it to.

## When you reach for it

- You have photos or PDFs of field-book pages and want them kept with the cave.
- You want a sketch to sit under the Map so you can trace over it.
- You want to see which trip's pages are which, without keeping a list by hand.

![The Scans panel](scans.png)

## How to use it

1. Open the **Scans** panel. It sits below the [Profile](profile).
2. The scans already on the cave are listed in the tree on the left.
3. Click into the Scans panel: its **Scans** tab comes to the front of the ribbon. To add scans, click **Add scans…** in its **Add** group and pick a folder of pictures or PDFs. You can also drop files or a folder onto the panel. A PDF is added as one picture per page; a page that is already a picture beside the PDF (such as `Trip_Page_1.jpg` next to `Trip.pdf`) is not made again. They are kept with the cave.
4. Pick a page in the tree on the left. Use **Find a scan** to search by name. Scroll to zoom and drag to pan, and use the **Fit** and **Turn** buttons above the page.
5. Each page shows the trips it goes with, or **not placed**. A page goes with the trips that surveyed the stations it is matched to (a tie-in station gives both trips). Nothing is linked by hand: move a shot to another trip and its pages follow.
6. To keep only the sketch, click **Trim to outline** in the Scans tab's **Tools** group. Drag a loop round the part to keep, or click its corners, then click **Close outline**.
7. Click **Align under map** (also in **Tools**) to place the page. Click a spot on the scan, then click that spot's station on the Map, or choose it from the **Station…** list.
8. Match at least two spots. Two matches place and scale the scan, and more fit it better. Click **Done** when you finish.
9. Keep **Scans** ticked in the **Sketches** group of the Map tab (click into the Map panel) to see the scan under the [Map](map). Use **Strength** to make it fainter or stronger.

### Where your scans are kept

Scans you add are kept in this browser with the cave. They go inside the cave's file when you save it (with **Scans** ticked under **Saved cave files include**), so they travel with the cave to another computer. In Chrome or Edge and in the desktop app, a cave with a project folder also gets them written into its `scans` folder. In the desktop app, a cave without one gets them written into the scans folder you picked for it. A file already there is never replaced: if a different page has the same name, the new one is written beside it as `name (2)`. If a page cannot be written there, it is still kept with the cave. Each page can be up to 25 MB, and a cave can keep up to 500 MB of scans in this browser.

In the desktop app, the folder you pick for a cave is remembered for that cave and read again, fresh from your computer, each time the cave opens, so a changed page is the changed page. A cave that has no folder of its own offers the folder you used before: choose **Reopen folder** in the Scans tab's **Add** group.

Pages read from a folder some other way show a note that they are only on this computer. Click **Keep with cave** in the Scans tab's **List** group to keep them with the cave too.

:::member
A cave on the CaveCAD server keeps its scans there instead, so your other devices and anyone you share it with see them.
:::

### Place a scan in a profile or cross section

1. Click **Align under map** (or **Trim to outline**).
2. In the Scans tab's **Place** group (greyed until Trim or Align is on), open the list and choose **Map**, **Profile** or **Cross Section**. Each has its own placement. For a page with more than one sketch, the next list says which sketch; for a Cross Section, **Station…** says at which station.
3. Match spots as above. In a Cross Section you can tick **Set scale from a wall** to use a measured wall.

### Matching, step by step

- Click a spot on the scan that you can find in the view you are placing it in: a station mark on the Map, or a station or any place on it in a Profile or Cross Section.
- Two matches place and scale the scan; more fit it better. One match places it at the average scale of your other scans, north up.
- With **Set scale from a wall** (Cross Section), click the station on the scan, then the cave wall straight out from it (left, right, up or down: the line snaps to the nearest). The passage's measurement there sets the scale.
- A trimmed scan keeps only what is inside its outline: the rest is dimmed in the panel and left out of the Map. **Use the whole scan** takes the trim away.

### Where the scans live on this computer

When a scan page is opened from its real place, CaveCAD asks once for the full path of the scans folder, so every page can be shown where it really is. Paste the folder's path (on a Mac: in Finder, right-click the folder, hold Option, and choose "Copy … as Pathname"; in Windows: hold Shift, right-click the folder, and choose "Copy as path"). After that, the panel shows the page's real location to copy; paste it in Finder with Shift+Cmd+G, or in the Explorer address bar.

### Fit style

With matches made, **Fit** chooses how the page is fitted: **Rigid** keeps the scan's shape, **Warp** (stretch) takes out scanner stretch, and **Rubber** (rubber sheet) bends the scan so every match lands on its station. Warp needs three matches; with fewer the page is fitted rigid. Fit is in the Align bar here, and in the ribbon when the page or the scan under the Map is picked.

### Change pages from the ribbon

- Click a page in the list to show it and pick it. **Shift**-click picks a run of pages, **Ctrl**-click (⌘ on a Mac) adds or drops one.
- The ribbon shows the pages' **Note**, **Complete** and **Hidden**, the **Trips** they go with (worked out from their matched stations, so read only), and for a placed page its **Fit**, **Clean paper**, **Strength** and **Opacity**. One page also shows where it is placed, how many matches it has and how far the survey has drifted under it.
- A scan clicked in the Map, a Profile or a Cross Section shows the same settings, for that view.

### Track what you have done

- Right-click a page or folder and choose **Mark complete** or **Mark all complete**. With several pages picked, right-click one of them to mark them all.
- Tick **Hide complete** in the Scans tab's **List** group to see only the pages that still need attention.

### Hide a page

- Right-click a page and choose **Hide in CaveCAD…** to take it out of sight. Hiding deletes nothing: the file stays where it is, and the page keeps its matches, outline and look. It just stops showing in the panel, the trip's scans and the views.
- To hide several, pick them (**Shift**-click for a run, **Ctrl**-click or ⌘ to add or drop one), then right-click one of them and choose **Hide**.
- **Hidden** at the bottom of the scan list shows how many pages are hidden. Open it and click **Show** to bring a page back as it was. Adding the same page again shows it too.
- To bring back several, pick them in that list the same way, then right-click one of them and choose **Unhide**. Right-click **Hidden** itself and choose **Unhide all** to bring back every page.
- In the desktop app, a hidden page whose file you delete from the cave's `scans` folder leaves the **Hidden** list.
- **Undo** in the panel takes back a hide.
:::member
- In a cave on the CaveCAD server, a hidden page is hidden on your other devices and for everyone the cave is shared with. It stays on the server.
:::

### Choose which folders Scans shows

On a computer, **Scan folders…** above the scan list shows every folder with its pages, their size, and whether they are on this computer and on the server.

- Pick a folder (Shift or Ctrl/Cmd for several) and click **Remove from Scans**. It leaves the list for everyone who shares the cave, and pictures that turn up in it later stay out too. No file is deleted. **Undo**, or **Show in Scans**, brings it back.
- **Delete…** deletes the pages in the picked folders, as below.
- **Add folder…** copies pictures into the cave. Adding pictures to a folder you removed shows that folder again.
- Right-clicking a folder in the scan list has **Remove from Scans** and **Delete all…** too.

### Delete a page

- Right-click a page, one of several picked pages, a folder, or **Hidden**, and choose **Delete…**. CaveCAD says what goes and asks first. **Undo** does not bring a deleted page back.
- In the desktop app, the file in the cave's `scans` folder goes to the Trash (Recycle Bin on Windows). A folder you added pages from is not touched.
:::member
- In a cave on the CaveCAD server, the page is deleted for everyone the cave is shared with, which frees its space there.
:::

## What can go wrong

| Message or symptom | What it means | Do this |
| --- | --- | --- |
:::member
| "Sign in to add scans: they are kept with the cave on the CaveCAD server." | You are not signed in. | Sign in, then add scans again. |
:::
:::member
| "You can look at this cave’s scans but not add them." | You are a watcher on this cave. | Ask the owner for edit access. |
:::
:::member
| "This cave is not syncing, so scans cannot be added to it now." | The connection to the server is down. | Check your connection and try again. |
:::
| "Sample caves can’t keep scans. Start or open your own cave, then add them." | A sample cave is not yours until you change it. | Start or open your own cave, or make a change to the sample so it becomes your own copy, then add the scans. |
| "Open or start a cave first: scans are kept with a cave." | No cave is open. | Open or start a cave, then add the scans. |
| "This browser has no space left for more scans." | The browser's storage is full. | Free some space on this computer, or save the cave as a file with its scans, then try again. Hiding a page does not free space. |
| "This cave already keeps 500 MB of scans in this browser…" | The cave has reached its limit for scans kept in this browser. Hidden pages still count, because hiding deletes nothing. | Add the rest to another cave, or scan them at a lower resolution so they take less room. |
| "… are over 25 MB and were not added" | A picture or PDF page is larger than 25 MB. | Scan or export it at a lower resolution, then add it again. |
| "No scans (pictures or PDFs) were found there." | The folder you picked has no usable pictures or PDFs. | Pick a different folder. |
| "That outline is too small or not a shape." | The trim outline has too few corners or is too small. | Trace a larger outline of at least three corners. |
| "The survey moved under this page (up to …) since it was matched." | Its stations have moved against each other by up to that much since you lined the scan up, so the scan may no longer line up with what was drawn over it. | Click **Check matches** in the Scans tab's **Matches** group, or **Keep matches** if it still lines up. |
| A message that there is no measurement at this station | The wall you picked has no measured distance. | Enter it in the [Notebook](notebook), or pick another wall. |
| "No scan matches." | Your search hides every page. | Clear **Find a scan**. |

## Related

- [Notebook](notebook)
- [Map](map)
- [Profile](profile)
- [Cross Section](section)
