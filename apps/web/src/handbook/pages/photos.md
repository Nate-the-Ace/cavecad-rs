# Photos

The Photos panel shows the photos taken at stations: a squeeze, a formation, a lead, the view down a pitch. Clips filmed at stations are in [Videos](videos). Each photo belongs to a station and a trip, and keeps its caption and the direction the camera pointed when the phone could measure it.

## When you reach for it

- You want to see what a station looks like before the next trip.
- You took photos underground on the phone and want to caption them or move one to the right station.
- You want to add pictures from a camera to a station on the desktop.

![The Photos panel](photos.png)

## How to use it

1. On the phone, press **Photo** at the bottom of the Survey screen (or in the Sketch bar). Take the picture with the phone's camera, or choose one from the library. The photo is saved to the station you stand at, and a sheet opens: type a caption if you like, change the station if it is wrong, press **Retake** for a better picture, or **Done** to go back to surveying.
2. To see photos on the phone, open [Notebook](notebook) and choose the third button, **Photos**. Photos are grouped by station.
3. On the desktop, open **Photos** from the View tab. Pick a station on the [Map](map) or in [Stations](stations) to see its photos large, with a strip of the others below.
4. To add pictures on the desktop, pick a station, then choose **Add photos…** or drop pictures on the panel.
5. Open a photo for the full view. Swipe (or use the arrow keys) to go through the station's photos. **Edit** changes the caption and the **Station** (to move it to another station), **Share** sends it, and **More** › **Remove** takes it out of the cave. **Undo** in the panel brings it back.
6. A picked photo or clip has its settings on the ribbon (and on the phone's settings strip): **Station**, **Note** (the caption), **Trip**, **Time**, **Heading** and **Tilt**, and **By**. Pick several to change them together: **Time** then reads **Shift all by** (type `+1 h 05 min`, and each moves by that, keeping their spacing) and **Heading** reads **Turn all by**. A time is typed in the zone the photo was taken in. When a time no longer falls on its trip's date, a note says so and offers **Move to** the trip that fits.
7. A heading you type corrects the compass reading; the reading itself is kept. On a clip the whole direction turns with it, over the picture and on the Map. A photo with no reading (one down a pitch) says **no bearing**: press **Type one…** to give it one.
8. A picked clip shows its player in the **Clip** group: **Play** shows it in this panel (and opens the panel). Drag the yellow handles, or type **In** and **Out**, to trim it: only that part plays, and only its depth points show. The file is never cut, so widening the trim brings everything back. **Poster** is the frame its thumbnail shows (the middle of the trim when not set; ⤓ sets it from where the clip is), and **Mute** plays it silent (shared and synced copies keep their sound). On the phone, open the clip and press **Trim** to show the handles, then **Done**.

On the Map, a small camera beside a station means it has photos, with a number when there is more than one. Click the camera to open them here. The photo you are looking at draws its direction as a dashed line from its station. Hiding the **Photos** layer (and **Clips** for video) in the [Layers](layers) panel (on the phone, the Map menu) hides the cameras.

A clip filmed on a phone with depth is the cave's LiDAR: its points show at its station in 3D and in the Profile and Cross Section, and [Walls from station clips](walls-from-clips) turns them into wall guides.

## What can go wrong

- **"… missing"** on a striped tile: the picture is not where the cave keeps it, for example the cave was copied without its `images` folder. The photo stays. Put the file back and it shows again.
- **Changed picture**: a different picture is at that name. It is still shown.
- **No preview**: this browser cannot show the picture type (HEIC outside Safari). The photo is kept.
- **No heading**: the phone could not measure one, the picture came from the library, or the camera pointed nearly straight up or down, where a direction means nothing.
- **"Waiting for …"**: the photo was taken before its station was surveyed. It moves to the station as soon as one with that name exists.
- **A measurement is gone from the list**: it lies outside the clip's trim. It is kept; widen the trim and it comes back.

## Related

- [Stations](stations)
- [Map](map)
- [Scans](scans)
- [Walls from station clips](walls-from-clips)
