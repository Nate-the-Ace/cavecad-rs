# Moving around the app: motion on the phone and the iPad

Date: 2026-12-31. Status: decided with Nathan. Mockup: `docs/prototypes/app-transitions-mockup.html`.

Decided: going in, the cave's picture on the shelf grows into the drawing, and shrinks back coming out. Between Plan,
Profile and Section, a quick fade (not the turn in the mockup). Speeds as in the mockup. Phone and iPad together.

| Move | What it does | Time |
| --- | --- | --- |
| Into the cave | the picture grows into the Map, the bars slide in, then the Map closes in on the station stood at | 450 ms, then 500 ms |
| Out of the cave (phone) | the same, backwards | 450 ms |
| Plan, Profile, Section | fade | 180 ms |
| Sheets and cards | up from the bottom edge | 240 ms |
| Note | the box opens out of its line and closes into it | 280 ms |
| A shot | the leg draws out from the station stood at, then fades into the survey's line | 400 ms |
| Next station | the To name slides over to From; the Map follows | 320 and 400 ms |

Rules: a move only answers a tap or a shot. It never holds up a tap, a stroke, a shot or a save. With Reduce Motion on,
things fade. The iPad's own slide between the dock and the cave (`lib/pad-cave.svelte.ts`) stays; there the picture grows
when a cave is opened from the shelf. The computer and the website are unchanged.

A pit's picture is drawn from the side, the Map from above: there the picture grows into the room without being laid on
the survey.

Code: `lib/motion.ts` (times and the sheets' moves), `lib/flight.ts` and `lib/flight-math.ts` (the growing picture),
`lib/survey-motion.svelte.ts` (shots and the next station).
