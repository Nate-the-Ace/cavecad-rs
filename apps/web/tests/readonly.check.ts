import { readFileSync } from 'node:fs';
import { FAULT_WHY, READS, REPLACES, WRITES, fault, fileLockedWhy, guardEngine, onEngineFault, readOnly, setFileLock, setWatchLock } from '../src/lib/readonly.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };

// ---- every engine call is a read or a write, and a write is refused while locked ----------------
const src = readFileSync(new URL('../src/lib/engine.ts', import.meta.url), 'utf8');
const body = src.slice(src.indexOf('const rawEngine = {'), src.indexOf('export const engine = guardEngine'));
const methods = [...body.matchAll(/^ {2}([a-zA-Z]+): /gm)].map((m) => m[1]);
ok(methods.length > 50, `found the engine's methods (${methods.length})`);
for (const name of methods) {
  const r = READS.includes(name), w = WRITES.includes(name);
  ok(r !== w, `engine.${name} must be listed as a read or as a write in lib/readonly.ts (reads: ${r}, writes: ${w})`);
}
for (const name of [...READS, ...WRITES]) ok(methods.includes(name), `readonly.ts lists ${name}, which engine.ts does not have`);

const calls: string[] = [];
const fake = guardEngine({
  addMapLine: () => (calls.push('addMapLine'), 'ok'),
  undo: () => (calls.push('undo'), true),
  openDxf: () => (calls.push('openDxf'), { ok: true, message: 'opened', warnings: [] }),
  scene: () => (calls.push('scene'), { stations: [] }),
  syncApply: () => (calls.push('syncApply'), 1),
});
readOnly.on = false;
ok(fake.addMapLine() === 'ok' && fake.undo() === true && calls.length === 2, 'an unlocked cave can be written');
calls.length = 0;
readOnly.on = true;
ok(String(fake.addMapLine()).startsWith('error: '), 'a write is refused with an error, as the callers expect');
ok(fake.undo() === false, 'undo says nothing was undone');
ok((fake.openDxf() as { ok: boolean }).ok === false, 'opening a file says it did not open');
ok(calls.length === 0, 'and none of them reached the engine');
fake.scene();
fake.syncApply();
ok(calls.join() === 'scene,syncApply', 'reads, and edits arriving from the server, still work');
readOnly.on = false;

// ---- a watcher's lock refuses changes to the cave, not opening another --------------------------------
for (const name of REPLACES) ok(WRITES.includes(name), `${name} (a cave-replacing call) is a write`);
calls.length = 0;
setWatchLock(true);
ok(String(fake.addMapLine()).startsWith('error: '), 'a watcher cannot draw');
ok(fake.undo() === false, 'a watcher cannot undo');
ok((fake.openDxf() as { ok: boolean }).ok === true, 'a watcher can still open another file');
fake.syncApply();
ok(calls.join() === 'openDxf,syncApply', 'and edits from the room still arrive');
setWatchLock(false);
calls.length = 0;
ok(fake.addMapLine() === 'ok' && calls.join() === 'addMapLine', 'the lock comes off');

// ---- a cave from a file this version may only read: locked until another cave replaces it -------------------------
{
  let serial = 7;
  const seen: string[] = [];
  const e = guardEngine({
    docSerial: () => serial,
    addMapLine: () => (seen.push('addMapLine'), 'ok'),
    setRoomId: () => (seen.push('setRoomId'), 'ok'),
    newCave: () => (seen.push('newCave'), (serial += 1), 'ok'),
    scene: () => (seen.push('scene'), {}),
    syncApply: () => (seen.push('syncApply'), 1),
  });
  setFileLock(7, 'it was saved by a newer CaveCAD; update the app to change it');
  ok(fileLockedWhy(7).includes('newer CaveCAD') && fileLockedWhy(8) === '', 'the lock is on the cave it was set for');
  ok(String(e.addMapLine()).startsWith('error: This cave is read-only here'), 'a cave saved by a newer version cannot be drawn on');
  ok(String(e.setRoomId()).startsWith('error: '), 'nor given a room');
  e.scene();
  e.syncApply();
  ok(seen.join() === 'scene,syncApply', 'it can still be looked at');
  ok(e.newCave() === 'ok' && e.addMapLine() === 'ok', 'starting another cave is allowed, and that cave is not locked');
  setFileLock(0, '');
  ok(fileLockedWhy(7) === '', 'the lock comes off');
}

// ---- the engine stops (a Rust panic is a trap): said once, then nothing more is written --------------------------
{
  const heard: string[] = [];
  onEngineFault((m) => heard.push(m));
  const seen: string[] = [];
  const e = guardEngine({
    enginePanic: () => 'index out of bounds: the len is 3 but the index is 7',
    docSerial: () => 1,
    setShot: () => { throw new WebAssembly.RuntimeError('unreachable'); },
    addMapLine: () => (seen.push('addMapLine'), 'ok'),
    newCave: () => (seen.push('newCave'), 'ok'),
    scene: () => (seen.push('scene'), {}),
    fileImage: () => { throw new Error('not a trap'); },
  });
  let threw = false;
  try { e.fileImage(); } catch { threw = true; }
  ok(threw && fault.message === '' && heard.length === 0, 'an ordinary error is not the engine stopping');
  threw = false;
  try { e.setShot(); } catch (x) { threw = x instanceof WebAssembly.RuntimeError; }
  ok(threw, 'the trap still reaches the caller');
  ok(fault.message.includes('index out of bounds') && heard.length === 1 && heard[0] === fault.message, 'the app is told once, with what the engine said');
  ok(e.addMapLine() === `error: ${FAULT_WHY}` && e.newCave() === `error: ${FAULT_WHY}` && seen.length === 0, 'after that no write reaches the engine, not even opening another cave');
  e.scene();
  ok(seen.join() === 'scene', 'reads are still tried');
  try { e.setShot(); } catch { /* refused, not thrown */ }
  ok(heard.length === 1, 'and it is not said twice');
  fault.message = '';
}

if (bad) process.exit(1);
console.log('readonly ok');
