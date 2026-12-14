// A scan page's settings, a placement's Fit and look (lib/scan-props.ts, spec 2026-12-14-trips-scans-registry).
import { applyTick, commonProps, multiState, sharedValue, tickAll, writeAll, type Subject } from '../src/lib/properties.ts';
import { placementFor, scanFitProp, scanLookProps, scanPageProps, scanWhat, type Placement, type ScanPageData } from '../src/lib/scan-props.ts';

let bad = false;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad = true;
    console.error('FAIL:', m);
  }
};
type D = { page?: ScanPageData; place: Placement | null };
type S = Subject<D>;
const calls: string[] = [];
const look0 = { clean: false, strength: 0.5, opacity: 0.6 };
const io = {
  setComplete: (p: string[], on: boolean) => (calls.push(`complete ${p.join('+')}=${on}`), 'ok'),
  setHidden: (p: string[], on: boolean) => (calls.push(`hidden ${p.join('+')}=${on}`), 'ok'),
  link: (t: string, p: string) => (calls.push(`link ${t}:${p}`), 'ok'),
  unlink: (t: string, p: string) => (calls.push(`unlink ${t}:${p}`), 'ok'),
  setMode: (t: string, v: string, p: string, m: string) => (calls.push(`mode ${t}:${v}:${p}=${m}`), 'ok'),
  look: () => look0,
  setLook: (t: string, v: string, p: string, l: typeof look0) => (calls.push(`look ${t}:${v}:${p}=${l.clean},${l.strength},${l.opacity}`), 'ok'),
};
const links = [{ trip: 't1', path: 'a/p.jpg' }, { trip: 't2', path: 'a/p.jpg' }, { trip: 't1', path: 'a/q.jpg' }];
const yes = () => true;
ok(placementFor('a/p.jpg', links, 't2', 'map', yes)?.trip === 't2', 'the open trip, when the page is linked to it');
ok(placementFor('a/q.jpg', links, 't3', 'map', yes)?.trip === 't1', 'else its only linked trip');
ok(placementFor('a/p.jpg', links, 't3', 'map', yes) === null, 'several links and none open: none');
ok(placementFor('a/q.jpg', links, 't1', 'map', () => false) === null, 'not placed in that view: none');

const placed = (mode: Placement['mode'], matches = 4): Placement => ({ ref: { trip: 't1', view: 'map', path: 'a/p.jpg' }, look: look0, mode, matches });
const page = (path: string, o: Partial<ScanPageData> = {}): S => ({ type: 'scanpage', id: path, data: { page: { path, complete: false, hidden: false, trips: ['t1'], at: null, tripName: 'Lower Pitfall', drift: null, ...o }, place: o.at ?? null } });
const pageProps = scanPageProps<S>(io, (s) => s.data.page!, () => [['t1', 'Nov 29 · Lower Pitfall'], ['t2', 'Dec 6 · Upper series']], (m) => `${m.toFixed(1)} m`);
const p = (id: string) => pageProps.find((x) => x.id === id)!;
calls.length = 0;
writeAll([page('a/p.jpg', { complete: true }), page('a/q.jpg'), page('a/r.jpg')], p('scanpage.complete'), true);
writeAll([page('a/p.jpg'), page('a/q.jpg', { hidden: true })], p('scanpage.hidden'), true);
ok(calls.join('|') === 'complete a/q.jpg+a/r.jpg=true|hidden a/p.jpg=true', `one call each, only the pages that differ (got ${calls.join('|')})`);
const two = [page('a/p.jpg', { trips: ['t1', 't2'] }), page('a/q.jpg')];
const trips = p('scanpage.trips');
ok(multiState(two, trips, 't1').on === 2 && multiState(two, trips, 't2').on === 1, 'Trips: t1 on both, t2 on one (dashed, 1 of 2)');
calls.length = 0;
tickAll(two, trips, 't2', true);
ok(calls.join() === 'link t2:a/q.jpg', 'ticking links only the page that lacks it');
calls.length = 0;
const off = applyTick(two, trips, 't1', false);
ok(calls.join() === 'unlink t1:a/p.jpg,unlink t1:a/q.jpg' && off.said.startsWith('Took 2 pages off Nov 29 · Lower Pitfall'), `unticking unlinks each and says what went (got ${calls.join()} / ${off.said})`);

const fit = scanFitProp<S>(io, (s) => s.data.place);
const scanS = (pl: Placement | null): S => ({ type: 'scan', id: 'x', data: { place: pl } });
ok(!fit.applies(page('a/p.jpg')) && !fit.applies(scanS(placed(null))) && fit.applies(scanS(placed('rigid'))), 'Fit only with a placement that has matches');
ok(fit.options!().map(([, l]) => l).join() === 'Rigid,Warp,Rubber' && fit.look === 'segmented', 'Rigid / Warp / Rubber as buttons');
calls.length = 0;
fit.write(scanS(placed('rigid')), 'warp');
ok(calls.join() === 'mode t1:map:a/p.jpg=warp', 'Fit writes the placement');
ok(fit.hint!([scanS(placed('warp', 2))])?.text.includes('rigid') && fit.hint!([scanS(placed('warp', 3))]) === null, 'warp with fewer than three matches says it is fitted rigid');
const looks = scanLookProps<S>(io, (s) => s.data.place);
const opacity = looks.find((x) => x.id === 'scan.opacity')!;
ok(opacity.applies(page('a/p.jpg', { at: placed('rigid') })) && opacity.applies(scanS(placed(null))) && !opacity.applies(page('a/q.jpg')), 'the look applies to a page with a placement and to a placed scan');
calls.length = 0;
opacity.write(page('a/p.jpg', { at: placed('rigid') }), 0.8);
ok(calls.join() === 'look t1:map:a/p.jpg=false,0.5,0.8', 'a look change keeps the rest of the look');
ok(sharedValue([page('a/p.jpg', { at: placed('rigid') }), scanS({ ...placed(null), look: { ...look0, opacity: 0.3 } })], opacity).various, 'a page and a scan that differ read VARIOUS');
ok(p('scanpage.placed').read(page('a/p.jpg', { at: placed('rigid') })) === 'Map · Lower Pitfall' && p('scanpage.placed').read(page('a/q.jpg')) === 'Not placed', 'Placed in words');
ok(p('scanpage.matches').read(page('a/p.jpg', { at: placed('rigid', 4) })) === '4' && !p('scanpage.matches').applies(page('a/q.jpg')), 'Matches only when placed');
ok(p('scanpage.drift').read(page('a/p.jpg', { at: placed('rigid'), drift: 0.1 })) === '0.1 m', 'Drift in the unit');
ok(commonProps(two, pageProps).every((x) => !['scanpage.placed', 'scanpage.matches', 'scanpage.drift'].includes(x.id)), 'two pages: no Placed, Matches or Drift');
ok(scanWhat({ trip: 't', view: 'map', path: 'a/p3.jpg|#2' }) === 'p3.jpg (sketch 2) · under the Map', 'a placed scan named');

if (bad) process.exit(1);
console.log('scan props ok');
