# Scans

The Scans panel holds your scanned notebook pages and puts the sketches on them onto the survey. You loop a sketch, say what it is, and click its stations.

## When you reach for it

- You have photos or PDFs of field-book pages and want them kept with the cave.
- A page holds a plan, a profile and cross sections, and each belongs somewhere different.
- You want a hand sketch to bend so it fits the surveyed stations, and to trace over it on the Map.

![A plan placed from a scanned page in the Scans panel](scans.png)

## How to use it

1. Open the **Scans** panel. Its **Scans** tab comes to the front of the ribbon while you work in it.
2. Click **Add scans…** and pick a folder of pictures or PDFs, or drop files or a folder onto the panel. On an iPad it offers your photos, the camera and Files instead, and **Scan pages** photographs paper notes: it finds each page's edges, crops to them and straightens the page, one page after another. A PDF is added as one picture per page; a page that is already a picture beside the PDF (such as `Trip_Page_1.jpg` next to `Trip.pdf`) is not made again.
3. Click a page in the list. Scroll to zoom, and hold **Shift** and drag, or drag with the middle button or two fingers, to move about. **Turn** in the **Page** group turns a page that was scanned sideways.
4. Drag a loop round one sketch. For a page with only one, click **Whole page is one sketch**.
5. Choose **Plan**, **Profile** or **Cross Section** on the card.
6. For a plan or profile, click two stations and name each, then the farthest one. From the third on, the sketch bends so every station lands exactly. Dashed marks show where the rest are likely to be, and a click near one fills in its name.
7. For a cross section, click the station and type its name, then click a wall straight left, right, up or down from it.
8. Drag any point to move it. The bend follows as you drag, in the [Map](map), [Profile](profile) and [Cross Section](section) panels you have open. **Escape** puts it back.
9. Click **Complete**. The sketch greys out on the page. Click it to work on it again.
10. When every sketch on the page is done, click **Page complete** in the ribbon. The next unfinished page opens.

Keep **Scans** ticked in the **Sketches** group of the Map tab (click into the Map panel) to see the sketches under the Map.

### The list

- A page with nothing placed is in its folder. Once a sketch on it is placed, the page moves under its trip. A page with sketches from two trips is under the first.
- Nothing is linked by hand: move a shot to another trip and its pages follow.
- Under a page are its sketches. Click one to go to it.
- The numbers on a trip or folder are how many of its pages are complete.
- **Find a page** searches by name. **Previous** and **Next** in the ribbon follow the list.
- In a narrow panel the list folds away. Click the page's name, top left, to open it.
- Clicking a page turns the [Notebook](notebook) to its trip, and picking a trip in the Notebook turns to its page.

### When the survey changes

A placed sketch follows its stations by itself. Nothing needs to be checked or matched again.

### One station

A plan with one named station can still be placed when another plan on the page gives a size. It reads **Estimated**, with a dashed edge. Drag the round handle on the Map to turn it. A second station settles it.

### Stations that are not surveyed yet

Name them anyway. The sketch waits, with a clock beside it in the list, and appears by itself once enough of its stations are in the [Notebook](notebook). A mistyped name waits too: click it on the card to correct it.

### The same drawing twice

If two loops hold the same drawing, both are kept and both are marked. Click **Show it** on the card to see the other.

### Fit style

**Fit** in the ribbon chooses how a sketch is fitted from the third station on. **Rubber sheet** bends it so every station lands exactly. The other choices keep more of the drawing's own shape.

### Where your scans are kept

Scans you add are kept in this browser with the cave. They go inside the cave's file when you save it (with **Scans** ticked under **Saved cave files include**), so they travel with the cave to another computer. In Chrome or Edge and in the desktop app, a cave with a project folder also gets them written into its `scans` folder. In the desktop app, a cave without one gets them written into the scans folder you picked for it. A file already there is never replaced: if a different page has the same name, the new one is written beside it as `name (2)`. If a page cannot be written there, it is still kept with the cave. Each page can be up to 25 MB, and a cave can keep up to 500 MB of scans in this browser.

