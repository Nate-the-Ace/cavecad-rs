# Android device check: a real Cavway X1

Run this on the Android phone (Android 10, adb serial `cbc10654`) with a real Cavway X1 (`CavwayX1-xxxx`). Install the
debug build first: `cd apps/android && source ~/android-env.sh && ./gradlew assembleDebug && adb install -r app/build/outputs/apk/debug/app-debug.apk`.

## Before you start

- **Location must be ON.** On Android 10 the system hides BLE scan results while Location is off. The app says
  `location-off` if it is. Swipe down and turn Location on.
- Bluetooth on, X1 awake and close (not paired in system Settings: the app connects directly).
- Keep the phone's screen on and unlocked for the whole run (see "Screen off" below).
- **The phone's clock is wrong** (it reads April 2022). Shot timestamps and trip dates in the app will be 2022. That is
  the phone, not the app. Do not report it as a bug; fix the date in Settings if it gets in the way.
- **WebView version.** The web app runs in the system Android System WebView. Check its version in Settings > Apps >
  Android System WebView (or `adb shell dumpsys webviewupdate`). The phone is expected to have **version 140**.
  If it is much older, drawing or CSS may differ; note the version in your result.

## Checklist

1. **Permission prompt.** Fresh install (or clear app data). Survey > Connect instrument. Android asks for Location
   (Android 10: `ACCESS_FINE_LOCATION`). Allow. Deny once on a second run: Connect shows a permission message, nothing crashes.
2. **Pick by name.** The picker lists nearby devices. Pick the one named `CavwayX1-...` (non-X1 devices are filtered out).
   Expected: connected, the instrument chip shows the X1 name.
3. **Press the X1's button.** A shot (tape, compass, clino) appears in Survey. Expected: exactly one shot per press.
4. **Take shot from the screen.** Tap Take shot. Expected: the X1 fires (laser/beep) and the shot arrives like in step 3.
5. **Three close shots make a leg.** Name two stations, shoot three close shots. Expected: a leg is created.
6. **Out of range and back.** Walk away until the app shows Reconnecting, return. Expected: Reconnecting, then
   connected again; no shot lost and no shot doubled (count shots before and after).
7. **Haptic per shot.** Each arriving shot buzzes the phone (a short tick). A rejected shot (for example no cave open)
   gives a double pulse. Phone vibration must be enabled in system sound settings.
8. **Keep screen on while connected.** While connected (or the simulator running) the screen must not time out.
   After Disconnect it times out normally again.
9. **Screen off.** Press the power button with the X1 connected. See "Screen off" below for what to expect.
10. **Sketch finger drawing.** Sketch tab: draw with one finger, undo/redo. Expected: smooth strokes, no page scroll
    or pull-to-refresh while drawing, pinch zoom if the web offers it.
11. **Bluetooth off.** With the picker open, turn Bluetooth off in the quick settings: the picker closes and the app says
    Bluetooth is off. While connected, turn it off: the app shows disconnected.

## Screen off (important)

A **foreground service is NOT implemented.** Android may stop BLE traffic and the WebView when the screen turns off or
the app goes to the background, and battery optimisation (Settings > Battery > the app > Don't optimise) may kill it
sooner. So: keep the screen on while surveying. The app holds a keep-awake (`FLAG_KEEP_SCREEN_ON`) while connected so
the screen does not time out by itself, but it cannot stop you pressing the power button. If shots are missing after the
screen was off, that is expected for now; background BLE is a separate plan.

## What is NOT verified yet

From the A5 report and this task. Not yet seen on real hardware:

- **Shot value events from the real X1** (the `ble` `value` events with real packets) arriving in Survey. The BLE link
  (pick, connect, discover) was verified against `CavwayX1-0312`; the shot packets and the sketch of a whole survey were not.
- **Write replies on real hardware**: writing to the X1 (Take shot from the screen) and the reply/`ok` for with-response
  and no-response writes. The no-response write now completes right after `writeCharacteristic` succeeds (no wait for
  `onCharacteristicWrite`); that logic has JVM tests only.
- **The cancel path**: dismissing the picker with no choice (should answer `null`, no error), and cancelling a pick
  mid-scan.
- **The Bluetooth-off word** (`bluetooth-off`): radio turned off with a pick pending (picker closes, pick fails) and
  while connected (pending ops fail, `disconnected` is emitted). The receiver is registered in the app but was never
  exercised on a device.
- **Haptics feel**: the double pulse (warning) was confirmed in `dumpsys vibrator`; the tick (`shot`) and click
  (`success`) are not yet confirmed on the phone, and whether any of them is *felt* is a human check (step 7).
- Reconnect without losing or doubling a shot (step 6), and behaviour with the screen off (step 9).
- Android 11+ and 12+ permission flows (`BLUETOOTH_SCAN` / `BLUETOOTH_CONNECT`) and the API 33 GATT overloads: only
  Android 10 is available.
