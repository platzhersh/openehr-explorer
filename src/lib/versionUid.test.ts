import { describe, expect, it } from "vitest";
import { precedingVersionUid } from "./versionUid";

const loaded = { uid: { value: "abc::local::2" } };

describe("precedingVersionUid", () => {
  it("takes the version from the loaded composition when the route has none", () => {
    expect(precedingVersionUid("abc", loaded)).toBe("abc::local::2");
  });

  it("keeps the version the route names, so a stale one is still refused", () => {
    expect(precedingVersionUid("abc::local::1", loaded)).toBe("abc::local::1");
  });

  it("ignores a composition that is not the route's", () => {
    expect(precedingVersionUid("def", loaded)).toBe("def");
  });

  it.each([null, {}, { uid: {} }])("keeps the route's id when %o names none", (composition) => {
    expect(precedingVersionUid("abc", composition)).toBe("abc");
  });
});
