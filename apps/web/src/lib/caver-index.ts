// The cavers of every cave kept on this device, so typing a team member can suggest names from the other caves
// without opening them: one IndexedDB record per shelf cave (database `cavecad-cavers`, store `caves`, keyed by the
// shelf record id), written whenever that cave is saved here (lib/shelf.svelte.ts) and deleted when it leaves the
// shelf. Nothing in it goes into a cave file or a sync file unless a name is picked. The ranking is pure (no browser),
// so it is checked in Node (tests/caverindex.check.ts); only the three store functions touch IndexedDB.

/** One caver as the index keeps it: the name and the date of their last trip ('' when none). */
export interface IndexedCaver {
  name: string;
  last: string;
}
/** What the index keeps for one cave on the shelf. */
export interface IndexedCave {
  cave: string;
  caveName: string;
  cavers: IndexedCaver[];
}
/** One of the open cave's cavers, as the engine lists them (engine.ts `CaverRow` has these and more). */
export interface HereCaver {
  id: string | null;
  name: string;
  last: string;
  trips: number;
}
/** A suggestion: the name, its key, the other cave it comes from ('' for this cave), this cave's trip count, and whether it is a new name typed. */
export interface CaverSuggestion {
  name: string;
  /** This cave's caver id, for a pick from this cave (it is added by id, never by name); absent otherwise. */
  id?: string;
  key: string;
  from: string;
  trips?: number;
  isNew?: boolean;
}

/** A name as names are matched: lower case, every space removed (crates/cave-team `name_key`). */
export const nameKey = (name: string): string => name.replace(/\s+/g, '').toLowerCase();

const cmp = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);

/** Whether `name` fits what was typed: its key starts with the typed key, or one of its words starts with the typed text. */
function matches(name: string, typed: string): boolean {
  const t = typed.trim().toLowerCase();
  if (!t) return true;
  if (nameKey(name).startsWith(nameKey(t))) return true;
  return name.toLowerCase().split(/[\s.,;'-]+/).some((w) => w.startsWith(t));
}

/**
 * The names to offer for what was typed: this cave's cavers first (most recent trip first, then most trips, then by
 * name), then cavers from the other caves on this device (most recent first), each with its cave's name. Names in
 * `onTrip` (keys) and names already offered are skipped; `thisCave` is the shelf id of the open cave, whose own index
 * entry is never read (the cave itself is). At most `limit`.
 */
export function suggestCavers(typed: string, here: readonly HereCaver[], others: readonly IndexedCave[], onTrip: ReadonlySet<string>, thisCave: string, limit = 8): CaverSuggestion[] {
  const seen = new Set<string>(onTrip);
  const out: CaverSuggestion[] = [];
  const mine = [...here].sort((a, b) => cmp(b.last, a.last) || b.trips - a.trips || cmp(nameKey(a.name), nameKey(b.name)));
  for (const c of mine) {
    const key = nameKey(c.name);
    if (!key || seen.has(key) || !matches(c.name, typed)) continue;
    seen.add(key);
    out.push({ name: c.name.trim(), key, from: '', trips: c.trips, ...(c.id ? { id: c.id } : {}) });
  }
  const theirs: { name: string; key: string; from: string; last: string }[] = [];
  for (const cave of others) {
    if (cave.cave === thisCave) continue;
    for (const c of cave.cavers) theirs.push({ name: c.name, key: nameKey(c.name), from: cave.caveName, last: c.last });
  }
  theirs.sort((a, b) => cmp(b.last, a.last) || cmp(a.key, b.key));
  for (const c of theirs) {
    if (!c.key || seen.has(c.key) || !matches(c.name, typed)) continue;
    seen.add(c.key);
    out.push({ name: c.name, key: c.key, from: c.from });
  }
  return out.slice(0, limit);
}

/**
 * What Enter (or Done) adds for the typed text when no suggestion was chosen with the arrow keys: this cave's caver
 * whose name is exactly that (case and spaces ignored; picked by id), else another cave's caver of exactly that name
 * (its spelling), else the typed text as a new caver. A suggestion that only starts with the text is never taken: Enter
 * on "Ana" adds Ana, not Ana Ruiz. `null` for nothing typed.
 */
export function enterChoice(typed: string, here: readonly HereCaver[], others: readonly IndexedCave[], thisCave: string): CaverSuggestion | null {
  const name = typed.trim();
  const key = nameKey(name);
  if (!key) return null;
  const mine = here.find((c) => c.id && nameKey(c.name) === key);
  if (mine) return { name: mine.name.trim(), key, from: '', trips: mine.trips, id: mine.id ?? undefined };
  for (const cave of others) {
    if (cave.cave === thisCave) continue;
    const theirs = cave.cavers.find((c) => nameKey(c.name) === key);
    if (theirs) return { name: theirs.name.trim(), key, from: cave.caveName };
  }
  return { name, key, from: '', isNew: true };
}

/** What the index keeps for a cave: its cavers, each name once (the first of a key), none empty. Someone who only
 * edited the cave (no caver id: a device name such as "Laptop" among them) is not a caver and is not kept. */
export function indexEntry(cave: string, caveName: string, here: readonly HereCaver[]): IndexedCave {
  const seen = new Set<string>();
  const cavers: IndexedCaver[] = [];
  for (const c of here) {
    if (!c.id) continue;
    const name = c.name.trim();
    const key = nameKey(name);
    if (!key || seen.has(key)) continue;
    seen.add(key);
    cavers.push({ name, last: c.last });
  }
  return { cave, caveName, cavers };
}

const DB = 'cavecad-cavers';
const STORE = 'caves';
let opening: Promise<IDBDatabase> | null = null;

function open(): Promise<IDBDatabase> {
  opening ??= new Promise<IDBDatabase>((resolve, reject) => {
    const r = indexedDB.open(DB, 1);
    r.onupgradeneeded = () => {
      if (!r.result.objectStoreNames.contains(STORE)) r.result.createObjectStore(STORE);
    };
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => {
      opening = null;
      reject(r.error);
    };
  });
  return opening;
}

const finished = (tx: IDBTransaction) =>
  new Promise<void>((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error);
  });

/** Keeps a cave's cavers in the index (a cave with none leaves no record). */
export async function noteCavers(entry: IndexedCave): Promise<void> {
  const d = await open();
  const tx = d.transaction(STORE, 'readwrite');
  if (entry.cavers.length) tx.objectStore(STORE).put(entry, entry.cave);
  else tx.objectStore(STORE).delete(entry.cave);
  await finished(tx);
}

/** Drops a cave from the index (it left the shelf). */
export async function forgetCavers(cave: string): Promise<void> {
  const d = await open();
  const tx = d.transaction(STORE, 'readwrite');
  tx.objectStore(STORE).delete(cave);
  await finished(tx);
}

/** Every cave's entry in the index. */
export async function allCavers(): Promise<IndexedCave[]> {
  const d = await open();
  const req = d.transaction(STORE, 'readonly').objectStore(STORE).getAll();
  return new Promise<IndexedCave[]>((resolve, reject) => {
    req.onsuccess = () => resolve(req.result as IndexedCave[]);
    req.onerror = () => reject(req.error);
  });
}
