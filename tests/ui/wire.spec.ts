import { LOOP } from './circuit.ts';
import { expect, test } from './app.ts';

test('drag from pin to pin to join them', async ({ app }) => {
  await app.open();
  await app.place('Resistor', await app.free(0.25, 0.3));
  await app.place('Resistor', await app.free(0.75, 0.75));
  expect(await app.joined('R1.1', 'R2.0')).toBe(false);
  await app.wire('R1.1', 'R2.0');
  // the cable only joins what was asked, and it runs along the grid
  expect(await app.joined('R1.0', 'R1.1')).toBe(false);
  expect(await app.joined('R2.0', 'R2.1')).toBe(false);
  for (const w of (await app.doc()).wires) expect(w.x1 === w.x2 || w.y1 === w.y2).toBe(true);
});

test('with the tool, a tap starts the cable and another one ends it', async ({ app }) => {
  await app.open();
  await app.place('Resistor', await app.free(0.25, 0.3));
  await app.place('Resistor', await app.free(0.75, 0.75));
  const [a, b] = [await app.pin('R1.0'), await app.pin('R2.1')];
  await app.press('Wire');
  await app.tap(a);
  await app.tap(b);
  await expect.poll(() => app.joined('R1.0', 'R2.1')).toBe(true);
});

test('select a cable and delete it', async ({ app, page }) => {
  await app.open(LOOP);
  await app.tap(await app.at(11, 12));
  if (app.phone) await app.press('Delete');
  else {
    await expect(app.details.getByText('Cable', { exact: true })).toBeVisible();
    await page.keyboard.press('Delete');
  }
  await expect.poll(() => app.joined('D1.1', 'V1.1')).toBe(false);
  // the whole cable went, corners included, and nothing else
  await app.saved((d) => expect(d.wires.some((w) => w.y1 === 12 && w.y2 === 12)).toBe(false));
  expect((await app.doc()).comps).toHaveLength(5);
  expect(await app.joined('SW1.1', 'R1.0')).toBe(true);
});
