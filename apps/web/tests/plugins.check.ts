// apps/web/tests/plugins.check.ts
import { ALL_SERVICES, defaultCatalog } from '../src/lib/instrument/plugins/index.ts';
import { X1_SERVICE } from '../src/lib/instrument/cavway.ts';
import { CAVE_BLE_SERVICE } from '../src/lib/instrument/caveble.ts';
import { BATTERY_SERVICE, BRIC_CONTROL_SERVICE, BRIC_MEASURE_SERVICE, DEVICE_INFO_SERVICE } from '../src/lib/instrument/bric.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

ok(same(defaultCatalog.registry.list().map((p) => p.id), ['x1', 'sap5', 'sap6', 'bric', 'nus']), 'registry ids x1,sap5,sap6,bric,nus');
ok(same(defaultCatalog.identify('CavwayX1-1', []), { id: 'x1', label: 'Cavway X1' }), 'CavwayX1 is x1');
ok(same(defaultCatalog.identify('DistoXBLE-1', []), { unsupported: 'DistoX BLE' }), 'DistoXBLE is unsupported');
const nus = defaultCatalog.identify('foo', [X1_SERVICE]);
ok(!!nus && 'id' in nus && nus.id === 'nus', 'unknown name on Nordic UART is nus');
ok(defaultCatalog.identify('foo', []) === null, 'unknown name, no services is null');
ok(same(ALL_SERVICES, [X1_SERVICE, CAVE_BLE_SERVICE, BRIC_MEASURE_SERVICE, BRIC_CONTROL_SERVICE, BATTERY_SERVICE, DEVICE_INFO_SERVICE]) && ALL_SERVICES.length === 6, 'ALL_SERVICES has the six services');

if (bad) { console.log(`${bad} failed`); process.exit(1); }
console.log('plugins ok');
