# Watch link: the messages between CaveCAD on iPhone and the watch

Design: `docs/superpowers/specs/2026-12-02-watch-remote-design.md`. Examples both sides test against:
`docs/watch-link/fixtures/` (TS: `apps/web/tests/watchlink.check.ts`; Swift: `apps/watch/WatchLinkKit/Tests`).

Every message is a JSON object with `v` (contract version, now 1) and `type`. Over WatchConnectivity each one
travels as the string value of the key `json` in the dictionary (`["json": "<the JSON>"]`). Lengths are metres;
the watch formats them with `units`. Stations are named by `cave_id::Id` (`standing.id`, `note.station`); labels are
display text only.

## Phone -> watch

### status (`updateApplicationContext`: only the latest is kept)

| Field | Type | Meaning |
|---|---|---|
| seq | int | increases with every status and event |
| from, to | string | the stations being shot between |
| standing | {id: string or null, label} or null | where the surveyor stands; id null for a station not yet in the cave |
| waiting | 0, 1, 2 | close shots grouping toward a leg |
| last | {distance, azimuth, inclination, kind: leg/splay/refused, text} or null | the latest thing written, or the refused reading |
| splaysHere | int | splays at the standing station among the session's last 50 entries (the session log keeps 50) |
| walls | {left, right, up, down: number or null} or null | dimensions at the standing station from its splays; null when the station has no line yet |
| missing | string[] | wall names with no value (empty when `walls` is null) |
| instruction | string | the session's next-step line |
| message | string | refusal or error text, empty when all is well |
| held | {count, text} or null | only when `auto` is off and something waits for Accept |
| x1 | {linked: bool, battery: number or null} | instrument link (battery unknown in phase 1) |
| phoneBattery | 0..1 or null | |
| shotsTrip | int or null | shots written this session |
| uploadsWaiting | int or null | edits waiting to upload (null until phase 2) |
| laser | bool or null | |
| units | "metric" or "imperial" | the View tab's unit setting |

### event (`sendMessage`, only when reachable)

`{ seq, kind: "splay" | "group" | "leg" | "refused" | "link_lost", n? }`; `n` is the group size for `group`.
At most one shot event (leg wins over splay) per change; group only when two frontsights agree.
The watch plays one haptic per seq and ignores a seq it has seen.

### reply (answer to a cmd, through the cmd's reply handler)

`{ id, ok, error? }`, `id` the cmd's id.

## Watch -> phone

### cmd (`sendMessage` with a reply handler; never queued)

`{ id, name }`, name one of `undo`, `next_station`, `accept`, `discard`, `laser_on`, `laser_off`, `fire`, `photo`.
No reply in 3 s: the watch gives the warning haptic and "Phone didn't answer".

### note (`transferUserInfo`: queued)

`{ id, station, text, spokenAt }`: filed as a voice note on that station through the app's own station voice notes
(phase 2; the fields may grow to carry audio once that feature lands); a repeated id is ignored; spokenAt is display only.

### baro (`transferUserInfo`: queued)

`{ station, metres }`: the watch's relative altitude when the leg reaching `station` arrived. Display only.

## Phone-internal (plugin -> web page, never sent to the watch)

`{ type: "link", paired, installed, reachable }`: the plugin's view of the watch, sent on every change.
