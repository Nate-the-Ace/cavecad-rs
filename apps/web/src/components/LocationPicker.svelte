<script lang="ts">
  // Where the cave is: find the area by a place's name, then click the entrance on the USGS aerial or topo map; or type its coordinate
  // (decimal or degrees, minutes and seconds); or take this device's own location (standing at or near the entrance).
  // The device is asked where it is (and the person for the permission) only when Use Current Location is pressed. Says which station the entrance is; a cave with none gets A1. The coordinate is shown to the person
  // only: it is never logged and never put in the app's address.
  import 'leaflet/dist/leaflet.css';
  import type * as Leaflet from 'leaflet';
  import { onMount, untrack } from 'svelte';
  import { LocateFixed, Search } from '@lucide/svelte';
  import { openLocationSettingsNative } from '../lib/desktop';
  import { parseLatLon } from '../lib/latlon-text';
  import { cave } from '../lib/cave.svelte';
  import { formatLength } from '../lib/units';
  import { devicePosition, NoFix } from '../lib/locate';
  import { BASEMAPS, MOST_ZOOM, TILE_ZOOM } from '../lib/usgs-tiles';
  import { findPlaces, placeWords, type Place } from '../lib/places';

  let {
    start = null,
    station = null,
    stations,
    onpick,
    oncancel,
  }: {
    start?: { lat: number; lon: number } | null;
    station?: string | null;
    stations: { id: string; label: string }[];
    /** `station`: '' when the cave has none (its entrance is to be made). `accuracy`: how far off the device's location may be (metres), when it came from the device. */
    onpick: (p: { lat: number; lon: number; station: string; source: 'map' | 'typed' | 'device'; accuracy?: number }) => void;
    oncancel: () => void;
  } = $props();

  let el = $state<HTMLDivElement>();
  let point = $state<{ lat: number; lon: number } | null>(null);
  let source = $state<'map' | 'typed' | 'device'>('map');
  /** The device's location: how far off it may be (metres), while it is the point. */
  let accuracy = $state<number | null>(null);
  let locating = $state(false);
  let noFix = $state<NoFix | null>(null);
  let find = $state('');
  /** What the search found, and what it says instead of places. */
  let places = $state<Place[] | null>(null);
  let said = $state('');
  let asking: AbortController | null = null;
  let finder = $state<HTMLDivElement>();
  let gone = false;
  let ring: Leaflet.Circle | null = null;
  let text = $state('');
  let bad = $state(false);
  /** The entrance station: the one suggested, else the first. */
  let chosen = $state(untrack(() => (station && stations.some((s) => s.id === station) ? station : (stations[0]?.id ?? ''))));
  let mapFailed = $state('');
  let map: Leaflet.Map | null = null;
  let marker: Leaflet.CircleMarker | null = null;
  let L: typeof Leaflet | null = null;

  const fmt = (p: { lat: number; lon: number }) => `${p.lat.toFixed(6)}, ${p.lon.toFixed(6)}`;

  function place(p: { lat: number; lon: number }, pan: boolean) {
    point = p;
    if (!map || !L) return;
    if (marker) marker.setLatLng([p.lat, p.lon]);
    else marker = L.circleMarker([p.lat, p.lon], { radius: 8, color: '#fff', weight: 2, fillColor: '#e4572e', fillOpacity: 0.9 }).addTo(map);
    if (pan) map.setView([p.lat, p.lon], Math.max(map.getZoom(), 16));
  }

  function clearRing() {
    ring?.remove();
    ring = null;
    accuracy = null;
  }

  /** Asks the device where it is, and puts the entrance there to start from. */
  async function locate() {
    locating = true;
    noFix = null;
    try {
      const fix = await devicePosition();
      if (gone) return;
      const p = { lat: fix.lat, lon: fix.lon };
      clearRing();
      accuracy = Math.max(1, Math.round(fix.accuracy));
      text = fmt(p);
      bad = false;
      source = 'device';
      place(p, true);
      if (map && L) {
        ring = L.circle([p.lat, p.lon], { radius: fix.accuracy, color: '#4ea1ff', weight: 1.5, fillOpacity: 0.12 }).addTo(map);
        map.fitBounds(ring.getBounds(), { maxZoom: 18, padding: [30, 30] });
      }
    } catch (e) {
      noFix = e instanceof NoFix ? e : new NoFix('nofix');
    } finally {
      locating = false;
    }
  }

  /** Enter in the search: a coordinate becomes the entrance; words are looked up, and a place chosen only moves the map. */
  async function search() {
    asking?.abort();
    places = null;
    said = '';
    if (parseLatLon(find)) {
      text = find.trim();
      readTyped();
      return;
    }
    if (!placeWords(find)) return;
    const mine = (asking = new AbortController());
    said = 'Looking…';
    try {
      const found = await findPlaces(find, mine.signal);
      if (asking !== mine) return;
      places = found;
      said = found.length ? '' : 'No place by that name';
    } catch {
      if (asking === mine) said = 'Places could not be looked up';
    }
  }

  function closePlaces() {
    asking?.abort();
    asking = null;
    places = null;
    said = '';
  }

  function goTo(p: Place) {
    find = p.name;
    closePlaces();
    map?.setView([p.lat, p.lon], 15);
  }

  function findKeys(e: KeyboardEvent) {
    if (e.key === 'Enter' && e.target instanceof HTMLInputElement) (e.preventDefault(), void search());
    else if (e.key === 'Escape' && (places || said)) (e.stopPropagation(), closePlaces());
    else if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && places?.length) {
      e.preventDefault();
      const rows = [...(finder?.querySelectorAll('button') ?? [])];
      const at = rows.indexOf(document.activeElement as HTMLButtonElement) + (e.key === 'ArrowDown' ? 1 : -1);
      if (at < 0) finder?.querySelector('input')?.focus();
      else rows[Math.min(at, rows.length - 1)]?.focus();
    }
  }

  onMount(() => {
    if (start) {
      point = start;
      text = fmt(start);
    }
    (async () => {
      try {
        L = (await import('leaflet')).default;
        if (gone || !el) return;
        map = L.map(el).setView(start ? [start.lat, start.lon] : [37.5, -86.0], start ? 16 : 7);
        const layers = Object.fromEntries(
          BASEMAPS.map((b) => {
            const layer = L!.tileLayer(b.url, { maxZoom: MOST_ZOOM, maxNativeZoom: TILE_ZOOM, attribution: 'Maps and places: USGS The National Map' });
            // a map whose pictures all fail says so; the first that comes takes it back
            let came = false;
            layer.on('loading', () => (came = false));
            layer.on('tileload', () => ((came = true), (mapFailed = '')));
            layer.on('load', () => !came && !gone && map?.hasLayer(layer) && (mapFailed = 'Map pictures could not be loaded'));
            return [b.label, layer];
          }),
        );
        Object.values(layers)[0].addTo(map);
        L.control.layers(layers, undefined, { collapsed: false }).addTo(map);
        map.on('click', (e: Leaflet.LeafletMouseEvent) => {
          const p = { lat: e.latlng.lat, lon: e.latlng.lng };
          text = fmt(p);
          bad = false;
          source = 'map';
          clearRing();
          place(p, false);
        });
        if (start) place(start, false);
        queueMicrotask(() => map?.invalidateSize());
      } catch (e) {
        mapFailed = `The map could not be shown (${(e as Error).message}). You can still type the coordinate.`;
      }
    })();
    return () => {
      gone = true;
      asking?.abort();
      map?.remove();
      map = null;
      marker = null;
    };
  });

  /** Reads the typed coordinate; true when it could be read. */
  function readTyped(): boolean {
    if (!text.trim()) {
      bad = false;
      return false;
    }
    const p = parseLatLon(text);
    bad = !p;
    if (!p) return false;
    if (!point || fmt(point) !== fmt(p)) {
      source = 'typed';
      clearRing();
      place(p, true);
    }
    return true;
  }

  function use() {
    if (!readTyped() || !point || (stations.length && !chosen)) return;
    onpick({ lat: point.lat, lon: point.lon, station: chosen, source, ...(source === 'device' && accuracy !== null ? { accuracy } : {}) });
  }

  function keys(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      oncancel();
    }
  }
