// A feedback report: what the person wrote, optionally the app's log, a screenshot and a few facts about
// the app, put in one zip they can save, copy or send. Never the cave itself: no file name, no
// coordinates (the engine's log already redacts them), only counts.

import { cave } from './cave.svelte';
import { engine, loadBuildInfo } from './engine';
import { panelState } from './workspace.svelte';
import { pageErrors } from './diagnostics';
import { zip } from './zip';
import { desktopBearer } from './desktop-signin';

export type FeedbackKind = 'bug' | 'idea' | 'question';
export const KIND_LABEL: Record<FeedbackKind, string> = { bug: 'Something is wrong', idea: 'An idea', question: 'A question' };

export interface Draft {
  kind: FeedbackKind;
  message: string;
  includeLog: boolean;
  includeDetails: boolean;
  /** A PNG of the screen, if one was taken or attached. */
  screenshot: Blob | null;
}

/** The engine's log and the page's own errors, as plain lines. */
export function logText(): string {
  let lines: string[] = [];
  try {
    lines = engine.events(0).map((e) => `${e.seq} ${e.level.toUpperCase()} ${e.source}: ${e.message}`);
  } catch {
    lines = ['(the engine was not running)'];
  }
  const errs = pageErrors();
  return [...lines.slice(-2000), ...(errs.length ? ['', '--- errors in the page ---', ...errs] : [])].join('\n');
}

/** Facts about the app and the machine that help to reproduce a problem. Counts only, never positions. */
export async function details(): Promise<Record<string, unknown>> {
  const info = await loadBuildInfo().catch(() => null);
  let stations = 0;
  let legs = 0;
  try {
    const s = engine.scene(cave.adjusted);
    stations = s.stations.length;
    legs = s.legs.length;
  } catch {
    // no cave open
  }
  return {
    build: info ? { git: info.git, dirty: info.dirty, builtAt: info.builtAt } : null,
    engine: (() => {
      try {
        return engine.version();
      } catch {
        return 'not loaded';
      }
    })(),
    browser: navigator.userAgent,
    language: navigator.language,
    screen: { width: window.innerWidth, height: window.innerHeight, pixelRatio: window.devicePixelRatio },
    units: cave.units,
    adjusted: cave.adjusted,
    compactRibbon: cave.compactRibbon,
    panelsOpen: Object.keys(panelState.open).filter((k) => panelState.open[k]),
    tool: cave.tool,
    pick: cave.pick.kind,
    stations,
    legs,
  };
}

/** The report as a zip, and its text (for copying). */
export async function buildReport(d: Draft): Promise<{ name: string; zip: Uint8Array; text: string }> {
  const enc = new TextEncoder();
  const when = new Date();
  const facts = d.includeDetails ? await details() : null;
  const text = [`${KIND_LABEL[d.kind]}`, `Sent ${when.toISOString()}`, '', d.message.trim() || '(no message)', ...(facts ? ['', 'About the app:', JSON.stringify(facts, null, 2)] : [])].join('\n');
  // report.json is what the feedback receiver reads: an id, the kind, a one-line summary and where it came from.
  const id = Array.from(crypto.getRandomValues(new Uint8Array(3)), (b) => b.toString(16).padStart(2, '0')).join('');
  const first = d.message.trim().split('\n')[0].slice(0, 80);
  const info = await loadBuildInfo().catch(() => null);
  const attachments = ['feedback.txt', ...(d.includeLog ? ['log.txt'] : []), ...(d.screenshot ? ['screenshot.png'] : [])];
  const report = { id, type: d.kind, summary: first || KIND_LABEL[d.kind], email: '', os: navigator.platform || '', cavecad: { version: `web ${info ? info.git + (info.dirty ? '+' : '') : 'unknown'}` }, attachments };
  const files = [{ name: 'report.json', data: enc.encode(JSON.stringify(report)) }, { name: 'feedback.txt', data: enc.encode(text) }];
  if (d.includeLog) files.push({ name: 'log.txt', data: enc.encode(logText()) });
  if (d.screenshot) files.push({ name: 'screenshot.png', data: new Uint8Array(await d.screenshot.arrayBuffer()) });
  const stamp = when.toISOString().replace(/[:T]/g, '-').slice(0, 19);
  return { name: `cavecad-feedback-${stamp}.zip`, zip: zip(files, when), text };
}

/** Saves bytes as a file download. */
export function download(name: string, bytes: Uint8Array, type = 'application/zip') {
  const url = URL.createObjectURL(new Blob([bytes as BlobPart], { type }));
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 5000);
}

const BASE = (import.meta.env.VITE_ACCOUNT_BASE as string | undefined) ?? '';

const WHY: Record<string, string> = {
  // a person cannot fix the relay's key
  key: 'Feedback could not be sent right now.',
  'too-big': 'The report is too big to send. Leave the screenshot out, or save the report instead.',
  busy: 'Too many reports were sent this hour. Try again later, or save the report instead.',
  'bad-zip': 'The report could not be read.',
  'no-report': 'The report could not be read.',
};
const CANNOT = 'This copy of CaveCAD cannot send reports right now. Save the report instead.';

/** Sends the report through CaveCAD's server (POST /api/feedback), which holds the feedback address and key. Returns what happened in words. */
export async function send(name: string, bytes: Uint8Array): Promise<{ ok: boolean; message: string }> {
  try {
    const bearer = desktopBearer();
    const r = await fetch(`${BASE}/api/feedback?name=${encodeURIComponent(name)}`, {
      method: 'POST',
      headers: { 'content-type': 'application/zip', ...(bearer ? { Authorization: 'Bearer ' + bearer } : {}) },
      body: bytes as BodyInit,
    });
    const out = (await r.json().catch(() => null)) as { ok?: boolean; error?: string } | null;
    if (out?.ok) return { ok: true, message: 'Sent. Thank you.' };
    if (r.status === 413) return { ok: false, message: WHY['too-big'] };
    const why = WHY[out?.error ?? ''];
    return { ok: false, message: why ? (why.endsWith('instead.') ? why : `${why} Save the report instead.`) : CANNOT };
  } catch {
    return { ok: false, message: CANNOT };
  }
}
