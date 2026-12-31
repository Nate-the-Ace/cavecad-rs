// Writes docs/prototypes/desktop-visual-language-mockup.html from page.tmpl.html: the app's own theme colours and lucide icons.
// Usage: node --experimental-strip-types docs/prototypes/tools/desktop-look/build_page.mjs
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { cssVars, DEFAULT } from '../../../../apps/web/src/lib/theme.ts';

const here = import.meta.dirname;
const icons = join(here, '../../../../apps/web/node_modules/@lucide/svelte/dist/icons');
const icon = (name) => {
  const src = readFileSync(join(icons, `${name}.svelte`), 'utf8');
  // each icon file carries its drawing as a preview picture in its comment
  const svg = Buffer.from(/base64,([^)]+)\)/.exec(src)[1], 'base64').toString();
  return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${/<svg[^>]*>([\s\S]*)<\/svg>/.exec(svg)[1].trim()}</svg>`;
};
const vars = (dark) => Object.entries(cssVars(DEFAULT, dark)).map(([k, v]) => `${k}:${v}`).join(';');
const html = readFileSync(join(here, 'page.tmpl.html'), 'utf8')
  .replace('/*THEMES*/', `.t-dark{${vars(true)}}\n.t-light{${vars(false)}}`)
  .replace(/\{\{([a-z0-9-]+)\}\}/g, (_, n) => icon(n));
writeFileSync(join(here, '../../desktop-visual-language-mockup.html'), html);
console.log('ok', html.length);
