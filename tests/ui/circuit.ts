// Saved circuits: their format, who is joined to whom, and the ones the tests start from.
export type Part = { id: string; type: string; x: number; y: number; rot: number; flip: boolean; p: Record<string, unknown> };
export type Wire = { id: number; x1: number; y1: number; x2: number; y2: number; c?: number };
export type Doc = {
  comps: Part[];
  wires: Wire[];
  opts: { win: string; start: string };
  scope: { id: string; k: number }[];
};
export type Project = { id: string; name: string; at: number; edited: boolean; doc: Doc };
export type Point = [number, number];

const TWO: Point[] = [[-2, 0], [2, 0]];
/** Pins of the parts used here, before turning them. */
const PINS: Record<string, Point[]> = {
  vdc: TWO, switch: TWO, resistor: TWO, capacitor: TWO, led: TWO,
  pot: [...TWO, [0, -2]],
  ground: [[0, 0]],
  rail: [[0, 0]],
};
export const pinned = (p: Part) => p.type in PINS;

/** Grid position of a pin written like `R1.0`. */
export function pinOf(d: Doc, name: string): Point {
  const [id, k] = name.split('.');
  const p = d.comps.find((c) => c.id === id);
  if (!p) throw new Error(`there is no ${id} in the circuit`);
  let [x, y] = PINS[p.type][Number(k)];
  if (p.flip) y = -y;
  for (let i = 0; i < p.rot % 4; i++) [x, y] = [-y, x];
  return [p.x + x, p.y + y];
}

/** Which node each point belongs to, following the cables. Points that touch are joined too. */
export function nodes(d: Doc): (p: Point) => string {
  const up = new Map<string, string>();
  const key = (x: number, y: number) => `${x},${y}`;
  const root = (k: string): string => (up.has(k) && up.get(k) !== k ? root(up.get(k)!) : k);
  for (const w of d.wires) {
    // every step of the cable, so a cable that ends in the middle of another one counts
    const n = Math.max(Math.abs(w.x2 - w.x1), Math.abs(w.y2 - w.y1));
    for (let i = 0; i <= n; i++) {
      const x = w.x1 + Math.sign(w.x2 - w.x1) * i;
      const y = w.y1 + Math.sign(w.y2 - w.y1) * i;
      if (i === 0 || i === n) up.set(root(key(x, y)), root(key(w.x1, w.y1)));
    }
  }
  return ([x, y]) => root(key(x, y));
}

const part = (id: string, type: string, x: number, y: number, rot = 0, p: Record<string, unknown> = {}): Part => ({
  id, type, x, y, rot, flip: false, p,
});
const path = (first: number, ...at: Point[]): Wire[] =>
  at.slice(1).map(([x2, y2], i) => ({ id: first + i, x1: at[i][0], y1: at[i][1], x2, y2 }));

/** A 9 V source, a switch, a resistor and an LED in a loop. */
export const LOOP: Partial<Doc> = {
  comps: [
    part('V1', 'vdc', 4, 8, 1, { v: '9' }),
    part('SW1', 'switch', 8, 4, 0, { closed: true }),
    part('R1', 'resistor', 14, 4, 0, { r: '330' }),
    part('D1', 'led', 18, 8, 1, { color: 'red' }),
    part('GND1', 'ground', 4, 12),
  ],
  wires: [
    ...path(1, [4, 6], [4, 4], [6, 4]),
    ...path(3, [10, 4], [12, 4]),
    ...path(4, [16, 4], [18, 4], [18, 6]),
    ...path(6, [18, 10], [18, 12], [4, 12], [4, 10]),
  ],
};

/** A potentiometer across 10 V, solved for 30 seconds so time does not start over in the middle of a test. */
export const KNOB: Partial<Doc> = {
  comps: [
    part('V1', 'vdc', 4, 8, 1, { v: '10' }),
    part('RV1', 'pot', 10, 8, 0, { r: '10k', pos: 50 }),
    part('GND1', 'ground', 4, 12),
  ],
  wires: [...path(1, [4, 6], [4, 4], [8, 4], [8, 8]), ...path(4, [12, 8], [12, 12], [4, 12], [4, 10])],
  opts: { win: '30', start: 'rest' },
};

/** A bare ATmega328P on 5 V with this program. */
export const chip = (code: string): Partial<Doc> => ({
  comps: [
    part('U1', 'atmega328p', 12, 10, 0, { code }),
    part('VCC1', 'rail', 6, 7, 0, { v: '5' }),
    part('GND1', 'ground', 6, 12),
  ],
  wires: [...path(1, [8, 9], [6, 9], [6, 7]), ...path(3, [8, 10], [6, 10], [6, 12])],
  opts: { win: '3', start: 'rest' },
});