</script>

<div class="veil" role="presentation" onclick={oncancel}>
  <div class="box dwin" role="dialog" aria-modal="true" aria-label="Where is the cave?" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={keys}>
    <h2>Where is the cave?</h2>
    <div class="top">
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions: Enter, arrows and Escape for the box and what it found -->
      <div class="find" bind:this={finder} role="search" onkeydown={findKeys} onfocusout={(e) => !finder?.contains(e.relatedTarget as Node | null) && closePlaces()}>
        <Search size={16} />
        <input type="search" bind:value={find} placeholder="Town, creek, hollow or coordinate" aria-label="Find a place" autocomplete="off" spellcheck="false" />
        {#if places?.length || said}
          <div class="hits" aria-live="polite">
            {#each places ?? [] as p}<button onclick={() => goTo(p)}><b>{p.name}</b><span>{[p.kind, p.where].filter(Boolean).join(', ')}</span></button>{/each}
            {#if said}<p>{said}</p>{/if}
          </div>
        {/if}
      </div>
      <button class="me" onclick={locate} disabled={locating} title="Only if you are at the entrance: asks this device where it is"><LocateFixed size={16} /> {locating ? 'Finding your location…' : 'Use Current Location'}</button>
    </div>
    {#if accuracy !== null && source === 'device'}<div class="muted" title="CaveCAD looks for the likely entrance in the blue circle once the ground elevation is downloaded">Within about {formatLength(accuracy, cave.units, 0)}</div>{/if}
    {#if noFix}<div class="err" role="alert">{noFix.message} {#if noFix.settings}<button onclick={() => void openLocationSettingsNative()}>Open Location Settings</button>{/if}</div>{/if}
    <div class="map" bind:this={el}></div>
    {#if mapFailed}<p class="err" role="alert">{mapFailed}</p>{/if}
    <div class="fields">
      <label>Coordinate
        <input bind:value={text} placeholder="36.99, -86.44" title={"Or click the entrance on the map. Decimal degrees or 36°59'24\"N 86°26'24\"W"} autocomplete="off" spellcheck="false" oninput={() => (bad = false)} onblur={readTyped} onkeydown={(e) => e.key === 'Enter' && readTyped()} aria-invalid={bad} />
      </label>
      <label>Entrance station
        <select bind:value={chosen}>
          {#if !stations.length}<option value="">A1 (new)</option>{/if}
          {#each stations as s (s.id)}<option value={s.id}>{s.label}</option>{/each}
        </select>
      </label>
    </div>
    {#if bad}<p class="err" role="alert">Couldn't read that coordinate.</p>{/if}
    <div class="row">
      <button onclick={oncancel}>Cancel</button>
      <button class="go" disabled={!text.trim() || bad || (stations.length > 0 && !chosen)} onclick={use}>Use this location</button>
    </div>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.5); display: grid; place-items: center; z-index: 60; }
  .box { width: min(720px, 94vw); max-height: 94vh; overflow: auto; background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: var(--sq, 10px); padding: 18px 20px; display: flex; flex-direction: column; gap: 12px; outline: none; box-sizing: border-box; }
  h2 { margin: 0; font-size: 17px; }
  .top { display: flex; flex-wrap: wrap; gap: 8px; }
  .find { flex: 1; min-width: 220px; position: relative; }
  .find > :global(svg) { position: absolute; left: 9px; top: 50%; transform: translateY(-50%); color: var(--muted); pointer-events: none; }
  .find input { width: 100%; height: 100%; box-sizing: border-box; padding-left: 32px; }
  .hits { position: absolute; z-index: 1; left: 0; right: 0; top: calc(100% + 4px); max-height: 300px; overflow: auto; background: var(--panel-2); border: 1px solid var(--line); border-radius: var(--sq, 6px); box-shadow: 0 8px 24px rgba(0, 0, 0, 0.4); }
  .hits button { width: 100%; display: flex; flex-wrap: wrap; justify-content: space-between; gap: 2px 12px; border: 0; border-radius: 0; background: none; text-align: left; padding: 8px 10px; }
  .hits button:hover, .hits button:focus-visible { background: var(--hover); }
  .hits b { font-weight: 500; }
  .hits span, .hits p { color: var(--muted); }
  .hits p { margin: 0; padding: 8px 10px; font-size: var(--fs, 13px); }
  .me { display: inline-flex; align-items: center; gap: 6px; min-height: 36px; }
  .muted { color: var(--muted); font-size: var(--fs, 13px); }
  .map { isolation: isolate; height: min(420px, 50vh); border: 1px solid var(--line); border-radius: var(--sq, 8px); background: var(--panel-2); }
  .map :global(.leaflet-control-layers) { background: var(--panel); color: var(--text); border: 1px solid var(--line); }
  .map :global(.leaflet-control-layers label) { font-size: var(--fs, 13px); color: var(--text); }
  .fields { display: flex; gap: 12px; flex-wrap: wrap; }
  .fields label:first-child { flex: 1; min-width: 220px; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: var(--small, 12px); color: var(--muted); }
  input, select { font: inherit; font-size: 14px; padding: 6px 8px; border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--panel-2); color: var(--text); }
  input[aria-invalid='true'] { border-color: var(--danger); }
  .err { margin: 0; display: flex; flex-wrap: wrap; align-items: center; gap: 10px; color: var(--danger); font-size: var(--small, 12px); }
  .row { display: flex; justify-content: flex-end; gap: 8px; }
  button { font: inherit; font-size: var(--fs, 13px); padding: 6px 14px; border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--panel-2); color: var(--text); cursor: pointer; }
  button.go { background: var(--accent); border-color: var(--accent); color: #fff; }
  button:disabled { opacity: 0.5; cursor: default; }
</style>
