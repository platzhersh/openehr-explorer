/**
 * "What's New" changelog entries — see PRD-0018.
 *
 * Hand-curated, deliberately not generated from git history or the full
 * CHANGELOG: this is a short, user-facing highlight reel, not a commit log.
 * Add one entry per release that ships something worth announcing; skip
 * releases that are pure bugfixes/chores.
 *
 * List newest first. `version` must be a plain `major.minor.patch` string
 * matching the app version (`package.json` / `Cargo.toml`) at release time.
 */

export interface WhatsNewHighlight {
  title: string;
  description: string;
  /** Optional tour to offer alongside this highlight, from `src/lib/tours.ts`. */
  tourId?: string;
  /** Route to navigate to before starting `tourId`, if it differs from the current route. */
  routePath?: string;
}

export interface WhatsNewEntry {
  version: string;
  date: string;
  highlights: WhatsNewHighlight[];
}

export const WHATS_NEW: WhatsNewEntry[] = [
  {
    version: "0.16.1",
    date: "2026-12-27",
    highlights: [
      {
        title: "More EHR details",
        description:
          "Modifiable and Queryable show their values on EHRBase, and the EHR Detail tab lists the status's other details.",
        tourId: "ehrs",
        routePath: "/ehrs",
      },
      {
        title: "EHR search",
        description:
          "Searching by subject ID works on EHRBase, and values with an apostrophe no longer break the search.",
      },
      {
        title: "Search the EHR JSON",
        description: "Press Ctrl/Cmd+F on an EHR's JSON tab to find a key or value.",
      },
      {
        title: "Easier template selection",
        description: "Click anywhere on a template in the list to select it.",
      },
    ],
  },
  {
    version: "0.16.0",
    date: "2026-12-27",
    highlights: [
      {
        title: "Composition form fixes",
        description:
          "Invalid forms are no longer saved as empty compositions, the Time field is saved, updates work on EHRBase again and drafts come back with their values.",
      },
      {
        title: "Guides",
        description:
          "Open the website guides from the sidebar or with Ctrl/Cmd+Shift+G, starting with a beginner's guide.",
      },
      {
        title: "First steps",
        description:
          "Empty views now offer the next step, from adding a server to creating your first composition.",
      },
      {
        title: "Cleaner screens",
        description:
          "Readable timestamps, composition names in the directory, fewer badges and explanations moved into tooltips. Views also fit small windows.",
      },
    ],
  },
  {
    version: "0.15.1",
    date: "2026-12-19",
    highlights: [
      {
        title: "Keyboard navigation",
        description:
          "A clear focus ring, a skip-to-content link and arrow-key navigation in trees and lists let you work without a mouse. Dialogs keep focus inside them.",
      },
      {
        title: "Shortcuts list",
        description:
          "Press ? at any time to see every keyboard shortcut, or open the list from the command palette.",
      },
      {
        title: "Consistent tooltips",
        description:
          "Tooltips now look and behave the same everywhere: they appear after a short delay, stay inside the window and show the shortcut where there is one.",
      },
    ],
  },
  {
    version: "0.15.0",
    date: "2026-12-14",
    highlights: [
      {
        title: "Command palette",
        description:
          "Press Ctrl/Cmd+K to jump to any view or action from the keyboard. Commands adapt to the view you are in, such as the AQL Runner or the Composition Viewer.",
        tourId: "app-intro",
        routePath: "/dashboard",
      },
      {
        title: "Collapsible sidebar",
        description:
          "Collapse the sidebar to an icon-only rail when you want more room for the main view.",
      },
      {
        title: "Colored server badges",
        description:
          "Server types now show in vendor colors, so you can tell your CDRs apart at a glance.",
      },
      {
        title: "Choose whether to see tours",
        description:
          "The app now asks once whether you want product tours, and the app tour covers the new quick actions.",
      },
    ],
  },
  {
    version: "0.14.2",
    date: "2026-12-12",
    highlights: [
      {
        title: "Parent and child codes",
        description:
          "The concept description modal now lists a code's parent and child codes, so you can see where it sits in the terminology.",
        tourId: "terminology",
        routePath: "/terminology",
      },
      {
        title: "More terminology lookups succeed",
        description:
          "UCUM units, openEHR code sets and LOINC (LNC) tags now map to the right FHIR code system.",
      },
      {
        title: "Linux polish",
        description:
          "Dropdown menus match the app's styling, and the updater no longer offers an in-app install on systems without dpkg.",
      },
    ],
  },
  {
    version: "0.14.1",
    date: "2026-12-11",
    highlights: [
      {
        title: "Describe terminology concepts",
        description:
          "Open a modal with the details of a bound concept straight from the Template Browser or the Terminology Browser.",
        tourId: "templates",
        routePath: "/templates",
      },
      {
        title: "Icons on toolbar buttons",
        description:
          "The AQL Runner, EHR Browser, Composition Viewer and Server Manager toolbars now show icons next to their actions.",
      },
      {
        title: "Smoother server setup",
        description:
          "The server form no longer flickers while detecting the server type, and sandbox links tell you when they match a profile you already have.",
      },
    ],
  },
  {
    version: "0.14.0",
    date: "2026-12-11",
    highlights: [
      {
        title: "Try a sandbox in one click",
        description:
          "Set up the EHRBase or FerroEHR sandbox, or a local Docker EHRBase, from the Servers view. Each comes with a few starter queries.",
        tourId: "servers",
        routePath: "/servers",
      },
      {
        title: "Share queries and collections",
        description:
          "Copy a query as a link, export your saved queries as a collection, and open links to queries, servers and sandboxes straight in the app. It always asks before importing.",
        tourId: "aql",
        routePath: "/aql",
      },
      {
        title: "Copy requests as code",
        description: "The Request Inspector can copy any request as curl, Python or JavaScript.",
        tourId: "inspector",
      },
      {
        title: "Server type detected for you",
        description:
          "When you create a server profile, the app can work out whether it is EHRBase, Better, FerroEHR or generic.",
      },
      {
        title: "Smoother first run",
        description:
          "Themed checkboxes and radio buttons, and the consent dialog no longer overlaps the app tour.",
      },
    ],
  },
  {
    version: "0.13.0",
    date: "2026-12-09",
    highlights: [
      {
        title: "Example compositions for templates",
        description:
          "The Template Browser has a new Example tab that generates a sample composition for the selected template, in the format, data type and detail level you choose.",
      },
      {
        title: "Sidebar icons",
        description: "The sidebar navigation now uses line icons instead of letters.",
      },
      {
        title: "Linux ARM64 and Arch support",
        description:
          "ARM64 Linux builds are now available, and Arch Linux and Omarchy are supported.",
      },
      {
        title: "More resilient storage",
        description:
          "If the Windows config folder can't be created, the app tries another per-user folder, and a failed server-profile save now shows an error instead of failing silently.",
      },
    ],
  },
  {
    version: "0.12.1",
    date: "2026-12-04",
    highlights: [
      {
        title: "Cleaner Overview on Windows",
        description: "The Overview page no longer shows a stray horizontal scrollbar on Windows.",
      },
    ],
  },
  {
    version: "0.12.0",
    date: "2026-12-02",
    highlights: [
      {
        title: "Manage Better Platform templates",
        description:
          "Delete, retire and unretire templates on Better Platform, and filter the Template Browser by tags.",
        tourId: "templates",
        routePath: "/templates",
      },
      {
        title: "Restore and validate compositions",
        description:
          "Bring back deleted compositions on Better Platform, and validate a composition without saving it.",
      },
      {
        title: "Pick a terminology server from a list",
        description: "Search the HL7 terminology server registry instead of typing a URL by hand.",
        tourId: "terminology",
        routePath: "/terminology",
      },
      {
        title: "Better AQL editing and export",
        description:
          "Template path autocomplete, AQL paths shown beside FLAT paths, and result export that works, now with JSON.",
        tourId: "aql",
        routePath: "/aql",
      },
      {
        title: "More in the Request Inspector",
        description:
          "See the User-Agent on each request, and keep your request history when you switch server profile.",
        tourId: "inspector",
      },
    ],
  },
  {
    version: "0.11.0",
    date: "2026-11-27",
    highlights: [
      {
        title: "Overwrite templates on upload",
        description:
          "Uploading an OPT for a template that already exists can now replace it. On Better Platform, re-uploading an identical template is no longer reported as an error.",
        tourId: "templates",
        routePath: "/templates",
      },
      {
        title: "RM type badges for Better Platform",
        description:
          "Web templates from Better Platform now show RM type badges in the Template Browser, just like on other servers.",
      },
      {
        title: "Better Request Inspector",
        description:
          "XML and HTML request bodies are now syntax-highlighted, and Clear asks for confirmation before wiping the log.",
        tourId: "inspector",
      },
      {
        title: "Server list survives keychain problems",
        description:
          "Your servers are still listed when the OS keychain can't be read, and the app no longer probes the keychain at startup.",
      },
    ],
  },
  {
    version: "0.10.3",
    date: "2026-11-13",
    highlights: [
      {
        title: "More accessible tours and What's New",
        description:
          "Feature tours and this What's New panel are now proper modal dialogs: keyboard focus stays inside, Escape closes them, and screen readers announce them correctly.",
      },
    ],
  },
  {
    version: "0.10.2",
    date: "2026-11-07",
    highlights: [
      {
        title: "Copy a template's ID",
        description:
          "Template Metadata in the Template Browser now shows the template ID, with a copy button so you can paste it straight into a query or API call.",
      },
    ],
  },
  {
    version: "0.10.1",
    date: "2026-11-07",
    highlights: [
      {
        title: "Run queries with Cmd/Ctrl+Enter",
        description:
          "The AQL run shortcut now works reliably: Cmd+Enter on macOS, Ctrl+Enter on Windows and Linux.",
        tourId: "aql",
        routePath: "/aql",
      },
      {
        title: "Better Platform example compositions",
        description:
          "Templates on Better Platform servers now fall back to Better's own example endpoint when the standard one isn't available.",
        tourId: "templates",
        routePath: "/templates",
      },
      {
        title: "HTML responses highlighted in the Inspector",
        description:
          "The Request Inspector now syntax-highlights HTML responses, making error pages easier to read.",
        tourId: "inspector",
      },
      {
        title: "Clearer server list",
        description:
          "An empty server list now links to the sandbox setup guide, and the auth badge shows a key icon with a tooltip.",
        tourId: "servers",
        routePath: "/servers",
      },
    ],
  },
  {
    version: "0.10.0",
    date: "2026-10-09",
    highlights: [
      {
        title: "Custom API path per server",
        description:
          "Server profiles now have an optional REST API path prefix, so CDRs that don't serve openEHR under /rest/openehr/v1 can be connected.",
        tourId: "servers",
        routePath: "/servers",
      },
      {
        title: "Failed and pending requests in the Inspector",
        description:
          "The Request Inspector now shows requests that are still in flight or that failed, so you can see what went wrong instead of an empty log.",
        tourId: "inspector",
      },
      {
        title: "Dismissible error banners",
        description:
          "Request errors and server connection test results can now be dismissed with one click.",
      },
      {
        title: "Syntax-highlighted saved queries",
        description: "Stored AQL queries are now shown with syntax highlighting.",
      },
      {
        title: "Better keyboard and screen reader support",
        description:
          "Tree toggles are real buttons that announce whether they're expanded, and Escape reliably closes dialogs.",
      },
    ],
  },
  {
    version: "0.9.7",
    date: "2026-10-03",
    highlights: [
      {
        title: "Opt-in crash reporting",
        description:
          "If you've enabled anonymous usage analytics, crashes and unexpected errors are now reported too, so they get fixed faster. Crash reports contain only a scrubbed location and, for frontend errors, a bounded error type. A single anonymous session-count ping is still sent per launch, even if you opt out.",
      },
      {
        title: "Visible text selection in the AQL editor",
        description:
          "Selected text in the query editor now stands out clearly, making it easier to copy or edit parts of a query.",
      },
    ],
  },
  {
    version: "0.9.6",
    date: "2026-10-01",
    highlights: [
      {
        title: "Shortcut hints in the sidebar",
        description:
          "Hold Cmd (macOS) or Ctrl (Windows/Linux) for a moment and each sidebar tab shows its keyboard shortcut.",
      },
      {
        title: "Tab shortcuts match the sidebar",
        description:
          "Ctrl/Cmd+number shortcuts now follow the exact order of the tabs in the sidebar.",
      },
      {
        title: "Linux AppImage runs on older distros",
        description:
          "The AppImage is now built on Ubuntu 22.04, so it works on a wider range of Linux versions.",
      },
    ],
  },
  {
    version: "0.9.5",
    date: "2026-10-01",
    highlights: [
      {
        title: "Wayland fix now in the AppImage",
        description:
          "The published Linux AppImage is now repacked reliably, so it starts correctly on Wayland desktops.",
      },
    ],
  },
  {
    version: "0.9.4",
    date: "2026-10-01",
    highlights: [
      {
        title: "More reliable Linux AppImage",
        description:
          "The AppImage now starts correctly on Wayland desktops, so Linux users can run the app without extra workarounds.",
      },
      {
        title: "Steadier Template Browser",
        description:
          "The template panel no longer scrolls sideways, keeping long paths readable without horizontal scrolling.",
      },
    ],
  },
  {
    version: "0.9.3",
    date: "2026-10-01",
    highlights: [
      {
        title: "Full template paths on wide screens",
        description:
          "Long paths in the Template Browser are no longer cut off early when the window is wide, so you can read the whole path.",
      },
    ],
  },
  {
    version: "0.9.2",
    date: "2026-09-30",
    highlights: [
      {
        title: "Easier-to-read text",
        description:
          "Text contrast has been raised throughout the app to meet WCAG AA, so labels and secondary text are clearer everywhere.",
      },
      {
        title: "AQL editor remembers your query",
        description:
          "Your query is no longer lost when you switch to another view and come back to the AQL runner.",
        tourId: "aql",
        routePath: "/aql",
      },
    ],
  },
  {
    version: "0.9.1",
    date: "2026-09-23",
    highlights: [
      {
        title: "Sort the template list",
        description:
          "Sort templates by creation date, template ID, or concept, in either direction. The list now shows the newest templates first by default.",
        tourId: "templates",
        routePath: "/templates",
      },
      {
        title: "Dashboard icons",
        description:
          "The EHR, composition, and template counts on the dashboard now have icons, so you can tell them apart at a glance.",
        tourId: "dashboard",
        routePath: "/dashboard",
      },
    ],
  },
  {
    version: "0.9.0",
    date: "2026-09-07",
    highlights: [
      {
        title: "Terminology Browser",
        description:
          "Look up codes across terminology systems from a new standalone Terminology Browser, with per-tab explanations, worked examples, and a guided tour.",
        tourId: "terminology",
        routePath: "/terminology",
      },
      {
        title: "EHR status history & compositions tab",
        description:
          "The EHR detail view now shows full EHR_STATUS version history and a dedicated Compositions tab, with contributions reconstructed for context.",
        tourId: "ehrs",
        routePath: "/ehrs",
      },
      {
        title: "DIRECTORY version history",
        description:
          "Step through a folder's version history, view it at any point in time, and edit DIRECTORY entries as raw JSON when you need finer control.",
        tourId: "ehrs",
        routePath: "/ehrs",
      },
      {
        title: "Native save dialog for templates",
        description:
          "Downloading a template's OPT XML now opens your OS's native save dialog and confirms with a success toast, instead of a silent browser download.",
        tourId: "templates",
        routePath: "/templates",
      },
      {
        title: "FerroEHR composition fix",
        description:
          "Fixed creating and updating compositions against FerroEHR and EHRBase, and fixed EHR ID prefix search to work as a proper filter.",
      },
    ],
  },
  {
    version: "0.8.0",
    date: "2026-08-28",
    highlights: [
      {
        title: "Manage the DIRECTORY",
        description:
          "Create, rename, and delete DIRECTORY folders directly from the EHR Browser, on top of last release's read-only folder view.",
        tourId: "ehrs",
        routePath: "/ehrs",
      },
      {
        title: "Live dashboard",
        description:
          "The landing page now shows live EHR, composition, and template counts pulled straight from your connected server instead of a static welcome screen.",
        tourId: "dashboard",
        routePath: "/dashboard",
      },
      {
        title: "Sort and filter the EHR list",
        description:
          "Sort EHRs by creation date (ascending or descending) and filter by DIRECTORY entries, right from the EHR Browser's filter builder.",
        tourId: "ehrs",
        routePath: "/ehrs",
      },
      {
        title: "Template tools",
        description:
          "Download a template's OPT XML, upload new templates from the panel header, and collapse nodes in the OPT tree to focus on the part you care about.",
        tourId: "templates",
        routePath: "/templates",
      },
    ],
  },
  {
    version: "0.7.0",
    date: "2026-08-27",
    highlights: [
      {
        title: "Contribution audit trail",
        description:
          "Every write to an EHR — creating or updating a composition — is wrapped in a CONTRIBUTION with a full audit trail: who changed it, when, and why. Open it from any composition or EHR.",
      },
      {
        title: "Browse the DIRECTORY",
        description:
          "Explore an EHR's DIRECTORY — the versioned folder hierarchy linking compositions into a navigable structure — right from the EHR Browser.",
        tourId: "ehrs",
        routePath: "/ehrs",
      },
      {
        title: "Stored queries",
        description:
          "Server-defined STORED_QUERY definitions now show up in the AQL Runner — pick one, fill in its parameters, and run it without writing AQL by hand.",
        tourId: "aql",
        routePath: "/aql",
      },
      {
        title: "Feature tours",
        description:
          "Every major screen now has a short, skippable walkthrough of its key features. Look for the compass icon in a view's header to replay one any time.",
      },
      {
        title: "What's New",
        description:
          "This panel — a quick summary of what changed after an update, without digging through the full changelog. Reopen it any time from Settings.",
      },
    ],
  },
];

