// node tools/cavecad-app-mcp/test.mjs   (a dev test build must be running; it changes the app and puts it back)
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { writeFileSync, readFileSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const srv = spawn('node', [new URL('./server.mjs', import.meta.url).pathname], { stdio: ['pipe', 'pipe', 'inherit'] });
const pend = new Map(); let id = 0;
createInterface({ input: srv.stdout }).on('line', (l) => { const m = JSON.parse(l); pend.get(m.id)?.(m); pend.delete(m.id); });
const rpc = (method, params) => new Promise((res) => { const i = ++id; pend.set(i, res); srv.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: i, method, params }) + '\n'); });
let pass = 0, fail = 0;
const call = async (name, args = {}) => { const r = await rpc('tools/call', { name, arguments: args }); const t = r.result?.content?.[0]?.text ?? JSON.stringify(r.error); let v; try { v = JSON.parse(t); } catch { v = t; } return { err: !!r.result?.isError || !!r.error, v, t }; };
const t = async (label, name, args, ok) => { const r = await call(name, args); const good = ok(r); good ? pass++ : fail++; console.log(`${good ? 'PASS' : 'FAIL'} ${label}\n     -> ${r.t.slice(0, 160).replace(/\n/g, ' ')}`); return r; };

await rpc('initialize', { protocolVersion: '2024-11-05', capabilities: {}, clientInfo: { name: 't', version: '0' } });
const list = await rpc('tools/list', {});
const names = list.result.tools.map((x) => x.name);
const need = ['shelf_list', 'shelf_open', 'shelf_openSample', 'shelf_show', 'shelf_close', 'shelf_remove', 'cave_new', 'cave_save', 'cave_openFile', 'cave_import', 'cave_export', 'cave_close', 'history_undo', 'history_redo', 'state_describe', 'settings_get', 'settings_set', 'app_gate', 'app_acceptPolicy', 'app_startTour', 'app_skipTour'].map((n) => 'cavecad_' + n);
const miss = need.filter((n) => !names.includes(n));
(miss.length ? fail++ : pass++, console.log(`${miss.length ? 'FAIL' : 'PASS'} tools/list has every phase-1 action${miss.length ? ': missing ' + miss.join(', ') : ''}`));

// remember what to put back
await t('unknown tool says so', 'cavecad_nope', {}, (r) => r.err);
const keys = await call('cavecad_app_eval', { code: `return {p: localStorage.getItem('cavecad.policy'), l: localStorage.getItem('cavecad.landed'), t: localStorage.getItem('cavecad.tour'), n: localStorage.getItem('cavecad.name'), u: localStorage.getItem('cavecad.units')}` });
const saved = keys.v;

// first run: guard
await call('cavecad_app_eval', { code: `localStorage.removeItem('cavecad.policy'); location.reload(); return 1` });
await new Promise((r) => setTimeout(r, 6000));
await t('state_describe works behind the gate', 'cavecad_state_describe', {}, (r) => !r.err && r.v.privacyGate === true);
await t('a mutating action is refused behind the gate', 'cavecad_shelf_show', {}, (r) => r.err && /privacy gate/i.test(r.t));
await t('app_acceptPolicy works behind the gate', 'cavecad_app_acceptPolicy', {}, (r) => !r.err && r.v.needed === false);
await call('cavecad_app_eval', { code: `localStorage.setItem('cavecad.landed','1'); localStorage.setItem('cavecad.tour','1'); location.reload(); return 1` });
await new Promise((r) => setTimeout(r, 6000));

// shelf
const idsBefore = new Set(((await call('cavecad_shelf_list')).v.caves ?? []).map((c) => c.id));
const shelf = await t('shelf_list', 'cavecad_shelf_list', {}, (r) => !r.err && Array.isArray(r.v.caves) && r.v.samples.length >= 4);
await t('shelf_openSample bad id', 'cavecad_shelf_openSample', { id: 'nope' }, (r) => r.err && /one of/.test(r.t));
await t('shelf_openSample pitfall', 'cavecad_shelf_openSample', { id: 'pitfall', discard: true }, (r) => !r.err && r.v.summary.stations === 71);
await t('state_describe after open', 'cavecad_state_describe', {}, (r) => !r.err && /Pitfall/.test(r.v.cave.name) && r.v.shelfOpen === false);
await t('shelf_open unknown id', 'cavecad_shelf_open', { id: 'does-not-exist', discard: true }, (r) => r.err);
await t('shelf_show', 'cavecad_shelf_show', {}, (r) => !r.err && r.v.open === true);
await t('shelf_close', 'cavecad_shelf_close', {}, (r) => !r.err && r.v.open === false);

