import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import type { Locator, Page } from '@playwright/test';
import { chip, KNOB, LOOP } from './circuit.ts';
import { App, expect, test, watch } from './app.ts';

/** Click something that downloads a file and read it. */
async function download(page: Page, click: () => Promise<void>) {
  const [file] = await Promise.all([page.waitForEvent('download'), click()]);
  return { name: file.suggestedFilename(), text: fs.readFileSync(await file.path(), 'utf8') };
}
/** Open a file with the button of this part of the menu. */
async function choose(app: App, menu: Locator, name: string, text: string) {
  const [dialog] = await Promise.all([app.page.waitForEvent('filechooser'), app.press('Open a file', menu)]);
  await dialog.setFiles({ name, mimeType: 'application/json', buffer: Buffer.from(text) });
}

test('a reload finds the circuit as it was', async ({ app, page }) => {
  await app.open(LOOP);
  await app.place('Resistor', await app.free(0.5, 0.5));
  const before = await app.project();
  expect(before.doc.comps).toHaveLength(6);
  await page.reload();
  await app.ready();
  const after = await app.project();
  expect(after.doc).toEqual(before.doc);
  expect(after.name).toBe('Test circuit');
  await app.inspect('R2');
});

test('save a project, start another one and come back', async ({ app }) => {
  await app.open(LOOP);
  const doc = await app.doc();
  let menu = await app.menu('Projects');
  await expect(menu.getByText('Nothing saved yet.')).toBeVisible();
  const name = menu.getByRole('textbox', { name: 'Circuit name' });
  await name.fill('Lámpara 中');
  await name.press('Enter');
  await app.press('Save this circuit', menu);
  await expect(app.page.getByText('Project saved')).toBeVisible();
  await app.press('New circuit', menu);
  await app.saved((d) => expect(d.comps).toEqual([]));

  menu = await app.menu('Projects');
  await expect(menu.getByText('5 parts')).toBeVisible();
  await app.press('Open it', menu);
  await expect(menu).toBeHidden();
  expect(await app.project()).toMatchObject({ name: 'Lámpara 中', doc });
  await expect(app.sheet).toHaveAccessibleName(/Lámpara 中/);

  // deleting asks first
  menu = await app.menu('Projects');
  await app.press('Delete', menu);
  await expect(menu.getByText('5 parts')).toBeVisible();
  await app.press('Yes, delete', menu);
  await expect(menu.getByText('Nothing saved yet.')).toBeVisible();
});

test('Ctrl S saves, also from the program, and the browser does not offer to save the page', async ({ app, page }) => {
  await app.open(chip('void setup() {}\nvoid loop() {}\n'));
  await app.code('U1');
  await app.editor.focus();
  await page.keyboard.press('Control+End');
  await page.keyboard.type('// end');
  await page.keyboard.press('ArrowLeft');
  const kept = await watch(page, 'keydown');
  await page.keyboard.press('Control+s');
  await expect(page.getByText('Project saved')).toBeVisible();
  await expect.poll(async () => (await kept()).at(-1)).toBe(true);
  await app.leave();
  if (app.phone) await app.press('Close', app.program);
  const menu = await app.menu('Projects');
  await expect(menu.getByText('3 parts')).toBeVisible();
});

test('download the circuit and open the file again', async ({ app, page }) => {
  await app.open(KNOB);
  const { name, doc } = await app.project();
  let menu = await app.menu('Export');
  const file = await download(page, () => app.hit(menu.getByRole('button', { name: /^Circuit \(\.csim\)/ })));
  expect(file.name).toMatch(/\.csim$/);

  await app.press('Go to the sheet', menu.getByRole('main'));
  menu = await app.menu('Projects');
  await app.press('New circuit', menu);
  await app.saved((d) => expect(d.comps).toEqual([]));
  await choose(app, await app.menu('Projects'), file.name, file.text);
  await app.saved((d) => expect(d).toEqual(doc));
  expect((await app.project()).name).toBe(name);
  await app.running();
});

test('a file that is not a circuit says so and changes nothing', async ({ app }) => {
  await app.open(LOOP);
  const doc = await app.doc();
  await choose(app, await app.menu('Projects'), 'broken.csim', '{"comps": oops');
  await expect(app.page.getByText('neither a circuit nor a SPICE model')).toBeVisible();
  expect(await app.doc()).toEqual(doc);
});

test('a shared link opens the same circuit in another browser', async ({ app, browser, page, baseURL, isMobile, viewport }) => {
  await app.open(KNOB);
  const doc = await app.doc();
  const menu = await app.menu('Export');
  await app.hit(menu.getByRole('button', { name: /^Copy a link/ }));
  const link = await menu.getByRole('textbox', { name: 'Link of the circuit' }).inputValue();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(link);

  const other = await browser.newContext({ baseURL, locale: 'en-US', viewport, isMobile, hasTouch: isMobile });
  const guest = new App(await other.newPage(), isMobile);
  // the link leads to the public page; what it carries is after the #
  await guest.page.goto(`/index.html${new URL(link).hash}`);
  await guest.ready();
  expect(await guest.doc()).toEqual(doc);
  await guest.running();
  await other.close();
});

test('the single file works from a folder', async ({ app }) => {
  const file = path.resolve(import.meta.dirname, process.env.LAZY_SIM_DIST ?? '../../dist', 'Lazy-Sim.html');
  await app.open(LOOP, pathToFileURL(file).href);
  await app.running();
  await app.inspect('R1');
  await expect.poll(() => app.reading('Current')).toBeGreaterThan(0.018);
});
