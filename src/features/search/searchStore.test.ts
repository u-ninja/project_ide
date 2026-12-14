import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { initialSearchState, resetSearch, useSearch } from "./searchStore";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const textHit = (line: number) => ({ relPath: "a.ts", line, column: 1, preview: "needle", matchStart: 0, matchLen: 6 });
const s = () => useSearch.getState();
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd);
const lastCall = (cmd: string) => { const all = calls(cmd); return all[all.length - 1]; };

beforeEach(() => {
  vi.useFakeTimers();
  vi.clearAllMocks();
  resetSearch();
  vi.mocked(invoke).mockImplementation((async (cmd: string) =>
    cmd === "search_text" ? { items: [textHit(1)], truncated: false } : { items: [], truncated: false }) as never);
});
afterEach(() => vi.useRealTimers());

describe("search store", () => {
  it("typing is debounced: several keystrokes make one search", async () => {
    s().setQuery("n");
    s().setQuery("ne");
    s().setQuery("needle");
    expect(calls("search_text")).toHaveLength(0);
    await vi.advanceTimersByTimeAsync(300);
    expect(calls("search_text")).toHaveLength(1);
    expect(calls("search_text")[0][1]).toEqual({ query: "needle", opts: { regex: false, caseSensitive: false } });
    expect(s().text?.items).toHaveLength(1);
  });

  it("an empty or whitespace query clears the results without searching", async () => {
    s().setQuery("needle");
    await vi.advanceTimersByTimeAsync(300);
    s().setQuery("   ");
    await vi.advanceTimersByTimeAsync(300);
    expect(calls("search_text")).toHaveLength(1);
    expect(s()).toMatchObject({ text: null, symbols: null, searching: false, error: null });
  });

  it("switching to symbols re-runs the same query as a symbol search", async () => {
    s().setQuery("needle");
    await vi.advanceTimersByTimeAsync(300);
    s().setMode("symbols");
    await vi.advanceTimersByTimeAsync(0);
    expect(calls("search_symbols")).toHaveLength(1);
    expect(calls("search_symbols")[0][1]).toEqual({ query: "needle" });
    expect(s()).toMatchObject({ mode: "symbols", text: null });
  });

  it("toggling an option re-runs immediately with it", async () => {
    s().setQuery("needle");
    await vi.advanceTimersByTimeAsync(300);
    s().toggleOption("caseSensitive");
    await vi.advanceTimersByTimeAsync(0);
    expect(lastCall("search_text")[1]).toEqual({ query: "needle", opts: { regex: false, caseSensitive: true } });
    s().toggleOption("regex");
    await vi.advanceTimersByTimeAsync(0);
    expect(lastCall("search_text")[1]).toMatchObject({ opts: { regex: true, caseSensitive: true } });
  });

  it("a slow older response never replaces a newer one", async () => {
    let resolveFirst: (v: unknown) => void = () => {};
    vi.mocked(invoke).mockImplementationOnce((() => new Promise((r) => (resolveFirst = r))) as never);
    s().setQuery("old");
    await vi.advanceTimersByTimeAsync(300); // first search starts and hangs
    vi.mocked(invoke).mockImplementation((async () => ({ items: [textHit(2)], truncated: false })) as never);
    s().setQuery("new");
    await vi.advanceTimersByTimeAsync(300);
    expect(s().text?.items[0].line).toBe(2);
    resolveFirst({ items: [textHit(99)], truncated: true });
    await vi.advanceTimersByTimeAsync(0);
    expect(s().text?.items[0].line).toBe(2);
    expect(s().text?.truncated).toBe(false);
  });

  it("a backend error becomes a readable message and clears stale results", async () => {
    s().setQuery("ok");
    await vi.advanceTimersByTimeAsync(300);
    vi.mocked(invoke).mockRejectedValue("Invalid regular expression: unclosed group");
    s().toggleOption("regex");
    await vi.advanceTimersByTimeAsync(0);
    expect(s().error).toBe("Invalid regular expression: unclosed group");
    expect(s().text).toBeNull();
    expect(s().searching).toBe(false);
  });

  it("keeps the truncated flag", async () => {
    vi.mocked(invoke).mockResolvedValue({ items: [textHit(1)], truncated: true } as never);
    s().setQuery("needle");
    await vi.advanceTimersByTimeAsync(300);
    expect(s().text?.truncated).toBe(true);
  });

  it("resetSearch cancels a pending search", async () => {
    s().setQuery("needle");
    resetSearch();
    await vi.advanceTimersByTimeAsync(500);
    expect(calls("search_text")).toHaveLength(0);
    expect(s()).toMatchObject({ ...initialSearchState });
  });
});
