// Builds the server for hosts that run plain JavaScript (cPanel / Plesk "Node.js App"): strips the types from
// src/*.ts into dist/server/*.js (no dependencies; Node's own stripper), and writes dist/app.js, the CommonJS
// startup file Passenger loads. Run on your machine or in CI, then upload dist/ (deploy/shared/README.md).
import { stripTypeScriptTypes } from 'node:module';
import { copyFileSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const out = join(root, 'dist');
rmSync(out, { recursive: true, force: true });
mkdirSync(join(out, 'server'), { recursive: true });

for (const f of readdirSync(join(root, 'src')).filter((n) => n.endsWith('.ts'))) {
  const code = stripTypeScriptTypes(readFileSync(join(root, 'src', f), 'utf8'), { mode: 'strip' });
  // `./x.ts` -> `./x.js` in static and dynamic imports
  const js = code.replace(/((?:from|import)\s*\(?\s*)(['"])(\.{1,2}\/[^'"]+)\.ts\2/g, '$1$2$3.js$2');
  writeFileSync(join(out, 'server', f.replace(/\.ts$/, '.js')), js);
}
writeFileSync(join(out, 'server', 'package.json'), '{"type":"module"}\n');
writeFileSync(join(out, 'app.js'), `// Passenger startup file (CommonJS): loads the ES-module server. Settings come from .env beside this file.
process.chdir(__dirname);
import('./server/main.js').catch((e) => { console.error(e); process.exit(1); });
`);
copyFileSync(join(root, 'scripts', 'backup.mjs'), join(out, 'backup.mjs'));
// the tool that makes a new install's pass key (a moved server copies its old key instead), so the host can run it
copyFileSync(join(root, '..', '..', 'tools', 'make-pass-key.mjs'), join(out, 'make-pass-key.mjs'));
console.log('built', readdirSync(join(out, 'server')).length - 1, 'modules into', out);
