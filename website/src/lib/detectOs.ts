// Detects the visitor's desktop OS from the browser. Shared by the hero
// download button and the install section so they always agree. Returns
// null for phones, tablets and anything unrecognised, so callers can show
// a neutral "choose your system" state instead of a wrong download.
import type { OsId } from "./latestRelease";

type UserAgentData = { mobile?: boolean; platform?: string };

function platformFromString(value: string): OsId | null {
  if (value.includes("win")) return "windows";
  if (value.includes("mac")) return "macos";
  if (value.includes("linux")) return "linux";
  return null;
}

function isMobileUA(ua: string): boolean {
  if (/iphone|ipad|ipod|android/.test(ua)) return true;
  if (navigator.maxTouchPoints <= 1) return false;
  // iPadOS's "desktop" Safari and Chrome's Android "desktop site" mode
  // both report as a plain desktop UA (Macintosh / X11 Linux) but,
  // unlike a real PC, expose multiple touch points.
  return ua.includes("macintosh") || ua.includes("linux");
}

function detectFromUserAgentData(uaData: UserAgentData | undefined): OsId | null {
  if (!uaData || uaData.mobile) return null; // phone/tablet
  return platformFromString((uaData.platform || "").toLowerCase());
}

export function detectOS(): OsId | null {
  const ua = (navigator.userAgent || "").toLowerCase();
  if (isMobileUA(ua)) return null; // phone/tablet
  const uaData = (navigator as Navigator & { userAgentData?: UserAgentData }).userAgentData;
  return detectFromUserAgentData(uaData) || platformFromString(ua);
}
