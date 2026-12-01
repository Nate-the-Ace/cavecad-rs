// CaveCAD's own file. A cave is a package (docs/superpowers/specs/2026-11-29-free-tier-and-oplog-design.md): the
// `.cavecad` file is a SQLite database holding the cave's operations (cavedb.ts), and the scans and surface files
// are files in the package folder beside it, never inside the database.
//
// To send a cave as one file, the package is zipped: `<name>.cavecad` plus `scans/<path>` and `surface/...`.
// Older files are still read: a zip holding `manifest.json` and `cave.json` (the ops as JSON).
//
// A newer version of the app always reads an older file; a file from a newer version is refused with a reason.
// A DXF is an export, not how a cave is saved.

import { unzip } from './unzip.ts';
import { zip, type ZipEntry } from './zip.ts';
import { isCaveFile, readCaveDb, writeCaveDb } from './cavedb.ts';

export const EXT = '.cavecad';
export const VERSION = 1;

export interface SurfaceParts {
  /** The `surface` setting's JSON (what was downloaded). */
  record: string;
  photo: Uint8Array | null;
  elevation: Uint8Array | null;
}

export interface Manifest {
  format: 'cavecad';
  version: number;
  /** The app build that wrote it. */
  app: string;
  name: string;
  savedAt: string;
  /** The scan pages inside, by their path in the scans folder. */
  scans: { path: string; bytes: number }[];
  /** The surface files inside, when included. */
  surface?: { path: string; bytes: number }[];
}

export interface Bundle {
  manifest: Manifest;
  /** The cave's ops, as JSON text. */
  cave: string;
  scans: { path: string; data: Uint8Array }[];
  surface: SurfaceParts | null;
}

const enc = new TextEncoder();
const dec = new TextDecoder();

/** The bytes of a CaveCAD file: the database alone, or (with scans or surface files) the package zipped for sending. */
export async function pack(opts: { name: string; app: string; cave: string; caveId?: string; scans?: { path: string; data: Uint8Array }[]; extra?: ZipEntry[]; surface?: SurfaceParts | null }): Promise<Uint8Array> {
  const scans = opts.scans ?? [];
  const sp = opts.surface;
  const surf: ZipEntry[] = sp ? [{ name: 'surface/surface.json', data: enc.encode(sp.record) }, ...(sp.photo ? [{ name: 'surface/photo.jpg', data: sp.photo }] : []), ...(sp.elevation ? [{ name: 'surface/elevation.tif', data: sp.elevation }] : [])] : [];
  const db = await writeCaveDb({ caveId: opts.caveId || randomId(), name: opts.name, generator: opts.app }, opts.cave);
  if (!scans.length && !surf.length && !opts.extra?.length) return db;
  return zip([
    { name: `${opts.name.replace(/[\\/:*?"<>|]+/g, ' ').trim() || 'cave'}${EXT}`, data: db },
    ...scans.map((s) => ({ name: `scans/${s.path}`, data: s.data })),
    ...surf,
    ...(opts.extra ?? []),
  ]);
}

const randomId = (): string => (typeof crypto !== 'undefined' && 'randomUUID' in crypto ? crypto.randomUUID() : `c${Date.now()}${Math.random().toString(36).slice(2)}`);

function manifestOf(name: string, app: string, scans: { path: string; data: Uint8Array }[], surface: { path: string; bytes: number }[] = []): Manifest {
  return { format: 'cavecad', version: VERSION, app, name, savedAt: '', scans: scans.map((s) => ({ path: s.path, bytes: s.data.length })), ...(surface.length ? { surface } : {}) };
}

/** Reads a CaveCAD file, or says why not (`null`: it is not one). A file from a newer version is refused with a reason. */
export async function unpack(bytes: Uint8Array): Promise<Bundle | { error: string } | null> {
  if (isCaveFile(bytes)) {
    const r = await readCaveDb(bytes);
    if ('error' in r) return r;
    return { manifest: manifestOf(r.meta.name, r.meta.generator, []), cave: r.ops, scans: [], surface: null };
  }
  const files = await unzip(bytes);
  if (!files) return null;
  const byName = new Map(files.map((f) => [f.name, f.data]));
  const scans = files.filter((f) => f.name.startsWith('scans/')).map((f) => ({ path: f.name.slice('scans/'.length), data: f.data }));
  const sj = byName.get('surface/surface.json');
  const surface: SurfaceParts | null = sj ? { record: dec.decode(sj), photo: byName.get('surface/photo.jpg') ?? null, elevation: byName.get('surface/elevation.tif') ?? null } : null;
  // a package: the database, and the files beside it
  const inner = files.find((f) => f.name.toLowerCase().endsWith(EXT) && !f.name.includes('/') && isCaveFile(f.data));
  if (inner) {
    const r = await readCaveDb(inner.data);
    if ('error' in r) return r;
    return { manifest: manifestOf(r.meta.name, r.meta.generator, scans, files.filter((f) => f.name.startsWith('surface/')).map((f) => ({ path: f.name, bytes: f.data.length }))), cave: r.ops, scans, surface };
  }
  // the older form: manifest.json and cave.json
  const m = byName.get('manifest.json');
  const cave = byName.get('cave.json');
  if (!m || !cave) return null;
  let manifest: Manifest;
  try {
    manifest = JSON.parse(dec.decode(m));
  } catch {
    return null;
  }
  if (manifest.format !== 'cavecad') return null;
  if (typeof manifest.version !== 'number' || manifest.version > VERSION) return { error: 'This file was saved by a newer CaveCAD. Update the app to open it.' };
  return { manifest, cave: dec.decode(cave), scans, surface };
}
