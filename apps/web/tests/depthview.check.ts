// Depth in clips without a browser (lib/depth-view.ts): the depth file's path, depth colour, the scale, the words of a
// measurement and the badges. Run: npm run test:depthview
import { DEPTH_FAR, DEPTH_NEAR, depthBadge, depthImage, depthOn, depthPathOf, isDepthPath, measureListLine, measureWords, scaleLabels, setDepthOn, sigmaText, viridis } from '../src/lib/depth-view.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad++;
    console.log('FAIL', m);
  }
};
const ID = '01J9Z8Q4V6W2X3Y4Z5A6B7C8D9';

ok(depthPathOf(`images/${ID}.mov`) === `images/${ID}.depth` && depthPathOf(`images/${ID}-cdcdcdcd.mp4`) === `images/${ID}-cdcdcdcd.depth`, 'depth sits beside its clip');
ok(isDepthPath(`images/${ID}.depth`) && !isDepthPath(`images/${ID}.track.json`) && !isDepthPath('Trip 1/x.depth'), 'a depth key and nothing else');

// colour: yellow near, purple far
ok(JSON.stringify(viridis(0)) === '[68,1,84]' && JSON.stringify(viridis(1)) === '[253,231,37]', 'the ends of viridis');
const img = depthImage(new Uint16Array([500, 8000, 20000, 0]), 4, 1);
ok(img[0] === 253 && img[1] === 231 && img[2] === 37, 'near (0.5 m) is yellow');
ok(img[4] === 68 && img[5] === 1 && img[6] === 84 && img[8] === 68, 'far (8 m) and beyond are purple');
ok(img[15] === 0 && img[3] === 110, 'a hole is see-through; the rest a see-through tint over the picture');
ok(DEPTH_NEAR === 0.5 && DEPTH_FAR === 8, 'the scale runs 0.5 m to 8 m');
ok(scaleLabels('metric').join(' · ') === '0.5 m · 3 m · 8 m+', `metric scale (got ${scaleLabels('metric').join(' · ')})`);
ok(scaleLabels('imperial').join(' · ') === '1.6 ft · 9.8 ft · 26.2 ft+', `imperial scale (got ${scaleLabels('imperial').join(' · ')})`);

// words
ok(sigmaText(0.05, 'metric') === '5 cm' && sigmaText(0.6, 'metric') === '0.6 m' && sigmaText(0.05, 'imperial') === '2 in', 'uncertainty in words');
const lid = { source: 'lidar' as const, frame_time: 11, a: 2.1, a_sigma: 0.051, b: 2.4, b_sigma: 0.054, between: 3.6, between_sigma: 0.05 };
const w = measureWords(lid, 'metric');
ok(w.aLabel === '2.1 m away' && w.bLabel === '2.4 m away' && w.mid === 'width 3.6 m' && w.line === 'Width: 3.6 m · ± 5 cm', `LiDAR words (got ${JSON.stringify(w)})`);
const est = measureWords({ source: 'estimated', frame_time: 4, a: 3.0, a_sigma: 0.6, b: null, b_sigma: null, between: null, between_sigma: null }, 'metric');
ok(est.aLabel === '≈ 3 m away' && est.line === 'Distance: ≈ 3 m · ± 0.6 m (estimated)' && est.mid === '', `estimated words (got ${JSON.stringify(est)})`);
ok(measureListLine('chamber', lid, 11, 'metric') === 'chamber width 3.6 m (0:11)', 'the panel’s line');
ok(measureListLine('', { ...lid, b: null, between: null, between_sigma: null }, 4.2, 'metric') === '2.1 m away (0:04)', 'a distance from the camera, unnamed');
ok(measureListLine('chamber', null, 11, 'metric') === 'chamber (no depth here) (0:11)', 'a pick with no reading says so');

// badges and the switch
ok(depthBadge('lidar') === 'Depth · LiDAR' && depthBadge('estimated') === 'Depth · estimated', 'the badges');
const mem = new Map<string, string>();
const st = { getItem: (k: string) => mem.get(k) ?? null, setItem: (k: string, v: string) => void mem.set(k, v) };
ok(depthOn(st) === false && depthOn(null) === false, 'Depth colour is off by default');
setDepthOn(st, true);
ok(depthOn(st) === true, 'the last choice is kept');

