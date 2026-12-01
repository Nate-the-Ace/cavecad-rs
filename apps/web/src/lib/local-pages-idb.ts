// The browser's store of local caves' scan pages (the rules and the contract are in local-pages.ts): one IndexedDB
// object store, `cavepages`, in the `cavecad-scans` database that also holds the folder remembered from last time
// and the old kept copy of a folder's pages (scans.svelte.ts). Those older stores are left as they are.
import { caveRange, pageKey, type LocalPageStore, type PageMeta, type StoredPage } from './local-pages';

const DB = 'cavecad-scans';
const VERSION = 3;

let opening: Promise<IDBDatabase> | null = null;

/** The scans database, made or brought up to date the first time. */
export function scansDb(): Promise<IDBDatabase> {
  opening ??= new Promise<IDBDatabase>((resolve, reject) => {
    const r = indexedDB.open(DB, VERSION);
    r.onupgradeneeded = () => {
      const names = r.result.objectStoreNames;
      if (!names.contains('folder')) r.result.createObjectStore('folder');
      if (!names.contains('files')) r.result.createObjectStore('files'); // the old kept copy: path to the page itself
      if (!names.contains('cavepages')) r.result.createObjectStore('cavepages'); // pageKey(cave, path) to a StoredPage
    };
    r.onsuccess = () => {
      const d = r.result;
      d.onversionchange = () => {
        d.close(); // a newer tab is upgrading: let it
        opening = null;
      };
      resolve(d);
    };
    r.onerror = () => {
      opening = null;
      reject(r.error);
    };
  });
  return opening;
}

const done = (tx: IDBTransaction) =>
  new Promise<void>((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error);
  });

const asked = (r: IDBRequest) =>
  new Promise<unknown>((resolve, reject) => {
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error);
  });

let persistAsked = false;

/** Asks the browser, once, to keep this site's storage even when space runs low (it may say no; nothing changes then). */
function askToPersist() {
  if (persistAsked) return;
  persistAsked = true;
  try {
    void navigator.storage?.persist?.().catch(() => false);
  } catch {
    /* not offered here */
  }
}

/** The IndexedDB page store. Errors are thrown as they come (local-pages.ts `storageMessage` puts them in words). */
export const idbPages: LocalPageStore = {
  async put(cave, path, blob, meta = {}) {
    const d = await scansDb();
    const tx = d.transaction('cavepages', 'readwrite');
    const page: StoredPage = { path, size: blob.size, type: meta.type || blob.type, addedAt: Date.now(), ...(meta.sha ? { sha: meta.sha } : {}), blob };
    tx.objectStore('cavepages').put(page, pageKey(cave, path));
    await done(tx);
    askToPersist();
  },
  async get(cave, path) {
    const d = await scansDb();
    return ((await asked(d.transaction('cavepages').objectStore('cavepages').get(pageKey(cave, path)))) as StoredPage | undefined) ?? null;
  },
  async list(cave) {
    const d = await scansDb();
    const [lo, hi] = caveRange(cave);
    const all = (await asked(d.transaction('cavepages').objectStore('cavepages').getAll(IDBKeyRange.bound(lo, hi)))) as StoredPage[];
    return all.map(({ blob: _blob, ...meta }): PageMeta => meta);
  },
  async remove(cave, path) {
    const d = await scansDb();
    const tx = d.transaction('cavepages', 'readwrite');
    tx.objectStore('cavepages').delete(pageKey(cave, path));
    await done(tx);
  },
  async clearCave(cave) {
    const d = await scansDb();
    const tx = d.transaction('cavepages', 'readwrite');
    const [lo, hi] = caveRange(cave);
    tx.objectStore('cavepages').delete(IDBKeyRange.bound(lo, hi));
    await done(tx);
  },
  async usage(cave) {
    const d = await scansDb();
    const store = d.transaction('cavepages').objectStore('cavepages');
    const range = cave === undefined ? undefined : IDBKeyRange.bound(...caveRange(cave));
    const all = (await asked(store.getAll(range))) as StoredPage[];
    return all.reduce((n, p) => n + p.size, 0);
  },
};

/** Every page of a cave with its picture (to show them when the cave opens). */
export async function allPages(cave: string): Promise<StoredPage[]> {
  const d = await scansDb();
  const [lo, hi] = caveRange(cave);
  return (await asked(d.transaction('cavepages').objectStore('cavepages').getAll(IDBKeyRange.bound(lo, hi)))) as StoredPage[];
}
