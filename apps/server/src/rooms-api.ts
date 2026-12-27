// The rooms API: each cave's history and live stream, and its rooms and guest lists (owners change those). The member is already known (api.ts); the device is named by the
// X-Cave-Device header and must be one of the member's own. Entries are plain JSON text for an open cave (the server
// can read them) or base64 locked text for a locked cave from before; the server stores and passes them on.
import type { IncomingMessage, ServerResponse } from 'node:http';
import type { Db } from './db.ts';
import { readJson, send, sendBadBody } from './http.ts';
import * as R from './rooms.ts';
import * as P from './presence.ts';
import * as N from './notes.ts';
import { broadcast, closeMember, listen, writeOrDrop } from './streams.ts';

const STATUS: Record<string, number> = {
  'not-found': 404,
  exists: 409,
  'bad-device': 400,
  'bad-key': 400,
  'bad-id': 400,
  'bad-request': 400,
  'bad-name': 400,
  'name-taken': 409,
  private: 409,
  'is-owner': 409,
  'no-member': 404,
  locked: 409,
  watcher: 403,
};
const PING_MS = 25_000;

/**
 * How `/stream` behaves. `poll` is for hosts that cannot keep a response open (shared hosting: a proxy that buffers,
 * a request timeout, several server processes): the stream sends what is missing, then `live`, then ends, and the
 * app reconnects after <last> (it already does that whenever a stream ends). Nothing is held in memory, so it also
 * works with more than one server process. Set from `STREAM_MODE=poll` in main.ts.
 */
export const streamMode = { poll: false };

/** How a stream catches up: batches of at most `rows` entries or about `bytes` of locked text. Tests shrink it and pause between batches. */
export const catchUp = { rows: 500, bytes: 4 * 1024 * 1024, afterBatch: null as null | (() => Promise<void>) };

/** A SQLite constraint error: a request that slipped past the checks above (answered 400, not 500). */
export const isConstraint = (e: unknown): boolean =>
  (e as { code?: unknown })?.code === 'ERR_SQLITE_ERROR' && ((e as { errcode?: number }).errcode ?? 0) % 256 === 19;

const text = (v: unknown, max: number): string => {
  if (typeof v !== 'string' || v.length === 0 || v.length > max || !/^[A-Za-z0-9+/=_-]+$/.test(v)) throw new Error('bad-request');
  return v;
};
/** Open caves hold plain JSON text: any non-empty string within the cap. */
const plain = (v: unknown, max: number): string => {
  if (typeof v !== 'string' || v.length === 0 || v.length > max) throw new Error('bad-request');
  return v;
};
/** A write's key version: absent means 0 (an open cave's). The writer refuses one that does not fit the cave's storage. */
const writeVersion = (v: unknown): number => (v === undefined ? 0 : int(v));
/** A write's text: plain within the cap for an open cave, base64 for a locked one. Called after the body is read. */
const body = (db: Db, memberId: string, cave: string, v: unknown, max: number): string => (R.caveStorage(db, memberId, cave) === 'open' ? plain(v, max) : text(v, max));
const int = (v: unknown): number => {
  if (typeof v !== 'number' || !Number.isInteger(v) || v < 0) throw new Error('bad-request');
  return v;
};
const wrappedList = (v: unknown): R.Wrapped[] => {
  if (!Array.isArray(v) || v.length > 100) throw new Error('bad-request');
  const list = v.map((w) => ({ device: text((w as R.Wrapped)?.device, 64), wrapped: text((w as R.Wrapped)?.wrapped, 4096) }));
  if (new Set(list.map((w) => w.device)).size !== list.length) throw new Error('bad-request');
  return list;
};
/** A query-string number (absent is 0); anything but a whole number of at least 0 is a bad request. */
const intParam = (s: string | null): number => int(s === null ? 0 : /^\d+$/.test(s) ? Number(s) : NaN);

/**
 * Handles `/api/devices` and `/api/caves...` for a signed-in member. `studio`: a CaveStudio session, which only reads
 * and has no device (a listed device would be sent locked caves' keys).
 */
