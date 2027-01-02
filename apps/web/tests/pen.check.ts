import { PenGuard, PALM_HOLD_MS, PALM_SIZE_MS, PEN_SILENT_MS, isEraser, widthFor } from '../src/lib/pen.ts';

const eq = (a: unknown, b: unknown, what: string) => {
  if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`${what}: got ${JSON.stringify(a)}, wanted ${JSON.stringify(b)}`);
};

// Pressure: monotonic, bounded, 1 at half pressure, never NaN.
eq(widthFor(0.5), 1, 'half pressure is normal weight');
eq(widthFor(0), 0.4, 'no pressure is thin');
eq(widthFor(1), 1.6, 'full pressure is thick');
eq(widthFor(7), 1.6, 'clamped high');
eq(widthFor(NaN), 1, 'unknown pressure is normal');

// Eraser: the pen's eraser button bit, or button 5; never a finger or a mouse.
eq(isEraser({ pointerType: 'pen', buttons: 32, button: 0 }), true, 'eraser bit');
eq(isEraser({ pointerType: 'pen', buttons: 1, button: 5 }), true, 'button 5');
eq(isEraser({ pointerType: 'pen', buttons: 1, button: 0 }), false, 'ordinary pen tip');
eq(isEraser({ pointerType: 'mouse', buttons: 32, button: 0 }), false, 'a mouse has no eraser');
// The side button (an S Pen has no eraser end) erases only when the setting is on; it stays a right click otherwise.
eq(isEraser({ pointerType: 'pen', buttons: 3, button: 0 }), false, 'side button held, setting off');
eq(isEraser({ pointerType: 'pen', buttons: 2, button: 2 }), false, 'side button press, setting off');
eq(isEraser({ pointerType: 'pen', buttons: 3, button: 0 }, true), true, 'side button held, setting on');
eq(isEraser({ pointerType: 'pen', buttons: 2, button: 2 }, true), true, 'side button press, setting on');
eq(isEraser({ pointerType: 'pen', buttons: 1, button: 0 }, true), false, 'ordinary pen tip, setting on');
eq(isEraser({ pointerType: 'pen', buttons: 32, button: 0 }, true), true, 'eraser end, setting on');
eq(isEraser({ pointerType: 'mouse', buttons: 2, button: 2 }, true), false, 'a mouse right button never erases');

// Palm rejection is for a hand resting while a pen draws: with no pen ever used, a big contact (an iPad reports a
// thumb in a pinch well past PALM_SIZE) is still a finger, or two-finger pan and zoom break (2026-11-21).
const fingersOnly = new PenGuard();
eq(fingersOnly.allowTouch({ timeStamp: 10, width: 130, height: 110 }), true, 'a big thumb is a finger when no pen has been used');

// Palm rejection.
const g = new PenGuard();
const touch = (t: number, size = 0) => ({ timeStamp: t, width: size, height: size });
eq(g.allowTouch(touch(0)), true, 'a finger is fine with no pen about');
g.pen({ type: 'pointerdown', timeStamp: 1000, buttons: 1 });
eq(g.allowTouch(touch(1100)), false, 'ignored while the pen is down');
g.pen({ type: 'pointermove', timeStamp: 1200, buttons: 1 });
g.pen({ type: 'pointerup', timeStamp: 1300, buttons: 0 });
eq(g.allowTouch(touch(1300 + PALM_HOLD_MS - 1)), false, 'ignored just after the pen lifts');
eq(g.allowTouch(touch(1300 + PALM_HOLD_MS + 1)), true, 'fingers work again after a pause');
g.pen({ type: 'pointermove', timeStamp: 5000, buttons: 0 }); // the pen hovers near the screen
eq(g.allowTouch(touch(5100)), false, 'ignored while the pen hovers');
eq(g.allowTouch(touch(5000 + PALM_SIZE_MS - 1, 100)), false, 'a palm-sized contact is no finger while the pen is in use');
eq(g.allowTouch(touch(5000 + PALM_SIZE_MS + 1, 100)), true, 'and is one again once the pen is put away (an iPad thumb is this big)');
eq(g.allowTouch(touch(6000, 12)), true, 'a fingertip is');
eq(g.drawing, false, 'hovering is not drawing');
// A lift that never arrives must not leave the fingers dead.
g.pen({ type: 'pointerdown', timeStamp: 9000, buttons: 1 });
eq(g.allowTouch(touch(9000 + PEN_SILENT_MS - 1)), false, 'the pen is down');
eq(g.allowTouch(touch(9000 + PEN_SILENT_MS + 1)), true, 'a silent pen has gone');

console.log('pen checks ok');
