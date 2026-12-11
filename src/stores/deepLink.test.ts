import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";

vi.mock("./query", () => ({ useQueryStore: () => ({}) }));
vi.mock("./server", () => ({ useServerStore: () => ({}) }));

import { useDeepLinkStore } from "./deepLink";

describe("deepLink store receive()", () => {
  beforeEach(() => setActivePinia(createPinia()));

  it("does not let a second link replace one awaiting confirmation", () => {
    const store = useDeepLinkStore();
    store.receive("openehr-explorer://open-query?aql=SELECT+1");
    const first = store.pending;
    store.receive("openehr-explorer://open-query?aql=SELECT+2");
    expect(store.pending).toBe(first);
    expect(store.error).toMatch(/waiting for confirmation/);
  });

  it("accepts a new link once the previous one is dismissed", () => {
    const store = useDeepLinkStore();
    store.receive("openehr-explorer://open-query?aql=SELECT+1");
    store.dismiss();
    store.receive("openehr-explorer://open-query?aql=SELECT+2");
    expect(store.pending?.action).toMatchObject({ aql: "SELECT 2" });
    expect(store.error).toBeNull();
  });
});
