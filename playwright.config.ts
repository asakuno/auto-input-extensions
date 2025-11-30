import { defineConfig, devices } from '@playwright/test';
import * as path from 'path';

/**
 * Playwright configuration for QA Form Filler E2E tests
 * @see https://playwright.dev/docs/test-configuration
 */
export default defineConfig({
  testDir: './e2e',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 2 : 0,
  workers: process.env.CI ? 1 : undefined,
  reporter: 'html',
  use: {
    baseURL: 'http://localhost:3000',
    trace: 'on-first-retry',
  },

  projects: [
    {
      name: 'chromium',
      use: {
        ...devices['Desktop Chrome'],
        // Load the Chrome extension
        launchOptions: {
          args: [
            `--disable-extensions-except=${path.join(__dirname, 'extension')}`,
            `--load-extension=${path.join(__dirname, 'extension')}`,
          ],
        },
      },
    },
  ],

  // Test server for test pages
  webServer: {
    command: 'npx serve -p 3000 e2e/fixtures',
    port: 3000,
    reuseExistingServer: !process.env.CI,
  },
});
