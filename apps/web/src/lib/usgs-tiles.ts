// The background maps of the entrance picker, from USGS The National Map. (`USGSImageryTopo`, aerial with roads and
// names in one, is no longer served, found 2026-12-25: the aerial has no names, so the topo map is offered beside it.)
const TILES = 'https://basemap.nationalmap.gov/arcgis/rest/services';

export type Basemap = { id: 'aerial' | 'topo'; label: string; url: string };

export const BASEMAPS: Basemap[] = [
  { id: 'aerial', label: 'Aerial', url: `${TILES}/USGSImageryOnly/MapServer/tile/{z}/{y}/{x}` },
  { id: 'topo', label: 'Topo', url: `${TILES}/USGSTopo/MapServer/tile/{z}/{y}/{x}` },
];

/** The closest zoom USGS has pictures for; closer in, these are enlarged. */
export const TILE_ZOOM = 16;
export const MOST_ZOOM = 19;
