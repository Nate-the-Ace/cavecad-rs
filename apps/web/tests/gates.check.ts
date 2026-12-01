// The phone layout's gates (lib/gates.ts): a cave must be open. Sign-in is not a gate any more (free use).
// Run: npm run test:gates
import { GATES, currentGate, signedInPhase, type GateCheck } from '../src/lib/gates.ts';

let failures = 0;
function check(what: string, ok: boolean) {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}

check('no cave: the cave gate', currentGate({ caveOpen: false })?.reason === 'cave');
check('the cave gate says what to do', currentGate({ caveOpen: false })?.message === 'Pick or start a cave to continue');
check('a cave open: open', currentGate({ caveOpen: true }) === null);
check('one gate', GATES.length === 1);

const extra: GateCheck = (s) => (s.caveOpen ? { reason: 'cave', message: 'extra' } : null);
check('a later gate only speaks once the earlier ones let through', currentGate({ caveOpen: true }, [...GATES, extra])?.message === 'extra');
check('no checks: open', currentGate({ caveOpen: false }, []) === null);

for (const p of ['ready', 'offline', 'offline-expired']) check(`${p} counts as a member`, signedInPhase(p));
for (const p of ['loading', 'welcome', 'notice', 'not-invited', 'removed', 'anonymous']) check(`${p} does not`, !signedInPhase(p));

console.log(failures ? `${failures} failed` : 'gates: all passed');
process.exit(failures ? 1 : 0);
