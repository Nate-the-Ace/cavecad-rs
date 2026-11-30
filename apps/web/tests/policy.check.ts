// The privacy policy text (lib/policy.ts) and the page that serves it (public/privacy.html) must agree.
// Run: npm run test:policy   (regenerate the page with: npm run gen:privacy)
import { readFileSync } from 'node:fs';
import { POLICY, POLICY_DATE, POLICY_VERSION } from '../src/lib/policy.ts';
import { renderPolicyHtml } from '../src/lib/policy-html.ts';

let failures = 0;
function check(what: string, ok: boolean) {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}

const all = JSON.stringify(POLICY).toLowerCase();
check('has a version', POLICY_VERSION.length > 0);
check('has a date', POLICY_DATE.length > 0);
check('every section after the intro has a heading', POLICY.slice(1).every((s) => s.heading.length > 0));
check('free use: nothing is sent to CaveCAD', all.includes('nothing is sent to cavecad'));
check('members: admins can read stored caves', all.includes('admins can technically read everything'));
check('has a way to leave', POLICY.some((s) => s.heading === 'Leaving'));
check('has a changes section', POLICY.some((s) => s.heading === 'Changes'));

const html = renderPolicyHtml(POLICY_VERSION, POLICY_DATE, POLICY);
check('page names the version', html.includes(`Version ${POLICY_VERSION}`));
check('escapes markup', renderPolicyHtml('1', 'd', [{ heading: 'a<b', paragraphs: ['x & y'] }]).includes('a&lt;b') && renderPolicyHtml('1', 'd', [{ heading: 'h', paragraphs: ['x & y'] }]).includes('x &amp; y'));
const file = readFileSync(new URL('../public/privacy.html', import.meta.url), 'utf8');
check('public/privacy.html is up to date (run: npm run gen:privacy)', file === html);

console.log(failures ? `${failures} failed` : 'policy: all passed');
process.exit(failures ? 1 : 0);
