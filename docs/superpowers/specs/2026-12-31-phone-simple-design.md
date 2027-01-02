# The phone, three screens: design

Date: 2026-12-31. Status: decided with Nathan. Mockup: `docs/prototypes/phone-simple-mockup.html`. Replaces the phone's
screens in `2026-12-23-phone-cave-mode-design.md` and `2026-12-14-phone-screen-menu-design.md`; what those say about shots,
Previous shot, names and trips still holds.

## Why

Nathan: "The phone app is for in-cave use only so it can be heavily trimmed down", then "this needs to be drastically
simplified". The phone had 17 screens behind one menu. The iPad's new in-cave look never reached it.

## Decisions (Nathan, 2026-12-31)

1. **Three screens**: Start (a trip nearby to join, the caves, a settings button), one sheet to go in (Trip,
   I am, I draw, X1, Go in), and the cave. The screen menu, the Survey, Sketch, Notebook and Settings screens go.
2. **The cave screen**: names, one view button (Plan, Profile, Section), Undo, and Out of cave (held, never tapped) on top;
   the sketch; four tools (Wall, Other lines, Symbols, Eraser) down one side; the reading; Photo, Video, Audio, Previous
   shot and Next station at the bottom. A lit tool tapped again is put down.
3. **Photo, video with depth and audio go on a station**: the bottom buttons save at the station stood at, and a tapped
   station's card has the same three for that station and shows what it holds. Depth is recorded on phones that sense it.
4. **No lists** of shots, stations, photos or notes. A thing is checked or corrected by tapping it on the sketch.
   Nothing recorded is deleted; the lists stay on the iPad and the computer.
5. **Danger is in Symbols**, red, with no button of its own.
6. **Sync runs by itself** while devices of a trip are near each other. No Sync button; a bar speaks up only when a person
   is needed (X1 lost, a sync that keeps failing).
7. **Settings is one sheet**: Units, Tools on the left or right, X1, Account.
8. **No downloading of caves on the phone** (Nathan, 2026-12-31): a phone works on a cave only on a trip, and gets the cave
   by joining the trip leader's device. The shelf lists only what is on the phone.
   **No New cave either**: a cave is started on a computer. A phone makes trips, and nothing else.
9. L R U D shows only while the survey needs it (Manual standard, shots taken as walls). Nathan has not yet said whether it
   should go for good.

## How

- The cave screen is built from the iPad's in-cave parts (`PadProps`, `PhoneSurveyCard` as a strip, `PadShelf`,
  `CameraButton`, `NoteButton`), so the phone and the iPad do not drift apart.
- Nothing changes in the cave file. A caver's unsent work must stay reachable: the Start screen shows a cave with changes
  not sent anywhere yet, and Repair opens by itself for a damaged cave.

## Room for the sketch (Nathan, 2026-12-31, after trying it in the simulator)

- Bars and tools are 44 points, the reading row 38. Everything is square and flat.
- A tapped station's card is one row: its name, its note and close. A second row shows only when the station holds
  pictures, clips or recordings. The note is one line; a tap opens a text box at the top.
- While that card is open, the camera, video and mic at the bottom (then in the accent colour) work on that station.
- A station's status (its lead mark) and its other settings are not on the phone; the iPad and the computer have them.
- Danger is three rows: note and Done, then the six hazards three across. Placing one is one Undo when nothing was said
  of it, and naming it is one more.
- Going in is six rows: the X1 and Connect share one, the trip and where it starts share one.
