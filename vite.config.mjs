import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";

const host = process.env.TAURI_DEV_HOST;

// `VITE_TARGET=web` builds the browser-only demo served at /try/ (OEH-182):
// the Tauri backend is replaced by sample data (src/lib/demo-ipc.ts).
const isWeb = process.env.VITE_TARGET === "web";

// The demo makes no requests besides its own static files, so drop the CDN
// <script>/<link> tags (medblocks-ui, Shoelace) that only the composition
// form needs — the form is desktop-only in the demo.
const stripExternalAssets = {
  name: "demo-strip-external-assets",
  transformIndexHtml: (html) =>
    isWeb
      ? html
          .replace(/<script\s+src="https:\/\/[^"]*"[\s\S]*?<\/script>/g, "")
          .replace(/<link\s+href="https:\/\/[^"]*"[\s\S]*?\/>/g, "")
      : html,
};

// https://vite.dev/config/
export default defineConfig(async () => ({
  base: isWeb ? "/try/" : "/",
  plugins: [
    stripExternalAssets,
    vue({
      template: {
        compilerOptions: {
          // Treat all tags starting with mb- as custom elements
          isCustomElement: (tag) => tag.startsWith('mb-')
        }
      }
    })
  ],

  build: {
    ...(isWeb ? { outDir: "dist-web" } : {}),
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (
            id.includes("node_modules/codemirror/") ||
            id.includes("node_modules/@codemirror/view/") ||
            id.includes("node_modules/@codemirror/state/")
          ) {
            return "codemirror";
          }
        },
      },
    },
  },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
