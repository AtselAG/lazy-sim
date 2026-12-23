import { LOOP } from './circuit.ts';
import { expect, test, watch } from './app.ts';

test('undo and redo every step with the buttons', async ({ app }) => {
  await app.open();
  await expect(app.button('Undo')).toBeDisabled();
  await app.place('Resistor', await app.free(0.3, 0.3));
  await app.place('Capacitor', await app.free(0.7, 0.7));
  await app.press('Rotate');
  await app.saved((d) => expect(d.comps[1].rot % 4).toBe(1));
  const full = await app.doc();

  await app.press('Undo');
  await app.saved((d) => expect(d.comps[1].rot).toBe(0));
  await app.press('Undo');
  await app.saved((d) => expect(d.comps).toHaveLength(1));
  await app.press('Undo');
  await app.saved((d) => expect(d.comps).toEqual([]));
  await expect(app.button('Undo')).toBeDisabled();

  for (let i = 0; i < 3; i++) await app.press('Redo');
  await app.saved((d) => expect(d).toEqual(full));
  await expect(app.button('Redo')).toBeDisabled();
});

test('a new change drops what was undone', async ({ app }) => {
  await app.open();
  await app.place('Resistor', await app.free(0.3, 0.3));
  await app.press('Undo');
  await expect(app.button('Redo')).toBeEnabled();
  await app.place('Capacitor', await app.free(0.7, 0.7));
  await expect(app.button('Redo')).toBeDisabled();
  expect((await app.doc()).comps.map((c) => c.type)).toEqual(['capacitor']);
});

test('the keyboard does it too, and the browser stays out of it', async ({ app, page }) => {
  await app.open(LOOP);
  await app.select('R1');
  await page.keyboard.press('Delete');
  await app.saved((d) => expect(d.comps).toHaveLength(4));
  const kept = await watch(page, 'keydown');
  await page.keyboard.press('Control+z');
  await app.saved((d) => expect(d.comps).toHaveLength(5));
  await page.keyboard.press('Control+y');
  await app.saved((d) => expect(d.comps).toHaveLength(4));
  await page.keyboard.press('Control+z');
  await app.saved((d) => expect(d.comps).toHaveLength(5));
  await page.keyboard.press('Control+Shift+z');
  await app.saved((d) => expect(d.comps).toHaveLength(4));
  // Control and Shift on their own mean nothing to the page; the four letters are taken
  await expect.poll(async () => (await kept()).filter(Boolean).length).toBe(4);
});

test('undo a value typed in the details', async ({ app, page }) => {
  await app.open(LOOP);
  await app.running();
  await app.inspect('R1');
  const field = app.details.getByRole('textbox', { name: /^Resistance/ });
  await expect(field).toHaveValue('330');
  await field.fill('3.3k');
  await page.keyboard.press('Enter');
  await app.saved((d) => expect(d.comps[2].p.r).toBe('3.3k'));
  await expect.poll(() => app.reading('Current')).toBeLessThan(0.0025);
  await app.press('Undo');
  await app.saved((d) => expect(d.comps[2].p.r).toBe('330'));
  await expect(field).toHaveValue('330');
  await expect.poll(() => app.reading('Current')).toBeGreaterThan(0.018);
});
