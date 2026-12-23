// Everything the app needs from the browser, behind one small object (see crates/web/src/browser.rs).
// Each feature degrades on its own: no cloud, no assistant or no storage never stops the simulator.
const LIMIT = 30000;
let worker = null, state = 'loading', timer = 0, inbox = [], current = null, opened = [], answer = null, cloud = null, cloudItems = null, sample = null, downloads = null, audio = null, src = null;
const wake = () => { if (window.csWake) window.csWake(); };
let script = window.CS_WORKER || './engine-worker.js', plain = !window.CS_WORKER;
function boot() {
  state = 'loading';
  const fail = (why) => { if (state === 'loading' && plain) { plain = false; copy(why); } else { state = 'failed: ' + why; wake(); } };
  try {
    worker = new Worker(script);
    worker.onmessage = ({ data: m }) => { if (m.ready) state = 'ready'; else if (m.failed) state = 'failed: ' + m.failed; else if (current === m.id) { clearTimeout(timer); current = null; inbox.push(m); } wake(); };
    worker.onerror = (e) => fail(e.message || 'worker');
  } catch (e) { fail(String(e)); }
}
// An isolated frame may not start a worker from its own address, but it can from a copy in memory.
async function copy(why) {
  try { const r = await fetch(script); if (!r.ok) throw new Error('HTTP ' + r.status); script = URL.createObjectURL(new Blob([await r.text()], { type: 'text/javascript' })); boot(); }
  catch (e) { state = 'failed: ' + why + ' / ' + ((e && e.message) || e); wake(); }
}
boot();
const use = async (n) => { try { return window.claude && window.claude.use ? await window.claude.use(n) : null; } catch (_) { return null; } };
use('downloads').then((d) => { downloads = d; }); use('sample').then((s) => { sample = s; wake(); });
(async () => {
  const [db, user] = await Promise.all([use('db'), use('user')]); if (!db || !user) return;
  try { const id = await user.id(); if (!id) return; cloud = db.collection('data/users/' + id); cloud.onSnapshot((s) => { if (s.metadata && s.metadata.fromCache && !s.docs.length) return; cloudItems = s.docs.map((d) => { const v = d.data(); return { id: d.id, name: String(v.name || ''), at: Number(v.at || 0), doc: String(v.doc || '') }; }); wake(); }, () => { cloud = null; wake(); }); wake(); } catch (_) { cloud = null; }
})();
// LTspice writes some of its libraries in UTF-16
const decode = (b) => { const a = new Uint8Array(b), le = (a[0] === 255 && a[1] === 254) || (a.length > 3 && a[1] === 0 && a[3] === 0), be = a[0] === 254 && a[1] === 255; return new TextDecoder(le ? 'utf-16le' : be ? 'utf-16be' : 'utf-8').decode(b); };
window.csHost = {
  status: () => state,
  run(id, deck) { current = id; clearTimeout(timer); timer = setTimeout(() => { if (current !== id) return; current = null; worker.terminate(); boot(); inbox.push({ id, title: '', names: [], n: 0, complex: false, cols: new Float64Array(0), errors: ['Simulation timed out'], ms: LIMIT }); wake(); }, LIMIT); worker.postMessage({ id, deck }); },
  poll: () => inbox.shift() || null,
  get(k) { try { return localStorage.getItem(k); } catch (_) { return null; } },
  set(k, v) { try { localStorage.setItem(k, v); return true; } catch (_) { return false; } },
  async save(name, bytes, mime) {
    const data = new Blob([bytes], { type: mime });
    if (downloads) { try { await downloads.save({ filename: name, data }); return; } catch (_) { /* fall through to a plain link */ } }
    const a = document.createElement('a'); a.href = URL.createObjectURL(data); a.download = name; document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 5000);
  },
  open() { const i = document.createElement('input'); i.type = 'file'; i.accept = '.csim,.json,.txt,.lib,.mod,.sub,.cir,.bjt,.dio,.mos,.jft,application/json,text/plain'; i.style.display = 'none'; document.body.append(i); i.onchange = async () => { const f = i.files[0]; i.remove(); if (f) { opened.push({ name: f.name, text: f.size < 5e6 ? decode(await f.arrayBuffer()) : '' }); wake(); } }; i.click(); },
  opened: () => opened.shift() || null,
  canAsk: () => !!sample,
  async ask(prompt) { const me = { text: '', done: false }; answer = me; try { const r = await sample(prompt, { cache: false, onText: (t) => { me.text = t.text; wake(); } }); me.text = r.text; } catch (e) { me.text = (me.text ? me.text + '\n\n' : '') + '(' + ((e && e.message) || e) + ')'; } me.done = true; wake(); },
  answer: () => answer,
  cloud: () => (cloud ? cloudItems : null),
  cloudPut: (id, name, doc) => { if (cloud) cloud.doc(id).set({ name, doc, at: Date.now() }).catch(() => {}); },
  cloudDelete: (id) => { if (cloud) cloud.doc(id).delete().catch(() => {}); },
  play(samples) { try { audio = audio || new AudioContext(); audio.resume(); if (src) { try { src.stop(); } catch (_) {} } const b = audio.createBuffer(1, samples.length, 44100); b.copyToChannel(samples, 0); src = audio.createBufferSource(); src.buffer = b; src.loop = true; src.connect(audio.destination); src.start(); return true; } catch (_) { return false; } },
  hush() { if (src) { try { src.stop(); } catch (_) {} src = null; } },
  copy(t) { try { navigator.clipboard.writeText(t).catch(() => {}); } catch (_) {} },
  // the circuit of a shared link; the address is cleaned so a reload keeps what was edited since
  hash: () => { const h = location.hash.slice(1); if (!h.startsWith('c=')) return ''; try { history.replaceState(null, '', location.pathname + location.search); } catch (_) {} return h.slice(2); },
  now: () => Date.now(),
  dark: () => !!(window.matchMedia && matchMedia('(prefers-color-scheme: dark)').matches),
  touch: () => !!(window.matchMedia && matchMedia('(pointer: coarse)').matches),
};
// a shared link pasted in a page that is already open
addEventListener('hashchange', () => { if (location.hash.startsWith('#c=')) location.reload(); });
