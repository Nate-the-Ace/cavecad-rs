// Station photos without a browser (lib/photo-files.ts): which files are photos, where a photo's picture is kept, the
// words for heading and tilt, the camera's aim from the orientation sensors, counts and groups for the Map and the panel.
// Run: npm run test:photos
import { mediaLayerKind, pictureNote, pictureKey, staleCached, standingTarget, MAX_CLIP_BYTES, MAX_PHOTO_BYTES, cameraAim, clipLength, clipProblem, clipTranscriptSlot, facingLine, isClip, isStill, isClipInfo, stationChoices, sizeText, facingShort, groupPhotos, isFreshShot, isPhotoPath, photoBy, photoCounts, photoDate, photoExt, photoFileName, photoMeta, photoProblem, sha256Hex, shortPhotoPath } from '../src/lib/photo-files.ts';
import { remember, rememberedFor } from '../src/lib/photo-credit.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad++;
    console.log('FAIL', m);
  }
};
const ID = '01J9Z8Q4V6W2X3Y4Z5A6B7C8D9';

// files
ok(photoExt('IMG_0042.HEIC') === 'heic' && photoExt('a.jpeg') === 'jpeg' && photoExt('a.webp') === 'webp', 'photo extensions, any case');
ok(photoExt('blob', 'image/jpeg') === 'jpg' && photoExt('blob', 'image/heic') === 'heic', 'a camera file with no extension goes by its type');
ok(photoExt('notes.txt') === null && photoExt('scan.pdf', 'application/pdf') === null, 'anything else is not a photo');
ok(isPhotoPath(`images/${ID}.jpg`) && isPhotoPath(`images/${ID}.HEIC`), 'a photo path: images/ + photo id + photo extension');
ok(!isPhotoPath('images/holiday.jpg') && !isPhotoPath(`Trip 1/${ID}.jpg`) && !isPhotoPath(`images/../${ID}.jpg`), 'a scan page or an unsafe path is not a photo path');
ok(photoFileName(`images/${ID}.jpg`) === `${ID}.jpg`, 'the name inside images/');
ok(MAX_PHOTO_BYTES === 25 * 1024 * 1024, 'the same 25 MB as a scan page');
ok(photoProblem('a.jpg', 26 * 1024 * 1024).includes('25 MB') && photoProblem('a.txt', 3).includes('not a photo') && photoProblem('a.jpg', 3) === '', 'what cannot be added says why');

// words
ok(facingLine(212, 4.2, 5) === 'Facing 216° true (212° magnetic + 4.2°) · tilt +5°', 'after the shot: true heading, with the magnetic one and the declination');
ok(facingLine(10, -3.1, -8.2) === 'Facing 7° true (10° magnetic − 3.1°) · tilt -8°', 'a west declination is taken off');
ok(facingLine(212, null, null) === 'Facing 212° magnetic', 'no declination known: the heading as measured, said so');
ok(facingLine(null, 4.2, -88) === 'No heading · tilt -88°', 'a pitch: tilt, and no invented bearing');
ok(facingShort(216.2, 5) === 'facing 216° · tilt +5°' && facingShort(null, null) === 'no heading', 'the short line');
ok(isPhotoPath(`images/${ID}-cdcdcdcd.heic`) && !isPhotoPath(`images/${ID}-xyz.heic`), 'a retaken picture keeps the photo id and adds 8 hex');
ok(shortPhotoPath(`images/${ID}.jpg`) === 'images/…D9.jpg', 'a missing picture is named short');
ok(photoDate('2026-12-13T15:00:00Z', 'en-US') === 'Dec 13, 2026' && photoDate('', 'en-US') === '', 'the date taken');
const P = { id: 'p1', trip: 't1', shown_heading: 216.2, tilt: 5, taken_at: '2026-12-13T15:00:00Z' };
ok(photoMeta(P, 'en-US') === 'facing 216° · tilt +5° · Dec 13', `the meta line (got ${photoMeta(P, 'en-US')})`);
ok(photoMeta({ ...P, taken_at: '' }, 'en-US') === 'facing 216° · tilt +5°', 'an unknown date is left out');
ok(photoBy(P) === '' && photoBy({ by_name: 'Ana Ruiz' }) === 'by Ana Ruiz', 'the photo-by slot names who took it, or nothing');
ok(photoMeta({ ...P, by_name: 'Ana Ruiz' }, 'en-US').endsWith(' · by Ana Ruiz'), 'the meta line ends with who took it');
ok(photoMeta({ ...P, shown_tilt: 9 }, 'en-US') === 'facing 216° · tilt +9° · Dec 13', 'the meta line shows the corrected tilt (spec 2026-12-14-media-registry)');

