import { defineConfig } from "@playwright/test";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "../..");

export default defineConfig({
  testDir: __dirname,
  testMatch: /.*\.spec\.mjs$/,
  timeout: 30_000,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [["github"], ["list"]] : [["list"]],
  use: {
    headless: true,
    trace: "on-first-retry",
    ...(process.env.PLAYWRIGHT_EXECUTABLE_PATH
      ? { launchOptions: { executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH } }
      : {}),
  },
  webServer: [
    {
      command: "npx next start -p 3000 -H 127.0.0.1",
      cwd: path.join(repoRoot, "apps/web"),
      url: "http://127.0.0.1:3000",
      reuseExistingServer: !process.env.CI,
      timeout: 60_000,
    },
    {
      command: "npx next start -p 3001 -H 127.0.0.1",
      cwd: path.join(repoRoot, "apps/admin"),
      url: "http://127.0.0.1:3001",
      reuseExistingServer: !process.env.CI,
      timeout: 60_000,
    },
  ],
});
