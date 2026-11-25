// From your Mac, against the throwaway app: node probe.mjs https://test.example.com
const base = process.argv[2]?.replace(/\/$/, '');
if (!base) { console.error('usage: node probe.mjs https://host'); process.exit(1); }
const get = async (p) => (await fetch(base + p)).json();
console.log('info', await get('/info'));
const h = await get('/headers');
console.log('seen address', h.remote, '| x-forwarded-for', h.headers['x-forwarded-for'], '| x-real-ip', h.headers['x-real-ip'], '| cf-connecting-ip', h.headers['cf-connecting-ip'], '| x-forwarded-proto', h.headers['x-forwarded-proto']);
// streaming: lines should arrive about a second apart; one burst at the end means the front server buffers
const t0 = Date.now(); const res = await fetch(base + '/slow'); const reader = res.body.getReader(); const times = []; let buf = '';
while (true) { const { value, done } = await reader.read(); if (done) break; buf += new TextDecoder().decode(value); while (buf.includes('\n')) { buf = buf.slice(buf.indexOf('\n') + 1); times.push(Math.round((Date.now() - t0) / 100) / 10); } }
console.log('slow: lines at', times.join(' '), times.length === 25 && times[0] < 3 ? '-> streaming works' : '-> buffered or cut: use STREAM_MODE=poll');
for (const mb of [1, 10, 30]) { try { const r = await fetch(base + '/body', { method: 'POST', body: new Uint8Array(mb * 1024 * 1024), headers: { 'Content-Type': 'application/octet-stream' } }); console.log('upload', mb, 'MB ->', r.status, r.ok ? await r.text() : ''); } catch (e) { console.log('upload', mb, 'MB failed', e.message); } }