/** Parses "major.minor.patch" into a comparable tuple. Non-numeric or malformed input sorts as 0.0.0. */
function parseVersion(version: string): [number, number, number] {
  const parts = version.split(".").map((p) => Number.parseInt(p, 10));
  return [parts[0] || 0, parts[1] || 0, parts[2] || 0];
}

/** Returns -1/0/1 as `a` is older/equal/newer than `b`. */
export function compareVersions(a: string, b: string): number {
  const [aMaj, aMin, aPatch] = parseVersion(a);
  const [bMaj, bMin, bPatch] = parseVersion(b);
  if (aMaj !== bMaj) return aMaj < bMaj ? -1 : 1;
  if (aMin !== bMin) return aMin < bMin ? -1 : 1;
  if (aPatch !== bPatch) return aPatch < bPatch ? -1 : 1;
  return 0;
}

/**
 * Entries strictly newer than `lastSeenVersion`, oldest first (so a user who
 * skipped several releases sees them in chronological order). Returns all
 * entries if `lastSeenVersion` is null — callers gate that case themselves
 * (a fresh install shouldn't be shown the full history, see `useWhatsNewStore`).
 */
export function getEntriesSince(lastSeenVersion: string | null): WhatsNewEntry[] {
  const entries = lastSeenVersion
    ? WHATS_NEW.filter((e) => compareVersions(e.version, lastSeenVersion) > 0)
    : WHATS_NEW.slice();
  return entries.sort((a, b) => compareVersions(a.version, b.version));
}
