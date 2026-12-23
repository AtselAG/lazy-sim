// Serves the built page to the tests.
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';

const root = path.join(path.resolve(import.meta.dirname, process.env.LAZY_SIM_DIST ?? '../../dist'), 'site');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.txt': 'text/plain', '.wasm': 'application/wasm' };
if (!fs.existsSync(path.join(root, 'index.html'))) {
  console.error(`There is no page in ${root}. Build it first: node tools/build.mjs`);
  process.exit(1);
}
http
  .createServer((req, res) => {
    // browsers ask for it on their own and would log an error
    if (req.url === '/favicon.ico') return res.writeHead(204).end();
    const file = path.join(root, path.normalize(new URL(req.url, 'http://x').pathname));
    if (!file.startsWith(root) || !fs.existsSync(file) || !fs.statSync(file).isFile()) return res.writeHead(404).end();
    res.writeHead(200, { 'content-type': `${types[path.extname(file)] ?? 'application/octet-stream'}; charset=utf-8` });
    fs.createReadStream(file).pipe(res);
  })
  .listen(Number(process.env.LAZY_SIM_PORT ?? 4173), '127.0.0.1');
