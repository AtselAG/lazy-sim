// Drives the page the way a person does: by the names people see, the pointer, the fingers and the keyboard.
// Nothing here knows which framework draws the interface. What it does rely on is what has to outlive any of
// them: visible names, the format of saved circuits, the keys of the browser storage and `canvas#sheet`.
import { test as base, expect, type CDPSession, type Locator, type Page } from '@playwright/test';
import { nodes, pinned, pinOf, type Doc, type Part, type Point, type Project } from './circuit.ts';

export { expect };
export type Spot = { x: number; y: number };
/** Where the origin of the grid is on the page, pixels per step, and a pin to check that it has not moved. */
type View = Spot & { px: number; anchor?: Spot };

const NOW = 'circuitsim.now';
const PREFS = 'circuitsim.prefs6';

export class App {
  private cdp?: CDPSession;
  private view?: View;

  constructor(
    readonly page: Page,
    readonly phone: boolean,
  ) {}

  // ---- opening and reading ----

  /** Open the page with this circuit already saved in the browser. */
  async open(doc: Partial<Doc> = {}, at = '/index.html') {
    const now = { id: 'p1', name: 'Test circuit', at: 1, edited: false, doc: { comps: [], wires: [], ...doc } };
    await this.page.addInitScript(
      ([k, v, prefs]) => {
        // only the first time: a reload has to find what the page saved
        if (localStorage.getItem(prefs)) return;
        localStorage.setItem(prefs, '{}');
        localStorage.setItem(k, v);
      },
      [NOW, JSON.stringify(now), PREFS] as const,
    );
    await this.page.goto(at);
    await this.ready();
  }
  async ready() {
    await expect(this.page.getByRole('button', { name: 'Menu' })).toBeVisible({ timeout: 30_000 });
    await this.frames(3);
  }
  /** The circuit as the page saves it after every change. */
  async project(): Promise<Project> {
    return JSON.parse((await this.page.evaluate((k) => localStorage.getItem(k), NOW)) ?? 'null');
  }
  async doc(): Promise<Doc> {
    return (await this.project()).doc;
  }
  /** Wait until the saved circuit passes the check. */
  async saved(check: (d: Doc) => void | Promise<void>) {
    await expect(async () => check(await this.doc())).toPass({ timeout: 10_000, intervals: [50, 100, 200] });
  }
  async part(id: string) {
    const p = (await this.doc()).comps.find((c) => c.id === id);
    expect(p, `${id} is in the circuit`).toBeTruthy();
    return p!;
  }
  /** Whether two pins, written like `R1.0`, are joined by cables. */
  async joined(a: string, b: string) {
    const d = await this.doc();
    const of = nodes(d);
    return of(pinOf(d, a)) === of(pinOf(d, b));
  }
  /** Let the page draw. */
  async frames(n = 2) {
    await this.page.evaluate(async (n) => {
      for (let i = 0; i < n; i++) await new Promise(requestAnimationFrame);
    }, n);
  }

  // ---- controls, by the name people see ----

  /** A button whose name starts like this. The shortcut that follows the name can be changed, so it is left out. */
  button(name: string, inside: Page | Locator = this.page): Locator {
    const safe = name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    return inside.getByRole('button', { name: new RegExp(`^${safe}( \\(.*\\))?$`) });
  }
  async press(name: string, inside?: Locator) {
    await this.hit(this.button(name, inside));
  }
  /** Click, or tap on a phone. */
  async hit(what: Locator) {
    await (this.phone ? what.tap() : what.click());
  }
  get sheet(): Locator {
    return this.page.getByRole('img', { name: /^Circuit sheet/ });
  }
  get details(): Locator {
    return this.page.getByRole('complementary', { name: 'Details' });
  }
  get parts(): Locator {
    return this.page.getByRole('complementary', { name: 'Parts' });
  }
  get program(): Locator {
    return this.page.getByRole('complementary', { name: 'Program' });
  }
  get time(): Locator {
    return this.page.getByRole('slider', { name: 'Moment of the simulation' });
  }
  /** Go to a section of the menu. */
  async menu(section: string): Promise<Locator> {
    await this.press('Menu');
    const menu = this.page.getByRole('dialog', { name: 'Menu' });
    await this.hit(menu.getByRole('navigation').getByRole('button', { name: section, exact: true }));
    await expect(menu.getByRole('heading', { name: section, level: 2 })).toBeVisible();
    return menu;
  }
  /** Moment of the simulation, from 0 to 1. */
  async moment() {
    return Number(await this.time.inputValue()) / 1000;
  }
  /** Wait for ngspice: the clock only moves once there is a result. */
  async running() {
    await expect.poll(() => this.moment(), { timeout: 30_000 }).toBeGreaterThan(0);
  }

