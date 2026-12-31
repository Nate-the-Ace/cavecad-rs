// What is picked when a trip, member or scan page joins a pick, and a list's Shift / Ctrl clicks (lib/pick-run.ts).
import { listClick, menuIds, runBetween, toggledPicks, type Pick, tapLetsGo } from '../src/lib/pick-run.ts';

let bad = false;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad = true;
    console.error('FAIL:', m);
  }
};
const P = (kind: string, id: string): Pick => ({ kind, id });
const txt = (l: Pick[] | null) => (l === null ? 'alone' : l.map((p) => `${p.kind}:${p.id}`).join());

ok(txt(toggledPicks([P('station', 'a')], 'leg', 'b')) === 'station:a,leg:b', 'survey things still mix');
ok(txt(toggledPicks([P('station', 'a'), P('scan', 's')], 'trip', 't1')) === 'trip:t1', 'a trip lets go of other kinds');
ok(txt(toggledPicks([P('trip', 't1')], 'trip', 't2')) === 'trip:t1,trip:t2', 'trips add among themselves');
ok(txt(toggledPicks([P('trip', 't1'), P('trip', 't2')], 'trip', 't1')) === 'trip:t2', 'and drop again');
ok(txt(toggledPicks([P('trip', 't1')], 'station', 'a')) === 'station:a', 'a station lets go of trips');
ok(txt(toggledPicks([P('member', 'm')], 'trip', 't1')) === 'trip:t1', 'members and trips do not mix');
ok(txt(toggledPicks([P('scanpage', 'p1')], 'scanpage', 'p2')) === 'scanpage:p1,scanpage:p2', 'scan pages add among themselves');
ok(toggledPicks([], 'halo', 'h') === null, 'a halo is picked alone');
ok(txt(toggledPicks([P('viewframe', 's|a')], 'viewframe', 's|b')) === 'viewframe:s|a,viewframe:s|b' && txt(toggledPicks([P('viewframe', 's|a')], 'sectiongrid', 'g')) === 'sectiongrid:g', 'frames add among themselves; a grid lets go of them');
ok(txt(toggledPicks([P('station', 'a')], 'sheet', 'x')) === 'sheet:x', 'a sheet lets go of other kinds');
ok(runBetween(['a', 'b', 'c', 'd'], 'b', 'd').join() === 'b,c,d' && runBetween(['a', 'b', 'c', 'd'], 'c', 'a').join() === 'a,b,c', 'a run either way');
ok(runBetween(['a', 'b'], 'x', 'b').join() === 'b' && runBetween(['a'], 'a', 'z').length === 0, 'no anchor: just the one; not in the list: nothing');
const order = ['a', 'b', 'c'];
ok(txt(listClick([P('trip', 'a')], 'trip', order, 'a', 'c', { shift: true, toggle: false })) === 'trip:a,trip:b,trip:c', 'Shift-click picks the run');
ok(txt(listClick([P('trip', 'a')], 'trip', order, 'a', 'c', { shift: false, toggle: true })) === 'trip:a,trip:c', 'Ctrl-click adds one');
ok(txt(listClick([P('trip', 'a'), P('trip', 'c')], 'trip', order, 'a', 'c', { shift: false, toggle: true })) === 'trip:a', 'Ctrl-click drops one');
ok(txt(listClick([P('trip', 'a'), P('trip', 'c')], 'trip', order, 'a', 'b', { shift: false, toggle: false })) === 'trip:b', 'a plain click picks one');

// what a right-click in a list acts on (the Scans panel's Hidden list)
ok(menuIds([P('scanpage', 'c'), P('scanpage', 'a')], 'scanpage', order, 'a').join() === 'a,c', 'right-click on a picked row: every picked row, in list order');
ok(menuIds([P('scanpage', 'a'), P('scanpage', 'b')], 'scanpage', order, 'c').join() === 'c', 'right-click on another row: that row alone');
ok(menuIds([P('scanpage', 'a'), P('scanpage', 'z')], 'scanpage', order, 'a').join() === 'a', 'a pick outside the list is left out');
ok(menuIds([P('trip', 'a'), P('trip', 'b')], 'scanpage', order, 'a').join() === 'a', 'another kind with the same id does not count');

// a layer row is picked only among layers (spec 2026-12-23-layers-design)
ok(txt(toggledPicks([P('station', 's'), P('layer', 'a')], 'layer', 'b')!) === 'layer:a,layer:b', 'Ctrl on a layer row keeps only layers');
ok(txt(toggledPicks([P('layer', 'a')], 'station', 's')!) === 'station:s', 'a station lets go of the layers');

// a tap away lets go of the selection on a touch screen
ok(tapLetsGo([], [P('station', 's')], 0), 'a tap on nothing lets go');
ok(tapLetsGo(['scan:a'], [P('station', 's')], 0), 'a tap on a scan alone lets go of a station');
ok(tapLetsGo(['scan:a'], [], 1), 'a tap on a scan alone lets go of a line');
ok(!tapLetsGo(['scan:a'], [], 0), 'with nothing selected a tap picks the scan');
ok(!tapLetsGo(['scan:b'], [P('scan', 'a')], 0), 'with a scan picked another joins it');
ok(!tapLetsGo(['station:s', 'scan:a'], [P('leg', 'l')], 0), 'a tap on a station does not let go');

if (bad) process.exit(1);
console.log('pick run ok');
