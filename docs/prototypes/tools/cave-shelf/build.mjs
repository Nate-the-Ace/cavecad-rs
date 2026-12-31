// Writes docs/prototypes/cave-shelf-mockup.html from page.tmpl.html: the app's theme colours, lucide icons and the sample caves.
// Usage: node --experimental-strip-types docs/prototypes/tools/cave-shelf/build.mjs
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { cssVars, DEFAULT } from '../../../../apps/web/src/lib/theme.ts';

const here = import.meta.dirname;
const icon = (name) => {
  const src = readFileSync(join(here, '../../../../apps/web/node_modules/@lucide/svelte/dist/icons', `${name}.svelte`), 'utf8');
  const svg = Buffer.from(/base64,([^)]+)\)/.exec(src)[1], 'base64').toString();
  return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${/<svg[^>]*>([\s\S]*)<\/svg>/.exec(svg)[1].trim()}</svg>`;
};
const names = ['search', 'layout-grid', 'list', 'plus', 'import', 'x', 'star', 'cloud', 'users', 'triangle-alert', 'chevron-right', 'chevron-down', 'folder', 'archive', 'download', 'ellipsis', 'sliders-horizontal', 'pencil', 'folder-plus'];
const vars = (dark) => Object.entries(cssVars(DEFAULT, dark)).map(([k, v]) => `${k}:${v}`).join(';');
const html = readFileSync(join(here, 'page.tmpl.html'), 'utf8')
  .replace('/*THEMES*/', () => `.t-dark{${vars(true)}}\n.t-light{${vars(false)}}`)
  .replace('/*CAVES*/', () => readFileSync(join(here, 'caves.json'), 'utf8'))
  .replace('/*ICONS*/', () => JSON.stringify(Object.fromEntries(names.map((n) => [n, icon(n)]))));
writeFileSync(join(here, '../../cave-shelf-mockup.html'), html);
console.log('ok', html.length);
