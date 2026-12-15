// A trip's and a trip member's settings (lib/trip-props.ts, spec 2026-12-14-trips-scans-registry), with a stand-in engine.
import { addToAll, applyAll, commonProps, sharedValue, teamChips, writeAll, type Prop, type Subject, type TeamPerson } from '../src/lib/properties.ts';
import { memberId, memberProps, parseMemberId, roleLabel, tripProps, type MemberData, type TripData } from '../src/lib/trip-props.ts';

let bad = false;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad = true;
    console.error('FAIL:', m);
  }
};
type T = Subject<TripData>;
type M = Subject<MemberData>;
const calls: string[] = [];
const teams = new Map<string, TeamPerson[]>();
const clashes: Record<string, string[]> = { C: ['Upper series'] };
const io = {
  setTripField: (t: string, f: string, x: string) => (calls.push(`${f} ${t}=${x}`), 'ok'),
  setDeclination: (t: string, d: number) => (calls.push(`decl ${t}=${d}`), 'ok'),
  tripTeam: (t: string) => teams.get(t) ?? [],
  addCaver: (t: string, c: string) => (calls.push(`+${t}:${c}`), 'ok'),
  addMember: (t: string, n: string) => (calls.push(`+${t}:${n}`), 'ok'),
  removeMember: (t: string, c: string) => (calls.push(`-${t}:${c}`), 'ok'),
  setRole: (t: string, c: string, r: string) => (calls.push(`role ${t}:${c}=${r}`), 'ok'),
  setPrefix: (t: string, p: string) => (calls.push(`prefix ${t}=${p}`), /\d$/.test(p) ? 'error: a station prefix must not end in a digit' : 'ok'),
  setStart: (t: string, s: string) => (calls.push(`start ${t}=${s}`), 'ok'),
  prefixClashes: (_t: string, p: string) => clashes[p] ?? [],
  nextPrefix: () => 'D',
  follow: (t: string) => void calls.push(`follow ${t}`),
};
const props = tripProps<T>(io, (s) => s.data, (m) => `${m.toFixed(1)} m`, () => [['s7', 'A7']]);
const byId = (id: string): Prop<T> => props.find((p) => p.id === id)!;
const trip = (id: string, o: Partial<TripData> = {}): T => ({ type: 'trip', id, data: { name: id, date: '2026-11-29', instruments: 'DistoX', declination: 1.5, source: 'user', unit: 'ft', tape: 'slope', prefix: '', start: null, index: 2, count: 12, shots: 46, splays: 20, length: 186.7, bearings: 66, ...o } });
const ids = (subs: T[]) => commonProps(subs, props).map((p) => p.id);

