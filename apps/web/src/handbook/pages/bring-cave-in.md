# Bring one cave into another

It should never be needed, but it can happen: a team's phone started its own cave instead of syncing the real one before the trip. Its sync file then comes in as a different cave with the same name, "Pitfall Cave (from Ana's iPhone)", beside yours. On the desktop app and the web app you bring that cave ("theirs") into the real one ("yours"), and everything the team surveyed lands where it belongs.

## How to avoid it

Every phone should carry the real cave before the team goes underground:

- **Sync from the desktop** to each phone before the trip (**Sync to phone…** on the Home tab).
- **Or pass it along in the cave.** With no signal, one phone that has the cave sends its sync file to the others (AirDrop or Quick Share) before you split up.
- **Set trips, teams and station prefixes first** (see [Notebook](notebook)). Each team with its own prefix never uses the same station names as another.

## When it happens

When a sync file holds a cave with the same name as yours but is not your cave, the sync adds it as its own cave and says so: "This is a different Pitfall Cave than yours (it was not synced before the trip), so it was added as its own cave". The line at the bottom of the window offers **Bring it into Pitfall Cave…**. The copy's menu in the Caves window has the same item.

## The procedure

![Bringing a phone's own Pitfall Cave into yours: what comes in, tie A1 and A2, rename the other names with a prefix, Bring in](bring-cave-in.mp4)

Both open one window with three steps. Nothing changes until the last button.

1. **What comes in.** Theirs and yours side by side, with counts: stations, legs, splays, trips, cavers, photos, clips, voice notes, drawn lines and symbols. The copy always comes into the original.
2. **Tie stations.** A plan shows both surveys. Theirs floats, drawn dashed beside yours, until one of its stations is tied to one of yours. Same-name pairs are suggested, the entrance first: press **Tie** on a suggestion, or click one of their stations on the plan and then the station of yours it is. With one tie their survey moves into place. A second tie closes a loop, and the window shows how far apart the two ends were and over what length ("0.4 m over 172 m (0.2%)"). A cave with a survey needs at least one tie; a cave with no legs at all (photos or notes only) needs none.
3. **Clashes.** Each thing the two caves disagree on, with what will happen. Press **Bring in**.

### Ties

A tie says two stations are the same place, like Survex's `*equate`. Both stations stay: theirs is shown under your name and shares its position, and later edits from that phone about it still land. If the loop a second tie closes is more than 1% off, the window says to check the tie: the two stations may not be the same place.

### Clashes

- **Station names both caves use** (and not tied) are renamed with a prefix you pick. It starts as the next free trip prefix in your cave. The leading letters are replaced, so A2 becomes N2 and 14 becomes N14, and their trips take that prefix. A name that is not letters then a number ("Entrance") is left as it is and stays a shared name, marked in the Stations table. **Keep both names** instead leaves every clash as a shared name, marked in the Stations table.
- **Drawing-wide settings** such as the drawing scale: yours is kept and theirs is listed. They only change how the map prints, never positions.
- **A pattern** of theirs with the same name and a different look comes in as "<name> from <device>", and their lines and areas use that one.
- **Photos, clips, voice notes and LiDAR shots tied only by a typed station name** are tied to the station that name means in theirs before anything is renamed, so they stay where the surveyor put them.
- **Cavers in both caves** (the same name) are one caver.
- **A scan page at the same place with different contents** is kept beside yours as "name (from <device>)".

## What happens

- Their edits come in as they were made, each under the name of whoever made it. The ties, renames and kept settings are one step of yours, "Bring in <their name>".
- **Their copy goes to the Trash** in the Caves window at once.
- **Undo** is on the result line. While nothing else has changed in the cave since, your cave's menu in the Caves window also has **Undo bring-in of <their name>**. It puts your cave back as it was and brings their copy back from the Trash. The bring-in is not in any panel's Undo.
- **Later files from that phone go in by themselves.** If the phone kept surveying before it heard, its next sync file goes straight into your cave, with the same rules (new clashing names get the prefix): "Ana's iPhone sent more of its own Pitfall Cave; it went into Pitfall Cave."

## On their phone

At its next sync from the desktop the phone gets your cave, which says it holds the phone's own cave. The phone asks "Replace your Pitfall Cave with the one from <device>? Everything of yours is in it." On yes it opens yours, adds anything of its own copy that is not in it yet, and moves its own copy to the Trash.

Bringing one cave into another is on the desktop app and the web app only. A phone never opens the window; it only gets the result.

## Related

- [Notebook](notebook): trips, teams and station prefixes
- [Caves: opening, starting and surface data](caves)
- [Stations](stations): shared names are marked there