In the desktop app, the folder you pick for a cave is remembered for that cave and read again, fresh from your computer, each time the cave opens, so a changed page is the changed page. A cave that has no folder of its own offers the folder you used before: choose **Reopen folder** in the Scans tab's **Add** group.

Pages read from a folder some other way show a note that they are only on this computer. Click **Keep with cave** at the foot of the list to keep them with the cave too.

:::member
A cave on the CaveCAD server keeps its scans there instead, so your other devices and anyone you share it with see them.
:::

### Where the scans live on this computer

When a scan page is opened from its real place, CaveCAD asks once for the full path of the scans folder, so every page can be shown where it really is. Paste the folder's path (on a Mac: in Finder, right-click the folder, hold Option, and choose "Copy … as Pathname"; in Windows: hold Shift, right-click the folder, and choose "Copy as path"). After that, the panel shows the page's real location to copy; paste it in Finder with Shift+Cmd+G, or in the Explorer address bar.

### Settings of a page or sketch

- Click a page in the list to show it and pick it. Its settings are in the **Scan page** tab beside the Scans tab. **Shift**-click picks a run of pages, **Ctrl**-click (⌘ on a Mac) adds or drops one.
- The ribbon shows the pages' **Note**, **Complete** and **Hidden**, the **Trips** they go with (worked out from their matched stations, so read only), and for a placed page its **Fit**, **Clean paper**, **Strength** and **Opacity**. One page also shows where it is placed, how many matches it has and how far the survey has drifted under it.
- A scan clicked in the Map, a Profile or a Cross Section shows the same settings, for that view.

### Track what you have done

- Right-click a page or folder and choose **Mark complete** or **Mark all complete**. With several pages picked, right-click one of them to mark them all.
- Click **Hide complete** in the Scans tab's **List** group to see only the pages that still need attention.

### Hide a page

- Right-click a page and choose **Hide** to take it out of sight. Hiding deletes nothing: the file stays where it is, and the page keeps its matches, outline and look. It just stops showing in the panel, the trip's scans and the views.
- To hide several, pick them (**Shift**-click for a run, **Ctrl**-click or ⌘ to add or drop one), then right-click one of them and choose **Hide**.
- **Hidden** at the bottom of the scan list shows how many pages are hidden. Open it, right-click a page and choose **Unhide** to bring it back as it was. Adding the same page again shows it too.
- To bring back several, pick them in that list the same way, then right-click one of them and choose **Unhide**. Right-click **Hidden** itself and choose **Unhide all** to bring back every page.
- In the desktop app, a hidden page whose file you delete from the cave's `scans` folder leaves the **Hidden** list.
- **Undo** in the panel takes back a hide.
:::member
- In a cave on the CaveCAD server, a hidden page is hidden on your other devices and for everyone the cave is shared with. It stays on the server.
:::

### Choose which folders Scans shows

**Choose folders…** in the Scans tab's **List** group shows every folder with its pages, their size, and whether they are on this computer and on the server.

- Pick a folder (Shift or Ctrl/Cmd for several) and click **Remove from Scans**. It leaves the list for everyone who shares the cave, and pictures that turn up in it later stay out too. No file is deleted. **Undo**, or **Show in Scans**, brings it back.
- **Delete…** deletes the pages in the picked folders, as below.
- **Add folder…** copies pictures into the cave. Adding pictures to a folder you removed shows that folder again.
- Right-clicking a folder in the list has **Remove folder from list** and **Delete all…** too.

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
| **Complete** is greyed | The sketch cannot be placed yet. | Name a second station, or for a cross section click a wall. |
| **Estimated** | One station is named, so its size and turn are a guess. | Name a second station, or for a cross section click a wall. |
| **Waiting** | A name on the sketch is not in the survey. | Click the name on the card to correct it, or enter the shot in the [Notebook](notebook). |
| **Same drawing as** … | Another loop holds the same drawing. | Click **Show it**, then delete the one you do not want. |
| One corner bends sharply | A point is on the wrong station or in the wrong place. | Drag the point, or click its name on the card to change it. |
| The list is empty | Your search, or **Hide complete**, hides every page. | Clear **Find a page**, or turn **Hide complete** off. |

## Related

- [Notebook](notebook)
- [Map](map)
- [Profile](profile)
- [Cross Section](section)