  // ---- pointer and fingers ----

  /** Click, or tap on a phone, at a point of the page. */
  async tap(at: Spot) {
    if (this.phone) await this.page.touchscreen.tap(at.x, at.y);
    else await this.page.mouse.click(at.x, at.y);
    await this.frames();
  }
  /** Drag with the mouse or with a finger. `hold` keeps the finger still first, which lifts a part from a list. */
  async drag(from: Spot, to: Spot, { hold = 0, steps = 12 } = {}) {
    const at = (i: number) => ({ x: from.x + ((to.x - from.x) * i) / steps, y: from.y + ((to.y - from.y) * i) / steps });
    if (!this.phone) {
      const { mouse } = this.page;
      await mouse.move(from.x, from.y);
      await mouse.down();
      for (let i = 1; i <= steps; i++) await mouse.move(at(i).x, at(i).y);
      await this.frames();
      await mouse.up();
    } else {
      await this.finger('touchStart', from);
      await this.page.waitForTimeout(hold);
      for (let i = 1; i <= steps; i++) await this.finger('touchMove', at(i));
      await this.frames();
      await this.finger('touchEnd');
    }
    await this.frames();
  }
  private async finger(type: 'touchStart' | 'touchMove' | 'touchEnd', at?: Spot) {
    this.cdp ??= await this.page.context().newCDPSession(this.page);
    await this.cdp.send('Input.dispatchTouchEvent', { type, touchPoints: at ? [at] : [] });
  }

  // ---- the sheet ----

