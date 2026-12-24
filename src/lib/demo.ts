// Build-time switch for the browser-only demo served at openehr-explorer.dev/try
// (`VITE_TARGET=web`, see vite.config.mjs and demo-ipc.ts). In the desktop
// build this is a constant `false`, so demo-only code is tree-shaken.
export const IS_DEMO: boolean = import.meta.env.VITE_TARGET === "web";

/** Where visitors install the real app. */
export const INSTALL_URL = "https://openehr-explorer.dev/docs.html#installation";
