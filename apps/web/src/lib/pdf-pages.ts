// A scanned PDF becomes one JPEG per page before it goes to the cave: the server keeps pictures only, the PDF itself
// is never uploaded. JPEG, not PNG: on Nathan's 9 real survey PDFs (89 pages, 9.7 MB) PNG pages took 67.7 MB and
// JPEG at quality 0.85 took 13.4 MB, with no visible loss on pencil and paper. A page that already is one plain JPEG
// (phone scanner apps) keeps it unchanged (pdf-raw.ts). pdf.js draws the rest, in a worker, loaded only when a PDF
// is added (it is large). Layered scanner PDFs keep the pencil in 1-bit layers over a soft JPEG: always drawn.
import { scanKind } from './scan-tree';
import { rawPageJpegs, type RawJpeg } from './pdf-raw';

/** Dots per inch pages are drawn at: enough to read a survey book's pencil, small enough to keep the host lean. */
export const PDF_DPI = 150;
/** No side of a page picture is longer than this (a poster-sized PDF page would otherwise be enormous). */
export const MAX_SIDE = 3000;
/** JPEG quality of a page picture (0 to 1). */
export const JPEG_QUALITY = 0.85;

/** The picture names for a PDF's pages, next to it: `Trip 3.pdf` with 12 pages gives `Trip 3 p01.jpg` … `Trip 3 p12.jpg`. */
export function pageNames(pdfPath: string, pages: number): string[] {
  const base = pdfPath.replace(/\.pdf$/i, '');
  const width = Math.max(2, String(pages).length);
  return Array.from({ length: pages }, (_, i) => `${base} p${String(i + 1).padStart(width, '0')}.jpg`);
}

/** The scale a page is drawn at: PDF_DPI, made smaller when a side would pass MAX_SIDE. */
export function pageScale(widthPt: number, heightPt: number): number {
  const scale = PDF_DPI / 72;
  const longest = Math.max(widthPt, heightPt) * scale;
  return longest > MAX_SIDE ? (scale * MAX_SIDE) / longest : scale;
}

type PdfJs = typeof import('pdfjs-dist');
let lib: Promise<PdfJs> | null = null;
function pdfjs(): Promise<PdfJs> {
  lib ??= (async () => {
    const [m, worker] = await Promise.all([import('pdfjs-dist'), import('pdfjs-dist/build/pdf.worker.min.mjs?url')]);
    m.GlobalWorkerOptions.workerSrc = worker.default;
    return m;
  })();
  return lib;
}

/** pdf.js drawing operations a page made of one picture may use (and nothing else: no text, lines or fills). */
const PLAIN_OPS = ['save', 'restore', 'transform', 'dependency', 'paintImageXObject', 'setGState'] as const;

/**
 * The page's own JPEG when the page is that one picture and nothing else (checked by pdf.js too: one picture of the
 * size the PDF says, no rotation, nothing else drawn, filling the page), so it is kept unchanged; null to draw it.
 */
async function keptJpeg(m: PdfJs, page: Awaited<ReturnType<Awaited<ReturnType<PdfJs['getDocument']>['promise']>['getPage']>>, raw: RawJpeg | null): Promise<Uint8Array<ArrayBuffer> | null> {
  if (!raw || page.rotate % 360 !== 0) return null;
  const ops = await page.getOperatorList();
  const allowed = new Set<number>(PLAIN_OPS.map((n) => m.OPS[n]));
  if (ops.fnArray.some((f) => !allowed.has(f))) return null;
  const images = ops.fnArray.flatMap((f, i) => (f === m.OPS.paintImageXObject ? [ops.argsArray[i] as unknown[]] : []));
  if (images.length !== 1 || images[0][1] !== raw.width || images[0][2] !== raw.height) return null;
  const v = page.getViewport({ scale: 1 });
  return Math.abs(raw.width / raw.height - v.width / v.height) < 0.02 * (v.width / v.height) ? raw.bytes : null;
}

/**
 * Makes one JPEG per page. A page that is a single plain JPEG (phone scanner apps) keeps that JPEG byte for byte;
 * any other page (layered scanner output, text) is drawn. `onPage` reports progress (page done, page count).
 */
export async function pdfToPages(path: string, file: Blob, onPage?: (done: number, of: number) => void): Promise<{ pages: Map<string, File>; kept: number }> {
  const m = await pdfjs();
  const data = new Uint8Array(await file.arrayBuffer());
  let raws: (RawJpeg | null)[] | null = null;
  try {
    raws = rawPageJpegs(data);
  } catch {
    raws = null; // not read here: every page is drawn
  }
  const doc = await m.getDocument({ data: data.slice() }).promise; // pdf.js takes its copy away to the worker
  try {
    const names = pageNames(path, doc.numPages);
    const out = new Map<string, File>();
    let kept = 0;
    for (let i = 1; i <= doc.numPages; i++) {
      const page = await doc.getPage(i);
      const name = names[i - 1];
      const file = (bytes: BlobPart) => new File([bytes], name.split('/').pop() ?? name, { type: 'image/jpeg' });
      const own = raws?.length === doc.numPages ? await keptJpeg(m, page, raws[i - 1]) : null;
      if (own) {
        out.set(name, file(own));
        kept++;
        page.cleanup();
        onPage?.(i, doc.numPages);
        continue;
      }
      const base = page.getViewport({ scale: 1 });
      const viewport = page.getViewport({ scale: pageScale(base.width, base.height) });
      const canvas = document.createElement('canvas');
      canvas.width = Math.ceil(viewport.width);
      canvas.height = Math.ceil(viewport.height);
      const ctx = canvas.getContext('2d');
      if (!ctx) throw new Error('this browser cannot draw the page');
      ctx.fillStyle = '#ffffff'; // a PDF page is paper (and a JPEG has no see-through)
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      await page.render({ canvasContext: ctx, viewport }).promise;
      page.cleanup();
      const blob = await new Promise<Blob | null>((ok) => canvas.toBlob(ok, 'image/jpeg', JPEG_QUALITY));
      canvas.width = canvas.height = 0; // let the memory go before the next page
      if (!blob) throw new Error(`page ${i} could not be made into a picture`);
      out.set(name, file(blob));
      onPage?.(i, doc.numPages);
    }
    return { pages: out, kept };
  } finally {
    void doc.destroy();
  }
}

/**
 * Replaces each PDF among the found scans with its pages as JPEGs (the PDF is dropped). Pictures pass through.
 * A PDF that cannot be read is left out and named in `failed`.
 */
export async function splitPdfs(found: Map<string, File>, onProgress?: (text: string) => void): Promise<{ pages: Map<string, File>; failed: string[] }> {
  const pages = new Map<string, File>();
  const failed: string[] = [];
  const pdfs = [...found].filter(([p]) => scanKind(p) === 'pdf');
  for (const [p, f] of found) if (scanKind(p) !== 'pdf') pages.set(p, f);
  for (const [n, [p, f]] of pdfs.entries()) {
    const label = p.split('/').pop() ?? p;
    try {
      const { pages: made } = await pdfToPages(p, f, (done, of) => onProgress?.(`Making pages from ${label}${pdfs.length > 1 ? ` (${n + 1} of ${pdfs.length})` : ''}: ${done} of ${of}…`));
      for (const [name, page] of made) pages.set(name, page);
    } catch {
      failed.push(label);
    }
  }
  return { pages, failed };
}
