// Talks to the CaveCAD server's account API (apps/server/src/api.ts). Pure: the fetch, the address and the
// desktop app's bearer token are passed in, so node tests run it against the real server code.
export type Role = 'admin' | 'member';
export type DriveProvider = 'gdrive' | 'onedrive' | 'dropbox' | 'webdav';
/** One cave's share of one person's storage on the server (name null for a locked or unnamed cave). */
export type CaveUse = { caveId: string; name: string | null; bytes: number };
/** One person's storage on the server, by kind, with their caves biggest first (apps/server/src/storage.ts). */
export type PersonUse = { memberId: string; name: string; colour: string; scans: number; scanCount: number; /** Bytes of the retired CaveCAD Capture's files still kept for old caves (shown as cave data). */ captures: number; captureCount: number; caveData: number; edits: number; total: number; caves: CaveUse[] };
/** The admins' Storage view: everyone biggest first, bytes measured on disk, the unowned rest, the plan's limit. */
export type StorageReport = { people: PersonUse[]; measured: number; system: number; limit: number | null };
export type Member = { id: string; email: string; displayName: string; colour: string; role: Role; provider: string | null; invitedBy: string | null; invitedByName?: string | null; createdAt: number; lastSeenAt: number | null; welcomedAt: number | null; avatar?: string | null };
export type Drive = { id: string; provider: DriveProvider; accountLabel: string; createdAt: number };
export type Invite = { id: string; email: string; role: Role; invitedBy: string; createdAt: number; expiresAt: number };
export type NotInvitedReason = 'none' | 'expired' | 'used' | 'cancelled' | 'other-email';
export type MeResult =
  | { kind: 'member'; member: Member; drives: Drive[]; firstVisit: boolean; noticeSeen?: boolean; signups: 'invite' | 'open'; pass: string; via?: 'tailnet' }
  | { kind: 'not-invited'; email: string; reason: NotInvitedReason; inviter?: string; via?: 'tailnet' }
  | { kind: 'removed'; email: string; via?: 'tailnet' }
  | { kind: 'signed-out' }
  | { kind: 'offline' };
export type InviteRequest = { id: string; email: string; note: string; createdAt: number };
export type InviteMade = { invite: Invite; link: string; emailed: boolean };

/** A refusal from the server, with its code (`not-admin`, `self`, `last-admin`, `already-member`, ...). */
export class AccountError extends Error {
  code: string;
  status: number;
  constructor(code: string, status: number) {
    super(code);
    this.code = code;
    this.status = status;
  }
}

export type ApiConfig = {
  base: string;
  fetch: typeof fetch;
  bearer?: () => string | null;
  /** The desktop app: on a 401, try to get a fresh token; true retries the request once. */
  onUnauthorized?: () => Promise<boolean>;
  /** A member-only call was refused as signed out, after any retry: the sign-in has expired. */
  onSignedOut?: () => void;
};

/** The account API at `base` ('' = this site). Same-origin credentials only: the web app is served by the same
 *  server, and the desktop app sends a bearer instead (the server never allows credentialed cross-origin calls). */
export function accountApi(c: ApiConfig) {
  const headers = (signup?: string) => {
    const h: Record<string, string> = { 'Content-Type': 'application/json' };
    const t = c.bearer?.();
    if (t) h.Authorization = 'Bearer ' + t;
    if (signup) h['X-Cave-Signup'] = signup;
    return h;
  };
  const refused = (res: Response) => res.type === 'opaqueredirect' || res.status === 401;
  /** Sends a request, and once more after a fresh desktop token when the first is refused as signed out. */
  const send = async (path: string, init: () => RequestInit): Promise<Response> => {
    const go = () => c.fetch(c.base + path, { ...init(), credentials: 'same-origin', redirect: 'manual' });
    const res = await go();
    if (refused(res) && c.onUnauthorized && (await c.onUnauthorized())) return go();
    return res;
  };
  const call = async <T>(method: string, path: string, body?: unknown): Promise<T> => {
    const res = await send(path, () => ({ method, headers: headers(), body: body === undefined ? undefined : JSON.stringify(body) }));
    if (refused(res)) {
      c.onSignedOut?.();
      throw new AccountError('signed-out', 401);
    }
    let out: T & { error?: string };
    try {
      out = (await res.json()) as T & { error?: string };
    } catch {
      throw new AccountError('error', res.status);
    }
    if (!res.ok) throw new AccountError(out?.error ?? 'error', res.status);
    return out;
  };

  return {
    /** Who is signed in; `signup` is the token from an invite link. Never throws. */
    async me(signup?: string): Promise<MeResult> {
      let res: Response;
      try {
        res = await send('/api/me', () => ({ headers: headers(signup) }));
      } catch {
        return { kind: 'offline' };
      }
      if (refused(res)) return { kind: 'signed-out' };
      if (!res.ok) return { kind: 'offline' };
      let out: { status: string } & Record<string, unknown>;
      try {
        out = (await res.json()) as { status: string } & Record<string, unknown>;
      } catch {
        return { kind: 'offline' }; // a page in the way (a captive portal, a proxy's error page) is not the server
      }
      if (!out || typeof out !== 'object') return { kind: 'offline' };
      if (out.status === 'member') return { kind: 'member', ...(out as unknown as Omit<Extract<MeResult, { kind: 'member' }>, 'kind'>) };
      const via = out.via === 'tailnet' ? { via: 'tailnet' as const } : {};
      if (out.status === 'removed') return { kind: 'removed', email: String(out.email), ...via };
      return { kind: 'not-invited', email: String(out.email), reason: out.reason as NotInvitedReason, inviter: out.inviter as string | undefined, ...via };
    },
    updateMe: (p: { displayName?: string; colour?: string; avatar?: string | null; welcomed?: boolean; noticeSeen?: boolean }) => call<{ member: Member }>('PATCH', '/api/me', p),
    addDrive: (provider: DriveProvider, accountLabel: string) => call<{ drive: Drive }>('POST', '/api/me/drives', { provider, accountLabel }),
    removeDrive: (id: string) => call<{ ok: true }>('DELETE', `/api/me/drives/${encodeURIComponent(id)}`),
    members: async () => (await call<{ members: Member[] }>('GET', '/api/admin/members')).members,
    setRole: (id: string, role: Role) => call<{ member: Member }>('PATCH', `/api/admin/members/${encodeURIComponent(id)}`, { role }),
    removeMember: (id: string) => call<{ ok: true }>('DELETE', `/api/admin/members/${encodeURIComponent(id)}`),
    invites: async () => (await call<{ invites: Invite[] }>('GET', '/api/admin/invites')).invites,
    invite: (email: string, role: Role) => call<InviteMade>('POST', '/api/admin/invites', { email, role }),
    resend: (id: string) => call<InviteMade>('POST', `/api/admin/invites/${encodeURIComponent(id)}/resend`),
    cancel: (id: string) => call<{ ok: true }>('DELETE', `/api/admin/invites/${encodeURIComponent(id)}`),
    setSignups: (signups: 'invite' | 'open') => call<{ signups: string }>('PUT', '/api/admin/settings/signups', { signups }),
    storage: () => call<StorageReport>('GET', '/api/admin/storage'),
    /** Asks for an invite. Works with no sign-in; the answer is the same whether or not anything was stored. */
    async requestInvite(email: string, note: string): Promise<void> {
      const res = await send('/api/invite-requests', () => ({ method: 'POST', headers: { ...headers(), 'Content-Type': 'application/json' }, body: JSON.stringify({ email, note }) }));
      if (res.status === 400) throw new AccountError('bad-email', 400);
      if (!res.ok) throw new AccountError('error', res.status);
    },
    inviteRequests: async () => (await call<{ requests: InviteRequest[] }>('GET', '/api/admin/invite-requests')).requests,
    approveRequest: (id: string) => call<InviteMade>('POST', `/api/admin/invite-requests/${encodeURIComponent(id)}/approve`),
    dismissRequest: (id: string) => call<{ ok: true }>('POST', `/api/admin/invite-requests/${encodeURIComponent(id)}/dismiss`),
  };
}
export type AccountApi = ReturnType<typeof accountApi>;

