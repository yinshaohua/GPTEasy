import { existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { defineConfig } from "@playwright/test";

const browserPreviewPort = Number(process.env.PLAYWRIGHT_PORT ?? 15021);
const browserPreviewUrl = `http://127.0.0.1:${browserPreviewPort}`;

const chromePath = process.env.PLAYWRIGHT_CHROME_PATH ?? [
  "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
  "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
].find(existsSync);

export default defineConfig({
  testDir: "./tests/ui",
  outputDir: join(tmpdir(), "gpteasy-playwright-results"),
  reporter: "list",
  use: {
    baseURL: browserPreviewUrl,
    browserName: "chromium",
    launchOptions: chromePath ? { executablePath: chromePath } : undefined,
    screenshot: "only-on-failure",
    trace: "retain-on-failure",
  },
  webServer: {
    command: `npm exec vite -- preview --host 127.0.0.1 --port ${browserPreviewPort} --strictPort`,
    url: browserPreviewUrl,
    reuseExistingServer: false,
  },
});