export async function handleRooms(db: Db, memberId: string, req: IncomingMessage, res: ServerResponse, now: number, studio = false): Promise<void> {
  const url = new URL(req.url ?? '/', 'http://x');
  const path = url.pathname;
  const method = req.method ?? 'GET';
  const device = studio ? '' : String(req.headers['x-cave-device'] ?? '');
  try {
    if (path === '/api/devices' && method === 'POST') {
      return send(res, 200, { device: R.registerDevice(db, memberId, text((await readJson(req)).publicKey, 200), now) });
    }
    // Lists only the caller's own devices, so it needs no device header (a new device asks before it has one).
    if (path === '/api/devices' && method === 'GET') return send(res, 200, { devices: R.myDevices(db, memberId) });
    if (!studio) {
      if (!device) throw new Error('bad-device');
      R.checkDevice(db, memberId, device, now);
    }
    if (path === '/api/caves' && method === 'GET') return send(res, 200, { caves: R.myCaves(db, memberId, device), gone: R.goneCaves(db, memberId), deleted: R.deletedCaves(db, memberId) });
    if (path === '/api/caves' && method === 'POST') {
      const b = await readJson(req);
      if (b.storage !== undefined && b.storage !== 'open' && b.storage !== 'locked') throw new Error('bad-request');
      if (b.storage === 'open') {
        if (b.wrapped !== undefined) throw new Error('bad-request');
        R.createCave(db, memberId, text(b.id, 64), [], now, 'open');
      } else R.createCave(db, memberId, text(b.id, 64), wrappedList(b.wrapped), now);
      return send(res, 200, { ok: true });
    }
    // An owner deletes a cave for good; a guest leaves one shared with them.
    const whole = /^\/api\/caves\/([A-Za-z0-9_-]{8,64})(\/leave)?$/.exec(path);
    if (whole && !whole[2] && method === 'DELETE') {
      for (const p of R.deleteCave(db, memberId, whole[1], now)) closeMember(whole[1], p);
      return send(res, 200, { ok: true });
    }
    if (whole && whole[2] && method === 'POST') {
      R.leaveCave(db, memberId, whole[1], now);
      closeMember(whole[1], memberId);
      return send(res, 200, { ok: true });
    }
    // Room chat: notes left in a room for the others on the cave.
    const notes = /^\/api\/caves\/([A-Za-z0-9_-]{8,64})\/rooms\/([0-9a-f-]{36})\/notes(?:\/(\d{1,15}))?$/.exec(path);
    if (notes) {
      const [, nc, nr, nid] = notes;
      if (!nid && method === 'GET') {
        const have = (url.searchParams.get('have') ?? '').split(',').filter(Boolean).slice(0, 200);
        return send(res, 200, N.roomNotes(db, memberId, nc, nr, have));
      }
      if (!nid && method === 'POST') return send(res, 200, { note: N.addNote(db, memberId, nc, nr, (await readJson(req, 16 * 1024)).text, now) });
      if (nid && method === 'DELETE') return N.deleteNote(db, memberId, nc, nr, Number(nid)), send(res, 200, { ok: true });
      return send(res, 404, { error: 'not-found' });
    }
    const summary = /^\/api\/caves\/([A-Za-z0-9_-]{8,64})\/notes$/.exec(path);
    if (summary && method === 'GET') return send(res, 200, { last: N.notesSummary(db, memberId, summary[1]) });
    const rm = /^\/api\/caves\/([A-Za-z0-9_-]{8,64})\/rooms(?:\/([0-9a-f-]{36})(?:\/guests\/([0-9a-f-]{36}))?)?$/.exec(path);
    if (rm) return await rooms(db, memberId, req, res, method, rm[1], rm[2] ?? '', rm[3] ?? '', now);
    const m = /^\/api\/caves\/([A-Za-z0-9_-]{8,64})\/(missing|keys|entries|stream|snapshot|label|open|presence)$/.exec(path);
    if (!m) return send(res, 404, { error: 'not-found' });
    const [, cave, what] = m;
    // Live presence: this copy is here (pointer and all, or leaving); the answer is everyone else here now.
    if (what === 'presence' && method === 'POST') {
      const b = await readJson(req, 64 * 1024);
      if (b.leave === true) return P.leave(db, device, cave), send(res, 200, { ok: true });
      const have = Array.isArray(b.have) ? (b.have as unknown[]).filter((x): x is string => typeof x === 'string').slice(0, 200) : [];
      // the newest note in each room comes along, so a new note shows as unread without a poll of its own
      return send(res, 200, { ...P.beHere(db, memberId, device, cave, P.cleanState(b.state), have, now, {
          emote: P.cleanEmote(b.emote),
          ...(typeof b.hand === 'boolean' ? { hand: b.hand } : {}),
          ...(typeof b.lower === 'string' && b.lower.length <= 64 ? { lower: b.lower } : {}),
        }), notes: N.notesSummary(db, memberId, cave) });
    }
    if (what === 'open' && method === 'POST') {
      const b = await readJson(req, 64 * 1024 * 1024);
      R.openCave(db, memberId, cave, int(b.upTo), plain(b.snapshot, 64 * 1024 * 1024), now);
      return send(res, 200, { ok: true });
    }
    if (what === 'missing' && method === 'GET') return send(res, 200, { devices: R.devicesMissingKey(db, memberId, cave) });
    if (what === 'keys' && method === 'POST') {
      const b = await readJson(req);
      R.putWrappedKeys(db, memberId, cave, int(b.version), wrappedList(b.wrapped));
      return send(res, 200, { ok: true });
    }
    // Writes: the body is read first; only then is the cave's storage looked at, and the writer checks the version
    // against it again in the same synchronous step as the write. A cave that converts while a body is arriving
    // therefore refuses a locked write instead of storing it as plain text.
    if (what === 'entries' && method === 'POST') {
      const b = await readJson(req, 2 * 1024 * 1024);
      const version = writeVersion(b.version);
      const locked = body(db, memberId, cave, b.locked, 2 * 1024 * 1024);
      const number = R.appendEntry(db, memberId, device, cave, version, locked, now);
      broadcast(cave, { t: 'entry', number, keyVersion: version, locked, authorDevice: device });
      return send(res, 200, { number });
    }
    if (what === 'snapshot' && method === 'PUT') {
      const b = await readJson(req, 64 * 1024 * 1024);
      R.putSnapshot(db, memberId, cave, int(b.upTo), writeVersion(b.version), body(db, memberId, cave, b.locked, 64 * 1024 * 1024), now);
      return send(res, 200, { ok: true });
    }
    if (what === 'label' && method === 'PUT') {
      const b = await readJson(req, 512 * 1024);
      R.putLabel(db, memberId, cave, writeVersion(b.version), body(db, memberId, cave, b.locked, 256 * 1024), now);
      return send(res, 200, { ok: true });
    }
    if (what === 'snapshot' && method === 'GET') {
      const after = url.searchParams.get('after');
      return send(res, 200, { snapshot: R.latestSnapshot(db, memberId, cave, after === null ? undefined : intParam(after)) });
    }
    if (what === 'stream' && method === 'GET') return await stream(db, memberId, cave, intParam(url.searchParams.get('after')), res);
    return send(res, 404, { error: 'not-found' });
  } catch (e) {
    if (res.headersSent) return void res.destroy(); // a stream already under way: just end it
    const code = e instanceof Error ? e.message : 'error';
    if (STATUS[code]) return send(res, STATUS[code], { error: code });
    if (isConstraint(e)) return send(res, 400, { error: 'bad-request' });
    if (e instanceof SyntaxError) return sendBadBody(res, e);
    throw e;
  }
}

