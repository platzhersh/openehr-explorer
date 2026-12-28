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
        // website/tsconfig.json extends a package that only website/ installs, so don't
        // look up tsconfig files when transforming: tests must run with root deps alone.
        oxc: { tsconfig: false },
        test: {
          name: "unit",
          environment: "node",
          // contrast.test.ts reads src/styles/{tokens,medblocks-overrides}.css as text; by default
          // Vitest stubs CSS imports to an empty string.
          css: { include: [/tokens\.css/, /medblocks-overrides\.css/] },
          include: ["src/**/*.test.ts", "website/src/**/*.test.ts"],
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
        // Vite only discovers a dependency when a story first imports it. On a cold cache (CI) that
        // triggers "optimized dependencies changed. reloading" mid-run, which aborts the run with
        // "Vitest failed to find the current suite". List such dependencies here so they are
        // pre-bundled up front.
        optimizeDeps: { include: ["@tauri-apps/plugin-deep-link"] },
        test: {
          name: "storybook",
          browser: {
            enabled: true,
            headless: true,
            provider: playwright({
              launchOptions: { executablePath: process.env.CHROMIUM_PATH || undefined },
              // CopyButton stories exercise the Clipboard API, which headless Chromium blocks by default.
              contextOptions: { permissions: ["clipboard-read", "clipboard-write"] },
            }),
            instances: [{ browser: "chromium" }],
          },
        },
      },
    ],
  },
});
