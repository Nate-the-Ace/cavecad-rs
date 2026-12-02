// The automation registry (lib/automation/registry.ts). Run: npm run test:automation
import { createRegistry, validate, type Action } from '../src/lib/automation/registry.ts';

let failures = 0;
function check(what: string, ok: boolean) {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}

const echo: Action = {
  id: 'test.echo', title: 'Echo', description: 'Gives back its input.', phase: 1, mutates: false,
  input: { type: 'object', properties: { text: { type: 'string' }, n: { type: 'integer', minimum: 0 }, mode: { type: 'string', enum: ['a', 'b'] } }, required: ['text'], additionalProperties: false },
  run: (i: { text: string }) => i.text,
};
const boom: Action = { id: 'test.boom', title: 'Boom', description: 'Throws.', phase: 1, mutates: true, input: { type: 'object' }, run: () => { throw new Error('first line\nsecond line'); } };
const nothing: Action = { id: 'test.nothing', title: 'Nothing', description: 'Returns undefined.', phase: 1, mutates: false, input: { type: 'object' }, run: () => undefined };
const gate: Action = { id: 'test.gate', title: 'Gate', description: 'Allowed while a gate is up.', phase: 1, mutates: false, duringFirstRun: true, input: { type: 'object' }, run: () => 'ok' };

const reg = createRegistry({ blocked: (a) => (blocking && !a.duringFirstRun ? 'The privacy gate is up.' : null) });
let blocking = false;
for (const a of [echo, boom, nothing, gate]) reg.register(a);

check('validate: ok input', validate({ text: 'x' }, echo.input) === null);
check('validate: missing required', /text/.test(validate({}, echo.input) ?? ''));
check('validate: wrong type', /text/.test(validate({ text: 3 }, echo.input) ?? ''));
check('validate: unknown field', /extra/.test(validate({ text: 'x', extra: 1 }, echo.input) ?? ''));
check('validate: enum', /mode/.test(validate({ text: 'x', mode: 'c' }, echo.input) ?? ''));
check('validate: integer, not fraction', /n/.test(validate({ text: 'x', n: 1.5 }, echo.input) ?? ''));
check('validate: minimum', /n/.test(validate({ text: 'x', n: -1 }, echo.input) ?? ''));
check('validate: input must be an object', validate('x', echo.input) !== null);

const a = await reg.run('test.echo', { text: 'hi' });
check('run: ok value', a.ok === true && a.value === 'hi');
const b = await reg.run('test.nope', {});
check('run: unknown id', b.ok === false && /No such action/.test(b.error));
const c = await reg.run('test.echo', {});
check('run: invalid input names the field', c.ok === false && /text/.test(c.error));
const d = await reg.run('test.boom', {});
check('run: thrown error is its first line', d.ok === false && d.error === 'first line');
const e = await reg.run('test.nothing', {});
check('run: undefined becomes null', e.ok === true && e.value === null);

blocking = true;
const f = await reg.run('test.echo', { text: 'x' });
check('blocked: refused with the sentence', f.ok === false && f.error === 'The privacy gate is up.');
const g = await reg.run('test.gate', {});
check('blocked: duringFirstRun action still runs', g.ok === true);
blocking = false;

// order: a slow first call must finish before a fast second one starts
const order: string[] = [];
reg.register({ id: 'test.slow', title: 'Slow', description: 'Waits.', phase: 1, mutates: false, input: { type: 'object' }, run: async () => { await new Promise((r) => setTimeout(r, 40)); order.push('slow'); } });
reg.register({ id: 'test.fast', title: 'Fast', description: 'Instant.', phase: 1, mutates: false, input: { type: 'object' }, run: () => { order.push('fast'); } });
await Promise.all([reg.run('test.slow', {}), reg.run('test.fast', {})]);
check('queue: calls run in order, not interleaved', order.join(',') === 'slow,fast');

const list = reg.list();
check('list: no functions leak', list.every((x) => !('run' in x)) && JSON.stringify(list).length > 10);
check('list: has the fields a tool needs', list.every((x) => x.id && x.title && x.description && x.input && typeof x.mutates === 'boolean' && typeof x.phase === 'number'));
check('register: duplicate id is refused', (() => { try { reg.register(echo); return false; } catch { return true; } })());

import { readFileSync, readdirSync } from 'node:fs';
import { BUILT_PHASE, INVENTORY } from '../src/lib/automation/inventory.ts';

const dir = new URL('../src/lib/automation/', import.meta.url);
const actionFiles = readdirSync(dir).filter((f) => /^actions-.*\.ts$/.test(f));
const registered = new Set<string>();
for (const f of actionFiles) for (const m of readFileSync(new URL(f, dir), 'utf8').matchAll(/^\s*id: '([a-zA-Z]+\.[a-zA-Z]+)'/gm)) registered.add(m[1]);

const ribbon = readFileSync(new URL('../src/components/Ribbon.svelte', import.meta.url), 'utf8');
const ribbonLabels = [...new Set([...ribbon.matchAll(/label: '([^']+)'/g)].map((m) => m[1]))];
const known = new Set(INVENTORY.map((e) => e.label));
const missing = ribbonLabels.filter((l) => !known.has(l));
check(`inventory covers every ribbon label (${ribbonLabels.length})${missing.length ? ': missing ' + missing.join(', ') : ''}`, missing.length === 0);
const unbuilt = INVENTORY.filter((e) => e.phase <= BUILT_PHASE && !e.uiOnly && !(e.action && registered.has(e.action)));
check(`entries up to phase ${BUILT_PHASE} have a registered action or a uiOnly reason${unbuilt.length ? ': ' + unbuilt.map((e) => e.label).join(', ') : ''}`, unbuilt.length === 0);
const inInventory = new Set(INVENTORY.map((e) => e.action).filter(Boolean));
const orphan = [...registered].filter((id) => !inInventory.has(id));
check(`every registered action is in the inventory${orphan.length ? ': ' + orphan.join(', ') : ''}`, orphan.length === 0);
check('inventory labels are unique', known.size === INVENTORY.length);

console.log(failures ? `${failures} failed` : 'automation: all passed');
process.exit(failures ? 1 : 0);
