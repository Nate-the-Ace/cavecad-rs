// CaveCAD's own file. A cave is a package (docs/superpowers/specs/2026-11-29-free-tier-and-oplog-design.md): the
// `.cavecad` file is a SQLite database holding the cave's operations (cavedb.ts), and the scans and surface files
// are files in the package folder beside it, never inside the database.
//
// To send a cave as one file, the package is zipped: `<name>.cavecad` plus `scans/<path>` and `surface/...`.
//
// A file from a newer version of the app is refused with a reason (or opened read-only, see cavedb.ts).
// A DXF is an export, not how a cave is saved.

import { unzip } from './unzip.ts';
import { zip, type ZipEntry } from './zip.ts';
import { isCaveFile, readCaveDb, salvageCaveDb, writeCaveDb, type CaveDbSalvage } from './cavedb.ts';

export const EXT = '.cavecad';
export const VERSION = 2;

export interface SurfaceParts {
  /** The `surface` setting's JSON (what was downloaded). */
  record: string;
  photo: Uint8Array | null;
  elevation: Uint8Array | null;
}

export interface Manifest {
  name: string;
  /** The scan pages inside a package, by their path in the scans folder. */
  scans: { path: string; bytes: number }[];
  /** The surface files inside a package, when included. */
  surface?: { path: string; bytes: number }[];
}

export interface Bundle {
  manifest: Manifest;
  /** The cave file's tables as the engine's image JSON (`engine.syncLoadImage` opens it). */
  image: string;
  scans: { path: string; data: Uint8Array }[];
  surface: SurfaceParts | null;
  /** The file's own cave id ('' when it has none): two files are copies of one cave only when these are equal. */
  caveId: string;
  /** The file's database when it holds more than this version reads (hand it back to `pack` when saving that cave). */
  carry: Uint8Array | null;
}

const enc = new TextEncoder();
const dec = new TextDecoder();

/** The bytes of a CaveCAD file: the database alone, or (with scans or surface files) the package zipped for sending. */
export async function pack(opts: { name: string; image: string; scans?: { path: string; data: Uint8Array }[]; extra?: ZipEntry[]; surface?: SurfaceParts | null; carry?: Uint8Array | null }): Promise<Uint8Array> {
  const scans = opts.scans ?? [];
  const sp = opts.surface;
  const surf: ZipEntry[] = sp ? [{ name: 'surface/surface.json', data: enc.encode(sp.record) }, ...(sp.photo ? [{ name: 'surface/photo.jpg', data: sp.photo }] : []), ...(sp.elevation ? [{ name: 'surface/elevation.tif', data: sp.elevation }] : [])] : [];
  const db = await writeCaveDb(opts.image, opts.carry ?? null);
  if (!scans.length && !surf.length && !opts.extra?.length) return db;
  return zip([
    { name: `${opts.name.replace(/[\\/:*?"<>|]+/g, ' ').trim() || 'cave'}${EXT}`, data: db },
    ...scans.map((s) => ({ name: `scans/${s.path}`, data: s.data })),
    ...surf,
    ...(opts.extra ?? []),
  ]);
}

/**
 * Reads whatever a damaged CaveCAD file still holds (the file alone, or the one inside a package), for recovery: see
 * `salvageCaveDb`. `null` when there is no cave file in it at all.
 */
export async function salvage(bytes: Uint8Array): Promise<CaveDbSalvage | { error: string } | null> {
  if (isCaveFile(bytes)) return salvageCaveDb(bytes);
  const files = await unzip(bytes).catch(() => null);
  const inner = files?.find((f) => f.name.toLowerCase().endsWith(EXT) && isCaveFile(f.data));
  return inner ? salvageCaveDb(inner.data) : null;
}

/** Reads a CaveCAD file, or says why not (`null`: it is not one). A file that cannot be read is refused with a reason. */
export async function unpack(bytes: Uint8Array): Promise<Bundle | { error: string } | null> {
  if (isCaveFile(bytes)) {
    const r = await readCaveDb(bytes);
    if ('error' in r) return r;
    return { manifest: { name: r.name, scans: [] }, image: r.image, scans: [], surface: null, caveId: r.caveId, carry: r.carry };
  }
  const files = await unzip(bytes);
  if (!files) return null;
  const byName = new Map(files.map((f) => [f.name, f.data]));
  const scans = files.filter((f) => f.name.startsWith('scans/')).map((f) => ({ path: f.name.slice('scans/'.length), data: f.data }));
  const sj = byName.get('surface/surface.json');
  const surface: SurfaceParts | null = sj ? { record: dec.decode(sj), photo: byName.get('surface/photo.jpg') ?? null, elevation: byName.get('surface/elevation.tif') ?? null } : null;
  // a package: the database, and the files beside it
  const inner = files.find((f) => f.name.toLowerCase().endsWith(EXT) && !f.name.includes('/') && isCaveFile(f.data));
  if (!inner) return null;
  const r = await readCaveDb(inner.data);
  if ('error' in r) return r;
  const surfaceList = files.filter((f) => f.name.startsWith('surface/')).map((f) => ({ path: f.name, bytes: f.data.length }));
  return { manifest: { name: r.name, scans: scans.map((s) => ({ path: s.path, bytes: s.data.length })), ...(surfaceList.length ? { surface: surfaceList } : {}) }, image: r.image, scans, surface, caveId: r.caveId, carry: r.carry };
}
