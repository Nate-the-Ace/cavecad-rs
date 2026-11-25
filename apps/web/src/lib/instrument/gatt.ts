// apps/web/src/lib/instrument/gatt.ts
// Everything about reaching a Bluetooth instrument that does not depend on WHICH instrument or HOW the
// radio is reached. Two things plug in: a GattTransport (Web Bluetooth in a browser, the host app's
// native bridge in the iPhone/Android app) and instrument plugins (one per device family; see plugins/).
// This file names no instrument.

import { hex } from './caveble.ts';
import type { Registry } from '../plugin.ts';
import type { Plugin } from '../plugin.ts';
import type { Instrument, LinkEvents } from './types.ts';

// ---- the radio, as seen from here ----

export interface GattChar {
  readonly uuid: string;
  /** What it can do, from `read`, `write`, `writeNoResponse`, `notify`, `indicate`. */
  readonly props: string[];
  /** Turns notifications on and calls `cb` with each value. */
  subscribe(cb: (bytes: Uint8Array) => void): Promise<void>;
  read(): Promise<Uint8Array>;
  write(data: Uint8Array, withResponse: boolean): Promise<void>;
}
export interface GattService {
  readonly uuid: string;
  characteristics(): Promise<GattChar[]>;
  characteristic(uuid: string): Promise<GattChar | null>;
}
export interface GattLink {
  services(): Promise<GattService[]>;
  service(uuid: string): Promise<GattService | null>;
}
export interface GattDevice {
  readonly name?: string;
  connect(): Promise<GattLink>;
  disconnect(): void;
  onDisconnect(listener: () => void): void;
}
/** What the chooser is asked to show. The transport turns it into its own kind of request. */
export interface DeviceRequest {
  anyDevice: boolean;
  namePrefixes: string[];
  filterServices: string[];
  /** Every service the page may reach (a browser only allows ones named up front). */
  reach: string[];
}
export interface GattTransport {
  /** `null` when this transport can work, otherwise what to tell the person. */
  available(): string | null;
  /** Lets the person pick a device. `null` when they cancel; throws on a real failure. */
  request(r: DeviceRequest): Promise<GattDevice | null>;
}

// ---- instrument plugins ----

export interface WriterSlot {
  /** Which characteristic commands and acknowledgements go to, and whether it wants a response. */
  use(c: GattChar | null, withResponse?: boolean): void;
}
export interface PluginEnv {
  events: LinkEvents;
  /** Queues a write to the writer set with `slot.use`. */
  write(bytes: Uint8Array): void;
  /** Narrows what the instrument is once a driver learns more than the connection could say. */
  setKind(id: string): void;
}
export interface InstrumentDriver {
  /** Forget per-connection state (repeat filters and the like). */
  reset(): void;
  /** Find the instrument's characteristics, subscribe, set the writer. */
  attach(link: GattLink, slot: WriterSlot): Promise<{ canTakeShot: boolean }>;
  /** The command that fires the instrument, or `null` when none is known. */
  takeShot?(): Uint8Array | null;
  /** Called on a deliberate disconnect. */
  flush?(): void;
}
export interface InstrumentPlugin extends Plugin {
  readonly label: string;
  create(env: PluginEnv): InstrumentDriver;
}

export interface GattOptions {
  mode: 'auto' | 'capture';
  /** Capture mode: more service uuids to be allowed to reach. */
  services?: string[];
  anyDevice?: boolean;
  /** Waits between reconnect attempts, in ms. */
  retryWaits?: number[];
}

/** What a set of instruments knows about itself: who they are, how to ask for them, which one a device is. */
export interface InstrumentCatalog {
  registry: Registry<InstrumentPlugin>;
  request(o: GattOptions): DeviceRequest;
  /** `{id,label}` for a plugin, `{unsupported}` for a known but unbuilt instrument, `null` when it cannot be told. */
  identify(name: string | undefined, serviceUuids: string[]): { id: string; label: string } | { unsupported: string } | null;
}

/** Finds a required service, or throws. For plugins. */
export async function needService(link: GattLink, uuid: string): Promise<GattService> {
  const s = await link.service(uuid);
  if (!s) throw new Error(`no service ${uuid}`);
  return s;
}
/** Finds a required characteristic, or throws. For plugins. */
export async function needChar(service: GattService, uuid: string): Promise<GattChar> {
  const c = await service.characteristic(uuid);
  if (!c) throw new Error(`no characteristic ${uuid}`);
  return c;
}

/** The instruments' microcontrollers need a gap between frames: writes go one at a time, this far apart. */
const WRITE_GAP_MS = 100;

