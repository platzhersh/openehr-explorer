import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";

const { saveQuery, loadSavedQueries, queryStore, serverStore } = vi.hoisted(() => {
  const queryStore = {
    queryText: "",
    savedQueries: [] as { name: string; query: string }[],
  };
  const serverStore = {
    profiles: [] as Record<string, unknown>[],
    saveProfile: vi.fn(),
    setActiveServer: vi.fn(),
  };
  return {
    queryStore,
    serverStore,
    saveQuery: vi.fn(async () => {}),
    loadSavedQueries: vi.fn(async () => {}),
  };
});

vi.mock("./query", () => ({
  useQueryStore: () => ({ ...queryStore, saveQuery, loadSavedQueries }),
}));
vi.mock("./server", () => ({ useServerStore: () => serverStore }));

import { MAX_COLLECTION_BYTES } from "../lib/deepLink";
import { useDeepLinkStore } from "./deepLink";

const collectionLink = (url = "https://example.org/openehr-explorer.json") =>
  `openehr-explorer://open-collection?url=${encodeURIComponent(url)}`;

const body = (queries: { name: string; query: string }[]) =>
  new Response(JSON.stringify({ queries }), { status: 200 });

beforeEach(() => {
  setActivePinia(createPinia());
  queryStore.savedQueries = [];
  serverStore.profiles = [];
  saveQuery.mockClear();
  serverStore.saveProfile.mockClear();
  serverStore.setActiveServer.mockClear();
  vi.restoreAllMocks();
});

describe("importing a collection", () => {
  it("skips a query that appears twice in the file", async () => {
    vi.spyOn(globalThis, "fetch").mockResolvedValue(
      body([
        { name: "a", query: "SELECT 1" },
        { name: "a", query: "SELECT 1" },
        { name: "b", query: "SELECT 2" },
      ]),
    );
    const store = useDeepLinkStore();
    store.receive(collectionLink());
    const outcome = await store.apply();
    expect(saveQuery).toHaveBeenCalledTimes(2);
    expect(outcome?.message).toBe("Imported 2 of 3 queries.");
  });

  it("saves nothing once the link is dismissed during the download", async () => {
    let release: (r: Response) => void = () => {};
    vi.spyOn(globalThis, "fetch").mockReturnValue(
      new Promise<Response>((resolve) => {
        release = resolve;
      }),
    );
    const store = useDeepLinkStore();
    store.receive(collectionLink());
    const applying = store.apply();
    store.dismiss();
    release(body([{ name: "a", query: "SELECT 1" }]));
    expect(await applying).toBeNull();
    expect(saveQuery).not.toHaveBeenCalled();
  });

  it("stops saving when the link is dismissed part-way through", async () => {
    vi.spyOn(globalThis, "fetch").mockResolvedValue(
      body([
        { name: "a", query: "SELECT 1" },
        { name: "b", query: "SELECT 2" },
      ]),
    );
    const store = useDeepLinkStore();
    saveQuery.mockImplementationOnce(async () => store.dismiss());
    store.receive(collectionLink());
    expect(await store.apply()).toBeNull();
    expect(saveQuery).toHaveBeenCalledTimes(1);
  });

  it("refuses a body over the limit and stops reading it", async () => {
    const cancel = vi.fn();
    const chunk = new Uint8Array(MAX_COLLECTION_BYTES);
    const stream = new ReadableStream<Uint8Array>({
      pull(controller) {
        controller.enqueue(chunk);
      },
      cancel,
    });
    vi.spyOn(globalThis, "fetch").mockResolvedValue(new Response(stream, { status: 200 }));
    const store = useDeepLinkStore();
    store.receive(collectionLink());
    await expect(store.apply()).rejects.toThrow("too large");
    expect(cancel).toHaveBeenCalled();
  });

  it("counts bytes, not characters", async () => {
    // Each "é" is two bytes, so this is under the limit in characters but over in bytes.
    const text = "é".repeat(MAX_COLLECTION_BYTES / 2 + 1);
    vi.spyOn(globalThis, "fetch").mockResolvedValue(new Response(text, { status: 200 }));
    const store = useDeepLinkStore();
    store.receive(collectionLink());
    await expect(store.apply()).rejects.toThrow("too large");
  });
});

describe("adding a server from a link", () => {
  const link = (extra = "") =>
    `openehr-explorer://add-server?name=Demo&url=${encodeURIComponent("https://cdr.example.org/ehrbase")}&type=ehrbase${extra}`;

  it("reuses a profile that is set up the same way", async () => {
    serverStore.profiles = [
      {
        id: "p1",
        name: "Mine",
        base_url: "https://cdr.example.org/ehrbase",
        server_type: "ehrbase",
      },
    ];
    const store = useDeepLinkStore();
    store.receive(link());
    await store.apply();
    expect(serverStore.saveProfile).not.toHaveBeenCalled();
    expect(serverStore.setActiveServer).toHaveBeenCalledWith("p1");
  });

  it("adds a new profile when the API path prefix differs", async () => {
    serverStore.profiles = [
      {
        id: "p1",
        name: "Mine",
        base_url: "https://cdr.example.org/ehrbase",
        server_type: "ehrbase",
        api_path_prefix: "/other/v1",
      },
    ];
    const store = useDeepLinkStore();
    store.receive(link());
    await store.apply();
    expect(serverStore.saveProfile).toHaveBeenCalledOnce();
  });

  it("adds a new profile when the server type differs", async () => {
    serverStore.profiles = [
      {
        id: "p1",
        name: "Mine",
        base_url: "https://cdr.example.org/ehrbase",
        server_type: "generic",
      },
    ];
    const store = useDeepLinkStore();
    store.receive(link());
    await store.apply();
    expect(serverStore.saveProfile).toHaveBeenCalledOnce();
  });
});

describe("receiving a second link", () => {
  it("does not replace one awaiting confirmation", () => {
    const store = useDeepLinkStore();
    store.receive("openehr-explorer://open-query?aql=SELECT+1");
    const first = store.pending;
    store.receive("openehr-explorer://open-query?aql=SELECT+2");
    expect(store.pending).toBe(first);
    expect(store.error).toMatch(/waiting for confirmation/);
  });

  it("is accepted once the previous link is dismissed", () => {
    const store = useDeepLinkStore();
    store.receive("openehr-explorer://open-query?aql=SELECT+1");
    store.dismiss();
    store.receive("openehr-explorer://open-query?aql=SELECT+2");
    expect(store.pending?.action).toMatchObject({ aql: "SELECT 2" });
    expect(store.error).toBeNull();
  });
});
