// Integration test for the typed actions, run ONE STEP AT A TIME so each can be looked at (with a screenshot of the window):
//   node tools/cavecad-app-mcp/test.mjs list                 the numbered steps
//   node tools/cavecad-app-mcp/test.mjs run N [shotsDir]     runs step N, prints PASS/FAIL and the result, saves NN-label.png
//   node tools/cavecad-app-mcp/test.mjs all                  runs every step in order (no screenshots)
// A dev test build must be running. Steps build on each other (the app keeps the state); what they remember between runs
// is in a small JSON file (CAVECAD_TEST_STATE, default in the temp folder). The last steps put the app back as found and
// remove every cave the test made.
import { spawn, execFileSync } from 'node:child_process';
import { createInterface } from 'node:readline';
import { readFileSync, writeFileSync, mkdtempSync, existsSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';

const STATE_FILE = process.env.CAVECAD_TEST_STATE || join(tmpdir(), 'cavecad-mcp-test-state.json');
const loadState = () => (existsSync(STATE_FILE) ? JSON.parse(readFileSync(STATE_FILE, 'utf8')) : {});
const saveState = (s) => writeFileSync(STATE_FILE, JSON.stringify(s));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

let srv, pend, nextId;
function startServer() {
  srv = spawn('node', [new URL('./server.mjs', import.meta.url).pathname], { stdio: ['pipe', 'pipe', 'inherit'] });
  pend = new Map();
  nextId = 0;
  createInterface({ input: srv.stdout }).on('line', (l) => { const m = JSON.parse(l); pend.get(m.id)?.(m); pend.delete(m.id); });
}
const rpc = (method, params) => new Promise((res) => { const i = ++nextId; pend.set(i, res); srv.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: i, method, params }) + '\n'); });
async function call(name, args = {}) {
  const r = await rpc('tools/call', { name, arguments: args });
  const t = r.result?.content?.[0]?.text ?? JSON.stringify(r.error);
  let v; try { v = JSON.parse(t); } catch { v = t; }
  return { err: !!r.result?.isError || !!r.error, v, t };
}
const evalPage = (code) => call('cavecad_app_eval', { code, timeoutMs: 20000 });

/** One step: a label, what it does (shown to the person), and run(state) -> { ok, shown }. */
const step = (label, what, run) => ({ label, what, run });
const expect = (label, what, tool, args, ok) =>
  step(label, what, async (st) => {
    const a = typeof args === 'function' ? args(st) : args;
    const r = await call(tool, a);
    return { ok: !!ok(r, st), shown: `${tool} ${JSON.stringify(a).slice(0, 200)}\n-> ${r.t.slice(0, 600)}` };
  });
const TEMP_KEYS = "[['p','cavecad.policy'],['l','cavecad.landed'],['t','cavecad.tour'],['n','cavecad.name'],['u','cavecad.units']]";

