import { KNOB, LOOP } from './circuit.ts';
import { expect, test } from './app.ts';

test('a circuit drawn by hand runs', async ({ app }) => {
  await app.open();
  await app.place('DC source', await app.free(0.2, 0.25));
  await app.place('Resistor', await app.free(0.75, 0.25));
  await app.place('Ground', await app.free(0.5, 0.8));
  await app.wire('V1.0', 'R1.0');
  await app.wire('R1.1', 'GND1.0');
  await app.wire('V1.1', 'GND1.0');
  await app.running();
  await app.inspect('R1');
  const volts = Number((await app.part('V1')).p.v);
  await app.reads('Voltage', volts);
  await app.reads('Current', volts / 1000);
});

test('pause, go on, go back to the start and choose a moment', async ({ app }) => {
  await app.open(KNOB);
  await app.running();
  await app.press('Pause');
  await app.frames(20);
  const still = await app.moment();
  await app.frames(20);
  expect(await app.moment()).toBe(still);
  await app.press('Run');
  await expect.poll(() => app.moment()).toBeGreaterThan(still);
  await app.press('Pause');
  await app.time.fill('800');
  await expect.poll(() => app.moment()).toBeCloseTo(0.8, 2);
  await app.press('Back to the start');
  await expect.poll(() => app.moment()).toBeLessThan(0.1);
});

test('a switch opens and closes with a tap', async ({ app }) => {
  await app.open(LOOP);
  await app.running();
  await app.inspect('R1');
  // 9 V minus the drop of a red LED, over 330 Ω
  await expect.poll(() => app.reading('Current')).toBeGreaterThan(0.018);
  await app.select('SW1');
  await app.saved((d) => expect(d.comps[1].p.closed).toBe(false));
  await app.inspect('R1');
  await app.reads('Current', 0, 1e-6);
});

test('turn a knob while it runs: the past stays, the future changes', async ({ app, page }) => {
  await app.open(KNOB);
  await app.running();
  await app.inspect('RV1');
  await app.reads('V wiper', 5);
  const knob = app.details.getByRole('slider', { name: 'Wiper' });
  await expect(knob).toHaveValue('50');
  // from the start, so the whole test fits before the end of the run
  await app.press('Back to the start');
  await expect.poll(() => app.moment()).toBeLessThan(0.1);
  await expect.poll(() => app.moment()).toBeGreaterThan(0.02);
  const start = await app.moment();

  const b = (await knob.boundingBox())!;
  const at = (k: number) => ({ x: b.x + 8 + (b.width - 16) * k, y: b.y + b.height / 2 });
  await app.drag(at(0.5), at(0.8), { steps: 20 });
  const pos = Number(await knob.inputValue());
  expect(pos).toBeGreaterThan(70);
  await app.saved((d) => expect(Number(d.comps[1].p.pos)).toBe(pos));
  // the wiper follows the knob and time did not start over
  await app.reads('V wiper', 10 - pos / 10, 0.06);
  expect(await app.moment()).toBeGreaterThan(start);

  // before the change the circuit is as it was
  await app.press('Pause');
  await app.time.fill(String(Math.floor(start * 500)));
  await app.reads('V wiper', 5);

  // the whole turn is one step of the history
  await app.press('Undo');
  await app.saved((d) => expect(Number(d.comps[1].p.pos)).toBe(50));
  await expect(app.button('Undo')).toBeDisabled();
  await page.keyboard.press('Escape');
});
