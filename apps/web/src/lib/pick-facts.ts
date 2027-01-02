// The facts `lib/ribbon-groups.ts` decides from, read off a pick's subjects (lib/property-defs.ts). Browser-side: it
// asks the symbol, fill and pattern registries, which the Node tests cannot load.
import type { AnySubject, DrawnInfo } from './property-defs';
import type { PhotoInfo, ShotDetail } from './engine';
import type { PickFacts } from './ribbon-groups';
import type { ScanPageData } from './scan-props';
import type { FrameData } from './sheet-props';
import { isStampKind } from './symbols';
import { isFillKind } from './fills';
import { patternFor } from './pattern-focus.svelte';
import { otherLevel } from './line-level';

/** What is picked, for the tab's title, What group and actions. `kindName` names a draw kind (`wall` → `Wall`). */
export function factsOf(subjects: AnySubject[], kindName: (kind: string) => string): PickFacts {
  const f: PickFacts = { stations: 0, legs: 0, splays: 0, drawn: [], photos: 0, clips: 0, voices: 0, trips: 0, members: 0, pages: 0, scans: 0, pageLinked: false, others: 0, frames: 0, cells: 0, grids: 0, sheets: 0, halo: 0, layers: 0 };
  for (const s of subjects) {
    if (s.type === 'station') f.stations += 1;
    else if (s.type === 'shot') {
      if ((s.data as ShotDetail).splay) f.splays += 1;
      else f.legs += 1;
    } else if (s.type === 'drawn') {
      const i = s.data as DrawnInfo;
      // Other level is asked only for ONE picked Map line (it reads where the line hangs)
      const level = subjects.length === 1 && i.view === 'map' && !isStampKind(i.kind) && otherLevel(s.id) !== null;
      f.drawn.push({ kind: i.kind, label: kindName(i.kind), symbol: isStampKind(i.kind), fill: isFillKind(i.kind), customFill: i.kind === 'fill-custom', leader: i.kind === 'callout', map: i.view === 'map', pattern: !!patternFor(s.id), otherLevel: level });
    } else if (s.type === 'photo') {
      if ((s.data as PhotoInfo).seconds !== null) f.clips += 1;
      else f.photos += 1;
    } else if (s.type === 'voice') f.voices += 1;
    else if (s.type === 'trip') f.trips += 1;
    else if (s.type === 'member') f.members += 1;
    else if (s.type === 'scan' || s.type === 'sketch') f.scans += 1;
    else if (s.type === 'scanpage') {
      f.pages += 1;
      // one page alone can be aligned or trimmed: its trips follow from its matches, so none is needed first
      // (a hidden page never shows, so the work would land on whichever page is on show)
      f.pageLinked = subjects.length === 1 && !(s.data as ScanPageData).hidden;
    } else if (s.type === 'viewframe') {
      if ((s.data as FrameData).frame.shows.startsWith('section:')) f.cells += 1;
      else f.frames += 1;
    } else if (s.type === 'sectiongrid') f.grids += 1;
    else if (s.type === 'sheet') f.sheets += 1;
    else if (s.type === 'halo') f.halo += 1;
    else if (s.type === 'layer') f.layers = (f.layers ?? 0) + 1;
    else f.others += 1;
  }
  return f;
}
