// Dev builds only (main.ts loads it under import.meta.env.DEV): `window.__clipWallsDemo('A4')` adds a synthetic clip
// with depth at a station of the open cave, so Walls from clips can be tried in a browser with no phone clip. The clip
// is compass placed (north-aligned frame): eight looks round the station, 1.5 m above it, at flat walls nearer to the
// sides than along the passage. It is a real photo entity (one undo step in Photos) with no picture file; the depth file
// is made here in the depth format (crates/cave-depth `write_posed`) and loaded into the engine. No production surface.

import { changed } from './cave.svelte';
import { engine } from './engine';
import { photos } from './photos.svelte';

const W = 256;
const H = 192;

/** Raw deflate (what miniz_oxide's `compress_to_vec` writes). */
async function deflate(bytes: Uint8Array): Promise<Uint8Array> {
  const s = new Blob([bytes as BlobPart]).stream().pipeThrough(new CompressionStream('deflate-raw'));
  return new Uint8Array(await new Response(s).arrayBuffer());
}

/** A depth file: header JSON, then each frame's time, pose (3×4 row-major, camera to capture) and deflated millimetres. */
async function depthFile(header: object, frames: { t: number; pose: number[]; mm: number }[]): Promise<Uint8Array> {
  const parts: Uint8Array[] = [new TextEncoder().encode('CCDEPTH1')];
  const u32 = (n: number) => {
    const b = new Uint8Array(4);
    new DataView(b.buffer).setUint32(0, n, true);
    return b;
  };
  const h = new TextEncoder().encode(JSON.stringify(header));
  parts.push(u32(h.length), h, u32(frames.length));
  for (const f of frames) {
    const t = new Uint8Array(8);
    new DataView(t.buffer).setFloat64(0, f.t, true);
    const pose = new Uint8Array(48);
    f.pose.forEach((v, i) => new DataView(pose.buffer).setFloat32(i * 4, v, true));
    const raw = new Uint8Array(W * H * 2);
    const dv = new DataView(raw.buffer);
    for (let i = 0; i < W * H; i++) dv.setUint16(i * 2, f.mm, true);
    const z = await deflate(raw);
    parts.push(t, pose, u32(z.length), z);
  }
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) (out.set(p, at), (at += p.length));
  return out;
}

/** Adds the synthetic clip at the station labelled `label`; answers its photo id, or why not. */
async function demo(label: string): Promise<string> {
  const st = engine.scene(true).stations.find((s) => s.label === label);
  if (!st) return `no station ${label}`;
  const sha = Array.from(crypto.getRandomValues(new Uint8Array(32)), (b) => b.toString(16).padStart(2, '0')).join('');
  const r = engine.photoAdd({ ext: 'mov', sha, size: 5, station: st.id, label: '', trip: '', caption: 'Walls from clips: synthetic clip (dev)', heading: null, tilt: null, taken_at: '', seconds: 3 }, 'photos');
  if (typeof r === 'string') return r;
  const [x, y, z] = st.at;
  const c = [x, z + 1.5, -y]; // the capture frame: y up, -z north
  const frames = Array.from({ length: 8 }, (_, i) => {
    const a = (i * Math.PI) / 4; // a turn of the phone about up
    const [co, si] = [Math.cos(a), Math.sin(a)];
    const mm = Math.round(1300 + 1500 * Math.cos(a) ** 2); // farther along the passage than across it
    return { t: 0.2 + i * 0.3, pose: [co, 0, si, c[0], 0, 1, 0, c[1], -si, 0, co, c[2]], mm };
  });
  const header = { version: 1, source: 'lidar', width: W, height: H, video_width: 960, video_height: 720, lens: { fx: 200, fy: 200, cx: 128, cy: 96 }, clip_sha: sha, north_aligned: true, start_camera: c, cards: [], card_times: [], posed: true, video_rotation: 0 };
  const info = engine.depthLoad(r.id, await depthFile(header, frames), sha);
  if (typeof info === 'string') return info;
  photos.list = engine.photoList();
  photos.depth[r.id] = info;
  photos.place[r.id] = engine.clipPlace(r.id);
  changed();
  return r.id;
}

/** Puts `__clipWallsDemo` on the window. */
export function installClipWallsDemo() {
  (window as unknown as { __clipWallsDemo: typeof demo }).__clipWallsDemo = demo;
}
