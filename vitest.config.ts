import { defineConfig } from "vitest/config";
import vue from "@vitejs/plugin-vue";
import { playwright } from "@vitest/browser-playwright";
import { storybookTest } from "@storybook/addon-vitest/vitest-plugin";

// Separate from vite.config.mjs on purpose: that config carries Tauri dev-server
// settings (fixed port, HMR host, etc.) that have no bearing on tests and
// would just add noise/fragility here.
export default defineConfig({
  test: {
    projects: [
      {
        // Fast unit tests (default `npm run test`).
        test: {
          name: "unit",
          environment: "node",
          // contrast.test.ts reads src/styles/{tokens,medblocks-overrides}.css as text; by default
          // Vitest stubs CSS imports to an empty string.
          css: { include: [/tokens\.css/, /medblocks-overrides\.css/] },
          include: ["src/**/*.test.ts"],
        },
      },
      {
        // Every story as a real-browser test, including its `play` function (ADR-0035).
        plugins: [
          vue({
            template: { compilerOptions: { isCustomElement: (tag) => tag.startsWith("mb-") } },
          }),
          storybookTest({ configDir: ".storybook" }),
        ],
        test: {
          name: "storybook",
          browser: {
            enabled: true,
            headless: true,
            // CI runners are slow to start the story iframe while Vite optimises dependencies on
            // first load; the 60s default sporadically failed unrelated stories ("iframe did not
            // become ready").
            connectTimeout: 180_000,
            provider: playwright({
              launchOptions: { executablePath: process.env.CHROMIUM_PATH || undefined },
              // CopyButton stories exercise the Clipboard API, which headless Chromium blocks by default.
              contextOptions: { permissions: ["clipboard-read", "clipboard-write"] },
            }),
            instances: [{ browser: "chromium" }],
          },
          setupFiles: [".storybook/vitest.setup.ts"],
        },
      },
    ],
  },
});
