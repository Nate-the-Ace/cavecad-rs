// The account API. Each request: who is this (identity adapter), are they a member (members.ts), then
// the route. Answers are JSON; rule errors from members.ts become 403/404/409 with their code.
import type { IncomingMessage, ServerResponse } from 'node:http';
import type { KeyObject } from 'node:crypto';
import type { Db } from './db.ts';
import { getSetting, setSetting } from './db.ts';
import * as M from './members.ts';
import { signPass } from './pass.ts';
import { sendInvite, type MailerConfig } from './mailer.ts';
import type { RequestLike } from './identity.ts';
import { serveStatic } from './static.ts';
import { send, sendBadBody, readJson } from './http.ts';
import { handleRooms } from './rooms-api.ts';
import { handleScans, sweepScans } from './scans.ts';
import { sweepCaptures } from './old-captures.ts';
import { handlePatterns } from './patterns.ts';
import { handlePrefs } from './prefs.ts';
import { cancelInvited, inviteGuest, ownsAnyCave } from './rooms.ts';
import { createSession, revokeAllFor, SESSION_MS } from './sessions.ts';
import { redeemHandoff } from './handoff.ts';
import { createStudioSession, findStudioSession, revokeStudioSession, studioMay } from './studio.ts';
import { storageReport } from './storage.ts';
import { approveRequest, dismissAll, dismissRequest, ipKey, listRequests, submitRequest } from './requests.ts';
import { clientIp } from './signin.ts';
import { forwardReport, makeFeedbackLimiter, readCapped, type FeedbackConfig } from './feedback.ts';

export type ApiDeps = {
  db: Db;
  whoIs: (r: RequestLike) => Promise<M.Identity | null>;
  adminEmail: string;
  passKey: KeyObject;
  publicUrl: string;
  mailer: MailerConfig;
  /** The report relay (FEEDBACK_ENDPOINT, FEEDBACK_KEY); absent or empty, POST /api/feedback answers 503. Never sent to a browser. */
  feedback?: FeedbackConfig;
  /** Where scanned pages are kept (a folder); absent, the server keeps none. */
  scansDir?: string;
  /** Where CaveCAD Capture's old LiDAR shots are kept (retired: only swept when their cave is deleted). */
  capturesDir?: string;
  /** Folders and files measured for the admins' Storage view (the data folder, the web app). */
  storagePaths?: string[];
  /** The hosting plan's disk limit in bytes, shown against the total; null or absent when unknown. */
  storageLimit?: number | null;
  /** Reached through `tailscale serve` only: /api/me says so, and the page hides sign-out and switching account. */
  tailnet?: boolean;
  now?: () => number;
};

const DESKTOP_ORIGINS = ['tauri://localhost', 'http://tauri.localhost', 'https://tauri.localhost'];
const STATUS: Record<string, number> = { 'admin-only': 403, locked: 409, private: 409, 'is-owner': 409, 'no-member': 404, 'bad-request': 400, 'not-admin': 403, 'not-found': 404, self: 409, 'last-admin': 409, 'already-member': 409, 'bad-email': 400, 'bad-role': 400, 'bad-provider': 400, 'bad-name': 400, 'bad-colour': 400 };

const limiters = new WeakMap<ApiDeps, ReturnType<typeof makeFeedbackLimiter>>();
const SAFE = ['GET', 'HEAD', 'OPTIONS'];
const originOf = (u: string) => {
  try {
    return new URL(u).origin;
  } catch {
    return '';
  }
};

/** Refuses state-changing requests a browser could have sent from another site. Returns true when it answered. */
function refusedCrossSite(d: ApiDeps, req: IncomingMessage, res: ServerResponse, method: string, origin: string, path: string): boolean {
  if (SAFE.includes(method)) return false;
  const type = String(req.headers['content-type'] ?? '').toLowerCase();
  // JSON only (a type a plain form cannot send, so the browser always asks first); a scan page's bytes are
  // application/octet-stream, which a form cannot send either, and only to a cave's scans.
  const pageUpload =
    type.startsWith('application/octet-stream') &&
    /^\/api\/caves\/[A-Za-z0-9_-]{8,64}\/scans$/.test(path);
  // A feedback report is a zip (or octet-stream), only to /api/feedback.
  const report = path === '/api/feedback' && method === 'POST' && (type.startsWith('application/zip') || type.startsWith('application/octet-stream'));
  if (!type.startsWith('application/json') && !pageUpload && !report) return send(res, 415, { error: 'bad-request' }), true;
  const desktop = DESKTOP_ORIGINS.includes(origin);
  const bearer = /^Bearer \S/.test(String(req.headers.authorization ?? ''));
  const site = req.headers['sec-fetch-site'];
  // The desktop app fetches its token from /api/desktop-token, so it has no bearer there yet.
  const desktopTrusted = desktop && (bearer || (path === '/api/desktop-token' && method === 'POST') || (path === '/api/feedback' && method === 'POST'));
  if (site !== undefined && site !== 'same-origin' && site !== 'none' && !desktopTrusted) return send(res, 403, { error: 'cross-site' }), true;
  if (req.headers.origin !== undefined && origin !== originOf(d.publicUrl) && !desktop) return send(res, 403, { error: 'cross-site' }), true;
  return false;
}

