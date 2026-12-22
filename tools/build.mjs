// Builds the web page into dist/site. Usage: node tools/build.mjs [--debug]
//   index.html, style.css, app.js (the wasm app), host.js, loader.js, engine-worker.js, eecircuit-engine.js
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

process.chdir(path.join(path.dirname(fileURLToPath(import.meta.url)), '..'));
const debug = process.argv.includes('--debug');
const cargo = process.env.CARGO || 'cargo';
const target = process.env.CARGO_TARGET_DIR || 'target';
const run = (c, ...a) => execFileSync(c, a, { stdio: 'inherit' });
const b64 = (f) => fs.readFileSync(f).toString('base64');
const out = 'dist/site', tmp = 'dist/tmp';

run(cargo, 'build', '-p', 'cs-web', '--target', 'wasm32-unknown-unknown', ...(debug ? [] : ['--release']));
fs.rmSync('dist', { recursive: true, force: true });
fs.mkdirSync(out, { recursive: true });
const built = `${target}/wasm32-unknown-unknown/${debug ? 'debug' : 'release'}/cs_web.wasm`;
run(process.env.WASM_BINDGEN || 'wasm-bindgen', '--target', 'web', '--no-typescript', '--out-dir', tmp, built);
const wasm = `${tmp}/cs_web_bg.wasm`;
if (!debug) {
  const features = ['bulk-memory', 'bulk-memory-opt', 'sign-ext', 'nontrapping-float-to-int', 'mutable-globals', 'reference-types', 'multivalue'];
  run('npx', '--prefix', 'tools', 'wasm-opt', '-O3', ...features.map((f) => `--enable-${f}`), '-o', wasm, wasm);
}

// app.js: the glue wasm-bindgen writes, plus the module itself as base64
const glue = fs.readFileSync(`${tmp}/cs_web.js`, 'utf8').replace(/new URL\('cs_web_bg\.wasm', import\.meta\.url\)/, 'undefined');
fs.writeFileSync(`${out}/app.js`, `${glue}
const B64 = "${b64(wasm)}";
export async function boot() {
  const b = atob(B64), a = new Uint8Array(b.length);
  for (let i = 0; i < b.length; i++) a[i] = b.charCodeAt(i);
  return __wbg_init({ module_or_path: a });
}
`);

// ngspice: the package ships its wasm twice (browser and Node); keep the browser copy
let engine = fs.readFileSync('tools/node_modules/eecircuit-engine/dist/eecircuit-engine.mjs', 'utf8');
const mark = 'data:application/wasm;base64,';
const first = engine.indexOf(mark);
for (let i = engine.indexOf(mark, first + mark.length); i > 0; i = engine.indexOf(mark, i + mark.length)) {
  const end = engine.slice(i).search(/["'`]/) + i;
  engine = engine.slice(0, i + mark.length) + engine.slice(end);
}
fs.writeFileSync(`${out}/eecircuit-engine.js`, engine);

const face = (weight, file) => `@font-face { font-family: "JetBrains Mono"; font-weight: ${weight}; font-display: swap; src: url(data:font/ttf;base64,${b64(file)}) format("truetype"); }\n`;
const css = face('400 500', 'crates/web/assets/jbm-400.ttf') + face('600 700', 'crates/web/assets/jbm-600.ttf') + fs.readFileSync('web/style.css', 'utf8');
fs.writeFileSync(`${out}/style.css`, css);
fs.writeFileSync(`${out}/index.html`, fs.readFileSync('web/index.html', 'utf8').replace('<!--STYLE-->', '<link rel="stylesheet" href="./style.css">'));
for (const f of ['engine-worker.js', 'host.js', 'loader.js']) fs.copyFileSync(`web/${f}`, `${out}/${f}`);
fs.copyFileSync('web/licenses.txt', `${out}/licenses.txt`);
fs.rmSync(tmp, { recursive: true });
for (const f of fs.readdirSync(out)) console.log(f, (fs.statSync(`${out}/${f}`).size / 1e6).toFixed(2) + ' MB');

// The same page in one file. Opened from a folder, a browser refuses to load modules next to the page,
// so every piece travels as text and starts from a blob: URL.
const read = (f) => fs.readFileSync(`${out}/${f}`, 'utf8');
const piece = (id, s) => {
  if (/<\/script|<!--/i.test(s)) throw new Error(`${id} cannot be embedded in a page`);
  return `<script type="text/plain" id="lz-${id}">${s}</script>\n`;
};
const start = `<script>
(() => {
  const text = (id) => document.getElementById('lz-' + id).textContent;
  const url = (s, type) => URL.createObjectURL(new Blob([s], { type: type || 'text/javascript' }));
  window.CS_URLS = { worker: url(text('worker')), engine: '', classic: true };
  const host = url(text('host')), app = url(text('app'));
  import(url(text('loader').replace('./host.js', host).replace('./app.js', app)));
  addEventListener('click', (e) => {
    const a = e.target.closest && e.target.closest('a[href="./licenses.txt"]');
    if (a) a.href = url(text('licenses'), 'text/plain;charset=utf-8');
  }, true);
})();
</script>
`;
// a page opened from a folder cannot start a module worker either: engine and worker become one classic script
const last = /export \{ (\w+) as Simulation \};\s*$/;
if (!last.test(engine)) throw new Error('eecircuit-engine changed its export');
const worker = `const Simulation = (() => {${engine.replaceAll('import.meta.url', 'self.location.href').replace(last, 'return $1;')}})();\n`
  + read('engine-worker.js').replace("await import(self.name || './eecircuit-engine.js')", '{ Simulation: self.Engine }').replace(/^/, 'self.Engine = Simulation;\n');
if (/import\.meta|await import\(self/.test(worker)) throw new Error('the worker still has module syntax');
const pieces = [['worker', worker], ['host', read('host.js')], ['app', read('app.js')], ['loader', read('loader.js')], ['licenses', read('licenses.txt')]];
const single = read('index.html')
  .replace('<link rel="stylesheet" href="./style.css">', () => `<style>${css}</style>`)
  .replace('<script type="module" src="./loader.js"></script>', () => pieces.map(([id, s]) => piece(id, s)).join('') + start);
fs.writeFileSync('dist/Lazy-Sim.html', single);
console.log('Lazy-Sim.html', (single.length / 1e6).toFixed(2) + ' MB');
