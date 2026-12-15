import { defineConfig, devices } from "@playwright/test";

// Drives the screens in a browser against src/lib/api.mock.ts. The real backend is not involved:
// its rules are tested in eitan-core.
export default defineConfig({
  testDir: "e2e",
  forbidOnly: true,
  reporter: [["list"], ["html", { open: "never" }]],
  use: {
    ...devices["Desktop Chrome"],
    baseURL: "http://localhost:1420",
    locale: "ja-JP",
    trace: "retain-on-failure",
  },
  webServer: {
    command: "npm run dev",
    url: "http://localhost:1420",
    reuseExistingServer: false,
  },
});
