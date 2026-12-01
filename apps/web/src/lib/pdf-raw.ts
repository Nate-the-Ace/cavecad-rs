// Finds the PDF pages that are nothing but one plain JPEG (what phone scanner apps write), so the JPEG can be kept
// exactly as it is instead of being drawn and compressed again. Anything else (layered scanner output, text,
// masks, odd colour) gives null for that page, and that page is drawn instead (pdf-pages.ts).
// A small reader of plain PDF objects only: a page whose objects sit in a compressed object stream is not found,
// and is drawn. It reads; it never decides alone: pdf-pages.ts also checks each page with pdf.js before using it.

/** A page's JPEG as stored in the PDF, with the size its dictionary gives. */
export type RawJpeg = { bytes: Uint8Array<ArrayBuffer>; width: number; height: number };

/** The PDF as text, one character per byte (search only; bytes are cut from the original). */
function asText(b: Uint8Array): string {
  let s = '';
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000));
  return s;
}

/** Where each plain object's body starts (`12 0 obj` → just after it), the last one of a number winning (updates). */
function objectIndex(t: string): Map<number, number> {
  const at = new Map<number, number>();
  const re = /(?:^|[\s>\]])(\d+)\s+(\d+)\s+obj\b/g;
  for (let m; (m = re.exec(t)); ) at.set(Number(m[1]), m.index + m[0].length);
  return at;
}

/** The dictionary text starting at `from` (the first `<<`), with nested dictionaries kept whole. */
function dictAt(t: string, from: number): string | null {
  const start = t.indexOf('<<', from);
  if (start < 0 || start - from > 64) return null;
  let depth = 0;
  for (let i = start; i < t.length - 1; i++) {
    if (t[i] === '<' && t[i + 1] === '<') { depth++; i++; }
    else if (t[i] === '>' && t[i + 1] === '>') { depth--; i++; if (depth === 0) return t.slice(start, i + 1); }
  }
  return null;
}

/** The value text after `/Key` in a dictionary, at the top level only (a nested dictionary, array, ref or name). */
function valueOf(dict: string, key: string): string | null {
  let depth = 0;
  for (let i = 2; i < dict.length - 2; i++) {
    const c = dict[i];
    if (c === '<' && dict[i + 1] === '<') { depth++; i++; continue; }
    if (c === '>' && dict[i + 1] === '>') { depth--; i++; continue; }
    if (c === '[') { depth++; continue; }
    if (c === ']') { depth--; continue; }
    if (depth !== 0 || c !== '/') continue;
    const name = /^\/([^\s/<>[\]()]+)/.exec(dict.slice(i))?.[1];
    if (name !== key) continue;
    const rest = dict.slice(i + 1 + name.length).replace(/^\s+/, '');
    if (rest.startsWith('<<')) return dictAt(rest, 0);
    if (rest.startsWith('[')) return rest.slice(0, rest.indexOf(']') + 1);
    return /^(\d+\s+\d+\s+R|\/[^\s/<>[\]()]+|-?[\d.]+|true|false)/.exec(rest)?.[1] ?? null;
  }
  return null;
}

const refNum = (v: string | null) => (v && /^(\d+)\s+\d+\s+R$/.test(v) ? Number(v.split(/\s+/)[0]) : null);

/** Returns the JPEG of each page that is one plain JPEG and nothing else, null for every other page. Null if unreadable. */
export function rawPageJpegs(pdf: Uint8Array<ArrayBuffer>): (RawJpeg | null)[] | null {
  const t = asText(pdf);
  const at = objectIndex(t);
  const obj = (n: number | null) => (n === null || !at.has(n) ? null : dictAt(t, at.get(n)!));
  /** A dictionary value given inline or as a reference. */
  const resolve = (v: string | null) => (v?.startsWith('<<') ? v : obj(refNum(v)));
  const trailers = [...t.matchAll(/trailer\s*(<<)/g)].map((m) => dictAt(t, m.index! + m[0].length - 2));
  let root = refNum(trailers.map((d) => d && valueOf(d, 'Root')).filter(Boolean).pop() ?? null);
  if (root === null) {
    // a cross-reference stream instead of a trailer: its dictionary names the root too
    const x = /\/Type\s*\/XRef[^]*?\/Root\s+(\d+)\s+\d+\s+R/.exec(t) ?? /\/Root\s+(\d+)\s+\d+\s+R[^]*?\/Type\s*\/XRef/.exec(t);
    root = x ? Number(x[1]) : null;
  }
  const catalog = obj(root);
  if (!catalog) return null;

  const pages: string[] = [];
  const walk = (node: string | null, depth: number): boolean => {
    if (!node || depth > 32) return false;
    if (/\/Type\s*\/Page\b(?!s)/.test(node)) { pages.push(node); return true; }
    const kids = valueOf(node, 'Kids');
    if (!kids) return false;
    for (const m of kids.matchAll(/(\d+)\s+\d+\s+R/g)) if (!walk(obj(Number(m[1])), depth + 1)) return false;
    return true;
  };
  if (!walk(obj(refNum(valueOf(catalog, 'Pages'))), 0)) return null;

  return pages.map((page) => {
    const xobjects = resolve(valueOf(resolve(valueOf(page, 'Resources')) ?? '', 'XObject'));
    if (!xobjects) return null;
    const refs = [...xobjects.matchAll(/\/[^\s/<>[\]()]+\s+(\d+)\s+\d+\s+R/g)];
    if (refs.length !== 1) return null; // more than one picture (layers, logos): drawn
    const n = Number(refs[0][1]);
    const img = obj(n);
    if (!img || !/\/Subtype\s*\/Image\b/.test(img)) return null;
    const filter = valueOf(img, 'Filter');
    if (filter !== '/DCTDecode' && !/^\[\s*\/DCTDecode\s*\]$/.test(filter ?? '')) return null; // plain JPEG only
    if (valueOf(img, 'Decode') || valueOf(img, 'SMask') || valueOf(img, 'Mask') || valueOf(img, 'ImageMask') === 'true') return null;
    const cs = valueOf(img, 'ColorSpace');
    if (cs !== '/DeviceRGB' && cs !== '/DeviceGray') return null; // CMYK and others look wrong outside a PDF reader
    const width = Number(valueOf(img, 'Width'));
    const height = Number(valueOf(img, 'Height'));
    let len = Number(valueOf(img, 'Length'));
    const lenRef = refNum(valueOf(img, 'Length'));
    if (lenRef !== null) len = Number(/^\s*(\d+)/.exec(t.slice(at.get(lenRef) ?? -1, (at.get(lenRef) ?? 0) + 32))?.[1]);
    const head = t.indexOf('stream', at.get(n)! + img.length);
    if (!(width > 0 && height > 0 && len > 0) || head < 0) return null;
    let start = head + 6;
    if (t[start] === '\r') start++;
    if (t[start] === '\n') start++;
    const bytes = pdf.slice(start, start + len);
    // a whole JPEG: starts with FFD8 and ends with FFD9 (maybe followed by padding)
    if (bytes.length !== len || bytes[0] !== 0xff || bytes[1] !== 0xd8) return null;
    const tail = asText(bytes.subarray(Math.max(0, len - 16)));
    if (!tail.includes('\xff\xd9')) return null;
    return { bytes, width, height };
  });
}
