import { chip } from './circuit.ts';
import { expect, test, type App } from './app.ts';

/** Letters of one, two and four bytes, before and after what the tests look at. */
const ALL = 'ñ ° é 中文 привет 🙂';

const TALK = `// ${ALL}
void setup() {
  Serial.begin(9600);
  Serial.println("first");
}

void loop() {
  delay(1000);
}
`;
const COUNT = `int n = 5;
void setup() {
}
void loop() {
  n = n % 7 + 2;
  n = n * 10;
  delay(500);
}
`;
const program = async (app: App) => (await app.part('U1')).p.code;
/** A line of the console: the moment and what the chip sent. */
const said = (app: App, text: string) => app.program.getByText(new RegExp(`^\\d+\\.\\d{3}\\s*${text}$`));
/** Put the cursor at the end of a line, with the keyboard. */
async function endOf(app: App, line: number) {
  await app.editor.focus();
  await app.page.keyboard.press('Control+Home');
  for (let i = 1; i < line; i++) await app.page.keyboard.press('ArrowDown');
  await app.page.keyboard.press('End');
}

test('a new program changes what the chip does', async ({ app }) => {
  await app.open(chip(TALK));
  await app.running();
  await app.code('U1');
  await expect.poll(() => app.text()).toBe(TALK);
  await app.press('Console', app.program);
  await expect(said(app, 'first')).toBeVisible();
  const next = TALK.replace('first', ALL);
  await app.write(next);
  await expect(said(app, ALL)).toBeVisible();
  await expect(said(app, 'first')).toHaveCount(0);
  await app.leave();
  await expect.poll(() => program(app)).toBe(next);
});

test('an error names its line, and goes away once fixed', async ({ app }) => {
  await app.open(chip(TALK));
  await app.running();
  await app.code('U1');
  await expect(app.program.getByText('No errors')).toBeVisible();
  await app.write(TALK.replace('delay(1000);', `/* ${ALL} */ dela(1000);`));
  await expect(app.program.getByText(/^Line 8: /)).toBeVisible();
  await app.write(TALK);
  await expect(app.program.getByText('No errors')).toBeVisible();
});

test('typing in the middle keeps the cursor in its place', async ({ app, page }) => {
  await app.open(chip(TALK));
  await app.running();
  await app.code('U1');
  await endOf(app, 4);
  // slow enough for the circuit to be solved again between letters
  await page.keyboard.press('Enter');
  await page.keyboard.type('int x = 12; ', { delay: 60 });
  await page.waitForTimeout(1500);
  await page.keyboard.type('// °ñ中', { delay: 60 });
  await page.waitForTimeout(500);
  await page.keyboard.type(' ok', { delay: 60 });
  const lines = TALK.split('\n');
  // the new line starts where the one above did
  const want = [...lines.slice(0, 4), '  int x = 12; // °ñ中 ok', ...lines.slice(4)].join('\n');
  await expect.poll(() => app.text()).toBe(want);
  await app.leave();
  await expect.poll(() => program(app)).toBe(want);
  // what was typed are letters, not the shortcuts of the sheet
  const { comps } = await app.doc();
  expect(comps).toHaveLength(3);
  expect(comps[0]).toMatchObject({ rot: 0, flip: false });
});

test('suggestions complete the word, also after letters of several bytes', async ({ app, page }) => {
  await app.open(chip(TALK));
  await app.running();
  await app.code('U1');
  await endOf(app, 8);
  await page.keyboard.type(` /* ${ALL} */ digitalWr`);
  await expect(app.program.getByText('digitalWrite', { exact: true })).toBeVisible();
  // an editor may ignore the key for an instant, so a list that has just opened is not taken by accident
  await page.waitForTimeout(150);
  await page.keyboard.press('Tab');
  await page.keyboard.type('(13, HIGH);');
  const want = TALK.replace('delay(1000);', `delay(1000); /* ${ALL} */ digitalWrite(13, HIGH);`);
  await expect.poll(() => app.text()).toBe(want);
  await app.leave();
  await expect.poll(() => program(app)).toBe(want);
});

test('find and replace', async ({ app, page }) => {
  await app.open(chip(COUNT));
  await app.code('U1');
  await app.press('Find and replace', app.program);
  await app.program.getByRole('textbox', { name: 'Find', exact: true }).fill('500');
  await expect(app.program.getByText('1/1')).toBeVisible();
  await app.program.getByRole('textbox', { name: 'Replace with' }).fill('750');
  await app.press('All', app.program);
  await expect.poll(() => program(app)).toBe(COUNT.replace('500', '750'));
  await expect.poll(() => app.text()).toBe(COUNT.replace('500', '750'));
  await page.keyboard.press('Escape');
});

test('stop at a marked line and walk from there', async ({ app }) => {
  await app.open(chip(COUNT));
  await app.running();
  await app.code('U1');
  await app.hit(app.program.getByText('6', { exact: true }));
  // from the start, so there is always a mark ahead
  await app.press('Back to the start');
  await app.press('Step by step', app.program);
  const [start, mark] = [app.button('Start here', app.program), app.button('To the next mark', app.program)];
  await expect(start.or(mark)).toBeVisible();
  if (await start.isVisible()) await app.hit(start);
  await app.hit(mark);
  const n = async () => Number(/(?:^|\n)n\s+(\d+)/.exec(await app.program.innerText())?.[1]);
  // the marked line, which multiplies by ten, has not run yet
  await expect.poll(async () => (await n()) % 10).toBeGreaterThan(0);
  const before = await n();
  await app.press('Next line', app.program);
  await expect.poll(n).toBe(before * 10);
  await app.press('Previous line', app.program);
  await expect.poll(n).toBe(before);
});

test('undo outside the editor brings the old program back', async ({ app, page }) => {
  await app.open(chip(TALK));
  await app.running();
  await app.code('U1');
  await endOf(app, 1);
  await page.keyboard.type(' added');
  await app.leave();
  const added = TALK.replace('🙂', '🙂 added');
  await expect.poll(() => program(app)).toBe(added);
  await app.press('Undo');
  await expect.poll(() => app.text()).toBe(TALK);
  expect(await program(app)).toBe(TALK);
  await app.press('Redo');
  await expect.poll(() => app.text()).toBe(added);
});
