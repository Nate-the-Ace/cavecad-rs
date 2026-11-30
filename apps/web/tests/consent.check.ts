// Stored acceptance of the privacy policy (lib/consent.ts). Run: npm run test:consent
import { needsConsent, parseConsent, serializeConsent, versionSeen } from '../src/lib/consent.ts';

let failures = 0;
function check(what: string, ok: boolean) {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}

check('nothing stored: needs consent', needsConsent(null, '1'));
check('empty string: needs consent', needsConsent('', '1'));
check('bad JSON: needs consent', needsConsent('{nope', '1'));
check('wrong shape: needs consent', needsConsent('{"a":1}', '1'));
check('older version: needs consent again', needsConsent(serializeConsent('1', '2026-11-30T00:00:00Z'), '2'));
check('current version: no consent needed', !needsConsent(serializeConsent('2', '2026-11-30T00:00:00Z'), '2'));
const c = parseConsent(serializeConsent('3', '2026-11-30T10:00:00Z'));
check('round trip', c?.version === '3' && c?.at === '2026-11-30T10:00:00Z');
check('parse of null is null', parseConsent(null) === null);

// Every current user must be asked again after the deploy: none of them has these keys yet.
check('never seen: not seen', !versionSeen(null, '1'));
check('seen the current version', versionSeen('1', '1'));
check('seen an older version: asked again', !versionSeen('1', '2'));
check('a stored empty string is not seen', !versionSeen('', '1'));

console.log(failures ? `${failures} failed` : 'consent: all passed');
process.exit(failures ? 1 : 0);