  /** A point of the sheet that nothing covers, from 0 to 1 in each direction. */
  async free(fx: number, fy: number): Promise<Spot> {
    const b = (await this.sheet.boundingBox())!;
    // the panel of parts on the left, the details on the right, the bars above and below
    const m = this.phone ? (b.width > b.height ? [90, 60, 90, 70] : [30, 80, 60, 190]) : [480, 90, 340, 70];
    return { x: b.x + m[0] + (b.width - m[0] - m[2]) * fx, y: b.y + m[1] + (b.height - m[1] - m[3]) * fy };
  }
  /** Find where the grid is on screen: put two resistors, read where they went and undo them. Returns pixels per step. */
  async locate(): Promise<number> {
    this.view = undefined;
    const { comps } = await this.doc();
    const spots = [await this.free(0.02, 0.05), await this.free(0.98, 0.95)];
    const got: Part[] = [];
    for (const [i, s] of spots.entries()) {
      await this.page.keyboard.press('1');
      await this.tap(s);
      await this.saved((d) => expect(d.comps).toHaveLength(comps.length + i + 1));
      got.push((await this.doc()).comps.at(-1)!);
    }
    for (let i = 1; i >= 0; i--) {
      await this.press('Undo');
      await this.saved((d) => expect(d.comps).toHaveLength(comps.length + i));
    }
    let px = Math.hypot(spots[1].x - spots[0].x, spots[1].y - spots[0].y) / Math.hypot(got[1].x - got[0].x, got[1].y - got[0].y);
    let view: View = { px, x: spots[0].x - got[0].x * px, y: spots[0].y - got[0].y * px };
    // parts snap to the grid, so that is good to half a step; the pins, where the pointer turns into a cross, say the rest
    const d = await this.doc();
    const pins = d.comps.filter((c) => pinned(c)).map((c) => pinOf(d, `${c.id}.0`));
    if (pins.length) {
      const far = (p: Point) => Math.hypot(p[0] - pins[0][0], p[1] - pins[0][1]);
      const last = pins.reduce((a, p) => (far(p) > far(a) ? p : a));
      const p = await this.centre(view, pins[0]);
      if (far(last) > 0) {
        const q = await this.centre(view, last);
        px = Math.hypot(q.x - p.x, q.y - p.y) / far(last);
      }
      view = { px, x: p.x - pins[0][0] * px, y: p.y - pins[0][1] * px, anchor: p };
    }
    this.view = view;
    return px;
  }
  /** Middle of the round area where the pointer is over this pin. */
  private async centre(v: View, [x, y]: Point): Promise<Spot> {
    const guess = { x: v.x + x * v.px, y: v.y + y * v.px };
    const step = v.px * 0.25;
    const ring = [0, 1, 2, 3, 4].flatMap((r) =>
      Array.from({ length: (2 * r + 1) ** 2 }, (_, k) => [(k % (2 * r + 1)) - r, Math.floor(k / (2 * r + 1)) - r])
        .filter(([i, j]) => Math.max(Math.abs(i), Math.abs(j)) === r),
    );
    let found: Spot | undefined;
    for (const [i, j] of ring) {
      const q = { x: guess.x + i * step, y: guess.y + j * step };
      if ((await this.cursor(q)) === 'crosshair') {
        found = q;
        break;
      }
    }
    if (!found) throw new Error(`the pointer never found the pin at ${x}, ${y} of the grid`);
    // walk to both sides until the cross ends, first across and then down
    for (const k of ['x', 'y'] as const) {
      const edge = async (way: number) => {
        let n = 0;
        while (n < 12 && (await this.cursor({ ...found!, [k]: found![k] + way * (n + 1) * v.px * 0.08 })) === 'crosshair') n++;
        return found![k] + way * n * v.px * 0.08;
      };
      found = { ...found, [k]: ((await edge(-1)) + (await edge(1))) / 2 };
    }
    return found;
  }
  /** Point of the page for a point of the grid. */
  async at(x: number, y: number): Promise<Spot> {
    // a panel that opens can move the sheet
    const a = this.view?.anchor;
    if (!this.view || (a && (await this.cursor(a)) !== 'crosshair')) await this.locate();
    const v = this.view!;
    return { x: v.x + x * v.px, y: v.y + y * v.px };
  }
  /** Where a pin such as `R1.0` is on the page. */
  async pin(name: string): Promise<Spot> {
    const p = await this.at(...pinOf(await this.doc(), name));
    expect(await this.cursor(p), `the pointer over ${name}`).toBe('crosshair');
    return p;
  }
  /** Shape of the mouse pointer over a point of the sheet, or nothing if something covers it. */
  async cursor(at: Spot): Promise<string> {
    await this.page.mouse.move(at.x, at.y);
    await this.frames();
    return this.sheet.evaluate((e, p) => (document.elementFromPoint(p.x, p.y) === e ? getComputedStyle(e).cursor : ''), at);
  }
  /** Click or tap the middle of a part. */
  async select(id: string) {
    // on a phone the details cover the sheet
    if (this.phone && (await this.details.isVisible())) await this.press('Close', this.details);
    const p = await this.part(id);
    await this.tap(await this.at(p.x, p.y));
  }
  /** Drag from pin to pin. */
  async wire(a: string, b: string) {
    const [p, q] = [await this.pin(a), await this.pin(b)];
    await this.drag(p, q);
    await expect.poll(() => this.joined(a, b), { message: `${a} joined to ${b}` }).toBe(true);
  }

  // ---- parts and details ----