/** The bearer token a request carries; '' when none. */
const bearerOf = (req: IncomingMessage) => /^Bearer (\S+)$/.exec(String(req.headers.authorization ?? ''))?.[1] ?? '';

/** Handles one `/api/...` request. */
export async function handleApi(d: ApiDeps, req: IncomingMessage, res: ServerResponse): Promise<void> {
  const now = (d.now ?? Date.now)();
  const origin = String(req.headers.origin ?? '');
  if (DESKTOP_ORIGINS.includes(origin)) {
    res.setHeader('Access-Control-Allow-Origin', origin);
    res.setHeader('Access-Control-Allow-Headers', 'Authorization, Content-Type, X-Cave-Signup, X-Cave-Device');
    res.setHeader('Access-Control-Allow-Methods', 'GET, POST, PATCH, PUT, DELETE');
    res.setHeader('Vary', 'Origin');
  }
  if (req.method === 'OPTIONS') return void res.writeHead(204).end();
  const url = new URL(req.url ?? '/', 'http://x');
  const path = url.pathname;
  const method = req.method ?? 'GET';
  if (refusedCrossSite(d, req, res, method, origin, path)) return;

  try {
    // The desktop app's sign-in hand-off (handoff.ts); public, so before the identity check.
    if (path === '/api/desktop-token' && method === 'POST') {
      const b = await readJson(req);
      const who = redeemHandoff(d.db, String(b.code ?? ''), String(b.verifier ?? ''), now);
      if (!who) return send(res, 400, { error: 'sign-in-failed' });
      return send(res, 200, { token: createSession(d.db, who, 'desktop', now), expires_in: SESSION_MS / 1000 });
    }
    // CaveStudio's hand-off (studio.ts): its code gets a session that can only read caves.
    if (path === '/api/studio-token' && method === 'POST') {
      const b = await readJson(req);
      const who = redeemHandoff(d.db, String(b.code ?? ''), String(b.verifier ?? ''), now, 'cavestudio');
      if (!who) return send(res, 400, { error: 'sign-in-failed' });
      return send(res, 200, { token: createStudioSession(d.db, who, now), expires_in: SESSION_MS / 1000 });
    }
    if (path === '/api/studio-signout' && method === 'POST') {
      revokeStudioSession(d.db, bearerOf(req), now);
      return send(res, 200, { ok: true });
    }
    // Anyone may send a feedback report (feedback.ts): the server holds the relay's key and forwards it.
    if (path === '/api/feedback' && method === 'POST') {
      let limiter = limiters.get(d);
      if (!limiter) limiters.set(d, (limiter = makeFeedbackLimiter(() => (d.now ?? Date.now)())));
      if (!d.feedback?.endpoint || !d.feedback.key) return send(res, 503, { ok: false, error: 'not-configured' });
      const bytes = await readCapped(req);
      if (!bytes) {
        req.resume(); // drain (and discard) the rest so the answer arrives
        return send(res, 413, { error: 'too-big' });
      }
      if (!limiter.take(ipKey(clientIp(req)))) return send(res, 200, { ok: false, error: 'busy' });
      const out = await forwardReport(d.feedback, bytes);
      return send(res, out.status, out.body);
    }
    // Anyone may ask for an invite (requests.ts): same answer whoever asks, so it says nothing about who is a member.
    if (path === '/api/invite-requests' && method === 'POST') {
      const b = await readJson(req);
      const r = submitRequest(d.db, b.email, b.note, clientIp(req), now);
      return r.ok ? send(res, 200, { ok: true }) : send(res, 400, { error: r.error });
    }
  } catch (e) {
    if (e instanceof SyntaxError) return sendBadBody(res, e);
    throw e;
  }

  const studio = findStudioSession(d.db, bearerOf(req), now);
  if (studio && !studioMay(method, path)) return send(res, 403, { error: 'read-only' });
  const who = studio ?? (await d.whoIs(req as unknown as RequestLike));
  if (!who) return send(res, 401, { error: 'signed-out' });
  const token = String(req.headers['x-cave-signup'] ?? '') || undefined;
  const r = M.resolve(d.db, who, { adminEmail: d.adminEmail, now, token });
  const via = d.tailnet ? { via: 'tailnet' } : {};
  if (r.status !== 'member') return path === '/api/me' && method === 'GET' ? send(res, 200, { ...r, ...via }) : send(res, 403, { error: r.status });
  const me = r.member;

  /** Sends an invite by email (and gives back its link, for a Copy link fallback when the email fails). */
  const mail = async (made: { invite: M.Invite; token: string }) => {
    const link = `${d.publicUrl.replace(/\/$/, '')}/?signup=${made.token}`;
    const emailed = await sendInvite(d.mailer, { to: made.invite.email, inviter: me.displayName, link });
    return { invite: made.invite, link, emailed };
  };

  try {
    // A room's Add by email: a member is seated now; anyone else gets an invite (admins only) and a seat kept for them.
    const byEmail = /^\/api\/caves\/([A-Za-z0-9_-]{8,64})\/rooms\/([0-9a-f-]{36})\/invited$/.exec(path);
    if (byEmail && method === 'POST') {
      const b = await readJson(req);
      const got = inviteGuest(d.db, me.id, byEmail[1], byEmail[2], b.email, b.seat, now);
      if ('memberId' in got) return send(res, 200, { added: got.memberId });
      return send(res, 200, await mail(M.createInvite(d.db, me.id, got.invited, 'member', now)));
    }
    if (byEmail && method === 'DELETE') {
      cancelInvited(d.db, me.id, byEmail[1], byEmail[2], url.searchParams.get('email') ?? '');
      return send(res, 200, { ok: true });
    }
    // The member's settings that follow them to every device.
    const pref = /^\/api\/me\/prefs\/([a-z]{1,30})$/.exec(path);
    if (pref) return await handlePrefs(d.db, me.id, req, res, pref[1], now);
    // The member's pattern library and pattern shares.
    if (path === '/api/patterns' || path.startsWith('/api/patterns/')) return await handlePatterns(d.db, me.id, req, res, path, url.searchParams, now);
    // A cave's scanned pages: kept in the scans folder (none set: the server keeps no pages).
    const sc = /^\/api\/caves\/([A-Za-z0-9_-]{8,64})\/scans(?:\/([0-9a-f]{64}))?$/.exec(path);
    if (sc) return d.scansDir ? await handleScans(d.db, d.scansDir, me.id, req, res, sc[1], sc[2] ?? '', now) : send(res, 404, { error: 'not-found' });
    if (path === '/api/devices' || path === '/api/caves' || path.startsWith('/api/caves/')) {
      await handleRooms(d.db, me.id, req, res, now, studio !== null);
      // a deleted cave's pages go with it (a file another cave still uses stays)
      if (d.scansDir && method === 'DELETE' && /^\/api\/caves\/[A-Za-z0-9_-]{8,64}$/.test(path) && res.statusCode === 200) sweepScans(d.db, d.scansDir);
      // and its old Capture shots' files (no route serves them any more)
      const gone = /^\/api\/caves\/([A-Za-z0-9_-]{8,64})$/.exec(path);
      if (d.capturesDir && method === 'DELETE' && gone && res.statusCode === 200) sweepCaptures(d.db, d.capturesDir, gone[1]);
      return;
    }
    // What CaveStudio shows on its user button. Not `/api/me`: its pass unlocks CaveCAD itself.
    if (path === '/api/studio-me' && method === 'GET') {
      return send(res, 200, { name: me.displayName, email: me.email, colour: me.colour, avatar: me.avatar });
    }
    if (path === '/api/me' && method === 'GET') {
      return send(res, 200, { status: 'member', member: me, drives: M.listDrives(d.db, me.id), firstVisit: r.firstVisit, noticeSeen: M.noticeSeen(d.db, me.id), signups: getSetting(d.db, 'signups'), ...via, pass: signPass(d.passKey, { memberId: me.id, email: me.email, role: me.role }, now) });
    }
    if (path === '/api/me' && method === 'PATCH') {
      const b = await readJson(req);
      if (b.welcomed === true) M.markWelcomed(d.db, me.id, now);
      if (b.noticeSeen === true) M.markNoticeSeen(d.db, me.id);
      return send(res, 200, { member: M.updateProfile(d.db, me.id, { displayName: b.displayName as string | undefined, colour: b.colour as string | undefined, avatar: b.avatar as string | null | undefined }) });
    }
    if (path === '/api/me/drives' && method === 'POST') {
      const b = await readJson(req);
      return send(res, 200, { drive: M.addDrive(d.db, me.id, b.provider as M.DriveProvider, String(b.accountLabel ?? ''), now) });
    }
    // Every current member's name and email, for an owner picking guests for a cave's room (cave owners only).
    if (path === '/api/members/directory' && method === 'GET') {
      if (!ownsAnyCave(d.db, me.id)) return send(res, 403, { error: 'not-owner' });
      return send(res, 200, { members: M.listMembers(d.db).map((m) => ({ id: m.id, name: m.displayName, email: m.email })) });
    }
    const drive = /^\/api\/me\/drives\/([^/]+)$/.exec(path);
    if (drive && method === 'DELETE') {
      M.removeDrive(d.db, me.id, drive[1]);
      return send(res, 200, { ok: true });
    }

    if (path.startsWith('/api/admin/') && me.role !== 'admin') return send(res, 403, { error: 'not-admin' });
    if (path === '/api/admin/members' && method === 'GET') {
      const all = M.listMembers(d.db);
      const names = new Map(all.map((m) => [m.id, m.displayName]));
      return send(res, 200, { members: all.map((m) => ({ ...m, invitedByName: m.invitedBy ? names.get(m.invitedBy) ?? null : null })) });
    }
    const member = /^\/api\/admin\/members\/([^/]+)$/.exec(path);
    if (member && method === 'PATCH') return send(res, 200, { member: M.setRole(d.db, me.id, member[1], (await readJson(req)).role as M.Role) });
    if (member && method === 'DELETE') {
      const goneEmail = (d.db.prepare('SELECT email FROM members WHERE id = ?').get(member[1]) as { email: string } | undefined)?.email;
      M.removeMember(d.db, me.id, member[1], now);
      if (goneEmail) revokeAllFor(d.db, goneEmail, now);
      return send(res, 200, { ok: true });
    }
    if (path === '/api/admin/storage' && method === 'GET') return send(res, 200, storageReport(d.db, { paths: d.storagePaths, limit: d.storageLimit }));
    if (path === '/api/admin/invites' && method === 'GET') return send(res, 200, { invites: M.listInvites(d.db, now) });
    if (path === '/api/admin/invites' && method === 'POST') {
      const b = await readJson(req);
      return send(res, 200, await mail(M.createInvite(d.db, me.id, String(b.email ?? ''), b.role as M.Role, now)));
    }
    if (path === '/api/admin/invite-requests' && method === 'GET') return send(res, 200, { requests: listRequests(d.db) });
    if (path === '/api/admin/invite-requests/dismiss-all' && method === 'POST') return send(res, 200, { ok: true, count: dismissAll(d.db, me.id) });
    const request = /^\/api\/admin\/invite-requests\/([^/]+)\/(approve|dismiss)$/.exec(path);
    if (request && method === 'POST') {
      if (request[2] === 'approve') return send(res, 200, await mail(approveRequest(d.db, me.id, request[1], now)));
      dismissRequest(d.db, me.id, request[1]);
      return send(res, 200, { ok: true });
    }
    const invite = /^\/api\/admin\/invites\/([^/]+)(\/resend)?$/.exec(path);
    if (invite && invite[2] && method === 'POST') return send(res, 200, await mail(M.resendInvite(d.db, me.id, invite[1], now)));
    if (invite && !invite[2] && method === 'DELETE') {
      M.cancelInvite(d.db, me.id, invite[1], now);
      return send(res, 200, { ok: true });
    }
    if (path === '/api/admin/settings/signups' && method === 'PUT') {
      const v = (await readJson(req)).signups;
      if (v !== 'invite' && v !== 'open') return send(res, 400, { error: 'bad-setting' });
      setSetting(d.db, 'signups', v);
      return send(res, 200, { signups: v });
    }
    return send(res, 404, { error: 'not-found' });
  } catch (e) {
    const code = e instanceof Error ? e.message : 'error';
    if (STATUS[code]) return send(res, STATUS[code], { error: code });
    if (e instanceof SyntaxError) return sendBadBody(res, e);
    throw e;
  }
}

/**
 * Serves the web app to everyone. CaveCAD works without an account (caves stay in the visitor's browser); what an
 * account adds is decided by `/api/me` and the member routes, which still refuse anyone who is not a member.
 * `PUBLIC_FILES` stays exported for the tests and the edge check.
 */
export const PUBLIC_FILES = ['/privacy.html', '/favicon.svg', '/favicon-32.png', '/apple-touch-icon.png', '/icon-192.png', '/icon-512.png', '/manifest.webmanifest'];
export async function serveApp(_d: ApiDeps, dist: string, req: IncomingMessage, res: ServerResponse): Promise<void> {
  return serveStatic(dist, req, res);
}