// cave: export, new, save, undo guard, import/open round trip, close
const dir = mkdtempSync(join(tmpdir(), 'cc-auto-'));
await t('cave_export list', 'cavecad_cave_export', { format: 'list' }, (r) => !r.err && r.v.formats.includes('dxf'));
await t('cave_export dxf inline', 'cavecad_cave_export', { format: 'dxf' }, (r) => !r.err && r.v.file.data.length > 100);
const out = join(dir, 'pitfall.cavecad');
await t('cave_export cavecad saveTo', 'cavecad_cave_export', { format: 'cavecad', saveTo: out }, (r) => !r.err && r.v.file.savedTo === out && readFileSync(out).length > 1000);
await t('cave_export bad format', 'cavecad_cave_export', { format: 'nope' }, (r) => r.err);
await t('cave_new', 'cavecad_cave_new', { name: 'Automation Test Cave', unit: 'm', discard: true }, (r) => !r.err && r.v.summary.name === 'Automation Test Cave');
await t('cave_new bad unit', 'cavecad_cave_new', { name: 'x', unit: 'yd' }, (r) => r.err);
await t('cave_save', 'cavecad_cave_save', {}, (r) => !r.err);
await t('cave_openFile loadFrom round trip', 'cavecad_cave_openFile', { loadFrom: out, discard: true }, (r) => !r.err && r.v.summary?.stations === 71);
await t('history_undo needs a scope', 'cavecad_history_undo', {}, (r) => r.err && /scope/.test(r.t));
await t('history_undo map', 'cavecad_history_undo', { scope: 'map' }, (r) => !r.err && typeof r.v.changed === 'boolean');
await t('history_redo notebook', 'cavecad_history_redo', { scope: 'notebook' }, (r) => !r.err && typeof r.v.changed === 'boolean');
await t('cave_close', 'cavecad_cave_close', {}, (r) => !r.err);
await t('cave_save with no cave', 'cavecad_cave_save', {}, (r) => r.err && /No cave/.test(r.t));
await t('cave_export with no cave', 'cavecad_cave_export', { format: 'dxf' }, (r) => r.err && /No cave/.test(r.t));

// settings
await t('settings_set imperial', 'cavecad_settings_set', { units: 'imperial' }, (r) => !r.err && r.v.units === 'imperial');
await t('settings_get', 'cavecad_settings_get', {}, (r) => !r.err && r.v.units === 'imperial');
await t('settings_set bad value', 'cavecad_settings_set', { units: 'furlongs' }, (r) => r.err);
await t('settings_set unknown field', 'cavecad_settings_set', { colour: 'red' }, (r) => r.err);

// tour
await t('app_startTour', 'cavecad_app_startTour', {}, (r) => !r.err && r.v.active === true);
await t('app_gate shows the tour', 'cavecad_app_gate', {}, (r) => !r.err && r.v.tutorial?.step === 1);
await t('a mutating action is refused during the tour', 'cavecad_shelf_close', {}, (r) => r.err && /tutorial/i.test(r.t));
await t('app_skipTour', 'cavecad_app_skipTour', {}, (r) => !r.err && r.v.active === false);

// the test's own caves go again: only records that were not on the shelf before it started
const after = (await call('cavecad_shelf_list')).v.caves ?? [];
await call('cavecad_cave_close');
for (const c of after.filter((x) => !idsBefore.has(x.id))) await t(`shelf_remove cleans up ${c.name}`, 'cavecad_shelf_remove', { id: c.id, name: c.name }, (r) => !r.err && r.v.removed === c.id);
await t('shelf_remove wrong name is refused', 'cavecad_shelf_remove', { id: idsBefore.values().next().value ?? 'x', name: 'not the name' }, (r) => r.err);
await t('shelf_remove unknown id', 'cavecad_shelf_remove', { id: 'nope', name: 'x' }, (r) => r.err && /not on this shelf/.test(r.t));
const left = ((await call('cavecad_shelf_list')).v.caves ?? []).map((c) => c.id);
await t('the shelf is as it was before the test', 'cavecad_shelf_list', {}, () => left.length === idsBefore.size && left.every((i) => idsBefore.has(i)));

// put everything back
await call('cavecad_settings_set', { units: saved.u === 'imperial' ? 'imperial' : 'metric' });
await call('cavecad_app_eval', { code: `const s=${JSON.stringify(saved)}; for (const [k,v] of [['cavecad.policy',s.p],['cavecad.landed',s.l],['cavecad.tour',s.t],['cavecad.name',s.n]]) v===null?localStorage.removeItem(k):localStorage.setItem(k,v); return 1` });
console.log(`\n${pass} passed, ${fail} failed`);
srv.kill(); process.exit(fail ? 1 : 0);
