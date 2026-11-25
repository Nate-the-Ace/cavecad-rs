// The single door to the host app (the iPhone app today, the Android app later). Outside the app none of
// this exists and `isNative()` is false; every caller keeps its browser way of doing things, as with
// `desktop.ts`. The message format is docs/NATIVE-BRIDGE.md; the fixtures in apps/native-contract replay it.

type Poster = { postMessage(json: string): void };
interface Host {
  webkit?: { messageHandlers?: { cavecad?: Poster } };
  CaveCADNative?: Poster;
  __cavecadNative?: (json: string) => void;
}
const g = globalThis as unknown as Host;

interface Reply {
  ns: string;
  id?: number;
  type?: string;
  ok?: boolean;
  error?: string;
  data?: unknown;
}

const poster = (): Poster | undefined => g.webkit?.messageHandlers?.cavecad ?? g.CaveCADNative;

/** True inside the iPhone (or Android) app. */
export const isNative = (): boolean => poster() !== undefined;

let nextId = 1;
const pending = new Map<number, { resolve: (v: unknown) => void; reject: (e: Error) => void }>();
const listeners = new Map<string, Set<(type: string, data: unknown) => void>>();

function receive(json: string) {
  let m: Reply;
  try {
    m = JSON.parse(json) as Reply;
  } catch {
    return; // not ours
  }
  if (m.id !== undefined && pending.has(m.id)) {
    const p = pending.get(m.id)!;
    pending.delete(m.id);
    if (m.ok === false) p.reject(new Error(m.error ?? 'failed'));
    else p.resolve(m.data);
    return;
  }
  if (m.type !== undefined) for (const l of listeners.get(m.ns) ?? []) l(m.type, m.data);
}
g.__cavecadNative = receive;

/** Test hook: forget every pending call and listener, and reinstall the receiver. */
export function resetNativeForTests() {
  pending.clear();
  listeners.clear();
  nextId = 1;
  delete g.webkit;
  delete g.CaveCADNative;
  g.__cavecadNative = receive;
}

export interface Capability {
  /** True when the host app is there to answer. */
  available(): boolean;
  /** Fire and forget. */
  send(type: string, data?: unknown): void;
  /** A request the host answers (or refuses with an error word). */
  call<T = unknown>(type: string, data?: unknown): Promise<T>;
  /** Events the host sends for this namespace. Returns the function that stops listening. */
  on(listener: (type: string, data: unknown) => void): () => void;
}

/** One capability's side of the bridge, by namespace (`ble`, `shelf`, `haptics`, ...). */
export function capability(ns: string): Capability {
  return {
    available: isNative,
    send(type, data) {
      poster()?.postMessage(JSON.stringify({ ns, type, data: data ?? {} }));
    },
    call<T>(type: string, data?: unknown): Promise<T> {
      const p = poster();
      if (!p) return Promise.reject(new Error('not in the app'));
      const id = nextId++;
      return new Promise<T>((resolve, reject) => {
        pending.set(id, { resolve: resolve as (v: unknown) => void, reject });
        p.postMessage(JSON.stringify({ ns, type, id, data: data ?? {} }));
      });
    },
    on(listener) {
      let set = listeners.get(ns);
      if (!set) listeners.set(ns, (set = new Set()));
      set.add(listener);
      return () => set!.delete(listener);
    },
  };
}

/** `'ios'`, `'android'`, or `null` in a browser. Set by the host's `app.info` event. */
let platformName: 'ios' | 'android' | null = null;
let versionName = '';
capability('app').on((type, data) => {
  if (type === 'info') {
    const d = data as { platform?: 'ios' | 'android'; version?: string };
    platformName = d.platform ?? null;
    versionName = d.version ?? '';
  }
});
export const platform = (): 'ios' | 'android' | null => platformName;
/** The host app's version from `app.info`, or '' outside the app (or before it has said). */
export const appVersion = (): string => versionName;