const kept = new Map<string, string>();
const store = { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v) };
ok(rememberedFor(store, 't1') === '', 'nobody remembered for a trip at first');
remember(store, 't1', 'c2');
ok(rememberedFor(store, 't1') === 'c2' && rememberedFor(store, 't2') === '', 'the photographer picked last is remembered per trip');
ok(rememberedFor(null, 't1') === '', 'no storage: nothing remembered, nothing breaks');
const pressed = 1_000_000;
ok(isFreshShot(pressed + 8000, pressed) && !isFreshShot(pressed - 3_600_000, pressed) && !isFreshShot(0, pressed), 'only a picture made after the press keeps the aim read at the press');

// the camera's aim from the orientation sensors
const north = cameraAim({ alpha: 0, beta: 90, gamma: 0, absolute: true });
ok(north.heading === 0 && north.tilt === 0, `upright facing north (got ${JSON.stringify(north)})`);
ok(cameraAim({ alpha: 270, beta: 90, gamma: 0, absolute: true }).heading === 90, 'facing east');
ok(cameraAim({ alpha: 0, beta: 120, gamma: 0, absolute: true }).tilt === 30, 'tilted up 30°');
const down = cameraAim({ alpha: 0, beta: 0, gamma: 0, absolute: true });
ok(down.tilt === -90 && down.heading === null, 'flat, camera straight down: tilt -90 and no bearing');
ok(cameraAim({ alpha: 10, beta: 90, gamma: 0, webkitCompassHeading: 123.4, webkitCompassAccuracy: 10 }).heading === 123.4, "Safari's compass when it has one");
const rel = cameraAim({ alpha: 10, beta: 90, gamma: 0, absolute: false });
ok(rel.heading === null && rel.tilt === 0, 'a relative reading gives tilt only');
ok(JSON.stringify(cameraAim(null)) === '{"heading":null,"tilt":null}', 'no sensor: nothing measured');

// counts and groups
const L = [
  { station: 'S1', station_label: 'A1', waiting: false },
  { station: 'S1', station_label: 'A1', waiting: false },
  { station: null, station_label: 'B9', waiting: true },
  { station: 'S2', station_label: 'A2', waiting: false },
];
ok(JSON.stringify(photoCounts(L)) === '{"S1":2,"S2":1}', 'counts per station; waiting photos have none');
ok(groupPhotos(L).map((g) => g.title).join('|') === 'A1 · 2 photos|Waiting for B9 · 1 photo|A2 · 1 photo', 'groups in the order given, titled with their counts');

// clips
const MB = 1024 * 1024;
ok(photoExt('IMG_0001.MOV') === 'mov' && photoExt('blob', 'video/mp4') === 'mp4' && photoExt('blob', 'video/quicktime') === 'mov', 'clip extensions, by name or type');
ok(isPhotoPath(`images/${ID}.mp4`) && isPhotoPath(`images/${ID}-cdcdcdcd.MOV`) && isClip(`images/${ID}.mp4`) && !isClip(`images/${ID}.jpg`), 'a clip lives beside the photos');
ok(MAX_CLIP_BYTES === 100 * MB && photoProblem('c.mov', 90 * MB) === '' && photoProblem('c.mov', 101 * MB).includes('100 MB'), 'a clip may be up to 100 MB');
ok(clipProblem('c.mov', 24.2) === '' && clipProblem('c.mov', 30.4) === '', 'a clip up to 30 s (a recorder rounds a little over) is kept');
ok(clipProblem('c.mov', 45).includes('0:45') && clipProblem('c.mov', 45).includes('0:30'), 'a long clip is refused, saying how long it is and the limit');
ok(clipProblem('c.mov', null).includes('length'), 'a clip whose length cannot be read is refused, saying so');
ok(clipLength(24.2) === '0:24' && clipLength(9) === '0:09' && clipLength(61) === '1:01', 'a clip length as m:ss');
ok(sizeText(38 * MB) === '38 MB' && sizeText(0.4 * MB) === '0.4 MB', 'a size in words');
const LC = [
  { station: 'S4', station_label: 'A4', waiting: false, seconds: null },
  { station: 'S4', station_label: 'A4', waiting: false, seconds: 24 },
  { station: 'S4', station_label: 'A4', waiting: false, seconds: null },
  { station: 'S6', station_label: 'A6', waiting: false, seconds: 9 },
];
ok(groupPhotos(LC).map((g) => g.title).join('|') === 'A4 · 2 photos, 1 clip|A6 · 1 clip', 'groups count photos and clips apart');
ok(facingLine(212, 4.2, 5, true) === 'Facing 216° true at the start · tilt +5°', 'a clip: the heading as it started');
ok(clipTranscriptSlot({ id: 'c1', seconds: 24 }) === '', 'the clip transcript slot is empty until the voice notes plan fills it');

