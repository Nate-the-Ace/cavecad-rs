import type { Action } from './registry';
import { cave, unsaved } from '../cave.svelte';
import { engine } from '../engine';
import { shelf, storeOpenCave } from '../shelf.svelte';
import { closeOpenCave } from '../caves';
import { startCave, openBytes, importPicked, exportData } from '../files';

/** A file moved by the MCP server: the bytes as base64 (or text as utf8). */
const FILE = { type: 'object', description: 'A file: { name, encoding: "base64" | "utf8", data }. Give loadFrom (a path on this computer) to the MCP tool instead and it fills this in.', properties: {} } as const;
const toBytes = (f: { name: string; encoding: string; data: string }): Uint8Array =>
  f.encoding === 'utf8' ? new TextEncoder().encode(f.data) : Uint8Array.from(atob(f.data), (c) => c.charCodeAt(0));
const toBase64 = (b: Uint8Array): string => {
  let s = '';
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000));
  return btoa(s);
};
const needCave = () => { if (!cave.hasCave) throw new Error('No cave is open.'); };
const guard = (discard?: boolean) => { if (!discard && cave.hasCave && unsaved()) throw new Error('The open cave has unsaved changes. Pass discard: true to replace it anyway.'); };
const fileOf = (f: { name?: string; encoding?: string; data?: string } | undefined) => {
  if (!f?.name || !f.data || (f.encoding !== 'base64' && f.encoding !== 'utf8')) throw new Error('"file" must be { name, encoding: "base64" | "utf8", data }.');
  return f as { name: string; encoding: string; data: string };
};
const said = (r: { ok: boolean; message: string } | null): { message: string } => {
  if (!r) throw new Error('Cancelled.');
  if (!r.ok) throw new Error(r.message);
  return { message: r.message };
};

export const caveActions: Action[] = [
  {
    id: 'cave.new', title: 'New cave', phase: 1, mutates: true,
    description: 'Starts a new empty cave with one empty trip, replacing the open one (kept on the shelf at once). Fails with unsaved work unless discard is true.',
    input: { type: 'object', properties: { name: { type: 'string' }, unit: { type: 'string', enum: ['ft', 'm'] }, discard: { type: 'boolean' } }, required: ['name', 'unit'], additionalProperties: false },
    run: (i: { name: string; unit: 'ft' | 'm'; discard?: boolean }) => {
      guard(i.discard);
      const r = startCave(i.name, i.unit, null, true);
      return { ...said(r), summary: engine.shelfSummary() };
    },
  },
  {
    id: 'cave.save', title: 'Keep the cave', phase: 1, mutates: true,
    description: 'Keeps the open cave on the shelf now (and writes its folder, if it has one). The app also does this by itself after every edit; this is for a script that wants to be sure before it moves on.',
    input: { type: 'object', additionalProperties: false },
    run: async () => {
      needCave();
      if (!(await storeOpenCave())) throw new Error(shelf.problem || 'The cave could not be kept.');
      return { shelfId: shelf.currentId, unsaved: unsaved() };
    },
  },
  {
    id: 'cave.openFile', title: 'Open a cave file', phase: 1, mutates: true, transfer: 'in',
    description: 'Opens a CaveCAD file (or a zip holding one, or a TopoDroid zip) given as file. With the MCP tool, give loadFrom: a path on this computer. Fails with unsaved work unless discard is true.',
    input: { type: 'object', properties: { file: FILE, discard: { type: 'boolean' } }, required: ['file'], additionalProperties: false },
    run: async (i: { file: { name: string; encoding: string; data: string }; discard?: boolean }) => {
      guard(i.discard);
      const f = fileOf(i.file);
      return { ...said(await openBytes(f.name, toBytes(f))), summary: engine.shelfSummary() };
    },
  },
  {
    id: 'cave.import', title: 'Import survey data', phase: 1, mutates: true, transfer: 'in',
    description: 'Imports a survey data file (Compass, Walls, Survex, Therion, CSV, a TopoDroid zip) as the cave. With the MCP tool, give loadFrom. Fails with unsaved work unless discard is true.',
    input: { type: 'object', properties: { file: FILE, discard: { type: 'boolean' } }, required: ['file'], additionalProperties: false },
    run: async (i: { file: { name: string; encoding: string; data: string }; discard?: boolean }) => {
      guard(i.discard);
      const f = fileOf(i.file);
      return { ...said(await importPicked([{ name: f.name, bytes: toBytes(f) }])), summary: engine.shelfSummary() };
    },
  },
  {
    id: 'cave.export', title: 'Export the cave', phase: 1, mutates: false, transfer: 'out',
    description: 'Gives the open cave as a file: cavecad (the cave file), dxf, project (zip with scans) or a survey format id (see cave.export with format "list"). With the MCP tool, give saveTo: a path to write it to.',
    input: { type: 'object', properties: { format: { type: 'string' } }, required: ['format'], additionalProperties: false },
    run: async (i: { format: string }) => {
      if (i.format === 'list') return { formats: ['cavecad', 'dxf', 'project', ...engine.surveyFormats().map((f) => f.id)] };
      needCave();
      const r = await exportData(i.format);
      if ('error' in r) throw new Error(r.error);
      const text = r.mime === 'text/plain' || r.mime === 'application/dxf';
      return { file: { name: r.name, mime: r.mime, encoding: text ? 'utf8' : 'base64', data: text ? new TextDecoder().decode(r.bytes) : toBase64(r.bytes), bytes: r.bytes.length } };
    },
  },
  {
    id: 'cave.close', title: 'Close the cave', phase: 1, mutates: true,
    description: 'Puts the open cave away (its changes are kept on the shelf first).',
    input: { type: 'object', additionalProperties: false },
    run: async () => { needCave(); await closeOpenCave(); return { closed: true }; },
  },
];