export class GattInstrument implements Instrument {
  name = 'Bluetooth instrument';
  canTakeShot = false;
  groupsLegs = true;
  /** The id of the plugin that turned out to be the instrument, once known. */
  kind: string | null = null;
  private device: GattDevice | null = null;
  private writer: GattChar | null = null;
  private withResponse = false;
  private active: InstrumentDriver | null = null;
  private readonly drivers = new Map<string, InstrumentDriver>();
  private readonly transport: GattTransport;
  private readonly catalog: InstrumentCatalog;
  private readonly events: LinkEvents;
  private readonly opts: GattOptions;
  private wanted = false;
  private queue: Promise<void> = Promise.resolve();

  constructor(transport: GattTransport, catalog: InstrumentCatalog, events: LinkEvents, opts: GattOptions) {
    this.transport = transport;
    this.catalog = catalog;
    this.events = events;
    this.opts = opts;
    this.groupsLegs = opts.mode !== 'capture';
    for (const p of catalog.registry.list()) this.drivers.set(p.id, p.create({ events, write: (b) => this.write(b), setKind: (k) => { this.kind = k; } }));
  }

  async connect() {
    const why = this.transport.available();
    if (why !== null) {
      this.events.status('unsupported', why);
      return;
    }
    this.events.status('connecting');
    try {
      const dev = await this.transport.request(this.catalog.request(this.opts));
      if (!dev) {
        this.events.status('idle');
        return;
      }
      this.device = dev;
      this.wanted = true;
      dev.onDisconnect(() => void this.lost());
      await this.attach();
    } catch (e) {
      this.events.status('error', e instanceof Error ? e.message : String(e));
    }
  }

  disconnect() {
    this.wanted = false;
    this.active?.flush?.();
    this.device?.disconnect();
    this.events.status('idle');
  }

  /** Fires the instrument, as pressing its own button does (where that is known to work). */
  takeShot() {
    const bytes = this.active?.takeShot?.();
    if (bytes) this.write(bytes);
  }

  /** Queues a write: one at a time, with a gap, and never throwing (a lost ack is sent again by the instrument). */
  private write(data: Uint8Array) {
    this.queue = this.queue.then(async () => {
      const c = this.writer;
      if (!c) return;
      try {
        await c.write(data, this.withResponse); // a transport falls back to "with response" itself when the characteristic cannot do without
      } catch {
        /* nothing to do: see above */
      }
      await new Promise((r) => setTimeout(r, WRITE_GAP_MS));
    });
  }

  private async attach() {
    const link = await this.device!.connect();
    for (const d of this.drivers.values()) d.reset();
    this.writer = null;
    this.withResponse = false;
    this.canTakeShot = false;
    this.active = null;
    const services = await link.services();
    if (this.opts.mode === 'capture') {
      await this.attachCapture(services);
      this.name = this.device?.name || 'Bluetooth device';
      this.events.status('connected', this.name);
      return;
    }
    const found = this.catalog.identify(this.device?.name, services.map((s) => s.uuid));
    if (!found) throw new Error('This device offers none of the services of a supported instrument. Try "Show every Bluetooth device" under the capture settings, or capture its frames to find out what it sends.');
    if ('unsupported' in found) throw new Error(`${found.unsupported} is recognised but not supported yet.`);
    const driver = this.drivers.get(found.id);
    if (!driver) throw new Error(`No plugin for ${found.label}.`);
    this.kind = found.id;
    this.active = driver;
    const slot: WriterSlot = {
      use: (c, withResponse = false) => {
        this.writer = c;
        this.withResponse = withResponse;
      },
    };
    const done = await driver.attach(link, slot);
    this.canTakeShot = done.canTakeShot;
    this.name = this.device?.name ? `${found.label} ${this.device.name}` : found.label;
    this.events.status('connected', this.name);
  }

  /** Capture: every notifiable characteristic of every service reached, logged as hex. */
  private async attachCapture(services: GattService[]) {
    for (const service of services) {
      for (const c of await service.characteristics()) {
        this.events.frame(`found ${service.uuid} / ${c.uuid}: ${c.props.join(' ')}`, 'found');
        if (c.props.includes('read')) {
          try {
            this.events.frame(hex(await c.read()), c.uuid);
          } catch {
            /* some characteristics refuse a read: the log says so by saying nothing */
          }
        }
        if (c.props.includes('notify') || c.props.includes('indicate')) {
          await c.subscribe((b) => this.events.frame(hex(b), c.uuid));
        }
      }
    }
  }

  /** The link dropped (the instrument went out of range, or into a pocket): try again a few times, quietly. */
  private async lost() {
    this.writer = null;
    if (!this.wanted) return;
    this.events.status('lost', 'Reconnecting…');
    for (const wait of this.opts.retryWaits ?? [500, 1500, 4000, 8000]) {
      await new Promise((r) => setTimeout(r, wait));
      if (!this.wanted) return;
      try {
        await this.attach();
        return;
      } catch {
        /* try the next wait */
      }
    }
    this.events.status('lost', 'Connection lost. Press Connect to try again.');
  }
}
