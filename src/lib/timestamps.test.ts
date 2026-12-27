import { afterEach, describe, expect, it, vi } from "vitest";
import { localDay, readableTimestamp } from "./timestamps";

describe("readableTimestamp", () => {
  it("formats a date-time, with seconds on request", () => {
    const value = "2026-03-05T14:07:09";
    expect(readableTimestamp(value, { locale: "en-GB" })).toBe("5 Mar 2026, 14:07");
    expect(readableTimestamp(value, { locale: "en-GB", seconds: true })).toBe(
      "5 Mar 2026, 14:07:09",
    );
  });

  it("accepts nanoseconds, compact offsets and zone suffixes", () => {
    for (const value of [
      "2026-03-05T14:07:09.123456789Z",
      "2026-03-05T14:07:09+0100",
      "2026-03-05T14:07:09+01:00[Europe/Zurich]",
    ]) {
      expect(readableTimestamp(value)).not.toBeNull();
    }
  });

  it("does not shift a date-only value", () => {
    expect(readableTimestamp("2026-03-05", { locale: "en-GB" })).toBe("5 Mar 2026");
  });

  it("leaves partial and unknown values alone", () => {
    for (const value of [
      "2026-03",
      "2026",
      "yesterday",
      "",
      "2026-13-45T99:99:00Z",
      "2026-02-30",
      "2026-02-30T10:00:00Z",
    ]) {
      expect(readableTimestamp(value)).toBeNull();
    }
  });
});

describe("in a fixed time zone", () => {
  afterEach(() => vi.unstubAllEnvs());

  it("moves a late UTC time to the viewer's next day", () => {
    vi.stubEnv("TZ", "Asia/Tokyo");
    expect(localDay("2026-03-05T23:30:00Z")).toBe("2026-03-06");
  });

  it("applies the written offset", () => {
    vi.stubEnv("TZ", "UTC");
    for (const value of [
      "2026-03-05T14:07:09.123456789+01:00",
      "2026-03-05T14:07:09+0100",
      "2026-03-05T14:07:09+01:00[Europe/Zurich]",
    ]) {
      expect(readableTimestamp(value, { locale: "en-GB" })).toBe("5 Mar 2026, 13:07");
    }
  });
});

describe("localDay", () => {
  it("uses the viewer's day, not the day written in the string", () => {
    const value = "2026-03-05T23:30:00Z";
    const date = new Date(value);
    expect(localDay(value)).toBe(`2026-03-${String(date.getDate()).padStart(2, "0")}`);
  });

  it("falls back to the date portion", () => {
    expect(localDay("2026-03-05")).toBe("2026-03-05");
  });
});