ok(['trip.name', 'trip.prefix', 'trip.start', 'trip.order'].every((id) => ids([trip('a')]).includes(id)), 'one trip: Name, Prefix, Start station and Order');
ok(['trip.name', 'trip.prefix', 'trip.start', 'trip.order'].every((id) => !ids([trip('a'), trip('b')]).includes(id)), 'two trips: none of those');
ok(sharedValue([trip('a'), trip('b', { date: '2026-12-06' })], byId('trip.date')).various, 'Date reads VARIOUS when trips differ');
calls.length = 0;
writeAll([trip('a'), trip('b', { date: '' }), trip('c', { date: '2026-12-01' })], byId('trip.date'), '2026-11-29');
ok(calls.join('|') === 'date b=2026-11-29|date c=2026-11-29', `one date for all, only where it differs (got ${calls.join('|')})`);
ok(byId('trip.date').hint!([trip('a', { date: '' })])!.text.startsWith('No date'), 'a trip with no date says so');
ok(byId('trip.date').hint!([trip('a')]) === null, 'a dated trip: no hint');
ok(sharedValue([trip('a'), trip('b', { declination: 2 })], byId('trip.declination')).various, 'Decl. reads VARIOUS when trips differ');
ok(byId('trip.declination').write(trip('a'), null).startsWith('error'), 'an empty declination is refused');
ok(byId('trip.declination').warn!([trip('a')]) === 'Changing it turns every bearing of this trip (66 shots). Undo turns them back.', 'the warning names the shots');
ok(applyAll([trip('a')], byId('trip.declination'), 3).said === 'Turned 66 bearings by +1.5°. Undo turns them back.', 'the words after one trip turned');
ok(applyAll([trip('a'), trip('b', { declination: 0 }), trip('c', { declination: 3 })], byId('trip.declination'), 3).said === 'Turned 132 bearings on 2 trips. Undo turns them back.', 'several: the trips that turned');
ok(byId('trip.shots').total!([trip('a'), trip('b', { shots: 86 })]) === '132 in all' && byId('trip.length').total!([trip('a'), trip('b', { length: 100 })]) === '286.7 m in all', 'Shots and Length are totals for several');
ok(byId('trip.decl_source').read(trip('a')) === 'typed' && byId('trip.decl_source').read(trip('b', { source: 'igrf' })) === 'IGRF' && byId('trip.decl_source').read(trip('c', { source: '' })) === '—', 'Decl. from in words');
ok(byId('trip.unit').read(trip('a')) === 'feet' && byId('trip.order').read(trip('a')) === '3 of 12', 'Unit and Order in words');
const clash = byId('trip.prefix').hint!([trip('a', { prefix: 'C' })])!;
ok(clash.text.startsWith('Upper series already uses C') && clash.fix?.label === 'Use D', 'a clash names the other trip and offers the free letter');
calls.length = 0;
clash.fix!.run();
ok(calls.join('|') === 'prefix a=D|follow a', `Use D sets it and the Survey follows (got ${calls.join('|')})`);
calls.length = 0;
ok(byId('trip.prefix').write(trip('a'), 'B2').startsWith('error') && !calls.includes('follow a'), 'a refused prefix does not follow');
calls.length = 0;
byId('trip.start').write(trip('a'), 's7');
ok(calls.join('|') === 'start a=s7|follow a' && byId('trip.start').options!()[0][1] === 'Not set', 'Start station follows; Not set first');
teams.set('t1', [{ caver: 'ana', name: 'Ana Ruiz', role: 'book', written: false }]);
teams.set('t2', []);
teams.set('t3', [{ caver: 'ana', name: 'Ana Ruiz', role: 'book', written: false }]);
ok(teamChips([trip('t1'), trip('t2'), trip('t3')], byId('trip.team')).map((c) => `${c.name} ${c.on} of ${c.of}`).join() === 'Ana Ruiz 2 of 3', 'a team of three trips: Ana on two');

const mprops = memberProps<M>(io, (s) => s.data);
const role = mprops.find((p) => p.id === 'member.role')!;
const mem = (trip: string, caver: string, r = ''): M => ({ type: 'member', id: memberId(trip, caver), data: { trip, caver, name: 'Ana Ruiz', role: r, tripName: 'Lower Pitfall', tripDate: '2026-11-29', trips: 7, roles: ['book', 'point'] } });
ok(role.read(mem('t1', 'ana', 'photographer')) === 'Photographer' && roleLabel('rigging') === 'rigging', 'a known role reads its label, another as typed');
calls.length = 0;
writeAll([mem('t1', 'ana', 'book'), mem('t2', 'ana')], role, 'photo');
ok(calls.join('|') === 'role t1:ana=photo|role t2:ana=photo', `one role for all, as typed (the engine keeps "photo" as photographer) (got ${calls.join('|')})`);
ok(sharedValue([mem('t1', 'ana', 'book'), mem('t2', 'ana', 'point')], role).various, 'Role reads VARIOUS for two members');
ok(role.options!().map(([, l]) => l).join() === 'Instruments,Book,Sketch,Point,Photographer', 'the five roles offered as you type');
ok(mprops.find((p) => p.id === 'member.roles')!.read(mem('t1', 'ana', 'book')) === 'Point', 'Other roles leave out this trip’s');
ok(JSON.stringify(parseMemberId(memberId('t1', 'ana'))) === '{"trip":"t1","caver":"ana"}' && parseMemberId('nonsense') === null, 'member ids');

// a written-only person (no caver record) on one of two trips: "+" adds them to the other by name, not by caver id
teams.set('w1', [{ caver: 'wid', name: 'Wes Poe', role: '', written: true }]);
teams.set('w2', []);
calls.length = 0;
addToAll([trip('w1'), trip('w2')], byId('trip.team'), { name: 'Wes Poe' });
ok(calls.join('|') === '+w2:Wes Poe', `a written-only person goes on the other trip by name (got ${calls.join('|')})`);
// declination: none reads as 0, so typing 0 on a trip with none writes nothing and says nothing
calls.length = 0;
const none = trip('n', { declination: null });
ok(byId('trip.declination').write(none, 0) === 'ok' && !calls.length, 'declination 0 on a trip with none writes nothing');
ok(applyAll([none], byId('trip.declination'), 0).said === '', 'and says nothing');
ok(byId('trip.declination').write(none, 2) === 'ok' && calls.join('|') === 'decl n=2', 'a real value still writes');

if (bad) process.exit(1);
console.log('trip props ok');
