// A server cave's files (lib/server-files.ts): which list each one the server names belongs in, and what this device
// keeps that the server still lacks. Run: npm run test:serverfiles
import { caveOnServer, missingOnServer, serverGroup } from '../src/lib/server-files.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const same = (a: unknown, b: unknown, m: string) => ok(JSON.stringify(a) === JSON.stringify(b), `${m}: ${JSON.stringify(a)} !== ${JSON.stringify(b)}`);

const ID = '01J9Z8Q4V6W2X3Y4Z5A6B7C8D9';
const PHOTO = `images/${ID}.jpg`;
const CLIP = `images/${ID}.mp4`;
const TRACK = `images/${ID}.track.json`;
const DEPTH = `images/${ID}.depth`;
const NOTE = `audio/${ID}.m4a`;
const SCAN = 'Trip 3/page 1.png';
const CAPTURE = 'lidar/shot-1.cvcap';

// a clip's depth goes with the clip, wherever the cave is opened (it was read as a scan page, so no other device found it)
same(serverGroup(DEPTH), 'photos', 'a clip depth file is listed with the photos');
same(serverGroup(PHOTO), 'photos', 'a photo');
same(serverGroup(CLIP), 'photos', 'a clip');
same(serverGroup(TRACK), 'photos', 'a clip direction track');
same(serverGroup(NOTE), 'notes', 'a voice note');
same(serverGroup(SCAN), 'list', 'a scan page');
same(serverGroup(`images/${ID}-0a1b2c3d.depth`), 'photos', 'a retaken clip depth file');

// what this device keeps that the server lacks: every photo, clip, track, depth and voice note, never scans or old Capture shots
const kept = [
  { path: PHOTO, size: 10, sha: 'p' },
  { path: CLIP, size: 20, sha: 'c' },
  { path: TRACK, size: 3, sha: 't' },
  { path: DEPTH, size: 40, sha: 'd' },
  { path: NOTE, size: 5, sha: 'n' },
  { path: '/scans/x.png', size: 7, sha: 's' },
  { path: CAPTURE, size: 9, sha: 'l' },
];
same(missingOnServer(kept, [{ path: PHOTO }, { path: CLIP }]).map((m) => m.path), [TRACK, DEPTH, NOTE], 'only what the server lacks, only media');
same(missingOnServer(kept, kept), [], 'nothing when the server has it all');
same(missingOnServer([{ path: DEPTH, size: 40, sha: 'd' }], []), [{ path: DEPTH, size: 40, sha: 'd' }], 'keeps size and sha for the queue');
same(missingOnServer([{ path: DEPTH, size: 40 }], []), [{ path: DEPTH, size: 40, sha: '' }], 'a file kept before shas were recorded still goes');

// whether the open cave is a server cave: the engine is asked for its room only once it has loaded (a panel drawn before
// that, such as the Scans panel's Add button, used to call into the missing wasm and throw `__wbindgen_free`)
const never = () => { ok(false, 'the engine was asked for its room before it loaded'); return ''; };
const base = { server: true, loaded: true, signedIn: true, sample: false };
same(caveOnServer({ ...base, loaded: false, roomId: never }), true, 'signed in, engine still loading: a server cave, engine not asked');
same(caveOnServer({ ...base, loaded: false, signedIn: false, roomId: never }), false, 'signed out, engine still loading');
same(caveOnServer({ ...base, server: false, roomId: never }), false, 'no server for this person');
same(caveOnServer({ ...base, signedIn: false, roomId: () => 'cave_1' }), true, 'a cave with a room is on the server');
same(caveOnServer({ ...base, roomId: () => '' }), true, 'signed in, no room yet: it will be put on the server');
same(caveOnServer({ ...base, sample: true, roomId: () => '' }), false, 'a sample never goes to the server');

if (bad) {
  console.log(`${bad} failed`);
  process.exit(1);
}
console.log('server files: ok');
