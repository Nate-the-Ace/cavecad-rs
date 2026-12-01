// Writes public/privacy.html from lib/policy.ts. Run: npm run gen:privacy
import { writeFileSync } from 'node:fs';
import { POLICY, POLICY_DATE, POLICY_VERSION } from '../src/lib/policy.ts';
import { renderPolicyHtml } from '../src/lib/policy-html.ts';

writeFileSync(new URL('../public/privacy.html', import.meta.url), renderPolicyHtml(POLICY_VERSION, POLICY_DATE, POLICY));
console.log(`wrote public/privacy.html (version ${POLICY_VERSION})`);
