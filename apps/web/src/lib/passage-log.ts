// What the 3D view tells the log about the passage it built. The passage is rebuilt on every edit and
// setting change; the log hears about filled stations and wall notes only when they change, and
// afresh when another cave opens (`reset`).

/** Where a line goes: `engine.log` in the app. */
export type PassageLogSink = (level: 'info' | 'warn', source: string, message: string) => void;

/** Remembers what was last logged about the passage, so a rebuild that changes nothing says nothing. */
export function passageLog(log: PassageLogSink) {
  let notes = '';
  let filled = 0;
  return {
    /** Log what this build says, if it differs from what was logged last. */
    report(built: { filled: number; notes: string[] }) {
      if (built.filled !== filled) {
        filled = built.filled;
        if (filled > 0) log('info', 'passage', `${filled} unmeasured station${filled === 1 ? '' : 's'} filled in from the nearest measurements (shown paler)`);
      }
      const key = built.notes.join('\n');
      if (key !== notes) {
        notes = key;
        for (const n of built.notes) log('warn', 'passage', n);
      }
    },
    /** Forget what was logged: a new cave's notes are logged again. */
    reset() {
      notes = '';
      filled = 0;
    },
  };
}
