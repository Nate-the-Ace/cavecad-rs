// Depth points of clips placed by their cards, for the 3D view and the Profile and Cross Section (screen only, never
// printed). A clip not placed by its cards has no points anywhere (spec Part G: the engine gives none), only its path. At rest: every card-placed clip, thinned
// unless zoomed close. While a card-placed clip plays in the Photos panel: its points up to the playing time (they fill
// in as the camera's view passes), faint until its first card is accepted, its path and the camera, and the snap from
// its compass placement onto its card placement at that moment.
import { cave } from './cave.svelte';
import { engine } from './engine';
import { photos } from './photos.svelte';
import { cloudColours, playingFaint } from './depth-view';

/** One clip's points, relative to its station (`origin`, survey metres), with colours by distance from the camera. */
export interface ClipCloud {
  id: string;
  station: string;
  label: string;
  origin: [number, number, number];
  points: Float32Array;
  colours: Float32Array;
  /** Drawn faint: a playing clip before its first card is accepted. */
  faint: boolean;
  firstCard: number | null;
}

const cache = new Map<string, ClipCloud>();

function cloudOf(id: string, upto: number, keep: number): ClipCloud | null {
  const place = photos.place[id];
  const p = photos.list.find((x) => x.id === id);
  if (!place?.origin || !p?.station) return null;
  const key = `${id}|${keep}|${Number.isFinite(upto) ? Math.floor(upto * 4) : 'all'}|${cave.version}`;
  const hit = cache.get(key);
  if (hit) return hit;
  const points = engine.clipCloud(id, upto, keep);
  const c: ClipCloud = { id, station: p.station, label: p.station_label, origin: place.origin, points, colours: cloudColours(points), faint: false, firstCard: place.first_card ?? null };
  if (cache.size > 64) cache.clear();
  cache.set(key, c);
  return c;
}

/** Every card-placed clip's cloud at rest (all of it), thinned to `keep`. */
export function restingClouds(keep: number): ClipCloud[] {
  void cave.version;
  return photos.list.filter((p) => photos.place[p.id]?.by_cards && p.id !== photos.playing?.id).flatMap((p) => cloudOf(p.id, Infinity, keep) ?? []);
}

/** The playing clip: its points so far, its path so far and where the camera is, or null. */
export function playingCloud(keep: number): { cloud: ClipCloud; path: Float32Array; t: number } | null {
  const play = photos.playing;
  const place = play ? photos.place[play.id] : null;
  if (!play || !place) return null;
  const cloud = cloudOf(play.id, play.t, keep);
  return cloud ? { cloud: { ...cloud, faint: playingFaint(play.t, cloud.firstCard, place.by_cards) }, path: engine.clipPath(play.id, play.t), t: play.t } : null;
}