const STEPS = [
  step('setup-first-run', "Remember the app's stored settings, then clear the privacy-policy acceptance and reload, so the first-run gate is showing.", async (st) => {
    const k = await evalPage(`const o={};for(const [a,key] of ${TEMP_KEYS})o[a]=localStorage.getItem(key);return o`);
    st.saved = k.v;
    await evalPage(`localStorage.removeItem('cavecad.policy'); location.reload(); return 1`);
    await sleep(6000);
    return { ok: !k.err, shown: `remembered ${JSON.stringify(k.v)}` };
  }),
  step('tools-list', 'tools/list contains every phase-1 action as a tool.', async () => {
    const list = await rpc('tools/list', {});
    const names = list.result.tools.map((x) => x.name);
    const need = ['shelf_list', 'shelf_open', 'shelf_openSample', 'shelf_show', 'shelf_close', 'shelf_remove', 'cave_new', 'cave_save', 'cave_openFile', 'cave_import', 'cave_export', 'cave_close', 'history_undo', 'history_redo', 'state_describe', 'settings_get', 'settings_set', 'app_gate', 'app_acceptPolicy', 'app_startTour', 'app_skipTour'].map((n) => 'cavecad_' + n);
    const miss = need.filter((n) => !names.includes(n));
    return { ok: !miss.length, shown: `${names.length} tools${miss.length ? '; missing ' + miss.join(', ') : ''}` };
  }),
  step('unknown-tool', 'A tool that does not exist says so.', async () => {
    const r = await call('cavecad_nope', {});
    return { ok: r.err, shown: r.t };
  }),
  expect('state-behind-gate', 'state.describe works while the privacy gate is up (it reports privacyGate: true).', 'cavecad_state_describe', {}, (r) => !r.err && r.v.privacyGate === true),
  expect('refused-behind-gate', 'A changing action (shelf.show) is refused while the gate is up.', 'cavecad_shelf_show', {}, (r) => r.err && /privacy gate/i.test(r.t)),
  expect('accept-policy', 'app.acceptPolicy accepts the policy (as a test would), so the gate goes away.', 'cavecad_app_acceptPolicy', {}, (r) => !r.err && r.v.needed === false),
  step('setup-skip-landing', 'Mark the landing and tutorial as seen and reload, so only the app and the shelf show.', async () => {
    await evalPage(`localStorage.setItem('cavecad.landed','1'); localStorage.setItem('cavecad.tour','1'); location.reload(); return 1`);
    await sleep(6000);
    return { ok: true, shown: 'reloaded' };
  }),
  step('shelf-list', 'shelf.list gives the caves on the shelf and the four samples (and remembers the shelf as it was, for the cleanup).', async (st) => {
    const r = await call('cavecad_shelf_list');
    st.idsBefore = (r.v.caves ?? []).map((c) => c.id);
    return { ok: !r.err && Array.isArray(r.v.caves) && r.v.samples.length >= 4, shown: `${r.v.caves?.length} caves on the shelf, samples: ${r.v.samples?.map((s) => s.id).join(', ')}` };
  }),
  expect('open-sample-bad-id', 'shelf.openSample with an id that is not a sample is refused with the list of valid ids.', 'cavecad_shelf_openSample', { id: 'nope' }, (r) => r.err && /one of/.test(r.t)),
  expect('open-sample', 'shelf.openSample opens Pitfall Cave (71 stations) and puts the shelf away.', 'cavecad_shelf_openSample', { id: 'pitfall', discard: true }, (r) => !r.err && r.v.summary.stations === 71),
  expect('state-after-open', 'state.describe now shows Pitfall Cave as the open cave, shelf closed.', 'cavecad_state_describe', {}, (r) => !r.err && /Pitfall/.test(r.v.cave.name) && r.v.shelfOpen === false),
  expect('open-unknown-id', 'shelf.open with an id that is not on the shelf says so.', 'cavecad_shelf_open', { id: 'does-not-exist', discard: true }, (r) => r.err),
  expect('shelf-show', 'shelf.show brings the Cave Shelf up.', 'cavecad_shelf_show', {}, (r) => !r.err && r.v.open === true),
  expect('shelf-close', 'shelf.close puts it away again.', 'cavecad_shelf_close', {}, (r) => !r.err && r.v.open === false),
  expect('export-list', 'cave.export with format "list" names every export format.', 'cavecad_cave_export', { format: 'list' }, (r) => !r.err && r.v.formats.includes('dxf')),
  expect('export-dxf', 'cave.export dxf returns the drawing as DXF text.', 'cavecad_cave_export', { format: 'dxf' }, (r) => !r.err && r.v.file.data.length > 100),
  step('export-cavecad-file', 'cave.export cavecad with saveTo writes the cave file to disk (the MCP server writes it).', async (st) => {
    st.dir = st.dir || mkdtempSync(join(tmpdir(), 'cc-auto-'));
    st.out = join(st.dir, 'pitfall.cavecad');
    const r = await call('cavecad_cave_export', { format: 'cavecad', saveTo: st.out });
    const size = existsSync(st.out) ? readFileSync(st.out).length : 0;
    return { ok: !r.err && r.v.file.savedTo === st.out && size > 1000, shown: `wrote ${st.out}, ${size} bytes` };
  }),
  expect('export-bad-format', 'cave.export with a format that does not exist is refused.', 'cavecad_cave_export', { format: 'nope' }, (r) => r.err),
  expect('new-cave', 'cave.new makes an empty cave called "Automation Test Cave" (metres).', 'cavecad_cave_new', { name: 'Automation Test Cave', unit: 'm', discard: true }, (r) => !r.err && r.v.summary.name === 'Automation Test Cave'),
  expect('new-cave-bad-unit', 'cave.new with a unit that is not ft or m is refused.', 'cavecad_cave_new', { name: 'x', unit: 'yd' }, (r) => r.err),
  expect('save', 'cave.save keeps the open cave on the shelf.', 'cavecad_cave_save', {}, (r) => !r.err),
  step('open-file', 'cave.openFile with loadFrom opens the Pitfall file written earlier (a round trip).', async (st) => {
    const r = await call('cavecad_cave_openFile', { loadFrom: st.out, discard: true });
    return { ok: !r.err && r.v.summary?.stations === 71, shown: r.t.slice(0, 500) };
  }),
  expect('undo-needs-scope', 'history.undo with no scope is refused: undo is always per panel.', 'cavecad_history_undo', {}, (r) => r.err && /scope/.test(r.t)),
  expect('undo-map', 'history.undo for the map scope answers whether anything changed (nothing to undo here).', 'cavecad_history_undo', { scope: 'map' }, (r) => !r.err && typeof r.v.changed === 'boolean'),
  expect('redo-notebook', 'history.redo for the notebook scope answers the same way.', 'cavecad_history_redo', { scope: 'notebook' }, (r) => !r.err && typeof r.v.changed === 'boolean'),
  expect('close-cave', 'cave.close puts the open cave away.', 'cavecad_cave_close', {}, (r) => !r.err),
  expect('save-no-cave', 'cave.save with no cave open says so.', 'cavecad_cave_save', {}, (r) => r.err && /No cave/.test(r.t)),
  expect('export-no-cave', 'cave.export with no cave open says so.', 'cavecad_cave_export', { format: 'dxf' }, (r) => r.err && /No cave/.test(r.t)),
  expect('settings-imperial', 'settings.set switches the display units to imperial.', 'cavecad_settings_set', { units: 'imperial' }, (r) => !r.err && r.v.units === 'imperial'),
  expect('settings-get', 'settings.get reads them back.', 'cavecad_settings_get', {}, (r) => !r.err && r.v.units === 'imperial'),
  expect('settings-bad-value', 'settings.set with a units value that does not exist is refused.', 'cavecad_settings_set', { units: 'furlongs' }, (r) => r.err),
  expect('settings-unknown-field', 'settings.set with an input it does not have is refused.', 'cavecad_settings_set', { colour: 'red' }, (r) => r.err),
  expect('start-tour', 'app.startTour starts the tutorial at step 1.', 'cavecad_app_startTour', {}, (r) => !r.err && r.v.active === true),
  expect('gate-shows-tour', 'app.gate reports the tutorial step.', 'cavecad_app_gate', {}, (r) => !r.err && r.v.tutorial?.step === 1),
  expect('refused-during-tour', 'A changing action (shelf.close) is refused while the tutorial runs.', 'cavecad_shelf_close', {}, (r) => r.err && /tutorial/i.test(r.t)),
  expect('skip-tour', 'app.skipTour ends the tutorial.', 'cavecad_app_skipTour', {}, (r) => !r.err && r.v.active === false),
  step('cleanup-remove-test-caves', 'shelf.remove removes every cave this test made (only ones not on the shelf when it started), one by one.', async (st) => {
    const after = (await call('cavecad_shelf_list')).v.caves ?? [];
    const mine = after.filter((c) => !(st.idsBefore ?? []).includes(c.id));
    const out = [];
    for (const c of mine) {
      const r = await call('cavecad_shelf_remove', { id: c.id, name: c.name });
      out.push(`${c.name}: ${r.err ? r.t : 'removed'}`);
      if (r.err) return { ok: false, shown: out.join('\n') };
    }
    return { ok: true, shown: out.length ? out.join('\n') : 'nothing to remove' };
  }),
  expect('remove-wrong-name', "shelf.remove with the wrong name is refused (it asks for the cave's name, like the shelf does).", 'cavecad_shelf_remove', (st) => ({ id: (st.idsBefore ?? ['x'])[0], name: 'not the name' }), (r) => r.err),
  expect('remove-unknown-id', 'shelf.remove with an unknown id says so.', 'cavecad_shelf_remove', { id: 'nope', name: 'x' }, (r) => r.err && /not on this shelf/.test(r.t)),
  step('shelf-as-before', 'The shelf is exactly as it was before the test.', async (st) => {
    const now = ((await call('cavecad_shelf_list')).v.caves ?? []).map((c) => c.id);
    const same = now.length === (st.idsBefore ?? []).length && now.every((i) => st.idsBefore.includes(i));
    return { ok: same, shown: `${now.length} caves now, ${(st.idsBefore ?? []).length} before` };
  }),
  step('restore-settings', 'Put the units, name and first-run flags back as they were found, and reload.', async (st) => {
    await call('cavecad_settings_set', { units: st.saved?.u === 'imperial' ? 'imperial' : 'metric' });
    await evalPage(`const s=${JSON.stringify(st.saved ?? {})}; for (const [a,key] of ${TEMP_KEYS}) s[a]==null?localStorage.removeItem(key):localStorage.setItem(key,s[a]); location.reload(); return 1`);
    await sleep(5000);
    return { ok: true, shown: 'restored ' + JSON.stringify(st.saved) };
  }),
];

