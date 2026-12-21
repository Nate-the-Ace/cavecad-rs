// Dev builds only (main.ts loads it under import.meta.env.DEV): `window.__syncFromUrl('/local/pitfall.cavecadsync')`
// syncs in a sync file served by the dev server, exactly as Home > Sync from phone… does with a picked file, so a real
// cave with its photos, clips and LiDAR can be tried locally. Put the file in `apps/web/public/local/` (git-ignored:
// real cave data is never committed).
import { syncFromBytes } from './handoff-flow';

async function syncFromUrl(url: string): Promise<string> {
  const res = await fetch(url);
  if (!res.ok) return `Could not read ${url} (${res.status}).`;
  const name = decodeURIComponent(url.slice(url.lastIndexOf('/') + 1));
  const r = await syncFromBytes(name, new Uint8Array(await res.arrayBuffer()));
  return r ? r.message : 'Kept on screen as it was.';
}

/** Puts `__syncFromUrl` on the window; a page opened with `?sync=/local/<file>` syncs that file in once it has started. */
export function installSyncFromUrl(): void {
  (window as unknown as { __syncFromUrl: typeof syncFromUrl }).__syncFromUrl = syncFromUrl;
  const asked = new URLSearchParams(location.search).get('sync');
  if (asked) setTimeout(() => void syncFromUrl(asked).then((m) => console.info('[sync-dev]', m)), 3000);
}
