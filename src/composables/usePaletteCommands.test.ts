import { describe, expect, it } from "vitest";
import { effectScope, ref } from "vue";
import { contextCommands, usePaletteCommands } from "./usePaletteCommands";

describe("usePaletteCommands", () => {
  it("lists a view's commands while it is mounted and drops them afterwards", () => {
    expect(contextCommands()).toEqual([]);
    const scope = effectScope();
    scope.run(() =>
      usePaletteCommands(() => [{ id: "x:a", label: "A", keywords: [], run: () => {} }]),
    );
    expect(contextCommands().map((c) => c.id)).toEqual(["x:a"]);
    scope.stop();
    expect(contextCommands()).toEqual([]);
  });

  it("re-evaluates the getter, so commands can come and go", () => {
    const hasResult = ref(false);
    const scope = effectScope();
    scope.run(() =>
      usePaletteCommands(() =>
        hasResult.value ? [{ id: "x:export", label: "Export", keywords: [], run: () => {} }] : [],
      ),
    );
    expect(contextCommands()).toEqual([]);
    hasResult.value = true;
    expect(contextCommands().map((c) => c.id)).toEqual(["x:export"]);
    scope.stop();
  });

  it("keeps several views' commands separate", () => {
    const a = effectScope();
    const b = effectScope();
    a.run(() => usePaletteCommands(() => [{ id: "a", label: "A", keywords: [] }]));
    b.run(() => usePaletteCommands(() => [{ id: "b", label: "B", keywords: [] }]));
    expect(contextCommands().map((c) => c.id)).toEqual(["a", "b"]);
    a.stop();
    expect(contextCommands().map((c) => c.id)).toEqual(["b"]);
    b.stop();
  });
});
