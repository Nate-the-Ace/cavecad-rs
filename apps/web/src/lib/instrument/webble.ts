// apps/web/src/lib/instrument/webble.ts
// Web Bluetooth transport. Chromium browsers have it, and so does Bluefy on an iPad; Safari does not. This file is
// only the radio: finding a device in the browser's chooser and presenting its services and characteristics through
// the neutral GATT types. Which instrument it is, and how to talk to it, is the plugins' business (plugins/) and
// the connect/reconnect/write-queue logic is `gatt.ts`'s, shared with the iPhone app's native transport.

import { GattInstrument, type DeviceRequest, type GattChar, type GattDevice, type GattLink, type GattOptions, type GattService, type GattTransport } from './gatt.ts';
import { ALL_SERVICES, defaultCatalog } from './plugins/index.ts';
import type { LinkEvents } from './types.ts';

export { ALL_SERVICES };

// The Web Bluetooth types are not in the DOM lib this project builds against: only what is used.
interface Gatt {
  connected: boolean;
  connect(): Promise<Gatt>;
  disconnect(): void;
  getPrimaryServices(): Promise<WebService[]>;
  getPrimaryService(uuid: string): Promise<WebService>;
}
interface WebService {
  uuid: string;
  getCharacteristics(): Promise<WebChar[]>;
  getCharacteristic(uuid: string): Promise<WebChar>;
}
interface WebChar {
  uuid: string;
  value?: DataView;
  properties: { notify: boolean; indicate: boolean; read: boolean; write?: boolean; writeWithoutResponse?: boolean };
  startNotifications(): Promise<WebChar>;
  readValue(): Promise<DataView>;
  writeValueWithoutResponse?(v: ArrayBufferView): Promise<void>;
  writeValue(v: ArrayBufferView): Promise<void>;
  addEventListener(type: 'characteristicvaluechanged', l: (e: Event) => void): void;
}
interface BtDevice {
  name?: string;
  gatt?: Gatt;
  addEventListener(type: 'gattserverdisconnected', l: () => void): void;
}
interface BtApi {
  requestDevice(o: unknown): Promise<BtDevice>;
}

const api = (): BtApi | undefined => (navigator as unknown as { bluetooth?: BtApi }).bluetooth;

/** True when this browser can talk to Bluetooth devices from a page. */
export const webBluetoothAvailable = (): boolean => api() !== undefined;

const bytesOf = (v: DataView) => new Uint8Array(v.buffer, v.byteOffset, v.byteLength);

class WebGattChar implements GattChar {
  readonly uuid: string;
  readonly props: string[];
  private readonly c: WebChar;
  constructor(c: WebChar) {
    this.c = c;
    this.uuid = c.uuid;
    this.props = Object.entries(c.properties).filter(([, on]) => on).map(([k]) => k);
  }
  async subscribe(cb: (bytes: Uint8Array) => void) {
    this.c.addEventListener('characteristicvaluechanged', (e) => {
      const v = (e.target as unknown as WebChar).value;
      if (v) cb(bytesOf(v));
    });
    await this.c.startNotifications(); // these may indicate; the browser enables whichever the instrument offers
  }
  async read() {
    return bytesOf(await this.c.readValue());
  }
  async write(data: Uint8Array, withResponse: boolean) {
    if (!withResponse && this.c.writeValueWithoutResponse) await this.c.writeValueWithoutResponse(data);
    else await this.c.writeValue(data);
  }
}
class WebGattService implements GattService {
  readonly uuid: string;
  private readonly s: WebService;
  constructor(s: WebService) {
    this.s = s;
    this.uuid = s.uuid;
  }
  async characteristics() {
    return (await this.s.getCharacteristics()).map((c) => new WebGattChar(c));
  }
  async characteristic(uuid: string) {
    try {
      return new WebGattChar(await this.s.getCharacteristic(uuid));
    } catch {
      return null;
    }
  }
}
class WebGattLink implements GattLink {
  private readonly g: Gatt;
  constructor(g: Gatt) {
    this.g = g;
  }
  async services() {
    return (await this.g.getPrimaryServices()).map((s) => new WebGattService(s));
  }
  async service(uuid: string) {
    try {
      return new WebGattService(await this.g.getPrimaryService(uuid));
    } catch {
      return null;
    }
  }
}
class WebGattDevice implements GattDevice {
  readonly name?: string;
  private readonly d: BtDevice;
  constructor(d: BtDevice) {
    this.d = d;
    this.name = d.name;
  }
  async connect() {
    return new WebGattLink(await this.d.gatt!.connect());
  }
  disconnect() {
    this.d.gatt?.disconnect();
  }
  onDisconnect(l: () => void) {
    this.d.addEventListener('gattserverdisconnected', l);
  }
}

export const webTransport: GattTransport = {
  available: () => (api() ? null : 'This browser has no Web Bluetooth. On an iPad, open CaveCAD in the Bluefy browser.'),
  async request(r: DeviceRequest) {
    try {
      const chooser = r.anyDevice
        ? { acceptAllDevices: true, optionalServices: r.reach }
        : { filters: [...r.namePrefixes.map((namePrefix) => ({ namePrefix })), ...r.filterServices.map((s) => ({ services: [s] }))], optionalServices: r.reach };
      return new WebGattDevice(await api()!.requestDevice(chooser));
    } catch (e) {
      // The person closing the chooser is not an error worth shouting about.
      const msg = e instanceof Error ? e.message : String(e);
      if (/cancel|chosen/i.test(msg)) return null;
      throw e;
    }
  },
};

export type WebBleOptions = Omit<GattOptions, 'retryWaits'>;

/** The Web Bluetooth instrument: the shared connect logic over the browser's radio. */
export class WebBleInstrument extends GattInstrument {
  constructor(events: LinkEvents, opts: WebBleOptions) {
    super(webTransport, defaultCatalog, events, opts);
  }
}
