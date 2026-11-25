import { currentGate, gateMessage, type GateCheck } from '../src/lib/gates.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };

ok(currentGate({ signedIn: true, caveOpen: false })?.reason === 'cave', 'no cave open: the cave gate holds');
ok(currentGate({ signedIn: true, caveOpen: true }) === null, 'signed in with a cave open: no gate');
ok(currentGate({ signedIn: false, caveOpen: true })?.reason === 'login', 'signed out: the login gate holds');
ok(currentGate({ signedIn: false, caveOpen: false })?.reason === 'login', 'login comes before cave');
ok((currentGate({ signedIn: true, caveOpen: false })?.message ?? '') !== '', 'a gate has a message');
const extra: GateCheck[] = [(s) => (s.caveOpen ? { reason: 'login', message: 'x' } : null)];
ok(currentGate({ signedIn: true, caveOpen: true }, extra)?.reason === 'login', 'checks are pluggable');
const m = gateMessage(currentGate({ signedIn: true, caveOpen: false }));
ok(m.locked && m.reason === 'cave' && !!m.message, 'locked message carries the reason');
ok(JSON.stringify(gateMessage(null)) === '{"locked":false}', 'open message is just locked:false');
process.exit(bad ? 1 : 0);
