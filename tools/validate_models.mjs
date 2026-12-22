// Runs every model of a list through ngspice in a small bias circuit and reports the ones that misbehave.
// Usage: node tools/validate_models.mjs [list.txt]      (default: crates/core/data/real_parts.txt)
// The list has the format of real_parts.txt. Exits with 1 if any model fails.
import { Simulation } from 'eecircuit-engine';
import fs from 'node:fs'; import path from 'node:path'; import { fileURLToPath } from 'node:url';

const list = process.argv[2] || path.join(path.dirname(fileURLToPath(import.meta.url)), '../crates/core/data/real_parts.txt');
const rows = (file) => fs.readFileSync(file, 'utf8').split('\n').filter(Boolean);

// SPICE type of each kind, as in Real::spice (crates/core/src/real.rs)
const TYPE = { d: 'd', led: 'd', zener: 'd', schottky: 'd', npn: 'npn', pnp: 'pnp', njf: 'njf', pjf: 'pjf', nmos: 'vdmos nchan', pmos: 'vdmos pchan' };

/** Bias circuit for one kind: [deck body, node to read, sign, lowest and highest accepted volts]. */
function bench(kind) {
  const s = ['pnp', 'pmos', 'pjf'].includes(kind) ? -1 : 1;
  switch (kind) {
    case 'npn': case 'pnp': // 100k into the base: the collector must leave the supply
      return [`v1 a 0 ${s * 10}\nr1 a c 1k\nr2 a b 100k\nq1 c b 0 mx`, 'v(c)', s, -0.1, 9.9];
    case 'nmos': case 'pmos': // 10 V on the gate: it must turn on
      return [`v1 a 0 ${s * 12}\nr1 a c 100\nv2 g 0 ${s * 10}\nm1 c g 0 mx`, 'v(c)', s, -0.01, 8];
    case 'njf': case 'pjf': // gate at the source: it must conduct
      return [`v1 a 0 ${s * 10}\nr1 a c 100\nj1 c 0 0 mx`, 'v(c)', s, -0.1, 9.9999];
    default: // forward drop at about 10 mA
      return ['v1 a 0 60\nr1 a b 5k\nd1 b 0 mx', 'v(b)', 1, 0.05, 12];
  }
}

const print = console.log; console.log = console.warn = console.error = () => {}; // the engine is chatty
const sim = new Simulation(); await sim.start();
sim.setNetList('warmup\nv1 a 0 1\nr1 a 0 1\n.op\n.end'); await sim.runSim();

async function check(line) {
  const [, , kind, params] = line.split('|'); if (!TYPE[kind]) return `unknown kind ${kind}`;
  const [body, node, sign, lo, hi] = bench(kind); const [type, channel = ''] = TYPE[kind].split(' ');
  let r = null, log = [];
  try { sim.setNetList(`check\n${body}\n.model mx ${type}(${channel} ${params})\n.op\n.end`); r = await sim.runSim(); log = sim.getError() || []; } catch (e) { log = [String(e)]; }
  const bad = log.find((x) => /error|unrecog|unknown|abort|singular|no such/i.test(x) && !/gmin/i.test(x)); if (bad) return bad.trim();
  if (!r || r.numPoints !== 1) return 'no operating point';
  const v = sign * (r.data.find((d) => d.name.toLowerCase() === node)?.values[0] ?? NaN);
  return v > lo && v < hi ? '' : `${node} = ${(sign * v).toPrecision(4)} V, outside the expected range`;
}

let good = 0; const bad = [];
for (const line of rows(list)) { const why = await check(line); if (why) bad.push(`${line.split('|', 3).join(' | ')}: ${why}`); else good++; }
print(`${good} accepted, ${bad.length} rejected`); for (const b of bad) print('  ' + b);
process.exit(bad.length ? 1 : 0);
