# Cavway X1: how it works, from the open sources (2026-10-14)

Worked out WITHOUT the instrument, from the vendor's own public material. Anything marked **UNVERIFIED** has
two sources that disagree, or only one source, and is checked on the real X1 (see the end).

## Sources (all read in full for this note)

| What | Where | Licence |
|---|---|---|
| Official "Cavway X1 Communication Protocol" v1.0, 2025-03-06 (PDF) | github.com/tswcmpass/CavwayDocs | docs |
| User Manual, Rev. C, 2026-03 (PDF, 8 languages) | github.com/tswcmpass/CavwayDocs | docs |
| TopoDroid fork with X1 driver (`app/src/main/java/com/topodroid/dev/cavway/`, by Siwei Tian) | github.com/tswcmpass/Topodroid | GPL-3.0+ |
| Cavway Assistant for Windows (C#; USB; shot parser `Shot.cs`, `UART.cs`) | github.com/tswcmpass/CavwayAssistant_Win | GPLv3 |
| Nathan's own Web Serial port and X1 emulator (USB only; his reading of the C# code) | github.com/Nate-the-Ace/cavway-assistant-web, cavway-x1-emulator | GPLv3 |

Nothing here was copied from the GPL code: the layout below is facts from the PDF and the manual. Writing our
own decoder from this note keeps the CaveCAD code free of their licence; copying from the Java or C# would not.

## It is not CaveBLE

The first Survey build used the open "CaveBLE" protocol (Shetland Attack Pony). The X1 does not speak it. It uses
the **Nordic UART Service** layout:

| | UUID |
|---|---|
| Service | `6e400001-b5a3-f393-e0a9-e50e24dcca9e` |
| Write (app to X1) | `6e400002-b5a3-f393-e0a9-e50e24dcca9e` |
| Read, notify (X1 to app) | `6e400003-b5a3-f393-e0a9-e50e24dcca9e` |

Good news: this is a plain BLE GATT service, so Web Bluetooth (Chrome, and Bluefy on an iPad) can reach it.
Not classic Bluetooth serial.

## Two ways in

- **Bluetooth LE** (phones, tablets): the service above. The BLE module's own firmware is a separate number
  (0.4.0 on the manual's info page). The X1 has a "Force pair" option, off by default; with it off, do NOT pair in
  the operating system, just scan and connect from the app (the manual says this for Android and TopoDroid).
- **USB-C virtual serial port** (computers): WCH CH343, VID `0x1a86`, PID `0x55D3`, 115200 8N1. Used for
  firmware upgrade, downloading history and calibration coefficients (Cavway Assistant, and Nathan's web port).
  Web Serial, so Chrome or Edge on a laptop; not an iPad.

## Framing (writes to the X1)

BLE: `"data:"` (`64 61 74 61 3a`), one length byte, the payload, then `0d 0a`. The Windows app and Nathan's port use
the same frame on USB; the PDF says USB needs no header or footer (**UNVERIFIED** which is stricter).

Examples (BLE, as written to the Write characteristic):

    laser trigger   64 61 74 61 3a 01 38 0d 0a
    ack             64 61 74 61 3a 01 <flag|0x55> 0d 0a
    read memory     64 61 74 61 3a 04 3d <addrLo> <addrHi> <n> 0d 0a

Single-byte commands (length 1): `30` leave calibration, `31` enter calibration, `32` toggle calibration,
`34` power off, `36` laser on, `37` laser off, `38` laser trigger (take a shot).

Multi-byte, from TopoDroid's driver (not used by CaveCAD): `39 addrLo addrHi d0 d1 d2 d3` writes 4 bytes to memory,
`3e addrLo addrHi n data…` writes n bytes, `3a`/`3b`/`3c` are firmware read/write and hardware signature (bootloader).
Never send these by hand.

### Remote shots, measured (tools/cave-x1, x1-timing, 2026-11-17, firmware 1.1.6)

- The laser goes off after every remote shot. `38` with the laser off does nothing (0 of 5).
- Laser on, then `38` after 0 to 1000 ms: the reading arrives 1.40 to 1.50 s after the laser on, whatever the delay
  (30 of 30). The X1 waits internally; triggering sooner gains nothing.
- Laser on and settled (1.5 s), then `38`: usually 0.36 to 0.39 s, sometimes 2.2 s, once no answer (of 5).
- A laser on sent 50 or 150 ms after `38` (while it measures) loses the next shot (8 of 8); at 300 ms it works, no gain.
- So three remote shots (a leg) take about 3.3 s at best (5 of 5 legs, all flagged LEG by the X1).
- Probed for a remote scan start (laser off, 5 s listening): `35` and `3f` do nothing. `39` was also sent alone by
  mistake (it is TopoDroid's memory write); the X1 answered nothing and measured normally afterwards.

## Memory map (read with `3d addrLo addrHi n`; reply is `3d addrLo addrHi n data...`)

| Address | What | Bytes |
|---|---|---|
| `0x0000..0x7FFF` | stored shots, 64 bytes each, 0 = most recent | 64 |
| `0x8000` | device clock (u32, seconds; the Windows app writes local wall-clock as if UTC) | 4 |
| `0x8008` | serial number | 4 |
| `0x9040` | calibration info | 16 |
| `0x9080` | calibration coefficients, both sensor sets | 128 |
| `0xE000` | firmware version (3 bytes: major, minor, patch) | 4 |
| `0xE004` | hardware version (one byte / 10) | 4 |
| `0xC044` | status word (TopoDroid reads it) | |

TopoDroid caps one read at 124 bytes. Writes use `3e` (same layout; the device echoes `3d`). Firmware flashing
(`4b`, `4c`, `4d`) is a USB matter and is not needed for surveying.

## The shot packet (X1 pushes it on the Read characteristic)

"When the storage is not empty, data is automatically transmitted through the BLE read characteristic (notify)."
The X1 stores every shot in memory; each stored shot carries a **transferred** flag (the manual's `*` on the
right in memory mode). The app must acknowledge each packet or the X1 keeps it as unsent and sends it again. A
long press of `>` on the X1 clears the transferred flag of unsent shots (a re-send, or a way out of a stuck
queue).

Layout (little-endian unless noted). Offsets are bytes in the 64-byte packet:

| Offset | Field | Scale |
|---|---|---|
| 0 | type: `0x01` shot, `0x02` calibration | |
| 1 | flag byte (below) | |
| 2, 3, 4 | distance = `b2<<16 \| b4<<8 \| b3` (the order is unusual: high, low, middle) | millimetres |
| 5, 6 | azimuth, u16 | `x * 360 / 65535` degrees (the PDF and TopoDroid use 65536; negligible) |
| 7, 8 | inclination, **signed** i16 | `x * 360 / 65535` degrees |
| 9, 10 | roll, u16 | same |
| 11, 12 | sensor 1 absG | |
| 13, 14 | sensor 1 absM | |
| 15, 16 | sensor 1 dip | same angle scale |
| 17..20 | time, u32 seconds (device local clock) | |
| 21..32 | sensor 1 raw G (x, y, z) then M (x, y, z), i16 | |
| 33..44 | sensor 2 raw G then M, i16 | |
| 45..55 | accuracy error info (0xFF first byte = none) | parser in the PDF |
| 56, 57 | laser signal quality | |
| 58..63 | sensor 2 absG, absM, dip | |

Flag byte, as the Windows app (`Shot.cs`) reads it, which is the code that runs:

- bit 7 = 0: the shot belongs to a **leg** (bit 7 = 1: an ordinary shot, i.e. a splay)
- bit 0 = 0: a calibration shot
- bits 1 to 3: the mark set on the X1 with its M button: `0` feature, `1` ridge, `2` **backsight**, `3` generic
  (the manual lists "No mark" too)

Acknowledge = the flag byte `OR 0x55`, sent framed (TopoDroid: `sendCommand(packet[1] | 0x55)`).

## What the instrument does (manual, Rev. C)

- Two pairs of three-axis gravity and magnetic sensors. The X1 computes azimuth, inclination and roll ON the
  device, from stored calibration coefficients, and compares the two sensor pairs. A disagreement is "ACC ERR"
  (flagged `E` in memory, and detailed in the error bytes). The packet carries the raw readings too.
- Pressing DIST once turns the laser on; again takes the shot. Hold 2 s for a delayed shot.
- **The device decides what a leg is.** "Whenever three or more consecutive close shots are taken" it double
  beeps and shows LEG. So a surveyor shoots a station-to-station leg three times; the X1 marks them as a leg.
  Every other shot is a splay. This is the DistoX way, and it is NOT one-press-one-shot.
- Shot marks (M button while the laser is on): none, feature, ridge, backsight, generic.
- Scan mode (hold DIST+M, or `>`): continuous automatic shots held steady, up to 200, for splay fans (`S` in memory).
- Memory mode: the shots shown newest first with markers: `E` accuracy error, `C` calibration, `S` scan, `*`
  not transferred, `_` has a mark, bold = leg.
- Calibration is done on the device alone (groups of four shots), with the same method as the DistoX2.
- Battery: 1800 mAh, non-magnetic. USB-C charges and carries data. IP67.

## What is built from this

All of it is Rust, in `crates/cave-instrument` (the instrument side) and `crates/cave-session` (the session); the
browser keeps only the Bluetooth transport (`lib/instrument/webble.ts`) and the screen.

- `cavway.rs`: the decoder, framing, ack, commands, memory queries, accuracy-error parsing, and an encoder used by the
  simulator and tests (the 33-byte short form, a 70 m shot, flags and marks, framing bytes).
- `link.rs` `X1Link`: decode, acknowledge every packet (a repeat too), drop a byte-for-byte repeat of one of the last
  eight packets, leave calibration shots out.
- `legs.rs` `LegAssembler`: every shot is reported at once, as a splay (Nathan, 2026-12-31). When the X1 flags one as a
  leg, that shot and the two before it (if they match it: tape 5 cm or 0.5 %, compass and clino 2 degrees) become ONE
  leg, the average, circular for the compass, and their splays leave the page in the same edit. A further close shot
  refines it. Close shots the X1 does not flag stay splays. An instrument with no leg flag (BRIC) makes a leg of three
  close shots. With LRUD on (splays are walls) shots wait, up to 8 seconds, so a leg never overwrites a wall.
- `cave-session` `rules.rs`: an `auto` mode where the instrument says what each thing is: a splay is at the station
  stood at, a leg marked Backsight goes to the leg awaiting one (or the last leg, if backsights are not switched on),
  anything else is the next leg. Moving on without a backsight is understood from the next splay or leg.
- `cave-session` `session.rs`: one event start to finish (decide, write as ONE undoable notebook edit, new state);
  `tests/session.rs` runs whole trips from a simulated X1 into a real document under all three flag behaviours,
  repeated and short packets, with and without backsights.
- `sim.rs`: a pretend instrument for every device (see INSTRUMENTS.md). `webble.ts` connects any of them (service
  filter or "show every device", writes one at a time 100 ms apart as TopoDroid does, reconnect) and `capture`.
- Not built: marks other than Backsight reaching the notebook (feature, ridge and generic are decoded and carried but
  not written), history download over BLE (`query_frame` and `parse_reply` exist), calibration, laser buttons.

## UNVERIFIED (settled with the real X1)

1. **Packet size over BLE: 33 or 64 bytes?** (the decoder takes both) The PDF says 64. TopoDroid's X1 driver only accepts a packet of exactly
   33 bytes (offsets 0 to 32: through sensor 1's raw M), and asks for no larger MTU (the X1 negotiates it). The
   decoder should take any length of 33 or more, and the log will say which.
2. **Where the leg flag is:** settled, bit 7 of the flag byte, 0 for a leg (captures of 2026-11-13; `ff ff 7f` for a
   three-shot leg on 2026-12-31).
3. **Which packets carry the leg flag:** settled, only the shot that completes the leg, and each further one that agrees.
   Its test is stricter than ours: three shots spread over 1.7 degrees of compass
   and 2.2 of clino were not flagged, three spread over 1.4 and 1.0 were.
4. **Backsight:** a shot marked "Backsight" on the X1 is the reversed leg. Check its azimuth is about 180 degrees
   off the foresight and its clino sign flipped, as the notebook expects.
5. **The ack:** `flag | 0x55` as written in both sources (an odd choice; check the X1 stops re-sending).
6. **TopoDroid's distance bug:** its code reads the top byte shifted by 8, not 16, so a shot past 65.5 m is wrong
   there. The PDF and the Windows app agree with the 16-bit shift. Use that.
7. **Bearings:** magnetic or true. The X1 has no declination setting in the manual; assume magnetic and let the
   trip's declination apply (as for typed readings).
8. **Advertised name** (for a chooser filter): not in any source. Filter on the service UUID instead.
9. Whether pushing starts on its own after connect, or after the first command; and whether a shot taken while the
   app is connected is pushed at once.
10. Web Bluetooth specifics on the iPad (Bluefy): write without response vs with, notification rate, reconnect.
