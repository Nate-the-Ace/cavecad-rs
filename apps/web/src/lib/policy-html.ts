// Builds public/privacy.html from the policy text. Pure (no imports) so a plain-node check can run it.

interface Section {
  heading: string;
  paragraphs?: string[];
  bullets?: string[];
}

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/** The whole privacy page as HTML. */
export function renderPolicyHtml(version: string, date: string, sections: Section[]): string {
  const body = sections
    .map((s) => {
      const head = s.heading ? `  <h2>${esc(s.heading)}</h2>\n` : '';
      const bullets = s.bullets?.length ? `  <ul>\n${s.bullets.map((b) => `    <li>${esc(b)}</li>\n`).join('')}  </ul>\n` : '';
      const paras = (s.paragraphs ?? []).map((p) => `  <p>${esc(p)}</p>\n`).join('');
      return head + bullets + paras;
    })
    .join('');
  return `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>CaveCAD privacy</title>
  <style>
    :root { color-scheme: light dark; }
    body { font: 16px/1.5 system-ui, sans-serif; max-width: 40rem; margin: 3rem auto; padding: 0 16px; }
    h1 { font-size: 1.6rem; }
    h2 { font-size: 1.15rem; margin-top: 2rem; }
    .meta { color: #667085; font-size: 0.85rem; }
  </style>
</head>
<body>
  <h1>CaveCAD privacy</h1>
  <p class="meta">Version ${esc(version)} · ${esc(date)}</p>
${body}</body>
</html>
`;
}
