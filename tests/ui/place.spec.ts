import { LOOP } from './circuit.ts';
import { expect, test, watch } from './app.ts';

test('drag a part from the panel to the sheet', async ({ app }) => {
  await app.open();
  const b = (await (await app.card('Resistor')).boundingBox())!;
  await app.drag({ x: b.x + b.width / 2, y: b.y + b.height / 2 }, await app.free(0.5, 0.5), { hold: 400 });
  await app.saved((d) => expect(d.comps.map((c) => [c.id, c.type])).toEqual([['R1', 'resistor']]));
});

test('choose a part and then its place', async ({ app }) => {
  await app.open();
  expect(await app.place('Capacitor', await app.free(0.3, 0.3))).toBe('C1');
  expect(await app.place('Resistor', await app.free(0.7, 0.7))).toBe('R1');
  const [c, r] = (await app.doc()).comps;
  expect(r.x).toBeGreaterThan(c.x);
  expect(r.y).toBeGreaterThan(c.y);
});

test('a part let go outside the sheet is not placed', async ({ app }) => {
  await app.open();
  const b = (await (await app.card('Resistor')).boundingBox())!;
  const bar = (await app.button('Menu').boundingBox())!;
  const over = { x: bar.x + bar.width / 2, y: bar.y + bar.height / 2 };
  await app.drag({ x: b.x + b.width / 2, y: b.y + b.height / 2 }, over, { hold: 400 });
  expect((await app.doc()).comps).toEqual([]);
  // and nothing stays stuck to the pointer
  await app.tap(await app.free(0.5, 0.5));
  expect((await app.doc()).comps).toEqual([]);
});

test('move and turn a part', async ({ app }) => {
  await app.open(LOOP);
  const old = await app.part('R1');
  await app.drag(await app.at(old.x, old.y), await app.at(old.x, old.y - 3));
  await app.saved((d) => expect(d.comps.find((c) => c.id === 'R1')).toMatchObject({ x: old.x, y: old.y - 3, rot: 0 }));
  // its cables follow it
  expect(await app.joined('SW1.1', 'R1.0')).toBe(true);
  expect(await app.joined('R1.1', 'D1.0')).toBe(true);
  await app.press('Rotate');
  await app.saved((d) => expect(d.comps.find((c) => c.id === 'R1')!.rot).toBe(1));
});

test('a part dropped on a cable goes in series', async ({ app }) => {
  await app.open(LOOP);
  expect(await app.joined('D1.1', 'V1.1')).toBe(true);
  const spot = await app.at(11, 12);
  await app.page.keyboard.press('1');
  await app.tap(spot);
  await app.saved((d) => expect(d.comps).toHaveLength(6));
  expect((await app.doc()).comps.at(-1)).toMatchObject({ id: 'R2', y: 12 });
  expect(await app.joined('D1.1', 'V1.1')).toBe(false);
  expect(await app.joined('D1.1', 'R2.1')).toBe(true);
  expect(await app.joined('R2.0', 'V1.1')).toBe(true);
});

test('the wheel zooms the sheet and not the page', async ({ app, page }) => {
  test.skip(app.phone, 'a phone has no wheel');
  await app.open(LOOP);
  const before = await app.locate();
  const kept = await watch(page, 'wheel');
  const mid = await app.free(0.5, 0.5);
  await page.mouse.move(mid.x, mid.y);
  await page.mouse.wheel(0, -200);
  await expect.poll(kept).toEqual([true]);
  expect(await app.locate()).toBeGreaterThan(before * 1.3);
});
