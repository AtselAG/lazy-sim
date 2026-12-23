import { defineConfig } from '@playwright/test';

// The same tests run against any build of the page. LAZY_SIM_DIST is a folder with `site/` and `Lazy-Sim.html`.
const port = Number(process.env.LAZY_SIM_PORT ?? 4173);
const phone = { isMobile: true, hasTouch: true, deviceScaleFactor: 2 };

export default defineConfig({
  testDir: '.',
  timeout: 60_000,
  expect: { timeout: 15_000 },
  fullyParallel: true,
  // ngspice, the interpreter and the drawing share the processor: more pages at once only makes them slow
  workers: process.env.CI ? 2 : undefined,
  forbidOnly: !!process.env.CI,
  retries: 0,
  reporter: process.env.CI ? [['list'], ['html', { open: 'never' }]] : 'list',
  use: {
    baseURL: `http://127.0.0.1:${port}`,
    channel: process.env.LAZY_SIM_CHANNEL,
    locale: 'en-US',
    trace: 'retain-on-failure',
    permissions: ['clipboard-read', 'clipboard-write'],
  },
  projects: [
    { name: 'desktop', use: { viewport: { width: 1366, height: 800 } } },
    { name: 'phone-portrait', use: { viewport: { width: 390, height: 844 }, ...phone } },
    { name: 'phone-landscape', use: { viewport: { width: 844, height: 390 }, ...phone } },
  ],
  webServer: {
    command: 'node serve.mjs',
    env: { LAZY_SIM_PORT: String(port) },
    url: `http://127.0.0.1:${port}/index.html`,
    reuseExistingServer: false,
  },
});