/** A PNG of the CaveCAD window with the system's screencapture (the page cannot take one itself). */
function shoot(file) {
  mkdirSync(dirname(file), { recursive: true });
  const swift = '/tmp/cavecad-winid.swift';
  writeFileSync(swift, `import CoreGraphics
import Foundation
let ws = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
var best = 0; var area = 0.0
for w in ws {
  let owner = (w[kCGWindowOwnerName as String] as? String) ?? ""
  if !owner.lowercased().contains("cavecad") { continue }
  let b = w[kCGWindowBounds as String] as! [String: Any]
  let a = (b["Width"] as! Double) * (b["Height"] as! Double)
  if a > area { area = a; best = w[kCGWindowNumber as String] as! Int }
}
print(best)
`);
  const id = execFileSync('swift', [swift], { encoding: 'utf8' }).trim();
  if (!id || id === '0') throw new Error('no CaveCAD window on screen');
  execFileSync('/usr/sbin/screencapture', ['-x', '-o', '-l', id, file]);
}

const [cmd, arg, shotsDir = join(tmpdir(), 'cavecad-mcp-shots')] = process.argv.slice(2);
if (cmd === 'list' || !cmd) {
  STEPS.forEach((s, i) => console.log(`${String(i + 1).padStart(2)}. ${s.label}: ${s.what}`));
  process.exit(0);
}
startServer();
await rpc('initialize', { protocolVersion: '2024-11-05', capabilities: {}, clientInfo: { name: 't', version: '0' } });
let fail = 0;
const runOne = async (i, shots) => {
  const s = STEPS[i];
  if (!s) { console.log(`no step ${i + 1}`); fail++; return; }
  const st = loadState();
  let r;
  try { r = await s.run(st); } catch (e) { r = { ok: false, shown: String(e?.message ?? e) }; }
  saveState(st);
  console.log(`${r.ok ? 'PASS' : 'FAIL'} ${i + 1}/${STEPS.length} ${s.label}\n  what: ${s.what}\n  ${r.shown.replace(/\n/g, '\n  ')}`);
  if (!r.ok) fail++;
  if (shots) {
    const f = join(shotsDir, `${String(i + 1).padStart(2, '0')}-${s.label}.png`);
    await sleep(700);
    try { shoot(f); console.log(`  screenshot: ${f}`); } catch (e) { console.log(`  screenshot failed: ${e.message}`); }
  }
};
if (cmd === 'run') await runOne(Number(arg) - 1, true);
else if (cmd === 'all') { writeFileSync(STATE_FILE, '{}'); for (let i = 0; i < STEPS.length; i++) await runOne(i, false); console.log(`\n${STEPS.length - fail} passed, ${fail} failed`); }
else console.log('usage: test.mjs list | run N [shotsDir] | all');
srv.kill();
process.exit(fail ? 1 : 0);
