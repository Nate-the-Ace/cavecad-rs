// apps/web/src/lib/instrument/native-ble.ts
// The iPhone (and later Android) app's radio, reached over the `ble` capability of the native bridge
// (docs/NATIVE-BRIDGE.md). The host does the scanning, connecting and service discovery; this file presents the
// result through the neutral GATT types so the same plugins and `GattInstrument` run unchanged.

import { capability, type Capability } from '../native.ts';
import { GattInstrument, type DeviceRequest, type GattChar, type GattDevice, type GattLink, type GattOptions, type GattService, type GattTransport } from './gatt.ts';
import { defaultCatalog } from './plugins/index.ts';
import type { LinkEvents } from './types.ts';

interface Tree {
  deviceId: string;
  services: { uuid: string; chars: { uuid: string; props: string[] }[] }[];
}

const toHex = (b: Uint8Array) => Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');
// The contract sends compact hex; spaces are tolerated so `caveble.hex` output also parses.
const fromHex = (h: string) => Uint8Array.from(h.replace(/\s+/g, '').match(/../g) ?? [], (x) => parseInt(x, 16));

const WORDS: Record<string, string> = {
  permission: 'Bluetooth permission was refused. Allow Bluetooth for CaveCAD in Settings.',
  'location-off': 'Turn Location on: Android needs it to find Bluetooth devices.',
  'bluetooth-off': 'Bluetooth is off. Turn it on and try again.',
  unsupported: 'This device has no Bluetooth Low Energy.',
};

class NativeChar implements GattChar {
  readonly uuid: string;
  readonly props: string[];
  private readonly ble: Capability;
  private readonly deviceId: string;
  private readonly service: string;
  private readonly values: Map<string, (b: Uint8Array) => void>;
  constructor(ble: Capability, deviceId: string, service: string, uuid: string, props: string[], values: Map<string, (b: Uint8Array) => void>) {
    this.ble = ble;
    this.deviceId = deviceId;
    this.service = service;
    this.uuid = uuid;
    this.props = props;
    this.values = values;
  }
  async subscribe(cb: (b: Uint8Array) => void) {
    this.values.set(`${this.service}/${this.uuid}`, cb);
    await this.ble.call('subscribe', { deviceId: this.deviceId, service: this.service, char: this.uuid });
  }
  async read() {
    const r = await this.ble.call<{ hex: string }>('read', { deviceId: this.deviceId, service: this.service, char: this.uuid });
    return fromHex(r.hex);
  }
  async write(data: Uint8Array, withResponse: boolean) {
    await this.ble.call('write', { deviceId: this.deviceId, service: this.service, char: this.uuid, hex: toHex(data), response: withResponse });
  }
}

class NativeService implements GattService {
  readonly uuid: string;
  private readonly chars: NativeChar[];
  constructor(uuid: string, chars: NativeChar[]) {
    this.uuid = uuid;
    this.chars = chars;
  }
  async characteristics() {
    return this.chars;
  }
  async characteristic(uuid: string) {
    return this.chars.find((c) => c.uuid === uuid) ?? null;
  }
}

class NativeLink implements GattLink {
  private readonly list: NativeService[];
  constructor(list: NativeService[]) {
    this.list = list;
  }
  async services() {
    return this.list;
  }
  async service(uuid: string) {
    return this.list.find((s) => s.uuid === uuid) ?? null;
  }
}

class NativeDevice implements GattDevice {
  readonly name?: string;
  private readonly ble: Capability;
  private readonly id: string;
  private readonly values = new Map<string, (b: Uint8Array) => void>();
  private lost: (() => void) | null = null;
  private off: (() => void) | null = null;
  constructor(ble: Capability, id: string, name?: string) {
    this.ble = ble;
    this.id = id;
    this.name = name;
  }
  async connect() {
    const tree = await this.ble.call<Tree>('connect', { deviceId: this.id });
    this.off?.();
    this.off = this.ble.on((type, data) => {
      const d = data as { deviceId: string; service?: string; char?: string; hex?: string };
      if (d.deviceId !== this.id) return;
      if (type === 'value') this.values.get(`${d.service}/${d.char}`)?.(fromHex(d.hex ?? ''));
      else if (type === 'disconnected') this.lost?.();
    });
    return new NativeLink(tree.services.map((s) => new NativeService(s.uuid, s.chars.map((c) => new NativeChar(this.ble, this.id, s.uuid, c.uuid, c.props, this.values)))));
  }
  disconnect() {
    this.ble.send('disconnect', { deviceId: this.id });
    this.off?.();
    this.off = null;
  }
  onDisconnect(l: () => void) {
    this.lost = l;
  }
}

export const nativeTransport: GattTransport = {
  available: () => (capability('ble').available() ? null : 'Bluetooth is only available in the CaveCAD app.'),
  async request(r: DeviceRequest) {
    const ble = capability('ble');
    try {
      const picked = await ble.call<{ deviceId: string; name?: string } | null>('pick', r);
      return picked ? new NativeDevice(ble, picked.deviceId, picked.name) : null;
    } catch (e) {
      const code = e instanceof Error ? e.message : String(e);
      throw new Error(WORDS[code] ?? code);
    }
  },
};

export type NativeBleOptions = Omit<GattOptions, 'retryWaits'>;

/** The instrument over the host app's radio. */
export class NativeBleInstrument extends GattInstrument {
  constructor(events: LinkEvents, opts: NativeBleOptions) {
    super(nativeTransport, defaultCatalog, events, opts);
  }
}
