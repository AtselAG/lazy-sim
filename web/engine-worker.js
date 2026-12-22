// ngspice in a module worker. In: {id, deck}. Out: {id, title, names, n, complex, cols, errors, ms}.
// The engine carries its WebAssembly as a data: URL; decoding it here avoids a network fetch the page may forbid.
const real = self.fetch.bind(self);
self.fetch = (u, o) => {
  const s = typeof u === 'string' ? u : (u && u.url) || String(u);
  if (!s.startsWith('data:application/wasm;base64,')) return real(u, o);
  const b = atob(s.slice(s.indexOf(',') + 1)), a = new Uint8Array(b.length);
  for (let i = 0; i < b.length; i++) a[i] = b.charCodeAt(i);
  return Promise.resolve(new Response(a, { headers: { 'Content-Type': 'application/wasm' } }));
};
let sim = null; const queue = [];
async function solve({ id, deck }) {
  const t0 = performance.now(); let r = null, errors = [];
  try { sim.setNetList(deck); r = await sim.runSim(); errors = (sim.getError() || []).filter((x) => x && x.trim()); } catch (e) { errors = [String((e && e.message) || e)]; }
  const data = r ? r.data : [], complex = !!r && r.dataType === 'complex', n = data.length ? data[0].values.length : 0;
  const cols = new Float64Array(data.length * n * (complex ? 2 : 1));
  data.forEach((d, i) => { if (complex) for (let k = 0; k < n; k++) { cols[i * n + k] = d.values[k].real; cols[(data.length + i) * n + k] = d.values[k].img; } else cols.set(d.values, i * n); });
  postMessage({ id, title: r ? (/title:\s*(\S+)/i.exec(r.header) || [])[1] || '' : '', names: data.map((d) => d.name.toLowerCase()), n, complex, cols, errors, ms: performance.now() - t0 }, [cols.buffer]);
}
let chain = Promise.resolve();
onmessage = (e) => { if (!sim) queue.push(e.data); else chain = chain.then(() => solve(e.data)); };
(async () => {
  try {
    const { Simulation } = await import(self.name || './eecircuit-engine.js');
    const s = new Simulation(); await s.start();
    s.setNetList('warmup\nv1 a 0 dc 1\nr1 a 0 1k\n.tran 1e-4 1e-3\n.end'); await s.runSim();
    sim = s; postMessage({ ready: true }); for (const q of queue.splice(0)) chain = chain.then(() => solve(q));
  } catch (e) { postMessage({ failed: String((e && e.message) || e) }); }
})();
