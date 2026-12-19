import { createApp } from "vue";
import { createPinia } from "pinia";
import { createRouter, createWebHashHistory, createWebHistory } from "vue-router";
import App from "./App.vue";
import { installErrorReporting } from "./lib/errorReport";
import { IS_DEMO } from "./lib/demo";
import "./styles/medblocks-overrides.css";

const router = createRouter({
  // The demo is static files on GitHub Pages under /try/: hash routing means
  // deep links and reloads need no server-side fallback.
  history: IS_DEMO ? createWebHashHistory() : createWebHistory(),
  routes: [
    {
      path: "/",
      redirect: "/dashboard",
    },
    {
      path: "/dashboard",
      name: "dashboard",
      component: () => import("./views/Dashboard.vue"),
    },
    {
      path: "/ehrs",
      name: "ehrs",
      component: () => import("./views/EhrBrowser.vue"),
    },
    {
      path: "/ehrs/:ehrId",
      name: "ehr-detail",
      component: () => import("./views/EhrBrowser.vue"),
      props: true,
    },
    {
      path: "/ehrs/:ehrId/compositions/:compositionUid",
      name: "composition",
      component: () => import("./views/CompositionViewer.vue"),
      props: true,
    },
    {
      path: "/ehrs/:ehrId/contributions/:contributionUid",
      name: "contribution",
      component: () => import("./views/ContributionViewer.vue"),
      props: true,
    },
    {
      path: "/templates",
      name: "templates",
      component: () => import("./views/TemplateBrowser.vue"),
    },
    {
      path: "/templates/:templateId",
      name: "template-detail",
      component: () => import("./views/TemplateBrowser.vue"),
      props: true,
    },
    {
      path: "/aql",
      name: "aql",
      component: () => import("./views/AqlRunner.vue"),
    },
    {
      path: "/terminology",
      name: "terminology",
      component: () => import("./views/TerminologyBrowser.vue"),
    },
    // Desktop-only screens: the demo has one fixed sample server, no settings
    // and writes nothing, so these routes fall back to the overview.
    ...(IS_DEMO
      ? [
          {
            path: "/:desktopOnly(servers|settings|compose|edit)/:rest(.*)*",
            redirect: "/dashboard",
          },
        ]
      : []),
    {
      path: "/servers",
      name: "servers",
      component: () => import("./views/ServerManager.vue"),
    },
    {
      path: "/settings",
      name: "settings",
      component: () => import("./views/Settings.vue"),
    },
    {
      path: "/compose/:templateId",
      name: "compose",
      component: () => import("./views/CompositionForm.vue"),
      props: true,
    },
    {
      path: "/compose/:templateId/:ehrId",
      name: "compose-for-ehr",
      component: () => import("./views/CompositionForm.vue"),
      props: true,
    },
    {
      path: "/edit/:ehrId/:compositionUid",
      name: "edit-composition",
      component: () => import("./views/CompositionForm.vue"),
      props: true,
    },
  ],
});

async function bootstrap() {
  if (IS_DEMO) {
    // Must run before anything calls invoke(): swaps the Tauri backend for
    // the in-browser sample data (see src/lib/demo-ipc.ts).
    const { installDemoBackend } = await import("./lib/demo-ipc");
    installDemoBackend();
  }
  const app = createApp(App);
  const pinia = createPinia();
  app.use(pinia);
  app.use(router);
  if (IS_DEMO) {
    // The sample server is always "up"; nothing to probe.
    const { useServerStore } = await import("./stores/server");
    useServerStore(pinia).connectionStatus["demo-cdr"] = "connected";
  }
  installErrorReporting(app);
  app.mount("#app");
}

void bootstrap();
