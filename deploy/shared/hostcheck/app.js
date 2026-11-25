// Throwaway Node.js App for hostcheck: Application root = this folder, startup file app.js. Delete it afterwards.
// GET /headers          the address and forwarding headers the app sees (sets CLIENT_IP_HEADER)
// GET /slow             one line per second for 25 s (a buffering or timing-out proxy shows up as one late burst)
// POST /body            counts the bytes sent (try 30 MB: the upload limit)
// GET /info             Node version, node:sqlite, memory
const http = require('node:http');
http.createServer((req, res) => {
  const path = req.url.split('?')[0];
  if (path === '/headers') return res.setHeader('Content-Type', 'application/json'), res.end(JSON.stringify({ remote: req.socket.remoteAddress, headers: req.headers }, null, 1));
  if (path === '/slow') {
    res.writeHead(200, { 'Content-Type': 'application/x-ndjson', 'Cache-Control': 'no-store' });
    let n = 0;
    const t = setInterval(() => { res.write(JSON.stringify({ n: ++n, at: Date.now() }) + '\n'); if (n >= 25) { clearInterval(t); res.end(); } }, 1000);
    res.on('close', () => clearInterval(t));
    return;
  }
  if (path === '/body' && req.method === 'POST') { let n = 0; req.on('data', (c) => (n += c.length)); req.on('end', () => res.end(JSON.stringify({ bytes: n }))); return; }
  if (path === '/info') { let sq = 'no'; try { require('node:sqlite'); sq = 'yes'; } catch {} return res.end(JSON.stringify({ node: process.version, sqlite: sq, rssMB: Math.round(process.memoryUsage().rss / 1e6), pid: process.pid, passenger: !!process.env.PASSENGER_APP_ENV })); }
  res.end('hostcheck ok');
}).listen(Number(process.env.PORT ?? 0));
