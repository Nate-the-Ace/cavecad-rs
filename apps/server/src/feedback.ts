// Limits for POST /api/feedback (the report relay): 10 per hour per address, 200 per hour for everyone.
// Kept in memory (a sliding window), not in the database: a restart forgets the counts, which is acceptable
// here because the relay has its own limits and the route only forwards.
export const FEEDBACK_PER_IP = 10;
export const FEEDBACK_ALL = 200;
const HOUR = 3_600_000;

export function makeFeedbackLimiter(now: () => number = Date.now) {
  const byIp = new Map<string, number[]>();
  let all: number[] = [];
  const fresh = (a: number[], t: number) => a.filter((x) => x > t - HOUR);
  return {
    /** True when one more report from `ip` (already a limiter key, see ipKey) may go; counts it. */
    take(ip: string): boolean {
      const t = now();
      all = fresh(all, t);
      const mine = fresh(byIp.get(ip) ?? [], t);
      if (mine.length >= FEEDBACK_PER_IP || all.length >= FEEDBACK_ALL) {
        if (mine.length) byIp.set(ip, mine); else byIp.delete(ip);
        return false;
      }
      mine.push(t);
      all.push(t);
      byIp.set(ip, mine);
      if (byIp.size > 5000) for (const [k, v] of byIp) if (!fresh(v, t).length) byIp.delete(k);
      return true;
    },
  };
}

/** The biggest report the route takes. */
export const MAX_REPORT_BYTES = 10 * 1024 * 1024;

/** Reads a body of at most `max` bytes; null when it is bigger (nothing past the cap is kept). */
export async function readCapped(req: import('node:http').IncomingMessage, max = MAX_REPORT_BYTES): Promise<Buffer | null> {
  if (Number(req.headers['content-length'] ?? 0) > max) return null;
  const chunks: Buffer[] = [];
  let size = 0;
  for await (const chunk of req) {
    const b = Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk);
    size += b.length;
    if (size > max) return null;
    chunks.push(b);
  }
  return Buffer.concat(chunks);
}

export type FeedbackConfig = { endpoint: string; key: string; fetch?: typeof fetch; timeoutMs?: number };

/** Sends a report to the Apps Script relay. Never returns or throws anything containing the endpoint or key. */
export async function forwardReport(c: FeedbackConfig, zip: Buffer): Promise<{ status: number; body: { ok: boolean; error?: string } }> {
  if (!c.endpoint || !c.key) return { status: 503, body: { ok: false, error: 'not-configured' } };
  try {
    const r = await (c.fetch ?? fetch)(`${c.endpoint}?k=${encodeURIComponent(c.key)}`, {
      method: 'POST',
      headers: { 'content-type': 'text/plain;charset=utf-8' },
      body: zip.toString('base64'),
      signal: AbortSignal.timeout(c.timeoutMs ?? 30_000),
    });
    const out = (await r.json()) as { ok?: unknown; error?: unknown } | null;
    if (out?.ok === true) return { status: 200, body: { ok: true } };
    const error = typeof out?.error === 'string' && /^[a-z-]{1,20}$/.test(out.error) ? out.error : 'relay';
    return { status: error === 'relay' ? 502 : 200, body: { ok: false, error } };
  } catch {
    return { status: 502, body: { ok: false, error: 'relay' } };
  }
}
