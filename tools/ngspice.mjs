// ngspice (WebAssembly) as a line-based service for the Rust tests: a JSON string per line in,
// a JSON header line plus raw little-endian f64 columns out. The browser uses web/engine-worker.js.
import { Simulation } from 'eecircuit-engine';
import readline from 'node:readline';
const log = console.log; console.log = () => {}; console.warn = () => {};
const s = new Simulation(); await s.start();
s.setNetList('warmup\nv1 a 0 dc 1\nr1 a 0 1k\n.tran 1e-4 1e-3\n.end'); await s.runSim();
for await (const line of readline.createInterface({ input: process.stdin })) {
  const deck = JSON.parse(line); const t0 = performance.now(); let r = null, err = [];
  try { s.setNetList(deck); r = await s.runSim(); err = (s.getError() || []).filter((x) => x && x.trim()); } catch (e) { err = [String(e)]; }
  const title = r ? (/title:\s*(\S+)/i.exec(r.header) || [])[1] || '' : ''; const cx = !!r && r.dataType === 'complex'; const cols = r ? r.data : [];
  const h = { title, names: cols.map((d) => d.name.toLowerCase()), n: cols.length ? cols[0].values.length : 0, complex: cx, errors: err, ms: performance.now() - t0 };
  process.stdout.write(JSON.stringify(h) + '\n'); const out = (f) => cols.forEach((d) => process.stdout.write(Buffer.from(Float64Array.from(d.values, f).buffer)));
  out(cx ? (v) => v.real : (v) => v); if (cx) out((v) => v.img);
}
