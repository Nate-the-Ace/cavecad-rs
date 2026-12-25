// A PDF's pages become JPEGs next to it: names sort in page order, and pages are drawn at 150 dpi with a size cap.
import { MAX_SIDE, PDF_DPI, pageNames, pageScale, pagesPresent } from '../src/lib/pdf-pages.ts';
import { scanKind } from '../src/lib/scan-tree.ts';
import { rawPageJpegs } from '../src/lib/pdf-raw.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };

ok(pageNames('2025/Trip 3.pdf', 3).join('|') === '2025/Trip 3 p01.jpg|2025/Trip 3 p02.jpg|2025/Trip 3 p03.jpg', 'names beside the PDF, two digits at least: ' + pageNames('2025/Trip 3.pdf', 3).join('|'));
ok(pageNames('Big.PDF', 120)[0] === 'Big p001.jpg' && pageNames('Big.PDF', 120)[119] === 'Big p120.jpg', 'as many digits as the last page needs, so they sort in order');
ok(pageNames('x.pdf', 2).every((n) => scanKind(n) === 'image'), 'every page is a picture the cave takes');

// --- a PDF beside pictures already made of its pages: those pages are not made again
const has = (pdf: string, pages: number, paths: string[]) => [...pagesPresent(pdf, pages, paths)].sort((a, b) => a - b).join();
ok(has('d/0360_001.pdf', 3, ['d/0360_001 Page 001.bmp', 'd/0360_001 Page 002.bmp', 'd/0360_001 Page 003.bmp']) === '1,2,3', 'Page 001 beside the PDF');
ok(has('d/T.pdf', 2, ['d/T_Page_1.jpg', 'd/T_Page_2.jpg']) === '1,2' && has('d/T .pdf', 1, ['d/T _Page_1.jpg']) === '1', "Acrobat's _Page_1, with a space before it too");
ok(has('d/T.pdf', 2, pageNames('d/T.pdf', 2)) === '1,2' && has('d/T.PDF', 2, ['d/t-p01.png', 'd/t-p02.png']) === '1,2', 'pages CaveCAD made before; any case');
ok(has('d/T.pdf', 7, ['d/T_Page_1.jpg', 'd/T_Page_3.jpg']) === '1,3', 'only some exported: the others are still made');
ok(has('d/T.pdf', 2, ['e/T_Page_1.jpg', 'd/Other_Page_1.jpg', 'd/T_Page_1.pdf', 'd/T_Page_1 old.jpg', 'd/T_Page_0.jpg']) === '', 'another folder, name or kind is not its page');
ok(has('d/T.pdf', 2, ['d/T_Page_1.jpg', 'd/T_Page_9.jpg']) === '', 'more pages than the PDF has: not made from it');
ok(has('d/T.pdf', 2, ['d/T-1.jpg', 'd/T-2.jpg']) === '1,2' && has('d/T.pdf', 3, ['d/T-1.jpg', 'd/T-2.jpg']) === '' && has('d/T.pdf', 1, ['d/T 1.jpg']) === '', 'bare numbers count only as the whole set');

const letter = pageScale(612, 792); // US letter, points
ok(Math.abs(letter - PDF_DPI / 72) < 1e-9, 'a letter page is drawn at 150 dpi');
ok(Math.round(612 * letter) === 1275 && Math.round(792 * letter) === 1650, 'which is 1275 by 1650 pixels');
const poster = pageScale(2592, 3456); // 36 x 48 in
ok(Math.abs(Math.max(2592, 3456) * poster - MAX_SIDE) < 1e-6, 'a poster page is shrunk so its long side is ' + MAX_SIDE);

