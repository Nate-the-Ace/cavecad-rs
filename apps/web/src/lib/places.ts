// Finding a place by name for the entrance picker: towns, streams, hollows, summits and the like from the USGS
// geographic names (The National Map, the same source as the imagery). Asked only when the person presses Enter, and
// only with the words they typed: never the cave's name or a coordinate. Never log the words.

/** A named place: what it is ("Valley"), its county and state, and where. */
export type Place = { name: string; kind: string; where: string; lat: number; lon: number };

const NAMES = 'https://carto.nationalmap.gov/arcgis/rest/services/geonames/MapServer';
/** Towns (incorporated, census, other), landforms, streams (at the mouth), other water, crossings. */
const LAYERS = [1, 2, 3, 5, 6, 7, 10];
const MOST = 12;

/** The words as typed: the name, and the state when it ends in one ("Mill Hollow, KY"). Null when there is too little to look for. */
export function placeWords(typed: string): { name: string; state: string } | null {
  const m = typed.trim().match(/^(.*?)(?:,\s*([A-Za-z]{2}))?$/);
  const name = (m?.[1] ?? '').replace(/[%_\\]/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 80);
  return name.length < 2 ? null : { name, state: (m?.[2] ?? '').toUpperCase() };
}

/** The address that asks one layer for names holding the words. */
export function placeUrl(layer: number, words: { name: string; state: string }): string {
  const text = words.name.toUpperCase().replace(/'/g, "''");
  const q = new URLSearchParams({
    where: `UPPER(gaz_name) LIKE '%${text}%'${words.state ? ` AND state_alpha='${words.state}'` : ''}`,
    outFields: 'gaz_name,gaz_featureclass,state_alpha,county_name',
    returnGeometry: 'true',
    outSR: '4326',
    geometryPrecision: '5',
    resultRecordCount: '100',
    f: 'json',
  });
  return `${NAMES}/${layer}/query?${q}`;
}

type Answer = { error?: { message?: string }; features?: { attributes?: Record<string, unknown>; geometry?: { points?: number[][]; x?: number; y?: number } }[] };

/** The places in one layer's answer; anything without a name and a point is left out. Throws when the service refused. */
export function readPlaces(answer: Answer): Place[] {
  if (answer.error) throw new Error(answer.error.message || 'refused');
  return (answer.features ?? []).flatMap((f) => {
    const a = f.attributes ?? {};
    const word = (k: string) => (typeof a[k] === 'string' ? (a[k] as string).trim() : '');
    const [lon, lat] = f.geometry?.points?.[0] ?? [f.geometry?.x, f.geometry?.y];
    if (!word('gaz_name') || typeof lat !== 'number' || typeof lon !== 'number' || Math.abs(lat) > 90 || Math.abs(lon) > 180) return [];
    const county = word('county_name');
    return [{ name: word('gaz_name'), kind: word('gaz_featureclass'), where: [county && `${county} County`, word('state_alpha')].filter(Boolean).join(', '), lat, lon }];
  });
}

/** Best first: the very name, then names that start with the words, then the rest; one of each place, a dozen at most. */
export function rankPlaces(all: Place[], name: string): Place[] {
  const n = name.toUpperCase();
  const rank = (p: Place) => (p.name.toUpperCase() === n ? 0 : p.name.toUpperCase().startsWith(n) ? 1 : 2);
  const seen = new Set<string>();
  return [...all]
    .sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name) || a.where.localeCompare(b.where))
    .filter((p) => {
      const key = `${p.name}|${p.kind}|${p.where}`;
      return !seen.has(key) && !!seen.add(key);
    })
    .slice(0, MOST);
}

/** Looks the words up. Some layers failing still gives the rest; all of them failing throws. */
export async function findPlaces(typed: string, signal?: AbortSignal, get: typeof fetch = fetch): Promise<Place[]> {
  const words = placeWords(typed);
  if (!words) return [];
  const answers = await Promise.allSettled(
    LAYERS.map(async (layer) => {
      const r = await get(placeUrl(layer, words), { signal, credentials: 'omit', referrerPolicy: 'no-referrer' });
      if (!r.ok) throw new Error(`HTTP ${r.status}`);
      return readPlaces((await r.json()) as Answer);
    }),
  );
  if (answers.every((a) => a.status === 'rejected')) throw new Error('Places could not be looked up');
  return rankPlaces(answers.flatMap((a) => (a.status === 'fulfilled' ? a.value : [])), words.name);
}