/**
 * A cave's rooms and guest lists: `GET .../rooms` (owners and guests), and for owners only `POST .../rooms {name}`,
 * `PATCH` and `DELETE .../rooms/:room`, `PUT .../rooms/:room/guests/:member {seat}` and `DELETE` of the same. Whoever's
 * seats changed has their open streams of the cave closed, so their app reads its seat again at once.
 */
async function rooms(db: Db, memberId: string, req: IncomingMessage, res: ServerResponse, method: string, cave: string, room: string, guest: string, now: number): Promise<void> {
  if (!room && method === 'GET') return send(res, 200, R.caveRooms(db, memberId, cave, now));
  if (!room && method === 'POST') return send(res, 200, { id: R.addRoom(db, memberId, cave, (await readJson(req)).name, now) });
  if (room && !guest && method === 'PATCH') {
    R.renameRoom(db, memberId, cave, room, (await readJson(req)).name);
    return send(res, 200, { ok: true });
  }
  if (room && !guest && method === 'DELETE') {
    for (const g of R.removeRoom(db, memberId, cave, room, now)) closeMember(cave, g);
    return send(res, 200, { ok: true });
  }
  if (guest && method === 'PUT') {
    R.setGuest(db, memberId, cave, room, guest, (await readJson(req)).seat, now);
    closeMember(cave, guest);
    return send(res, 200, { ok: true });
  }
  if (guest && method === 'DELETE') {
    R.removeGuest(db, memberId, cave, room, guest, now);
    closeMember(cave, guest);
    return send(res, 200, { ok: true });
  }
  return send(res, 404, { error: 'not-found' });
}