// --- pages that are one plain JPEG keep it byte for byte (pdf-raw.ts); anything else is drawn
const JPEG = (n: number) => Uint8Array.from([0xff, 0xd8, 0xff, 0xe0, ...Array(n).fill(7), 0xff, 0xd9]);
/** A small PDF: each page lists its pictures as [dictionary extras, bytes]; `lenRef` stores /Length as a reference. */
function pdf(pages: [string, Uint8Array][][], lenRef = false): Uint8Array<ArrayBuffer> {
  const parts: (string | Uint8Array)[] = [];
  const objs: (string | [string, Uint8Array])[] = ['<< /Type /Catalog /Pages 2 0 R >>', ''];
  const kids: number[] = [];
  for (const imgs of pages) {
    const pageNo = objs.length + 1;
    kids.push(pageNo);
    objs.push('');
    const refs = imgs.map(([extra, bytes], k) => {
      const no = objs.length + 1;
      objs.push([`<< /Type /XObject /Subtype /Image /Width 40 /Height 52 /BitsPerComponent 8 ${extra} /Length ${lenRef ? `${no + 1} 0 R` : bytes.length} >>`, bytes]);
      if (lenRef) objs.push(String(bytes.length));
      return `/Im${k} ${no} 0 R`;
    });
    objs[pageNo - 1] = `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 520] /Resources << /XObject << ${refs.join(' ')} >> >> >>`;
  }
  objs[1] = `<< /Type /Pages /Kids [${kids.map((k) => `${k} 0 R`).join(' ')}] /Count ${kids.length} >>`;
  parts.push('%PDF-1.4\n');
  objs.forEach((o, i) => {
    if (typeof o === 'string') parts.push(`${i + 1} 0 obj\n${o}\nendobj\n`);
    else parts.push(`${i + 1} 0 obj\n${o[0]}\nstream\n`, o[1], '\nendstream\nendobj\n');
  });
  parts.push(`trailer\n<< /Size ${objs.length + 1} /Root 1 0 R >>\n%%EOF`);
  const chunks = parts.map((p) => (typeof p === 'string' ? Uint8Array.from(p, (c) => c.charCodeAt(0)) : p));
  const out = new Uint8Array(chunks.reduce((n, c) => n + c.length, 0));
  let at = 0;
  for (const c of chunks) { out.set(c, at); at += c.length; }
  return out;
}
const rgb = '/ColorSpace /DeviceRGB /Filter /DCTDecode';
const j1 = JPEG(30), j2 = JPEG(45);
const simple = rawPageJpegs(pdf([[[rgb, j1]], [['/ColorSpace /DeviceGray /Filter [/DCTDecode]', j2]]]));
ok(simple?.length === 2 && simple[0]?.bytes.length === j1.length && simple[1]?.bytes.length === j2.length, 'two pages of one JPEG each: both kept');
ok(!!simple?.[0] && simple[0].bytes.every((b, i) => b === j1[i]) && simple[0].width === 40 && simple[0].height === 52, 'kept byte for byte, with its size');
const viaRef = rawPageJpegs(pdf([[[rgb, j1]]], true));
ok(viaRef?.[0]?.bytes.length === j1.length, 'a /Length given as a reference is followed');
const no = (extra: string, m: string, bytes = j1) => ok(rawPageJpegs(pdf([[[extra, bytes]]]))?.[0] === null, m);
no('/ColorSpace /DeviceRGB /Filter [/FlateDecode /DCTDecode]', 'a zipped JPEG is drawn');
no('/ColorSpace /DeviceCMYK /Filter /DCTDecode', 'a CMYK JPEG is drawn');
no(rgb + ' /Decode [1 0 1 0 1 0]', 'an inverted JPEG is drawn');
no(rgb + ' /SMask 9 0 R', 'a JPEG with a see-through mask is drawn');
no('/ColorSpace /DeviceGray /Filter /CCITTFaxDecode', 'a fax layer is drawn');
no(rgb, 'bytes that are not a whole JPEG are drawn', Uint8Array.from([1, 2, 3, 4]));
const layered = rawPageJpegs(pdf([[[rgb, j1], ['/ImageMask true /Filter /CCITTFaxDecode', JPEG(5)]]]));
ok(layered?.length === 1 && layered[0] === null, 'a page of a JPEG plus a 1-bit layer (scanner layers) is drawn');
ok(rawPageJpegs(Uint8Array.from('not a pdf', (c) => c.charCodeAt(0))) === null, 'not a PDF: nothing');

if (bad) { console.log(`${bad} failed`); process.exit(1); }
console.log('pdf pages: all ok');
