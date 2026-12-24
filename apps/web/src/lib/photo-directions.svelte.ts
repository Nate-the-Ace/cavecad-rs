// Which way photos and clips look, for the Map, the Profile and the Cross Section (spec "Direction in the views"). At
// rest: the selected station's photos and clips (the picked station, else the station of the photo looked at), each
// with its heading and tilt (true), and a clip's whole sweep from its track. While a clip plays in the desktop Photos
// panel: its direction now. The engine projects (cave_photo::view_direction, with the passage bearing at the station),
// so a pitch with no bearing gets tilt only. Read inside a `$derived` so the views redraw when it changes.
import { cave } from './cave.svelte';
import { engine, type ViewDirection } from './engine';
import { photos } from './photos.svelte';
import { sweepOf, trueHeading } from './clip-track';
import { shownTrack } from './media-span';
import { lensHalfWidths, mediaLayerKind } from './photo-files';

/** One photo's or clip's direction in the three views, and a clip's sweep (degrees, per view). */
export interface DirShown {
  photo: string;
  /** The layer it is on (Photos or Clips: `mediaLayerKind`). */
  layer: 'clip' | 'photo';
  station: string;
  label: string;
  now: ViewDirection;
  mapSweep: [number, number] | null;
  profileSweep: [number, number] | null;
  sectionSweep: [number, number] | null;
}

const deg = (r: number) => (r * 180) / Math.PI;

/** The directions to draw now. `alongOf`: the Profile's band direction at a station (by id), so its part is projected
 *  forward along the band as drawn; the other views leave it out. */
export function shownDirections(alongOf?: (station: string) => [number, number] | null): DirShown[] {
  void cave.version;
  const picked = cave.picks.find((p) => p.kind === 'station')?.id;
  const looked = photos.list.find((p) => p.id === photos.selected);
  const station = picked ?? looked?.station ?? null;
  const play = photos.playing;
  const out: DirShown[] = [];
  for (const p of photos.list) {
    const playing = !!play && play.id === p.id;
    if (!p.station || (p.station !== station && !playing)) continue;
    const aims: [number | null, number | null][] = [playing ? [play!.heading, play!.tilt] : [p.shown_heading, p.shown_tilt]];
    // the sweep: the samples inside the trim span, turned by the heading and tilt correction
    const raw = p.seconds !== null ? photos.tracks[p.id] : null;
    const track = raw ? shownTrack(raw, p) : null;
    if (track) for (const [, h, t] of track.samples) aims.push([trueHeading(h, p.declination), t]);
    let dirs: ViewDirection[];
    try {
      dirs = engine.photoViewDirections(p.station, aims, alongOf?.(p.station) ?? null);
    } catch {
      continue; // the engine is not ready
    }
    const [now, ...sweep] = dirs;
    out.push({
      photo: p.id,
      layer: mediaLayerKind(p),
      station: p.station,
      label: p.station_label,
      now,
      mapSweep: track ? sweepOf(sweep.map((d) => d.map)) : null,
      profileSweep: track ? sweepOf(sweep.map((d) => d.profile)) : null,
      sectionSweep: track ? sweepOf(sweep.map((d) => (d.section && d.along !== null ? deg(Math.atan2(d.section[1], d.section[0])) : null))) : null,
    });
  }
  return out;
}

/** This device's lens half-widths (degrees). */
export function lens(): { h: number; v: number } {
  try {
    return lensHalfWidths(localStorage);
  } catch {
    return lensHalfWidths(null);
  }
}
