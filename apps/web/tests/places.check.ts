// Finding a place by name (lib/places.ts): what is asked, what is read back, the order, and what a failure does.
import assert from 'node:assert/strict';
import { findPlaces, placeUrl, placeWords, rankPlaces, readPlaces, type Place } from '../src/lib/places.ts';

assert.deepEqual(placeWords('  Mill   Hollow, ky '), { name: 'Mill Hollow', state: 'KY' });
assert.deepEqual(placeWords('Mammoth Cave'), { name: 'Mammoth Cave', state: '' });
assert.equal(placeWords('100%')!.name, '100', 'a wildcard is not passed on');
assert.equal(placeWords(' a '), null);
assert.equal(placeWords('%%%'), null);

const where = (u: string) => new URL(u).searchParams.get('where');
assert.equal(where(placeUrl(5, { name: "Devil's Den", state: 'AR' })), "UPPER(gaz_name) LIKE '%DEVIL''S DEN%' AND state_alpha='AR'", 'a quote cannot end the words');
assert.equal(new URL(placeUrl(5, { name: 'x y', state: '' })).host, 'carto.nationalmap.gov');

const row = (name: string, points: number[][] | null, county: string | null = 'Example', kind = 'Valley') => ({ attributes: { gaz_name: name, gaz_featureclass: kind, state_alpha: 'KY', county_name: county }, geometry: points ? { points } : undefined });
assert.deepEqual(readPlaces({ features: [row('Mill Hollow', [[-84.9, 36.9], [-85, 37]])] }), [{ name: 'Mill Hollow', kind: 'Valley', where: 'Example County, KY', lat: 36.9, lon: -84.9 }]);
assert.equal(readPlaces({ features: [row('No point', null), row('', [[1, 2]]), row('Off the globe', [[-84, 200]])] }).length, 0);
assert.equal(readPlaces({ features: [row('X', [[1, 2]], null)] })[0].where, 'KY');
assert.throws(() => readPlaces({ error: { message: 'no' } }));

const p = (name: string, w = 'A'): Place => ({ name, kind: 'Valley', where: w, lat: 1, lon: 2 });
assert.deepEqual(rankPlaces([p('Old Mill'), p('Milltown'), p('Mill', 'B'), p('Mill'), p('Mill')], 'mill').map((x) => x.name + x.where), ['MillA', 'MillB', 'MilltownA', 'Old MillA']);
assert.equal(rankPlaces(Array.from({ length: 50 }, (_, i) => p(`Mill ${i}`)), 'mill').length, 12);

let asked = 0;
const some = (async (u: string) => (asked++, String(u).includes('/5/') ? Response.json({ features: [row('Mill Hollow', [[-84.9, 36.9]])] }) : Response.json({ error: { message: 'busy' } }))) as unknown as typeof fetch;
assert.equal((await findPlaces('mill', undefined, some)).length, 1, 'one layer answering is enough');
assert.equal(asked, 7);
assert.deepEqual(await findPlaces('m', undefined, some), [], 'too little to look for asks nothing');
assert.equal(asked, 7);
await assert.rejects(findPlaces('mill', undefined, (async () => new Response('', { status: 500 })) as unknown as typeof fetch));
console.log('places: ok');