  /** The card of a part in the panel of parts, found by searching. */
  async card(name: string): Promise<Locator> {
    // on a phone the panel hides as soon as a part is chosen
    if (this.phone || !(await this.parts.getByRole('searchbox').isVisible())) await this.press('Parts');
    await this.parts.getByRole('searchbox').fill(name);
    const card = this.parts.getByRole('button', { name, exact: true });
    await expect(card).toBeVisible();
    return card;
  }
  /** Choose a part and then a spot of the sheet. */
  async place(name: string, at: Spot): Promise<string> {
    const n = (await this.doc()).comps.length;
    await this.hit(await this.card(name));
    await this.tap(at);
    await this.saved((d) => expect(d.comps).toHaveLength(n + 1));
    return (await this.doc()).comps.at(-1)!.id;
  }
  /** Show the readings and values of a part. */
  async inspect(id: string) {
    await this.select(id);
    if (this.phone) await this.press('Readings and values');
    await expect(this.details.getByRole('textbox', { name: 'Reference' })).toHaveValue(id);
  }
  /** A reading of the selected part, in volts, amps or watts. */
  async reading(name: string): Promise<number> {
    const names = await this.details.getByRole('term').allInnerTexts();
    const values = await this.details.getByRole('definition').allInnerTexts();
    const text = values[names.findIndex((n) => n.trim() === name)];
    const m = /^\s*(-?[\d.]+)\s*([pnuµmkMG]?)[VAWΩ]/.exec(text ?? '');
    if (!m) return NaN;
    return Number(m[1]) * { p: 1e-12, n: 1e-9, u: 1e-6, µ: 1e-6, m: 1e-3, '': 1, k: 1e3, M: 1e6, G: 1e9 }[m[2]]!;
  }
  /** Wait until a reading is close to a value. */
  async reads(name: string, value: number, slack = Math.max(Math.abs(value) * 0.03, 1e-6)) {
    await expect
      .poll(async () => Math.abs((await this.reading(name)) - value) <= slack || (await this.reading(name)), {
        message: `${name} is about ${value}`,
        timeout: 20_000,
      })
      .toBe(true);
  }

  // ---- the program of a chip ----

  get editor(): Locator {
    return this.page.getByRole('textbox', { name: 'Program in C' });
  }
  /** Open the program of a chip from its details. */
  async code(id: string) {
    await this.inspect(id);
    await this.press('Open the program', this.details);
    await expect(this.editor).toBeVisible();
  }
  /** What the editor shows, whether it is a text box or an editable page. */
  async text(): Promise<string> {
    return this.editor.evaluate((e) =>
      e instanceof HTMLTextAreaElement ? e.value : [...e.children].map((l) => l.textContent).join('\n'),
    );
  }
  /** Replace the whole program at once, as when it is pasted. */
  async write(text: string) {
    await this.editor.focus();
    await this.page.keyboard.press('ControlOrMeta+a');
    await this.page.keyboard.insertText(text);
    await expect.poll(() => this.text()).toBe(text);
    // the last word may have opened the suggestions
    await this.page.keyboard.press('ArrowLeft');
  }
  /** Leave the editor, which is when the change goes into the history of the circuit. */
  async leave() {
    await this.page.keyboard.press('Escape');
    if (await this.editor.evaluate((e) => e === document.activeElement)) await this.page.keyboard.press('Escape');
    await expect(this.editor).not.toBeFocused();
  }
}

/** Remember whether the page kept each event of this kind from the browser. */
export async function watch(page: Page, kind: 'keydown' | 'wheel') {
  await page.evaluate((kind) => {
    const w = window as unknown as { kept: boolean[] };
    w.kept = [];
    // after every listener of the page
    addEventListener(kind, (e) => setTimeout(() => w.kept.push(e.defaultPrevented)), { capture: true, passive: true });
  }, kind);
  return () => page.evaluate(() => (window as unknown as { kept: boolean[] }).kept);
}

export const test = base.extend<{ app: App; quiet: void }>({
  app: async ({ page, isMobile }, use) => use(new App(page, isMobile)),
  // an error in the console is a failure even if the screen looks right
  quiet: [
    async ({ page }, use) => {
      const errors: string[] = [];
      page.on('pageerror', (e) => errors.push(String(e)));
      page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
      await use();
      expect(errors).toEqual([]);
    },
    { auto: true },
  ],
});
