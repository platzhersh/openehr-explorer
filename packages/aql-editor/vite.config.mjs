import { defineConfig } from "vite";
import { builtinModules } from "node:module";
import pkg from "./package.json" with { type: "json" };

// ESM library build. The implementation is shared with the desktop app
// (../../src/lib/aql), so it is bundled into dist/index.js; CodeMirror stays an
// external dependency so consumers dedupe it with their own copy.
const external = (id) =>
  Object.keys(pkg.dependencies).some((dep) => id === dep || id.startsWith(`${dep}/`)) ||
  builtinModules.includes(id);

export default defineConfig({
  build: {
    lib: { entry: "src/index.ts", formats: ["es"], fileName: () => "index.js" },
    rollupOptions: { external },
    sourcemap: true,
    target: "es2020",
    emptyOutDir: true,
  },
});
