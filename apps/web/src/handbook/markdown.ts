// The Handbook's Markdown: the small subset its pages use (headings, paragraphs, lists, bold, code, links between
// pages, images and clips, tables). Everything a page says is escaped, so a page can never put markup or script into the app.
// `resolve` turns a link's page id or an image's file name into its address, or null when there is none (the text
// is kept, the link dropped: the Handbook check reports such links, the reader never meets a dead one).

export type Resolve = (kind: 'link' | 'image', target: string) => string | null;

/**
 * Handles `:::member` ... `:::` blocks (each marker alone on its line): text for members only. With `member` false the
 * block is dropped whole, so a free user's Handbook never mentions a member feature; with it true only the two marker
 * lines go. The pages stay plain Markdown to read in an editor.
 * Markers inside a fenced code block are ordinary text. A block that is never closed ends at the end of the section it
 * is in (the next heading, or the end of the page), so a missing `:::` can never hide unrelated later content.
 */
export function memberBlocks(md: string, member: boolean): string {
  const lines = md.replace(/\r\n?/g, '\n').split('\n');
  const fenceOf = (t: string) => /^(`{3,}|~{3,})$|^(`{3,}|~{3,})\S*/.exec(t)?.slice(1).find(Boolean) ?? '';
  // Is the block opened at line `from` closed by a `:::` (outside code) before the next `:::member`?
  const closed = (from: number): boolean => {
    let fence = '';
    for (let j = from + 1; j < lines.length; j++) {
      const t = lines[j].trim();
      const f = fenceOf(t);
      if (fence) { if (f && f[0] === fence[0] && f.length >= fence.length && t === f) fence = ''; continue; }
      if (f) { fence = f; continue; }
      if (t === ':::') return true;
      if (t === ':::member') return false;
    }
    return false;
  };
  const out: string[] = [];
  let inside = false;
  let open = false; // the block in progress has a closing marker
  let started = false; // it has had a line of its own yet
  let fence = '';
  lines.forEach((line, i) => {
    const t = line.trim();
    const f = fenceOf(t);
    if (fence) {
      if (f && f[0] === fence[0] && f.length >= fence.length && t === f) fence = '';
      if (!inside || member) out.push(line);
      return;
    }
    if (inside && !open && started && /^#{1,6}\s/.test(t)) inside = false; // unterminated block: its section ended
    if (!inside && t === ':::member') { inside = true; open = closed(i); started = false; return; }
    if (inside && open && t === ':::') { inside = false; return; }
    if (f) fence = f;
    if (t) started = true;
    if (!inside || member) out.push(line);
  });
  return out.join('\n');
}

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

function inline(text: string, resolve: Resolve): string {
  let out = '';
  const re = /!\[([^\]]*)\]\(([^)\s]+)\)|\[([^\]]+)\]\(([^)\s]+)\)|\*\*([^*]+)\*\*|`([^`]+)`/g;
  let at = 0;
  for (const m of text.matchAll(re)) {
    out += esc(text.slice(at, m.index));
    if (m[2] !== undefined) {
      const src = resolve('image', m[2]);
      // a clip (an .mp4 from tools/handbook-clips.mjs) plays by itself, silent and looping, like a moving picture
      if (src && /\.mp4$/i.test(m[2]))
        out += `<video src="${esc(src)}" aria-label="${esc(m[1])}" title="${esc(m[1])}" autoplay loop muted playsinline preload="auto"></video>`;
      else out += src ? `<img src="${esc(src)}" alt="${esc(m[1])}">` : esc(m[1]);
    } else if (m[4] !== undefined) {
      const href = resolve('link', m[4]);
      out += href ? `<a href="${esc(href)}" data-page="${esc(m[4])}">${esc(m[3])}</a>` : esc(m[3]);
    } else if (m[5] !== undefined) out += `<strong>${esc(m[5])}</strong>`;
    else out += `<code>${esc(m[6])}</code>`;
    at = m.index + m[0].length;
  }
  return out + esc(text.slice(at));
}

const cells = (row: string) => row.trim().replace(/^\||\|$/g, '').split('|').map((c) => c.trim());

/** `member` says whether `:::member` blocks show (they are dropped by default). */
export function renderMarkdown(md: string, resolve: Resolve, member = false): string {
  const lines = memberBlocks(md, member).split('\n');
  const out: string[] = [];
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    if (!line.trim()) { i++; continue; }
    const h = /^(#{1,3})\s+(.*)$/.exec(line);
    if (h) { out.push(`<h${h[1].length}>${inline(h[2], resolve)}</h${h[1].length}>`); i++; continue; }
    if (/^\s*\|/.test(line) && /^\s*\|?\s*-{3}/.test(lines[i + 1] ?? '')) {
      const head = cells(line).map((c) => `<th>${inline(c, resolve)}</th>`).join('');
      const body: string[] = [];
      i += 2;
      while (i < lines.length && /^\s*\|/.test(lines[i])) {
        body.push(`<tr>${cells(lines[i]).map((c) => `<td>${inline(c, resolve)}</td>`).join('')}</tr>`);
        i++;
      }
      out.push(`<table><thead><tr>${head}</tr></thead><tbody>${body.join('')}</tbody></table>`);
      continue;
    }
    const list = /^\s*(-|\d+\.)\s+/.exec(line);
    if (list) {
      const ordered = list[1] !== '-';
      const items: string[] = [];
      while (i < lines.length && (ordered ? /^\s*\d+\.\s+/ : /^\s*-\s+/).test(lines[i])) {
        items.push(`<li>${inline(lines[i].replace(/^\s*(-|\d+\.)\s+/, ''), resolve)}</li>`);
        i++;
      }
      out.push(ordered ? `<ol>${items.join('')}</ol>` : `<ul>${items.join('')}</ul>`);
      continue;
    }
    // a paragraph always takes its first line (a stray `|` line that is not a table is just text), then runs on
    // until a blank line or the start of another block
    const para: string[] = [line.trim()];
    i++;
    while (i < lines.length && lines[i].trim() && !/^(#{1,3}\s|\s*(-|\d+\.)\s|\s*\|)/.test(lines[i])) { para.push(lines[i].trim()); i++; }
    out.push(`<p>${inline(para.join(' '), resolve)}</p>`);
  }
  return out.join('');
}
