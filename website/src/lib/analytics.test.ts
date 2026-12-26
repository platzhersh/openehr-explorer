import { describe, expect, it } from "vitest";
import {
  eventForCommand,
  eventForLink,
  safePageUrl,
  safeReferrer,
} from "./analytics";

const SITE = "https://openehr-explorer.dev";
const GH = "https://github.com/platzhersh/openehr-explorer";

describe("safePageUrl", () => {
  it("drops shared content from open.html and q.html", () => {
    expect(
      safePageUrl(
        `${SITE}/open.html?action=open-query&aql=SELECT%20secret&title=t&src=badge`,
      ),
    ).toBe(`${SITE}/open.html?src=badge`);
    expect(
      safePageUrl(
        `${SITE}/open.html?action=add-server&url=https://cdr.local&name=x`,
      ),
    ).toBe(`${SITE}/open.html`);
    expect(safePageUrl(`${SITE}/q.html#secret`)).toBe(`${SITE}/q.html`);
  });

  it("keeps campaign labels but not free text in them", () => {
    expect(safePageUrl(`${SITE}/?utm_source=openehr-campus`)).toBe(
      `${SITE}/?utm_source=openehr-campus`,
    );
    expect(safePageUrl(`${SITE}/?utm_source=SELECT%20secret`)).toBe(`${SITE}/`);
  });
});

describe("safeReferrer", () => {
  it("drops the query and hash", () => {
    expect(safeReferrer(`${SITE}/open.html?aql=secret#x`)).toBe(
      `${SITE}/open.html`,
    );
    expect(safeReferrer("https://openehr.org/openehr-campus/")).toBe(
      "https://openehr.org/openehr-campus/",
    );
    expect(safeReferrer("")).toBe("");
  });
});

describe("eventForLink", () => {
  it.each([
    [
      `${GH}/releases/download/v1/openEHR.Explorer_1_aarch64.dmg`,
      ["Install", "macos", "dmg"],
    ],
    [
      `${SITE}/downloads/1/openEHR.Explorer_1_x64-setup.exe`,
      ["Install", "windows", "exe"],
    ],
    [
      `${SITE}/downloads/1/openEHR.Explorer_1_x64.msi`,
      ["Install", "windows", "msi"],
    ],
    [
      `${GH}/releases/download/v1/openEHR.Explorer_1_amd64.deb`,
      ["Install", "linux", "deb"],
    ],
    [
      `${GH}/releases/download/v1/openEHR.Explorer_1_amd64.AppImage`,
      ["Install", "linux", "appimage"],
    ],
    [
      "https://apps.microsoft.com/detail/x",
      ["Install", "windows", "microsoft-store"],
    ],
    [GH, ["GitHub", "repository"]],
    [`${GH}/releases`, ["GitHub", "releases"]],
    [
      "openehr-explorer://open-query?aql=secret&src=share",
      ["Open in app", "open-query", "share"],
    ],
    [
      "openehr-explorer://open-query?aql=x&src=not%20a%20label",
      ["Open in app", "open-query"],
    ],
  ])("%s", (href, event) => expect(eventForLink(href)).toEqual(event));

  it("ignores other links", () => {
    expect(eventForLink("https://github.com/someone/else")).toBeNull();
    expect(eventForLink(`${SITE}/docs.html`)).toBeNull();
    expect(eventForLink("openehr-explorer://unknown?aql=secret")).toBeNull();
  });
});

describe("eventForCommand", () => {
  it("recognises install commands only", () => {
    expect(
      eventForCommand(
        "brew install --cask platzhersh/openehr-explorer/openehr-explorer",
      ),
    ).toEqual(["Install", "macos", "homebrew"]);
    expect(
      eventForCommand(
        "scoop bucket add x https://x\nscoop install openehr-explorer",
      ),
    ).toEqual(["Install", "windows", "scoop"]);
    expect(
      eventForCommand("sudo apt update && sudo apt install open-ehr-explorer"),
    ).toEqual(["Install", "linux", "apt"]);
    expect(eventForCommand("yay -S open-ehr-explorer-bin")).toEqual([
      "Install",
      "linux",
      "aur",
    ]);
    expect(
      eventForCommand("sudo apt install ./openEHR.Explorer_1_amd64.deb"),
    ).toEqual(["Install", "linux", "deb"]);
    expect(eventForCommand("docker compose up -d")).toBeNull();
    expect(eventForCommand("brew install rust")).toBeNull();
  });
});
