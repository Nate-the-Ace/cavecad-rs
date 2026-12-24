# Sheet

The Sheet panel shows your cave map on a piece of paper at a chosen scale, with a border, title block, scale bar and north arrow, ready to print.

## When you reach for it

- You want a printed or PNG copy of the map.
- You want to check that the cave fits on the paper at a given scale.
- You want to add the cave's name and survey notes to a title block.

![The Sheet panel](sheet.png)

## How to use it

Paper, scale and saving are in the bar at the top of the Sheet panel. Its other settings are in the Sheet panel's tab on the ribbon: click into the Sheet panel and the tab comes to the front.

1. Open the **Sheet** panel to see the page (View tab, **Panels**).
2. In the panel's bar, pick the **Paper** size.
3. Pick the **Way up**: **Best way up**, **Landscape** or **Portrait**.
4. Pick a **Scale**. **Best fit** chooses the largest scale that fits the cave on the paper.
5. In the Sheet panel's tab, in **Title block**, type the cave's name in **Cave name**, and in **Title block notes** type lines such as location, surveyors and date, separated by semicolons.
6. In **Show**, tick or untick **Title block**, **Scale bar** and **North**.
7. Read the note at the lower left of the panel. It says "Plotted at" followed by the scale.
8. In the panel's bar, click the picture button (**PNG**) to save a picture, or the printer button (**Print**) to open the print dialog. Choose "Save as PDF" there for a PDF.

### Notes on paper and units

- The paper follows your units until you pick one yourself: metric caves start on metric paper, imperial caves on imperial.
- The page you see is exactly what **PNG** and **Print** produce.

### Sheets of your own, viewframes and section grids

1. Click the sheet name at the top left of the **Sheet** panel to open the list: the **Quick sheet**, your own sheets, then each section grid with its sheets under it. Click one to show it. Its settings open in a tab on the ribbon (on a phone, in the settings strip).
2. A sheet of your own shows **Name**, **Paper** (**Paper**, **Portrait**) and **Title block**. Two sheets cannot share a name. Frames that filled the page fill the new paper; others keep their size and stay on it.
3. Click a viewframe on the sheet to change its **Scale** (or type one in **1:N**, such as `1:250` or `1" = 20 ft`), **Twist**, **Lock** and **Label**. **Shows** has a button for walls, the centreline, each Draw tab family, symbols and everything else: press one to hide or show that family through this frame (it switches **VP Show** on those layers; the [Layers](layers) panel does the same layer by layer, and changes a layer's colour or weight in this frame only). Shift-click more frames to change them together. A locked frame keeps its scale and twist.
4. A section grid's sheet shows the grid's settings: **Which** sections (**All sketched**, **By trip**, **Picked**), **Trip**, **Paper**, **Scale**, **Portrait**, what each cell shows, and its title block. Every change lays the grid out again; sheets you changed by hand are kept.
5. In **Title block**, a blue word is what the notebook fills in. Type over it to make it yours; clear it to follow the notebook again. **All fields…** has the rest.
6. Each sheet, frame and grid change is one step of the Sheet panel's **Undo**.

## What can go wrong

| Message or symptom | What it means | Do this |
| --- | --- | --- |
| "The cave does not fit this paper at this scale: pick a bigger sheet or a smaller scale." | The map runs off the page at the chosen scale. | Choose a bigger paper, or a smaller scale such as **Best fit**. |
| "No scale fits this cave on this paper." | Even the smallest scale is too large for this paper. | Choose a bigger paper. |
| "Could not open the print dialog." | The browser blocked the print window. | Allow pop-ups for CaveCAD, or use **PNG** instead. |
| The page is blank | No cave is open, or the engine is still loading. | Open a cave and wait a moment. |
| "another sheet is already called …" | Two sheets cannot share a name. | Choose another name. |
| Scale and Twist are greyed | The frame is locked. | Press **Lock** to unlock it. |
| "type a scale like 1:250 or 1" = 20 ft (1:10 to 1:100000)" | The typed scale is not one, or is too large or too small. | Type a scale in that range. |

## Related

- [Map](map)
- [Scans](scans)
- [Bringing survey data in](bringing-survey-data-in)