const entryLine = (e: { number: number; keyVersion: number; locked: string; authorDevice: string }) =>
  JSON.stringify({ t: 'entry', number: e.number, keyVersion: e.keyVersion, locked: e.locked, authorDevice: e.authorDevice }) + '\n';

/** Resolves when the response can take more, or has closed. */
const drained = (res: ServerResponse) =>
  new Promise<void>((resolve) => {
    const go = () => {
      res.off('drain', go);
      res.off('close', go);
      resolve();
    };
    res.on('drain', go);
    res.on('close', go);
  });

/**
 * Sends every entry after `after`, then new ones as they arrive, one JSON line each, until the client goes.
 * It listens first, so nothing posted during catch-up is missed: those lines wait in the listener's queue, and
 * going live sends only the ones catch-up did not. Catch-up reads in bounded batches and waits for the client
 * to drain, so a big history never sits whole in memory or blocks other requests.
 */
async function stream(db: Db, memberId: string, cave: string, after: number, res: ServerResponse): Promise<void> {
  R.entriesAfter(db, memberId, cave, after, 1); // checks the member may read this cave before anything is sent
  res.writeHead(200, { 'Content-Type': 'application/x-ndjson', 'Cache-Control': 'no-store', 'X-Accel-Buffering': 'no' });
  if (streamMode.poll) return await streamOnce(db, memberId, cave, after, res);
  const listener = listen(cave, memberId, res);
  const ping = setInterval(() => writeOrDrop(res, '{"t":"ping"}\n'), PING_MS);
  let done = false;
  const end = () => {
    if (done) return;
    done = true;
    clearInterval(ping);
    listener.stop();
  };
  res.on('close', end);
  let last = after;
  while (!done) {
    const batch = R.entriesAfter(db, memberId, cave, last, catchUp.rows, catchUp.bytes);
    if (batch.length === 0) break;
    for (const e of batch) {
      if (done) return;
      last = e.number;
      if (!res.write(entryLine(e))) await drained(res);
    }
    if (catchUp.afterBatch) await catchUp.afterBatch();
  }
  if (!done) listener.goLive(last);
}

/** Poll mode: every entry after `after`, then `live`, then the end of the response. */
async function streamOnce(db: Db, memberId: string, cave: string, after: number, res: ServerResponse): Promise<void> {
  let closed = false;
  res.on('close', () => (closed = true));
  let last = after;
  while (!closed) {
    const batch = R.entriesAfter(db, memberId, cave, last, catchUp.rows, catchUp.bytes);
    if (batch.length === 0) break;
    for (const e of batch) {
      last = e.number;
      if (!res.write(entryLine(e))) await drained(res);
      if (closed) return;
    }
  }
  if (!closed) res.end(JSON.stringify({ t: 'live' }) + '\n');
}
