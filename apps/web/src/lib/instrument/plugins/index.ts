// apps/web/src/lib/instrument/plugins/index.ts
// The instruments this build knows. Adding an instrument is: write a plugin beside these, add a name row to
// `identify.ts` if it advertises a recognisable name, and register it below. The core (gatt.ts) names none.
import { Registry } from '../../plugin.ts';
import { CAVE_BLE_SERVICE } from '../caveble.ts';
import { X1_SERVICE } from '../cavway.ts';
import { BATTERY_SERVICE, BRIC_CONTROL_SERVICE, BRIC_MEASURE_SERVICE, DEVICE_INFO_SERVICE } from '../bric.ts';
import { NAMES, hasNordicUart, identify } from '../identify.ts';
import type { GattOptions, InstrumentCatalog, InstrumentPlugin } from '../gatt.ts';
import { bricPlugin } from './bric.ts';
import { nordicPlugin } from './nordic.ts';
import { sap5Plugin } from './sap5.ts';
import { sap6Plugin } from './sap6.ts';
import { x1Plugin } from './x1.ts';

/** Every service the supported instruments use. A browser only lets a page reach services it named when asking, so all of them are named. */
export const ALL_SERVICES = [X1_SERVICE, CAVE_BLE_SERVICE, BRIC_MEASURE_SERVICE, BRIC_CONTROL_SERVICE, BATTERY_SERVICE, DEVICE_INFO_SERVICE];

export const instruments = new Registry<InstrumentPlugin>('instruments', 1);
for (const p of [x1Plugin, sap5Plugin, sap6Plugin, bricPlugin, nordicPlugin]) instruments.register(p);

export const defaultCatalog: InstrumentCatalog = {
  registry: instruments,
  request: (o: GattOptions) => ({
    anyDevice: o.mode === 'capture' || !!o.anyDevice,
    namePrefixes: NAMES.map((n) => n.prefix),
    filterServices: [CAVE_BLE_SERVICE, BRIC_MEASURE_SERVICE],
    reach: [...ALL_SERVICES, ...(o.services ?? [])],
  }),
  identify(name, serviceUuids) {
    const found = identify(name, serviceUuids);
    if (found) return found.kind === 'unsupported' ? { unsupported: found.label } : { id: found.kind, label: found.label };
    return hasNordicUart(serviceUuids) ? { id: 'nus', label: 'Nordic UART instrument' } : null;
  },
};