// ---- small rules the account page follows, kept here so node tests can check them ----

/** Where a kept offline pass leaves the app: still good, too old to edit with, or not to be trusted at all
 *  (no key in this build, unreadable, or not signed by CaveCAD), which signs out and forgets it. */
export function offlinePhase(why: 'ok' | 'expired' | 'no-key' | 'malformed' | 'signature'): 'offline' | 'offline-expired' | 'anonymous' {
  return why === 'ok' ? 'offline' : why === 'expired' ? 'offline-expired' : 'anonymous';
}

/** The member to show offline: who and what role come from the signed pass, only the name and colour
 *  from the copy kept beside it (which nothing vouches for). */
export function passMember(kept: Member, claims: { memberId: string; email: string; role: Role }): Member {
  return { ...kept, id: claims.memberId, email: claims.email, role: claims.role };
}

/**
 * Where a member lands: the first-sign-in page, the one-time "Where your caves live" notice (welcomed before it
 * existed and not seen it yet), or the app. A server that does not report the notice shows none.
 */
export function arrivalPhase(r: { firstVisit: boolean; noticeSeen?: boolean }): 'welcome' | 'notice' | 'ready' {
  return r.firstVisit ? 'welcome' : r.noticeSeen === false ? 'notice' : 'ready';
}

const MEMBER_PHASES = ['ready', 'offline', 'offline-expired'];

/** Who the person is is not settled yet: the server has not answered, or a member is still on the first-sign-in
 *  page or the one-time notice. Nothing member-only is taken away, or refused, in these phases. */
export const phasePending = (phase: string): boolean => phase === 'loading' || phase === 'welcome' || phase === 'notice';

/** Known not to be a member: free use, not invited, removed. */
export const nonMemberPhase = (phase: string): boolean => phase === 'anonymous' || phase === 'not-invited' || phase === 'removed';

/** Whether a panel in a remembered layout stays: only someone known not to be a member loses the member panels. */
export const layoutKeeps = (phase: string, allowed: boolean): boolean => allowed || !nonMemberPhase(phase);

/** A request to open something member-only: at once, once the phase is known (then asked again), or never. */
export function requestFate(phase: string, allowed: boolean): 'now' | 'later' | 'never' {
  return allowed ? 'now' : phasePending(phase) ? 'later' : 'never';
}

/** An invite link opened signed out goes straight to the sign-in page, once per page load. */
export const autoSignIn = (kind: MeResult['kind'], token: string | undefined, tried: boolean): boolean => kind === 'signed-out' && !!token && !tried;

/** A call refused as signed out means a sign-in ran out only when someone had signed in (not a free user). */
export const signInRanOut = (phase: string, hadMember: boolean): boolean => hadMember || MEMBER_PHASES.includes(phase);

/** The value of a settled call, or `fallback` when it failed. */
export const settledOr = <T>(r: PromiseSettledResult<T>, fallback: T): T => (r.status === 'fulfilled' ? r.value : fallback);

/** Wraps an async job so a call while one is running gets that same run instead of starting another. */
export function singleFlight<T>(job: () => Promise<T>): () => Promise<T> {
  let running: Promise<T> | null = null;
  return () => (running ??= job().finally(() => (running = null)));
}
