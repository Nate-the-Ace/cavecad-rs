// Opening a cave file's tables in the engine, and what has to be remembered about the file for as long as that cave is open:
// whether this version may change it at all (a newer CaveCAD can mark a file "read by older versions, not written"), and the
// file's own database when it holds more than this version reads, so that saving adds to it instead of replacing it (spec
// docs/superpowers/specs/2026-12-01-oplog-format-v2-design.md, D4). Both belong to one opened cave, named by the engine's
// `docSerial`: opening or starting another cave leaves them behind without anyone having to clear them.
import { engine } from './engine';
import { fileLockedWhy, setFileLock } from './readonly';

let carried: { serial: number; bytes: Uint8Array } | null = null;


/** Where what a file's check found is said to the person (the shelf store sets it; '' clears what was said before). */
export const fileCheck = { hear: (_message: string): void => {} };

/**
 * What the file check found in a cave's tables, as a sentence, or '' when all is well: every change's hash against its
 * content, every checkpoint against the changes. The cave still opens as far as it can be read; the person decides.
 */
export function checkSentence(image: string): string {
  const check = engine.verifyImage(image);
  if (!check) return '';
  const rows = check.bad.length, marks = check.badCheckpoints.length;
  if (!rows && !marks) return '';
  const what = [rows ? `${rows} damaged change${rows === 1 ? '' : 's'}` : '', marks ? 'changes missing or added since it was last saved' : ''].filter(Boolean).join(' and ');
  return `The file check found ${what} in this cave.`;
}

/**
 * Puts a cave file's tables on screen. A sentence when it could not (the cave that was open is left alone); otherwise null,
 * after saying in the console what the file asked to be told: changes by a newer CaveCAD that are not shown, and that the
 * cave may only be read here (then it is locked: nothing changes it and it is never saved over).
 */
export function openImage(file: { image: string; carry: Uint8Array | null; note?: string }): string | null {
  const r = engine.syncLoadImage(file.image);
  if (!r.ok) return r.error;
  const serial = engine.docSerial();
  carried = file.carry ? { serial, bytes: file.carry } : null;
  setFileLock(serial, r.readOnly ?? '');
  for (const w of r.warnings) engine.log('warn', 'file', w);
  if (r.readOnly) engine.log('warn', 'file', fileLockedWhy(serial));
  // every cave file is checked as it opens, wherever it came from (the shelf, a folder, a picked file)
  const check = checkSentence(file.image);
  const found = [file.note ?? '', check ? `${check} It opened as far as it could be read. To get a sound copy, pick it in the Cave Shelf and press Repair.` : ''].filter(Boolean).join(' ');
  if (found) engine.log('warn', 'file', found);
  fileCheck.hear(found);
  return null;
}

/** The database the open cave's file must be saved into (see `writeCaveDb`), or null when a new one is built. */
export function carryOfOpenCave(): Uint8Array | null {
  return carried && carried.serial === engine.docSerial() ? carried.bytes : null;
}

/** Why the open cave may not be changed or saved here (its file is for a newer CaveCAD to write), or ''. */
export function openCaveLocked(): string {
  return fileLockedWhy(engine.docSerial());
}
