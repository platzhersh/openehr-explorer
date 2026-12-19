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

const track = vi.hoisted(() => vi.fn());
vi.mock("../composables/useAnalytics", () => ({ useAnalytics: () => ({ track }) }));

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
  track.mockClear();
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

  it("aborts the download on dismiss, so a later link is accepted at once", async () => {
    let signal: AbortSignal | undefined;
    vi.spyOn(globalThis, "fetch").mockImplementation(
      (_url, init) =>
        new Promise<Response>((_resolve, reject) => {
          signal = init?.signal ?? undefined;
          signal?.addEventListener("abort", () => reject(new Error("aborted")));
        }),
    );
    const store = useDeepLinkStore();
    store.receive(collectionLink());
    const applying = store.apply();
    store.dismiss();
    expect(signal?.aborted).toBe(true);
    expect(await applying).toBeNull();
    store.receive("openehr-explorer://open-query?aql=SELECT+1");
    expect(store.pending?.action.kind).toBe("open-query");
  });

  it("gives up on a download that never answers", async () => {
    vi.useFakeTimers();
    try {
      vi.spyOn(globalThis, "fetch").mockImplementation(
        (_url, init) =>
          new Promise<Response>((_resolve, reject) => {
            init?.signal?.addEventListener("abort", () => reject(new Error("aborted")));
          }),
      );
      const store = useDeepLinkStore();
      store.receive(collectionLink());
      const applying = store.apply();
      const settled = expect(applying).rejects.toThrow("Could not download");
      await vi.advanceTimersByTimeAsync(30_000);
      await settled;
    } finally {
      vi.useRealTimers();
    }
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

  it("does not select the profile or navigate if dismissed while it saves", async () => {
    const store = useDeepLinkStore();
    serverStore.saveProfile.mockImplementationOnce(async () => store.dismiss());
    store.receive(link());
    expect(await store.apply()).toBeNull();
    expect(serverStore.saveProfile).toHaveBeenCalledOnce();
    expect(serverStore.setActiveServer).not.toHaveBeenCalled();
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

describe("link outcome analytics", () => {
  const queryLink = "openehr-explorer://open-query?aql=SELECT%201&src=badge";

  it("counts a confirmed link as applied, with only the action and source", async () => {
    const store = useDeepLinkStore();
    store.receive(queryLink);
    await store.apply();
    expect(track).toHaveBeenCalledWith("deep_link_applied", { action: "open-query", src: "badge" });
  });

  it("counts a cancelled link as dismissed, not applied", () => {
    const store = useDeepLinkStore();
    store.receive(queryLink);
    store.dismiss();
    expect(track).toHaveBeenCalledWith("deep_link_dismissed", {
      action: "open-query",
      src: "badge",
    });
    expect(track).not.toHaveBeenCalledWith("deep_link_applied", expect.anything());
  });

  it("does not count a dismissal when nothing is pending", () => {
    useDeepLinkStore().dismiss();
    expect(track).not.toHaveBeenCalled();
  });

  it("counts an unparseable link as failed without any link content", () => {
    useDeepLinkStore().receive("openehr-explorer://nope?x=secret");
    expect(track).toHaveBeenCalledWith("deep_link_failed", { reason: "invalid_link" });
  });

  it("counts a failed download as failed and keeps it pending for a retry", async () => {
    vi.spyOn(globalThis, "fetch").mockRejectedValue(new Error("offline"));
    const store = useDeepLinkStore();
    store.receive(collectionLink());
    await expect(store.apply()).rejects.toThrow();
    expect(track).toHaveBeenCalledWith("deep_link_failed", {
      action: "open-collection",
      src: "none",
      reason: "apply_failed",
    });
    expect(track).not.toHaveBeenCalledWith("deep_link_applied", expect.anything());
  });
});

describe("add-sandbox link", () => {
  const link = "openehr-explorer://add-sandbox?preset=ferroehr_public";

  it("selects a matching profile and says so instead of doing nothing", async () => {
    serverStore.profiles = [
      {
        id: "p1",
        name: "_FerroEHR Sandbox",
        base_url: "https://sandbox.ferroehr.eu/ferroehr",
        server_type: "ferro_ehr",
        api_path_prefix: null,
      },
    ];
    const store = useDeepLinkStore();
    store.receive(link);
    const outcome = await store.apply();
    expect(serverStore.setActiveServer).toHaveBeenCalledWith("p1");
    expect(outcome).toEqual({
      route: "/servers",
      message: '"_FerroEHR Sandbox" is already set up; selected it.',
    });
  });

  it("leaves setup to the server manager when no profile matches", async () => {
    const store = useDeepLinkStore();
    store.receive(link);
    expect(await store.apply()).toEqual({
      route: "/servers",
      query: { sandbox: "ferroehr_public" },
    });
    expect(serverStore.setActiveServer).not.toHaveBeenCalled();
  });
});
