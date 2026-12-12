/** @type {import('@playwright/test').PlaywrightTestConfig} */
module.exports = {
  testDir: './tests',
  timeout: 90_000,
  expect: { timeout: 20_000 },
  fullyParallel: false,
  workers: 1,
  retries: process.env.CI ? 1 : 0,
  reporter: [['list'], ['github']],
  use: {
    baseURL: process.env.E2E_BASE_URL || 'http://127.0.0.1:18082',
    headless: true,
    viewport: { width: 1440, height: 900 },
    trace: 'retain-on-failure'
  }
};