// fingerprint
ok((await sha256Hex(new Blob(['abc']))) === 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad', 'SHA-256 of a picture');

import { PHOTO_AIM_PX, PHOTO_MARK_DX, PHOTO_MARK_DY, aimSegment, onPhotoMark } from '../src/lib/viewport/photo-mark.ts';
ok(onPhotoMark(100 + PHOTO_MARK_DX, 100 + PHOTO_MARK_DY, 100, 100), 'a click on the camera mark hits it');
ok(!onPhotoMark(100, 100, 100, 100), 'a click on the station itself is not the mark');
const seg = aimSegment([100, 100], [103, 96], PHOTO_AIM_PX);
ok(!!seg && seg[0] === 100 && seg[1] === 100 && Math.abs(seg[2] - 124) < 1e-9 && Math.abs(seg[3] - 68) < 1e-9, `the direction line runs ${PHOTO_AIM_PX} px along the projected bearing`);
ok(aimSegment([100, 100], [100, 100], PHOTO_AIM_PX) === null, 'a bearing pointing at the viewer draws nothing');

import { clipElsewhere, lensHalfWidths, setLensFromFov } from '../src/lib/photo-files.ts';
const lensMem = new Map<string, string>();
const lensStore = { getItem: (k: string) => lensMem.get(k) ?? null, setItem: (k: string, v: string) => void lensMem.set(k, v), removeItem: (k: string) => void lensMem.delete(k) };
ok(JSON.stringify(lensHalfWidths(lensStore)) === '{"h":32,"v":24}' && JSON.stringify(lensHalfWidths(null)) === '{"h":32,"v":24}', 'the lens: 32° by 24° half-widths unless the device says');
setLensFromFov(lensStore, 70);
ok(JSON.stringify(lensHalfWidths(lensStore)) === '{"h":35,"v":28}', `a reported 70° field of view: 35° wide, 28° tall (got ${JSON.stringify(lensHalfWidths(lensStore))})`);
ok(clipElsewhere(`images/${ID}.mov`) === '', 'the freed-clip hook is empty until the sync plan points it at freedClipLabel');

// The standing station: by id once it exists (a repeated label never sends the photo elsewhere), by label before.
ok(JSON.stringify(standingTarget({ standing: 'A2', standingStation: ID }, 'T')) === JSON.stringify({ station: ID, label: '', trip: 'T' }), 'a station in the cave: its id, not its label');
ok(JSON.stringify(standingTarget({ standing: 'A3', standingStation: '' }, '')) === JSON.stringify({ station: '', label: 'A3', trip: '' }), 'no station yet: the label waits for it');

// The cache of found pictures follows the picture, not the photo id: a retake, its undo, or either from another device
// shows the picture the photo names now.
{
  const first = { id: ID, path: `images/${ID}.jpg`, sha: 'ab'.repeat(32) };
  const retaken = { id: ID, path: `images/${ID}-cdcdcdcd.heic`, sha: 'cd'.repeat(32) };
  const cached = { [ID]: pictureKey(first) };
  ok(staleCached([first], cached).length === 0, 'the same picture: the cache stands');
  ok(staleCached([retaken], cached)[0] === ID, 'retaken: found afresh');
  ok(staleCached([first], { [ID]: pictureKey(retaken) })[0] === ID, 'the retake undone: the old picture is found again, not the new one shown');
  ok(staleCached([{ ...first, sha: 'ee'.repeat(32) }], cached)[0] === ID, 'the same path with another fingerprint: found afresh');
  ok(staleCached([first], {}).length === 0, 'nothing cached: nothing stale');
}

// A picture not shown is a placeholder naming its file: missing, or changed (never shown as if it were the one recorded).
ok(pictureNote('ok', `images/${ID}.jpg`, true) === '', 'a checked picture is shown');
ok(pictureNote('changed', `images/${ID}.jpg`, true) === 'images/…D9.jpg changed', `a changed picture names its file (got ${pictureNote('changed', `images/${ID}.jpg`, true)})`);
ok(pictureNote('missing', `images/${ID}.jpg`, false) === 'images/…D9.jpg missing' && pictureNote('loading', `images/${ID}.jpg`, false) === 'Loading…', 'missing and loading');

// Adding or retaking a photo never undoes: the picture is kept first, then the entry is made. An undo after an await
// could take back another edit in the same panel's history (a Bluetooth shot recorded in the notebook meanwhile).
{
  const { readFileSync } = await import('node:fs');
  const src = readFileSync(new URL('../src/lib/photos.svelte.ts', import.meta.url), 'utf8');
  ok(!/engine\.undo\(/.test(src), 'photos.svelte.ts never calls engine.undo');
  const add = src.slice(src.indexOf('export async function addPhotos'), src.indexOf('export async function retakePhoto'));
  const retake = src.slice(src.indexOf('export async function retakePhoto'));
  ok(add.indexOf('keepPicture(') > -1 && add.indexOf('keepPicture(') < add.indexOf('engine.photoAdd('), 'a new photo: the picture is kept before the entry is added');
  ok(retake.indexOf('keepPicture(') > -1 && retake.indexOf('keepPicture(') < retake.indexOf('engine.photoRetake('), 'a retake: the new picture is kept before the entry changes');
}

// A clip in the full view: its box is the largest rectangle of the clip's shape that fits the space (never sized by
// the video itself, which WebKit resolves to a tiny box), so the overlays and their buttons have room.
import { clipBox } from '../src/lib/photo-files.ts';
{
  const near = (a: number, b: number) => Math.abs(a - b) < 0.01;
  const tall = clipBox(390, 600, 720, 960); // an upright 3:4 clip on a phone: fills the width
  ok(near(tall.w, 390) && near(tall.h, 520), `upright clip fills the width (${tall.w}×${tall.h})`);
  const wide = clipBox(390, 600, 1280, 720); // a landscape 16:9 clip: fills the width, shorter
  ok(near(wide.w, 390) && near(wide.h, 219.38), `landscape clip fills the width (${wide.w}×${wide.h})`);
  const short = clipBox(800, 300, 720, 1280); // little height: fills the height
  ok(near(short.h, 300) && near(short.w, 168.75), `limited by the height (${short.w}×${short.h})`);
  const unknown = clipBox(390, 600, 0, 0); // before the clip's size is known: the whole space
  ok(unknown.w === 390 && unknown.h === 600, 'before metadata: the whole space');
  ok(clipBox(0, 0, 720, 960).w === 0, 'no space: nothing');
}

// Opening a clip must not wait for its checksum: every picture gets its URL as soon as its file is found, and the
// SHA-256 check (a full read of up to 100 MB in the phone's WebView) runs afterwards.
{
  const { readFileSync } = await import('node:fs');
  const src = readFileSync(new URL('../src/lib/photos.svelte.ts', import.meta.url), 'utf8');
  const body = src.slice(src.indexOf('export async function refreshPhotos'), src.indexOf('const placedAt'));
  const url = body.indexOf('createObjectURL(');
  const hash = body.indexOf('checkPicture(');
  ok(url > -1 && hash > -1 && url < hash, 'refreshPhotos: a picture can show before its checksum is worked out');
  // and a clip's track and depth are loaded before the checksums too, so its overlays are not held behind them
  const track = body.indexOf('trackPathOf(');
  const depth = body.indexOf('engine.depthLoad(');
  ok(track > -1 && depth > -1 && track < hash && depth < hash, 'refreshPhotos: track and depth before the checksums');
}

// The full view keeps the last few clips' players alive, so flipping away and back does not load the clip again.
import { recentClips } from '../src/lib/photo-files.ts';
{
  let r: string[] = [];
  r = recentClips(r, 'a');
  r = recentClips(r, 'b');
  ok(JSON.stringify(r) === '["a","b"]', 'clips shown are kept, oldest first');
  r = recentClips(r, 'a');
  ok(JSON.stringify(r) === '["b","a"]', 'showing one again moves it to the newest, no duplicate');
  r = recentClips(r, 'c');
  r = recentClips(r, 'd');
  ok(JSON.stringify(r) === '["a","c","d"]', 'at most three are kept; the oldest goes');
  ok(recentClips(r, 'd') === r, 'the newest shown again: unchanged (no needless update)');
}

{
  const still = { seconds: null, path: 'images/a.jpg' };
  const clip = { seconds: 12.5, path: 'images/b.mov' };
  const odd = { seconds: 3, path: 'images/c.jpg' }; // a length on a picture file: not a clip
  ok(isStill(still) && !isClipInfo(still), 'a still is a still');
  ok(isClipInfo(clip) && !isStill(clip), 'a clip is a clip');
  ok(isStill(odd) && !isClipInfo(odd), 'a length on a picture is a still');
  ok(JSON.stringify(stationChoices('A4', { forward: 'A5', rear: 'A3' })) === JSON.stringify(['A4', 'A5', 'A3']), 'choices: standing, then neighbours');
  ok(JSON.stringify(stationChoices('A4', { forward: 'A4', rear: '' })) === JSON.stringify(['A4']), 'choices: no repeats, no blanks');
  ok(JSON.stringify(stationChoices('', { forward: '', rear: '' })) === '[]', 'choices: nothing stood at');
}

if (bad) process.exit(1);
// the media layer a photo entry is on follows the engine's rule (cave_layers::kind_of: the extension alone)
ok(mediaLayerKind({ path: 'images/b.MOV' }) === 'clip' && mediaLayerKind({ path: 'images/a.jpg' }) === 'photo', 'a .MOV is on Clips, a .jpg on Photos');
ok(mediaLayerKind({ path: 'images/c.mp4' }) === 'clip', 'a clip whose length is not read yet is still on Clips');
console.log('photos ok');