// how a clip is placed, in words
import { cloudColours, placeWords, type ClipPlace } from '../src/lib/depth-view.ts';
const byCards: ClipPlace = {
  by_cards: true, station: 'S4', label: 'A4', residual_m: 0.028, dropped: [], why: '',
  used: [{ word: 'CURRENT', station: 'S4', label: 'A4', off_m: 0.01 }, { word: 'FORWARD', station: 'S5', label: 'A5', off_m: 0.028 }, { word: 'REAR', station: 'S3', label: 'A3', off_m: 0.02 }],
};
const pw = placeWords(byCards, 'A4');
ok(pw.head === 'Placed by cards: A4 (CURRENT), A5 (FORWARD), A3 (REAR) · cards agree within 3 cm' && pw.sub === 'Direction and depth points follow the survey.', `placed by cards (got ${pw.head})`);
ok(pw.stationNote === 'from the CURRENT card' && placeWords(byCards, 'A6').stationNote === 'from the CURRENT card, you were at A6', 'the CURRENT card’s station wins, and says so');
const comp = placeWords({ by_cards: false, station: 'S6', label: 'A6', residual_m: 0, used: [], why: 'no station card seen', dropped: ['FORWARD card is 0.6 m from where A5 should be, so it was not used'] }, 'A6');
ok(comp.head === 'Placed by compass at A6 (standing station): no station card seen.' && comp.sub === 'Direction is approximate; depth points are placed by the compass (drawn paler).' && comp.extra.length === 1, `placed by compass (got ${comp.head})`);
const noNorth = placeWords({ by_cards: false, station: 'S6', label: 'A6', residual_m: 0, used: [], why: 'no station card seen', dropped: [], direction: false }, 'A6');
ok(noNorth.sub === 'No direction measured: depth points are not placed in the survey.', `no heading: nothing placed (got ${noNorth.sub})`);
import { FAINT_OPACITY, cloudOpacity, clipPlaceNote } from '../src/lib/depth-view.ts';
ok(FAINT_OPACITY === 0.35 && cloudOpacity(0.85, false) === 0.85 && Math.abs(cloudOpacity(0.85, true) - 0.2975) < 1e-9 && Math.abs(cloudOpacity(0.45, true) - 0.1575) < 1e-9, 'faint clouds: 0.35 of normal, everywhere');
const pl = (by_cards: boolean, direction?: boolean) => ({ by_cards, station: 'S6', label: 'A6', residual_m: 0, used: [], why: '', dropped: [], direction });
ok(clipPlaceNote(pl(true, true)) === '' && clipPlaceNote(null) === '' && clipPlaceNote(pl(false, true)) === 'placed by compass' && clipPlaceNote(pl(false)) === 'placed by compass' && clipPlaceNote(pl(false, false)) === 'no direction measured', 'the note beside a clip: cards none, compass "placed by compass", no heading "no direction measured"');
const cc = cloudColours(new Float32Array([0, 0, 0, 0.5, 1, 1, 1, 8]));
ok(cc.length === 6 && Math.abs(cc[0] - 253 / 255) < 1e-6 && Math.abs(cc[3] - 68 / 255) < 1e-6, 'points coloured by distance from the camera: near yellow, far purple');

import { profileDots, sectionDots, snapEase, zoomKeep } from '../src/lib/depth-view.ts';
ok(snapEase(0.5, 1.0) === 0 && Math.abs(snapEase(1.3, 1.0) - 0.5) < 1e-9 && snapEase(1.6, 1.0) === 1 && snapEase(3, null) === 1, 'the snap: none before the first card, eased over 0.6 s, done after');
ok(zoomKeep(20) === 0.15 && zoomKeep(80) === 1, 'thinned unless zoomed close');
import { playingFaint } from '../src/lib/depth-view.ts';
ok(playingFaint(0.5, 1.0, true) && !playingFaint(1.0, 1.0, true) && !playingFaint(2, 1.0, true), 'a card-placed clip: faint only before its first card');
ok(playingFaint(2, null, false) && playingFaint(2, 1.0, false), 'a clip the cards do not place: always faint (placed by the compass)');
const pts = new Float32Array([3, 0, -1, 2.5, /* 3 m east, 1 m down */ 0, 2, 0, 1.0 /* 2 m north */]);
const pd = profileDots(pts, 90, 10, 100);
ok(Math.abs(pd[0] - 13) < 1e-6 && Math.abs(pd[1] - 99) < 1e-6 && Math.abs(pd[2] - 10) < 1e-6, `along a passage running east (got ${Array.from(pd)})`);
const pitch = profileDots(pts, null, 10, 100);
ok(pitch[0] === 10 && pitch[2] === 10, 'a pitch: no bearing, the dots straight up and down at the station');
const sd = sectionDots(pts, 90);
ok(sd.length === 2 && Math.abs(sd[0] - -2) < 1e-6 && sd[1] === 0, `a 1 m slice across a passage running east: only the point 2 m to its left (got ${Array.from(sd)})`);
ok(sectionDots(pts, null).length === 0, 'a pitch: no bearing, so no "across" is invented and no section dots are drawn');

import { cameraAim } from '../src/lib/depth-view.ts';
ok(cameraAim(null, -80) === null && cameraAim(null, null) === null, 'a camera at a pitch with no heading: no direction (never north)');
ok(JSON.stringify(cameraAim(0, null)) === '{"heading":0,"tilt":0}' && JSON.stringify(cameraAim(135, -20)) === '{"heading":135,"tilt":-20}', 'a known heading (north included) is kept, an unknown tilt is level');

if (bad) process.exit(1);

// The tint is drawn every time the depth frame changes while a clip plays: it is coloured through a table into a
// reused buffer (no objects made per pixel; on a phone those made the player stutter and drift), the same colours.
{
  const n = 4000;
  const mm = new Uint16Array(n);
  for (let i = 0; i < n; i++) mm[i] = i % 37 === 0 ? 0 : 300 + i * 7;
  const reused = new Uint8ClampedArray(n * 4);
  const fast = depthImage(mm, n, 1, 110, reused);
  ok(fast === reused, 'the tint is drawn into the buffer it is given');
  let worst = 0;
  for (let i = 0; i < n; i++) {
    const d = mm[i];
    if (!d) { ok(fast[i * 4 + 3] === 0, 'no reading: see-through'); continue; }
    const m = Math.min(DEPTH_FAR, Math.max(DEPTH_NEAR, d / 1000));
    const want = viridis(1 - (m - DEPTH_NEAR) / (DEPTH_FAR - DEPTH_NEAR));
    for (let c = 0; c < 3; c++) worst = Math.max(worst, Math.abs(fast[i * 4 + c] - want[c]));
  }
  ok(worst <= 2, `table colours match viridis within 2 (worst ${worst})`);
  const again = depthImage(new Uint16Array([0, 0, 0, 0]), 4, 1, 110, new Uint8ClampedArray(16).fill(255));
  ok(again[3] === 0 && again[15] === 0, 'a reused buffer is cleared where there is no reading');
}
console.log('depthview ok');
