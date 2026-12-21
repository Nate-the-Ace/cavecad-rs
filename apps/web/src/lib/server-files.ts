// A server cave's files: which list each file the server names belongs in, and which files this device keeps that the
// server still lacks. Browser-free, so it runs under node (tests/serverfiles.check.ts). Used by cave-pages.svelte.ts
// (the lists) and keep-file.svelte.ts (the uploads).
import { isPhotoPath } from './photo-files.ts';
import { isTrackPath } from './clip-track.ts';
import { isDepthPath } from './depth-view.ts';
import { isNotePath } from './voice-files.ts';

/**
 * The list a file on the server belongs in: `photos` for a station photo or clip with its direction track and depth (they
 * are found there by path wherever the cave is opened), `notes` for a voice note, `list` (the Scans list) for the rest.
 */
export function serverGroup(path: string): 'photos' | 'notes' | 'list' {
  if (isPhotoPath(path) || isTrackPath(path) || isDepthPath(path)) return 'photos';
  if (isNotePath(path)) return 'notes';
  return 'list';
}

/**
 * Whether the open cave is kept on the CaveCAD server: one with a room is; otherwise a signed-in person's cave (not a
 * sample) is put there. `roomId` is asked only once the engine has `loaded`: panels draw before it has, and a call into
 * the missing wasm throws. Before then a signed-in person's cave counts as a server cave, the answer it gets after.
 */
export function caveOnServer(o: { server: boolean; loaded: boolean; roomId: () => string; signedIn: boolean; sample: boolean }): boolean {
  if (!o.server) return false;
  if (o.loaded && o.roomId()) return true;
  return o.signedIn && !o.sample;
}

/**
 * The photos, clips (with their tracks and depth) and voice notes this device keeps (page store entries) that the server
 * does not have at their path, with their size and sha for the upload queue ('' when the store kept none). Scan pages go
 * up their own way and old Capture shots are only carried, so neither is named.
 */
export function missingOnServer(kept: { path: string; size: number; sha?: string }[], server: { path: string }[]): { path: string; size: number; sha: string }[] {
  const there = new Set(server.map((s) => s.path));
  return kept.filter((k) => serverGroup(k.path) !== 'list' && !there.has(k.path)).map((k) => ({ path: k.path, size: k.size, sha: k.sha ?? '' }));
}
