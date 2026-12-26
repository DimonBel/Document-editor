import { defineConfig } from '@playwright/test';

// Runs against an already running stack: see the README.
// The browser installed on the machine is used, so nothing has to be downloaded.
const channel = process.env.E2E_BROWSER ?? (process.platform === 'win32' ? 'msedge' : 'chrome');

export default defineConfig({
  testDir: './e2e',
  // One worker, so that only two accounts are registered and sign-in stays
  // within its rate limit.
  workers: 1,
  timeout: 60_000,
  expect: { timeout: 15_000 },
  forbidOnly: Boolean(process.env.CI),
  retries: process.env.CI ? 1 : 0,
  reporter: 'list',
  use: {
    baseURL: process.env.E2E_BASE_URL ?? 'http://localhost:5173',
    channel,
    trace: 'retain-on-failure',
  },
});
